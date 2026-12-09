//! Wrapper around the bundled avrdude: argument building, output parsing, running.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Operation {
    /// Write a fuse byte, for example `lfuse` = 0xFF.
    WriteFuse { name: String, value: u8 },
    /// Write a bundled firmware file (file name only, resolved inside the firmware folder).
    WriteFlash { file: String },
    /// Write a hex file built by the app itself (absolute path). Never taken from the UI.
    #[serde(skip)]
    WriteFlashFile { path: PathBuf },
    /// Chip erase.
    Erase,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobSpec {
    pub programmer: String,
    pub part: String,
    pub port: Option<String>,
    pub baud: Option<u32>,
    #[serde(default)]
    pub operations: Vec<Operation>,
    /// Pass -D (skip chip erase) when writing flash through a bootloader.
    #[serde(default)]
    pub no_erase: bool,
    /// Pass -n (do not write anything), used for read-only probing.
    #[serde(default)]
    pub dry_run: bool,
    /// Pass -F (carry on despite a signature mismatch), used when the chip type is not known yet.
    #[serde(default)]
    pub force: bool,
    /// Extra arguments set by the backend only (never taken from the UI).
    #[serde(skip)]
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Ok,
    /// Bootloader answered with garbage or not at all ("not in sync").
    NotInSync,
    /// Programmer or ISP host did not answer.
    NoResponse,
    /// Port busy, missing or access denied.
    PortError,
    /// Signature read as 0x000000: chip dead, shorted or wiring wrong.
    SignatureZero,
    /// Signature read as 0xFFFFFF: no chip answering.
    SignatureFF,
    /// Signature differs from the selected part.
    SignatureMismatch,
    Cancelled,
    /// The tool went silent or ran far too long and was stopped.
    TimedOut,
    Failed,
}

/// Result of one avrdude run.
#[derive(Debug, Clone)]
pub struct JobResult {
    /// `Outcome::Ok` only when avrdude itself reported success.
    pub outcome: Outcome,
    pub signature: Option<String>,
}

pub fn firmware_path(firmware_dir: &Path, file: &str) -> Result<PathBuf, AppError> {
    let ok_name = !file.is_empty()
        && file
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        && !file.contains("..");
    if !ok_name {
        return Err(AppError::new("Invalid firmware file name."));
    }
    let p = firmware_dir.join(file);
    if !p.is_file() {
        return Err(AppError::new(format!(
            "Firmware file {file} is missing from the app."
        )));
    }
    Ok(p)
}

pub fn valid_port(port: &str) -> bool {
    let up = port.to_ascii_uppercase();
    up.strip_prefix("COM")
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
}

