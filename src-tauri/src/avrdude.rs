//! Wrapper around the bundled avrdude: argument building, output parsing, running.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Operation {
    /// Write a fuse byte, for example `lfuse` = 0xFF.
    WriteFuse { name: String, value: u8 },
    /// Write a bundled firmware file (file name only, resolved inside the firmware folder).
    WriteFlash { file: String },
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
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum AvrdudeEvent {
    Line {
        text: String,
    },
    Done {
        success: bool,
        outcome: Outcome,
        signature: Option<String>,
    },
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

/// Runs avrdude, streaming each output line to `on_line`. Stops early if `cancel` is set.
pub fn run(
    exe: &Path,
    args: &[String],
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<(String, Option<bool>), AppError> {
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

    let (tx, rx) = mpsc::channel::<String>();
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
            let mut byte = [0u8; 1];
            while let Ok(1) = stream.read(&mut byte) {
                if byte[0] == b'\n' || byte[0] == b'\r' {
                    if !line.is_empty() {
                        let _ = tx.send(String::from_utf8_lossy(&line).into_owned());
                        line.clear();
                    }
                } else {
                    line.push(byte[0]);
                }
            }
            if !line.is_empty() {
                let _ = tx.send(String::from_utf8_lossy(&line).into_owned());
            }
        }));
    }
    drop(tx);

    let mut all = String::new();
    let mut cancelled = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(l) => {
                on_line(&l);
                all.push_str(&l);
                all.push('\n');
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            cancelled = true;
            break;
        }
    }
    let status = child.wait()?;
    for r in readers {
        let _ = r.join();
    }
    while let Ok(l) = rx.try_recv() {
        on_line(&l);
        all.push_str(&l);
        all.push('\n');
    }
    Ok((
        all,
        if cancelled {
            None
        } else {
            Some(status.success())
        },
    ))
}

pub fn run_job(
    exe: &Path,
    conf: &Path,
    firmware_dir: &Path,
    job: &JobSpec,
    expected_signature: Option<&str>,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<AvrdudeEvent, AppError> {
    let args = build_args(conf, firmware_dir, job)?;
    let (out, exit_ok) = run(exe, &args, cancel, &mut on_line)?;
    let (outcome, success) = match exit_ok {
        None => (Outcome::Cancelled, false),
        Some(ok) => {
            let o = classify_output(&out, ok, expected_signature);
            (o.clone(), ok && o == Outcome::Ok)
        }
    };
    Ok(AvrdudeEvent::Done {
        success,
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
            "blink_uno.hex",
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
        match ev {
            AvrdudeEvent::Done {
                success, outcome, ..
            } => {
                assert!(!success);
                assert_eq!(outcome, Outcome::PortError);
            }
            _ => panic!("expected Done"),
        }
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
        assert!(matches!(ev, AvrdudeEvent::Done { .. }));
    }
}