fn valid_token(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn build_args(
    conf: &Path,
    firmware_dir: &Path,
    job: &JobSpec,
) -> Result<Vec<String>, AppError> {
    if !valid_token(&job.programmer) || !valid_token(&job.part) {
        return Err(AppError::new("Invalid programmer or chip type."));
    }
    let mut a = vec![
        "-C".to_string(),
        conf.to_string_lossy().into_owned(),
        "-c".to_string(),
        job.programmer.clone(),
        "-p".to_string(),
        job.part.clone(),
    ];
    if let Some(port) = &job.port {
        if !valid_port(port) {
            return Err(AppError::new("Invalid serial port name."));
        }
        a.push("-P".into());
        a.push(port.clone());
    }
    if let Some(b) = job.baud {
        a.push("-b".into());
        a.push(b.to_string());
    }
    if job.no_erase {
        a.push("-D".into());
    }
    if job.force {
        a.push("-F".into());
    }
    if job.dry_run {
        // -v makes avrdude print the device signature, which probing relies on.
        a.push("-n".into());
        a.push("-v".into());
    }
    for op in &job.operations {
        match op {
            Operation::WriteFuse { name, value } => {
                if !matches!(name.as_str(), "lfuse" | "hfuse" | "efuse" | "lock") {
                    return Err(AppError::new("Invalid fuse name."));
                }
                a.push("-U".into());
                a.push(format!("{name}:w:0x{value:02X}:m"));
            }
            Operation::WriteFlash { file } => {
                let p = firmware_path(firmware_dir, file)?;
                a.push("-U".into());
                a.push(format!("flash:w:{}:i", p.to_string_lossy()));
            }
            Operation::WriteFlashFile { path } => {
                if !path.is_absolute() || !path.is_file() {
                    return Err(AppError::new("The program file to upload is missing."));
                }
                a.push("-U".into());
                a.push(format!("flash:w:{}:i", path.to_string_lossy()));
            }
            Operation::Erase => a.push("-e".into()),
        }
    }
    a.extend(job.extra_args.iter().cloned());
    Ok(a)
}

/// Extracts the device signature (as `1E950F`) from avrdude output.
pub fn parse_signature(output: &str) -> Option<String> {
    let line = output
        .lines()
        .find(|l| l.to_ascii_lowercase().contains("device signature ="))?;
    let rest = &line[line.find('=')? + 1..];
    let rest = rest.split('(').next().unwrap_or(rest).to_ascii_lowercase();
    let cleaned: String = rest
        .replace("0x", " ")
        .chars()
        .filter(|c| c.is_ascii_hexdigit() || c.is_whitespace())
        .collect();
    let hex: String = cleaned.split_whitespace().collect();
    (hex.len() == 6).then(|| hex.to_ascii_uppercase())
}

pub fn classify_output(output: &str, exit_ok: bool, expected: Option<&str>) -> Outcome {
    let lo = output.to_ascii_lowercase();
    if let Some(sig) = parse_signature(output) {
        if sig == "000000" {
            return Outcome::SignatureZero;
        }
        if sig == "FFFFFF" {
            return Outcome::SignatureFF;
        }
        if let Some(e) = expected
            && !e.eq_ignore_ascii_case(&sig)
            && lo.contains("double check chip")
        {
            return Outcome::SignatureMismatch;
        }
    }
    if lo.contains("not in sync") || lo.contains("resp=0x") {
        return Outcome::NotInSync;
    }
    if lo.contains("programmer is not responding") || lo.contains("initialization failed") {
        return Outcome::NoResponse;
    }
    if lo.contains("can't open")
        || lo.contains("cannot open")
        || lo.contains("access is denied")
        || lo.contains("access denied")
        || lo.contains("ser_open")
    {
        return Outcome::PortError;
    }
    if exit_ok {
        Outcome::Ok
    } else {
        Outcome::Failed
    }
}

/// One piece of output from a running tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    Line(String),
    /// avrdude progress bar, for example ("Writing", 40).
    Progress {
        task: String,
        percent: u8,
    },
}

/// How a tool run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Success,
    Failure,
    Cancelled,
    /// Stopped because the tool went silent or ran far too long.
    TimedOut,
}

/// A tool that prints nothing for this long is considered stuck.
pub const IDLE_LIMIT: Duration = Duration::from_secs(90);
/// No job of this tool takes longer than this, even a full Mega backup over ISP.
pub const TOTAL_LIMIT: Duration = Duration::from_secs(20 * 60);

/// Reads avrdude's progress bar ("Writing | #####...") from a partial line.
pub fn parse_progress(partial: &str) -> Option<(String, u8)> {
    let (task, rest) = partial.split_once('|')?;
    let task = task.trim();
    if !matches!(task, "Reading" | "Writing" | "Erasing") {
        return None;
    }
    let hashes = rest.chars().filter(|&c| c == '#').count();
    Some((task.to_string(), (hashes * 2).min(100) as u8))
}

enum Msg {
    Line(String),
    Progress(String, u8),
}

/// Runs a tool, streaming its output to `on_out`. Stops early on cancel, silence or overrun.
pub fn run(
    exe: &Path,
    args: &[String],
    cancel: &AtomicBool,
    on_out: impl FnMut(Out),
) -> Result<(String, Exit), AppError> {
    run_with_limits(exe, args, cancel, IDLE_LIMIT, TOTAL_LIMIT, on_out)
}

pub fn run_with_limits(
    exe: &Path,
    args: &[String],
    cancel: &AtomicBool,
    idle_limit: Duration,
    total_limit: Duration,
    mut on_out: impl FnMut(Out),
) -> Result<(String, Exit), AppError> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::new(format!("Cannot start the programmer tool: {e}")))?;

    let (tx, rx) = mpsc::channel::<Msg>();
    let mut readers = Vec::new();
    for stream in [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || {
            let mut stream = stream;
            let mut line = Vec::new();
            let mut buf = [0u8; 256];
            let mut last_pct: Option<u8> = None;
            while let Ok(n) = stream.read(&mut buf) {
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    if b == b'\n' || b == b'\r' {
                        if !line.is_empty() {
                            let _ = tx.send(Msg::Line(String::from_utf8_lossy(&line).into_owned()));
                            line.clear();
                        }
                        last_pct = None;
                    } else {
                        line.push(b);
                        if b == b'#'
                            && let Some((task, pct)) =
                                parse_progress(&String::from_utf8_lossy(&line))
                            && last_pct != Some(pct)
                        {
                            last_pct = Some(pct);
                            let _ = tx.send(Msg::Progress(task, pct));
                        }
                    }
                }
            }
            if !line.is_empty() {
                let _ = tx.send(Msg::Line(String::from_utf8_lossy(&line).into_owned()));
            }
        }));
    }
    drop(tx);

    let started = Instant::now();
    let mut last_activity = Instant::now();
    let mut all = String::new();
    let mut stop: Option<Exit> = None;
    let handle = |m: Msg, all: &mut String, on_out: &mut dyn FnMut(Out)| match m {
        Msg::Line(l) => {
            all.push_str(&l);
            all.push('\n');
            on_out(Out::Line(l));
        }
        Msg::Progress(task, percent) => on_out(Out::Progress { task, percent }),
    };
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(m) => {
                last_activity = Instant::now();
                handle(m, &mut all, &mut on_out);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if cancel.load(Ordering::Relaxed) {
            stop = Some(Exit::Cancelled);
        } else if last_activity.elapsed() > idle_limit || started.elapsed() > total_limit {
            stop = Some(Exit::TimedOut);
        }
        if stop.is_some() {
            let _ = child.kill();
            break;
        }
    }
    let status = child.wait()?;
    for r in readers {
        let _ = r.join();
    }
    while let Ok(m) = rx.try_recv() {
        handle(m, &mut all, &mut on_out);
    }
    let exit = stop.unwrap_or(if status.success() {
        Exit::Success
    } else {
        Exit::Failure
    });
    Ok((all, exit))
}

pub fn run_job(
    exe: &Path,
    conf: &Path,
    firmware_dir: &Path,
    job: &JobSpec,
    expected_signature: Option<&str>,
    cancel: &AtomicBool,
    on_out: impl FnMut(Out),
) -> Result<JobResult, AppError> {
    let args = build_args(conf, firmware_dir, job)?;
    let (out, exit) = run(exe, &args, cancel, on_out)?;
    let outcome = match exit {
        Exit::Cancelled => Outcome::Cancelled,
        Exit::TimedOut => Outcome::TimedOut,
        Exit::Success | Exit::Failure => {
            classify_output(&out, exit == Exit::Success, expected_signature)
        }
    };
    Ok(JobResult {
        outcome,
        signature: parse_signature(&out),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn res() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("resources")
    }

    #[test]
    fn parses_both_signature_formats() {
        assert_eq!(
            parse_signature("avrdude: Device signature = 0x1e950f (probably m328p)").as_deref(),
            Some("1E950F")
        );
        assert_eq!(
            parse_signature("Device signature = 1E 93 07 (probably m8)").as_deref(),
            Some("1E9307")
        );
        assert_eq!(parse_signature("nothing here"), None);
    }

    #[test]
    fn parses_verbose_signature_line() {
        let out = "HW Version: 3
Device signature = 1E 95 0F (ATmega328P, ATA6614Q, LGT8F328P)
";
        assert_eq!(parse_signature(out).as_deref(), Some("1E950F"));
    }

    #[test]
    fn classifies_failures() {
        assert_eq!(
            classify_output(
                "avrdude: stk500_getsync(): not in sync: resp=0x00",
                false,
                None
            ),
            Outcome::NotInSync
        );
        assert_eq!(
            classify_output("programmer is not responding", false, None),
            Outcome::NoResponse
        );
        assert_eq!(
            classify_output("Device signature = 0x000000", false, None),
            Outcome::SignatureZero
        );
        assert_eq!(
            classify_output(
                "can't open device \"\\\\.\\COM9\": Access is denied",
                false,
                None
            ),
            Outcome::PortError
        );
        assert_eq!(classify_output("fine", true, None), Outcome::Ok);
    }

    #[test]
    fn builds_arguments_and_rejects_bad_input() {
        let r = res();
        let fw = r.join("firmware");
        let job = JobSpec {
            programmer: "stk500v1".into(),
            part: "m328p".into(),
            port: Some("COM5".into()),
            baud: Some(19200),
            operations: vec![
                Operation::WriteFuse {
                    name: "lfuse".into(),
                    value: 0xFF,
                },
                Operation::WriteFlash {
                    file: "optiboot_atmega328.hex".into(),
                },
            ],
            no_erase: false,
            dry_run: false,
            force: false,
            extra_args: vec![],
        };
        let a = build_args(&r.join("avrdude/avrdude.conf"), &fw, &job).unwrap();
        assert!(a.contains(&"lfuse:w:0xFF:m".to_string()));
        assert!(
            a.iter()
                .any(|x| x.starts_with("flash:w:") && x.ends_with(":i"))
        );

        let mut probe = job.clone();
        probe.dry_run = true;
        let a = build_args(&r.join("avrdude/avrdude.conf"), &fw, &probe).unwrap();
        assert!(a.contains(&"-n".to_string()) && a.contains(&"-v".to_string()));

        let mut bad = job.clone();
        bad.port = Some("COM5 -x".into());
        assert!(build_args(&r.join("avrdude/avrdude.conf"), &fw, &bad).is_err());
        let mut bad = job.clone();
        bad.operations = vec![Operation::WriteFlash {
            file: "..\\evil.hex".into(),
        }];
        assert!(build_args(&r.join("avrdude/avrdude.conf"), &fw, &bad).is_err());
    }

    #[test]
    fn bundled_firmware_files_exist() {
        let fw = res().join("firmware");
        for f in [
            "optiboot_atmega328.hex",
            "optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex",
            "arduinoisp_uno.hex",
            "blink_uno_1000.hex",
        ] {
            assert!(firmware_path(&fw, f).is_ok(), "{f}");
        }
    }

    #[test]
    fn real_avrdude_reports_missing_port() {
        let r = res();
        let job = JobSpec {
            programmer: "arduino".into(),
            part: "m328p".into(),
            port: Some("COM250".into()),
            baud: Some(115200),
            operations: vec![],
            no_erase: false,
            dry_run: true,
            force: false,
            extra_args: vec![],
        };
        let cancel = AtomicBool::new(false);
        let mut lines = 0;
        let ev = run_job(
            &r.join("avrdude/avrdude.exe"),
            &r.join("avrdude/avrdude.conf"),
            &r.join("firmware"),
            &job,
            None,
            &cancel,
            |_| lines += 1,
        )
        .unwrap();
        assert!(lines > 0);
        assert_eq!(ev.outcome, Outcome::PortError);
    }

    #[test]
    fn progress_bar_is_parsed() {
        assert_eq!(
            parse_progress("Writing | #########################"),
            Some(("Writing".to_string(), 50))
        );
        assert_eq!(
            parse_progress(
                "Reading | ################################################## | 100% 0.1s"
            ),
            Some(("Reading".to_string(), 100))
        );
        assert_eq!(parse_progress("avrdude: | x"), None);
    }

    #[test]
    fn silent_tool_is_stopped() {
        // avrdude waiting on a terminal prompt would hang forever; here it gets a short idle limit.
        let r = res();
        let cancel = AtomicBool::new(false);
        let args = vec![
            "-C".to_string(),
            r.join("avrdude/avrdude.conf")
                .to_string_lossy()
                .into_owned(),
            "-c".into(),
            "dryrun".into(),
            "-p".into(),
            "m328p".into(),
            "-t".into(),
        ];
        let (_, exit) = run_with_limits(
            &r.join("avrdude/avrdude.exe"),
            &args,
            &cancel,
            Duration::from_millis(1500),
            Duration::from_secs(30),
            |_| {},
        )
        .unwrap();
        // Terminal mode with stdin closed may also just exit; it must never hang.
        assert!(matches!(
            exit,
            Exit::TimedOut | Exit::Success | Exit::Failure
        ));
    }

    #[test]
    fn cancel_flag_stops_job() {
        let r = res();
        let job = JobSpec {
            programmer: "arduino".into(),
            part: "m328p".into(),
            port: Some("COM250".into()),
            baud: Some(115200),
            operations: vec![],
            no_erase: false,
            dry_run: true,
            force: false,
            extra_args: vec![],
        };
        let cancel = AtomicBool::new(true);
        let ev = run_job(
            &r.join("avrdude/avrdude.exe"),
            &r.join("avrdude/avrdude.conf"),
            &r.join("firmware"),
            &job,
            None,
            &cancel,
            |_| {},
        )
        .unwrap();
        // Either cancelled before output, or process finished first.
        assert_ne!(ev.outcome, Outcome::Ok);
    }
}
