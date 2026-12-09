//! Repair actions: burn a bootloader through the ISP programmer, upload the Blink test.

use crate::avrdude::{self, JobSpec, Operation, Outcome};
use crate::diagnosis::{Tools, chip_name};
use crate::error::AppError;
use crate::isp::{ISP_BAUD, ISP_PROGRAMMER};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const SIG_328P: &str = "1E950F";
pub const SIG_ATMEGA8: &str = "1E9307";
pub const SIG_2560: &str = "1E9801";
pub const SIG_328: &str = "1E9514";
pub const SIG_328PB: &str = "1E9516";

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum RepairEvent {
    Stage { text: String },
    Line { text: String },
    Progress { task: String, percent: u8 },
    Done { result: RepairResult },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairResult {
    pub success: bool,
    pub outcome: Outcome,
    pub title: String,
    pub message: String,
    pub steps: Vec<String>,
    pub backup_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BurnPlan {
    pub part: &'static str,
    pub chip: &'static str,
    pub ops: Vec<Operation>,
    pub note: Option<&'static str>,
}

fn fuse(name: &str, value: u8) -> Operation {
    Operation::WriteFuse {
        name: name.into(),
        value,
    }
}

fn ide_note(target_id: &str) -> &'static str {
    match target_id {
        "nano" => {
            "In the Arduino IDE choose board \"Arduino Nano\" with processor \"ATmega328P\" (not \"ATmega328P (Old Bootloader)\")."
        }
        _ => "In the Arduino IDE choose board \"Arduino Uno\".",
    }
}

fn optiboot_328_ops() -> Vec<Operation> {
    // Same values as the Arduino Uno entry of the Arduino AVR core.
    vec![
        Operation::Erase,
        fuse("lock", 0x3F),
        fuse("efuse", 0xFD),
        fuse("hfuse", 0xDE),
        fuse("lfuse", 0xFF),
        Operation::WriteFlash {
            file: "optiboot_atmega328.hex".into(),
        },
        fuse("lock", 0x0F),
    ]
}

/// Chooses fuses and bootloader for the chip found on the target board.
pub fn burn_plan(target_id: &str, signature: &str) -> Result<BurnPlan, AppError> {
    let sig = signature.to_ascii_uppercase();
    let uno_like = matches!(target_id, "uno-r3" | "uno-smd" | "nano");
    match (target_id, sig.as_str()) {
        (_, SIG_328P) if uno_like => Ok(BurnPlan {
            part: "m328p",
            chip: "ATmega328P",
            ops: optiboot_328_ops(),
            note: Some(ide_note(target_id)),
        }),
        // The Uno bootloader reports itself as an ATmega328P, so the IDE accepts these
        // pin-compatible chips as an ordinary Uno once the bootloader is in place.
        (_, SIG_328) if uno_like => Ok(BurnPlan {
            part: "m328",
            chip: "ATmega328 (without P)",
            ops: optiboot_328_ops(),
            note: Some(
                "This is an ATmega328 without the P (low-power) suffix. It runs Arduino sketches exactly like the ATmega328P. In the Arduino IDE choose board \"Arduino Uno\".",
            ),
        }),
        (_, SIG_328PB) if uno_like => Ok(BurnPlan {
            part: "m328pb",
            chip: "ATmega328PB",
            ops: optiboot_328_ops(),
            note: Some(
                "This is an ATmega328PB. It runs ordinary Uno sketches; its extra timers and serial ports are not used. In the Arduino IDE choose board \"Arduino Uno\".",
            ),
        }),
        ("uno-r3", SIG_ATMEGA8) => Ok(BurnPlan {
            part: "m8",
            chip: "ATmega8",
            ops: vec![
                Operation::Erase,
                fuse("hfuse", 0xCC),
                fuse("lfuse", 0xFF),
                Operation::WriteFlash {
                    file: "optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex".into(),
                },
            ],
            note: Some(crate::diagnosis::ATMEGA8_LIMITS),
        }),
        ("mega", SIG_2560) => Ok(BurnPlan {
            part: "m2560",
            chip: "ATmega2560",
            // Same values as the Arduino Mega 2560 entry of the Arduino AVR core.
            ops: vec![
                Operation::Erase,
                fuse("lock", 0x3F),
                fuse("efuse", 0xFD),
                fuse("hfuse", 0xD8),
                fuse("lfuse", 0xFF),
                Operation::WriteFlash {
                    file: "stk500boot_v2_mega2560.hex".into(),
                },
                fuse("lock", 0x0F),
            ],
            note: Some("In the Arduino IDE choose board \"Arduino Mega or Mega 2560\"."),
        }),
        (_, s) => Err(AppError::new(match chip_name(s) {
            Some("ATmega8") => "An ATmega8 is only supported on the Uno R3, where the chip sits in a socket. Fit an ATmega328P-PU instead.".to_string(),
            Some(name @ ("ATmega168" | "ATmega168P")) => format!(
                "The chip is an {name}. It has only 16 KB flash and this tool has no bootloader for it. Fit an ATmega328P instead."
            ),
            Some(name) => format!(
                "The chip is an {name}, which does not belong on the board chosen in step 1."
            ),
            None => format!(
                "The chip reports signature {s}, which this tool does not know, so nothing will be written to it."
            ),
        })),
    }
}

/// Plain-language preview of what a burn will change.
pub fn describe_plan(target_id: &str, signature: &str) -> Result<Vec<String>, AppError> {
    let plan = burn_plan(target_id, signature)?;
    let mut lines = vec![format!("Chip: {}", plan.chip)];
    for op in &plan.ops {
        lines.push(match op {
            Operation::Erase => "Erase the chip (its current program is removed)".into(),
            Operation::WriteFuse { name, value } if name == "lock" => {
                format!("Set the lock bits to 0x{value:02X}")
            }
            Operation::WriteFuse { name, value } => format!("Write the {name} to 0x{value:02X}"),
            Operation::WriteFlash { file } => format!("Write the bootloader {file}"),
            Operation::WriteFlashFile { path } => format!("Write {}", path.display()),
        });
    }
    if let Some(n) = plan.note {
        lines.push(n.into());
    }
    Ok(lines)
}

/// The Blink rates offered: the LED is on, then off, for this many milliseconds.
pub const BLINK_RATES: [u32; 3] = [100, 1000, 5000];

fn check_rate(ms: u32) -> Result<u32, AppError> {
    if BLINK_RATES.contains(&ms) {
        Ok(ms)
    } else {
        Err(AppError::new(
            "Choose a blink rate of 100, 1000 or 5000 ms.",
        ))
    }
}

/// The avrdude part name of a chip that is programmed through its bootloader.
pub fn avr_part(signature: &str) -> Option<&'static str> {
    Some(match signature.to_ascii_uppercase().as_str() {
        SIG_328P => "m328p",
        SIG_ATMEGA8 => "m8",
        SIG_2560 => "m2560",
        SIG_328 => "m328",
        SIG_328PB => "m328pb",
        _ => return None,
    })
}

/// Blink for the chip (hex file, avrdude part) when uploading through its bootloader.
pub fn blink_for(signature: &str, ms: u32) -> Result<(String, &'static str), AppError> {
    let ms = check_rate(ms)?;
    let unavailable = || AppError::new("The Blink test is not available for this chip.");
    let part = avr_part(signature).ok_or_else(unavailable)?;
    let name = match signature.to_ascii_uppercase().as_str() {
        SIG_ATMEGA8 => "atmega8",
        SIG_2560 => "mega",
        _ => "uno",
    };
    Ok((format!("blink_{name}_{ms}.hex"), part))
}

fn result(
    success: bool,
    outcome: Outcome,
    title: &str,
    message: &str,
    steps: &[&str],
    backup: Option<&Path>,
) -> RepairResult {
    RepairResult {
        success,
        outcome,
        title: title.into(),
        message: message.into(),
        steps: steps.iter().map(|s| s.to_string()).collect(),
        backup_path: backup.map(|p| p.to_string_lossy().into_owned()),
    }
}

/// Runs one avrdude job and returns its outcome and signature.
fn step(
    tools: &Tools,
    job: &JobSpec,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<(Outcome, Option<String>), AppError> {
    let ev = avrdude::run_job(
        tools.exe,
        tools.conf,
        tools.firmware,
        job,
        None,
        cancel,
        |o| match o {
            avrdude::Out::Line(text) => emit(RepairEvent::Line { text }),
            avrdude::Out::Progress { task, percent } => {
                emit(RepairEvent::Progress { task, percent })
            }
        },
    )?;
    Ok((ev.outcome, ev.signature))
}

fn stage(emit: &mut dyn FnMut(RepairEvent), text: &str) {
    emit(RepairEvent::Stage { text: text.into() });
}

/// Date and time as dd-mm-yyyy-hh.mmAM/PM, for example 08-12-2026-12.16PM.
pub fn stamp(day: u16, month: u16, year: u16, hour: u16, minute: u16) -> String {
    let (h12, half) = match hour {
        0 => (12, "AM"),
        1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        _ => (hour - 12, "PM"),
    };
    format!("{day:02}-{month:02}-{year:04}-{h12:02}.{minute:02}{half}")
}

/// The computer's local date and time, as `stamp` writes it.
#[cfg(windows)]
pub fn local_stamp() -> String {
    // SAFETY: GetLocalTime only fills the returned structure.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    stamp(t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute)
}

#[cfg(not(windows))]
pub fn local_stamp() -> String {
    stamp(1, 1, 1970, 0, 0)
}

/// A new backup file named by the local date and time. An existing file is never
/// overwritten: a second backup in the same minute gets -2, then -3 and so on.
fn backup_file(dir: &Path, stamp: &str) -> PathBuf {
    let first = dir.join(format!("{stamp}.hex"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{stamp}-{n}.hex")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Saves the current flash contents. Returns the file, or the outcome that stopped it.
fn backup(
    tools: &Tools,
    base: &JobSpec,
    dir: &Path,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<Result<PathBuf, Outcome>, AppError> {
    std::fs::create_dir_all(dir)?;
    let file = backup_file(dir, &local_stamp());
    stage(emit, "Saving a backup of the current chip contents...");
    let mut job = base.clone();
    job.operations.clear();
    job.extra_args = vec!["-U".into(), format!("flash:r:{}:i", file.to_string_lossy())];
    let (outcome, _) = step(tools, &job, cancel, emit)?;
    if outcome == Outcome::Ok && file.is_file() {
        Ok(Ok(file))
    } else {
        let _ = std::fs::remove_file(&file);
        Ok(Err(if outcome == Outcome::Ok {
            Outcome::Failed
        } else {
            outcome
        }))
    }
}

/// Result returned when the requested backup could not be made: nothing was written.
fn backup_failed(outcome: Outcome) -> RepairResult {
    if outcome == Outcome::Cancelled {
        return result(
            false,
            outcome,
            "Cancelled",
            "The backup was stopped. Nothing was changed on the chip.",
            &[],
            None,
        );
    }
    result(
        false,
        outcome,
        "Backup could not be saved",
        "The current contents could not be read, so nothing was written to the chip.",
        &[
            "Check the connection and try again.",
            "If the old program is not needed, untick \"Save a backup\" and try again.",
        ],
        None,
    )
}

pub struct BurnRequest<'a> {
    pub target_id: &'a str,
    pub port: &'a str,
    pub expected_signature: &'a str,
    pub backup_dir: Option<&'a Path>,
}

pub fn burn(
    tools: &Tools,
    req: &BurnRequest,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    let plan = burn_plan(req.target_id, req.expected_signature)?;
    let isp = |ops: Vec<Operation>, dry: bool| JobSpec {
        programmer: ISP_PROGRAMMER.into(),
        part: plan.part.into(),
        port: Some(req.port.into()),
        baud: Some(ISP_BAUD),
        operations: ops,
        dry_run: dry,
        force: dry,
        ..Default::default()
    };

    stage(emit, "Confirming the target chip...");
    let (outcome, sig) = step(tools, &isp(vec![], true), cancel, emit)?;
    if outcome == Outcome::Cancelled {
        return Ok(result(
            false,
            outcome,
            "Cancelled",
            "Nothing was changed on the chip.",
            &[],
            None,
        ));
    }
    if sig.as_deref().map(str::to_ascii_uppercase).as_deref()
        != Some(&req.expected_signature.to_ascii_uppercase())
    {
        return Ok(result(
            false,
            outcome,
            "Target chip not confirmed",
            "The chip did not report the expected signature, so nothing was changed.",
            &[
                "Check the wiring and the power of the target board, then run the connection test again.",
            ],
            None,
        ));
    }

    let mut saved = None;
    if let Some(dir) = req.backup_dir {
        match backup(tools, &isp(vec![], false), dir, cancel, emit)? {
            Ok(f) => saved = Some(f),
            Err(o) => return Ok(backup_failed(o)),
        }
    }

    stage(
        emit,
        &format!("Burning the bootloader to the {}...", plan.chip),
    );
    let (outcome, _) = step(tools, &isp(plan.ops.clone(), false), cancel, emit)?;
    Ok(match outcome {
        Outcome::Ok => {
            let mut r = result(
                true,
                outcome,
                "Bootloader burned and verified",
                &format!(
                    "The {} now has its bootloader and fuse settings.",
                    plan.chip
                ),
                &[
                    "Remove the programming wires.",
                    "Connect the repaired board to the computer with its own USB cable.",
                    "Continue to the next step to check the board and upload the Blink test.",
                ],
                saved.as_deref(),
            );
            if let Some(n) = plan.note {
                r.steps.push(n.into());
            }
            r
        }
        Outcome::Cancelled => result(
            false,
            outcome,
            "Cancelled",
            "The burn was stopped part way. The chip may have no bootloader now; run the burn again.",
            &[],
            saved.as_deref(),
        ),
        _ => result(
            false,
            outcome,
            "Burning failed",
            "The programmer reported an error. The chip may be without a bootloader now.",
            &[
                "Check the wiring and power, then run the burn again.",
                "If it fails again, the chip may be damaged.",
            ],
            saved.as_deref(),
        ),
    })
}

pub struct BlinkRequest<'a> {
    pub port: &'a str,
    pub signature: &'a str,
    pub programmer: &'a str,
    pub baud: u32,
    pub rate_ms: u32,
    pub backup_dir: Option<&'a Path>,
}

/// One program written through the board's own bootloader.
struct FlashRequest<'a> {
    port: &'a str,
    signature: &'a str,
    programmer: &'a str,
    baud: u32,
    part: &'a str,
    write: Operation,
    backup_dir: Option<&'a Path>,
}

/// How a bootloader write ended.
enum Flashed {
    /// The write ran; `outcome` says whether it worked.
    Ran {
        outcome: Outcome,
        saved: Option<PathBuf>,
    },
    /// Stopped before anything was written (cancelled, wrong board, backup failed).
    Stopped(RepairResult),
}

/// Confirms the board answers with the expected chip, optionally saves a backup, then writes.
/// Nothing is written unless the chip signature matches.
fn flash_through_bootloader(
    tools: &Tools,
    req: &FlashRequest,
    what: &str,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<Flashed, AppError> {
    let job = |ops: Vec<Operation>, dry: bool| JobSpec {
        programmer: req.programmer.into(),
        part: req.part.into(),
        port: Some(req.port.into()),
        baud: Some(req.baud),
        operations: ops,
        no_erase: true,
        dry_run: dry,
        force: dry,
        ..Default::default()
    };
    stage(emit, "Confirming the board...");
    let (outcome, sig) = step(tools, &job(vec![], true), cancel, emit)?;
    if outcome == Outcome::Cancelled {
        return Ok(Flashed::Stopped(result(
            false,
            outcome,
            "Cancelled",
            "Nothing was changed on the board.",
            &[],
            None,
        )));
    }
    if outcome == Outcome::PortError {
        return Ok(Flashed::Stopped(result(
            false,
            outcome,
            "The port is busy",
            "The board's port could not be opened. Nothing was changed.",
            &["Close the Serial Monitor and other programs using the board, then try again."],
            None,
        )));
    }
    if sig.as_deref().map(str::to_ascii_uppercase).as_deref()
        != Some(&req.signature.to_ascii_uppercase())
    {
        return Ok(Flashed::Stopped(result(
            false,
            outcome,
            "Board not confirmed",
            "The board did not answer as expected, so nothing was changed.",
            &["Run the board check again."],
            None,
        )));
    }
    let mut saved = None;
    if let Some(dir) = req.backup_dir {
        match backup(tools, &job(vec![], false), dir, cancel, emit)? {
            Ok(f) => saved = Some(f),
            Err(o) => return Ok(Flashed::Stopped(backup_failed(o))),
        }
    }
    stage(emit, what);
    let (outcome, _) = step(tools, &job(vec![req.write.clone()], false), cancel, emit)?;
    Ok(Flashed::Ran { outcome, saved })
}

fn cancelled_or_failed(outcome: Outcome, saved: Option<&Path>) -> RepairResult {
    if outcome == Outcome::Cancelled {
        return result(
            false,
            outcome,
            "Cancelled",
            "The upload was stopped.",
            &[],
            saved,
        );
    }
    result(
        false,
        outcome,
        "Upload failed",
        "The board did not accept the program.",
        &["Unplug and re-plug the board, close other programs using it, and try again."],
        saved,
    )
}

pub fn upload_blink(
    tools: &Tools,
    req: &BlinkRequest,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    let (file, part) = blink_for(req.signature, req.rate_ms)?;
    let flash = FlashRequest {
        port: req.port,
        signature: req.signature,
        programmer: req.programmer,
        baud: req.baud,
        part,
        write: Operation::WriteFlash { file },
        backup_dir: req.backup_dir,
    };
    let (outcome, saved) =
        match flash_through_bootloader(tools, &flash, "Uploading the Blink test...", cancel, emit)?
        {
            Flashed::Stopped(r) => return Ok(r),
            Flashed::Ran { outcome, saved } => (outcome, saved),
        };
    let chip = chip_name(req.signature).unwrap_or("the chip");
    Ok(match outcome {
        Outcome::Ok => result(
            true,
            outcome,
            "Blink uploaded",
            &format!(
                "The {chip} accepted the program. The LED on pin 13 (marked L) should now blink once a second."
            ),
            &[
                "If the L LED does not blink, its LED may be damaged: connect an external LED with a 220 ohm resistor between pin 13 (long leg) and GND. If that LED blinks, the board works.",
                "If neither blinks, run the board check again.",
            ],
            saved.as_deref(),
        ),
        _ => cancelled_or_failed(outcome, saved.as_deref()),
    })
}

pub struct ProgramRequest<'a> {
    pub port: &'a str,
    pub signature: &'a str,
    pub programmer: &'a str,
    pub baud: u32,
    /// Absolute path of the compiled .hex file.
    pub hex: &'a Path,
    pub backup_dir: Option<&'a Path>,
}

/// Uploads a compiled program (from the code editor) through the board's bootloader.
pub fn upload_program(
    tools: &Tools,
    req: &ProgramRequest,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    let part = avr_part(req.signature)
        .ok_or_else(|| AppError::new("Uploading is not available for this chip."))?;
    let flash = FlashRequest {
        port: req.port,
        signature: req.signature,
        programmer: req.programmer,
        baud: req.baud,
        part,
        write: Operation::WriteFlashFile {
            path: req.hex.to_path_buf(),
        },
        backup_dir: req.backup_dir,
    };
    let (outcome, saved) = match flash_through_bootloader(
        tools,
        &flash,
        &format!("Uploading to {}...", req.port),
        cancel,
        emit,
    )? {
        Flashed::Stopped(r) => return Ok(r),
        Flashed::Ran { outcome, saved } => (outcome, saved),
    };
    Ok(match outcome {
        Outcome::Ok => result(
            true,
            outcome,
            "Upload complete",
            &format!("The program is running on the board at {}.", req.port),
            &[],
            saved.as_deref(),
        ),
        _ => cancelled_or_failed(outcome, saved.as_deref()),
    })
}

/// Loads the ISP programmer sketch onto the healthy board, through its own bootloader only.
/// The healthy board's bootloader and fuses are never touched (the bootloader cannot write them),
/// and nothing is written unless the board first proves to be an ATmega328P with a bootloader.
pub fn load_isp_programmer(
    tools: &Tools,
    port: &str,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    let job = |ops: Vec<Operation>, dry: bool| JobSpec {
        programmer: "arduino".into(),
        part: "m328p".into(),
        port: Some(port.into()),
        baud: Some(115200),
        operations: ops,
        no_erase: true,
        dry_run: dry,
        ..Default::default()
    };
    stage(emit, "Checking that this is a healthy Uno...");
    let (outcome, sig) = step(tools, &job(vec![], true), cancel, emit)?;
    if outcome == Outcome::Cancelled {
        return Ok(result(
            false,
            outcome,
            "Cancelled",
            "Nothing was changed.",
            &[],
            None,
        ));
    }
    if outcome == Outcome::PortError {
        return Ok(result(
            false,
            outcome,
            "The port is busy",
            "The board's port could not be opened. Nothing was changed.",
            &[
                "Close the Arduino IDE, Serial Monitor and other programs using the board, then try again.",
            ],
            None,
        ));
    }
    if sig.as_deref() != Some(SIG_328P) {
        return Ok(result(
            false,
            outcome,
            "This board cannot be the programmer",
            "The board on this port did not answer as a healthy Uno (ATmega328P with its bootloader). Nothing was changed.",
            &[
                "Choose the port of the healthy Uno R3. The faulty board must not be plugged in now.",
                "Check the healthy board on the Diagnose tab: it must show \"Board is healthy\" with an ATmega328P.",
            ],
            None,
        ));
    }
    stage(emit, "Loading the ISP programmer onto the healthy board...");
    let ops = vec![Operation::WriteFlash {
        file: "arduinoisp_uno.hex".into(),
    }];
    let (outcome, _) = step(tools, &job(ops, false), cancel, emit)?;
    if outcome != Outcome::Ok {
        return Ok(result(
            false,
            outcome,
            "Loading failed",
            "The healthy board did not accept the ISP programmer. Its bootloader is not affected, so it is safe to try again.",
            &["Unplug the healthy board, plug it in again and try again."],
            None,
        ));
    }
    stage(emit, "Checking the ISP programmer...");
    let ready = crate::isp::programmer_ready(tools, port, cancel, |l| {
        emit(RepairEvent::Line { text: l.into() })
    })?;
    Ok(if ready == Outcome::Ok {
        result(
            true,
            Outcome::Ok,
            "ISP programmer loaded",
            "The healthy board is now the programmer. Its own bootloader was not changed, so a normal sketch can be uploaded to it again at any time.",
            &[],
            None,
        )
    } else {
        result(
            false,
            ready,
            "The ISP programmer does not answer",
            "The sketch was uploaded but the programmer did not answer the check.",
            &["Unplug the healthy board, plug it in again and press \"Check again\"."],
            None,
        )
    })
}

/// Which flashing tool and arguments write `file` (a .bin) to an Uno R4 in bootloader mode.
pub fn r4_flash_command(
    variant: &str,
    port: Option<&str>,
    file: &Path,
    r4_dir: &Path,
) -> Result<(PathBuf, Vec<String>), AppError> {
    let file = file.to_string_lossy().into_owned();
    match variant {
        "minima" => Ok((
            r4_dir.join("dfu-util.exe"),
            vec![
                "--device".into(),
                "0x2341:0x0069,:0x0369".into(),
                "-D".into(),
                file,
                "-a0".into(),
                "-Q".into(),
            ],
        )),
        "wifi" => {
            let port = port
                .filter(|p| avrdude::valid_port(p))
                .ok_or_else(|| AppError::new("Choose the serial port of the Uno R4 WiFi."))?;
            Ok((
                r4_dir.join("bossac.exe"),
                vec![
                    format!("--port={port}"),
                    "-U".into(),
                    "-e".into(),
                    "-w".into(),
                    file,
                    "-R".into(),
                ],
            ))
        }
        _ => Err(AppError::new("Unknown Uno R4 type.")),
    }
}

/// Which flashing tool and arguments upload Blink to an Uno R4 in bootloader mode.
pub fn r4_blink_command(
    variant: &str,
    port: Option<&str>,
    rate_ms: u32,
    firmware: &Path,
    r4_dir: &Path,
) -> Result<(PathBuf, Vec<String>), AppError> {
    let ms = check_rate(rate_ms)?;
    let name = match variant {
        "minima" => format!("blink_r4_minima_{ms}.bin"),
        "wifi" => format!("blink_r4_wifi_{ms}.bin"),
        _ => return Err(AppError::new("Unknown Uno R4 type.")),
    };
    let file = avrdude::firmware_path(firmware, &name)?;
    r4_flash_command(variant, port, &file, r4_dir)
}

/// Runs dfu-util or bossac and turns the result into plain language.
fn flash_r4(
    exe: &Path,
    args: &[String],
    success: RepairResult,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    stage(emit, "Uploading to the Uno R4...");
    let (out, exit) = avrdude::run(exe, args, cancel, |o| {
        if let avrdude::Out::Line(text) = o {
            emit(RepairEvent::Line { text })
        }
    })?;
    Ok(match exit {
        avrdude::Exit::Cancelled => result(
            false,
            Outcome::Cancelled,
            "Cancelled",
            "The upload was stopped.",
            &[],
            None,
        ),
        avrdude::Exit::TimedOut => result(
            false,
            Outcome::TimedOut,
            "The upload took too long",
            "The upload tool stopped answering and was closed.",
            &["Unplug the board, plug it in again, press reset twice quickly and try again."],
            None,
        ),
        avrdude::Exit::Success => success,
        avrdude::Exit::Failure => {
            let lo = out.to_ascii_lowercase();
            if lo.contains("no dfu capable") {
                result(
                    false,
                    Outcome::NoResponse,
                    "Bootloader not found",
                    "No Uno R4 in bootloader mode was found.",
                    &[
                        "Press the reset button twice quickly. The L LED should pulse.",
                        "If Windows does not recognise the board in this mode, install the Arduino USB drivers.",
                    ],
                    None,
                )
            } else {
                result(
                    false,
                    Outcome::Failed,
                    "Upload failed",
                    "The upload tool reported an error.",
                    &[
                        "Press reset twice quickly so the board is in bootloader mode, then try again.",
                        "Close other programs using the board.",
                    ],
                    None,
                )
            }
        }
    })
}

pub fn upload_blink_r4(
    firmware: &Path,
    r4_dir: &Path,
    variant: &str,
    port: Option<&str>,
    rate_ms: u32,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    let (exe, args) = r4_blink_command(variant, port, rate_ms, firmware, r4_dir)?;
    let done = result(
        true,
        Outcome::Ok,
        "Blink uploaded",
        "The Uno R4 accepted the program. The LED marked L should now blink once a second.",
        &[
            "Press reset once if the board does not start the program by itself.",
            "If the L LED does not blink, connect an external LED with a 220 ohm resistor between pin 13 (long leg) and GND. If that LED blinks, the board works and only its L LED is damaged.",
        ],
        None,
    );
    flash_r4(&exe, &args, done, cancel, emit)
}

/// Uploads a compiled program (.bin from the code editor) to an Uno R4 in bootloader mode.
pub fn upload_program_r4(
    r4_dir: &Path,
    variant: &str,
    port: Option<&str>,
    bin: &Path,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(RepairEvent),
) -> Result<RepairResult, AppError> {
    if !bin.is_file() {
        return Err(AppError::new("The program file to upload is missing."));
    }
    let (exe, args) = r4_flash_command(variant, port, bin, r4_dir)?;
    let done = result(
        true,
        Outcome::Ok,
        "Upload complete",
        "The Uno R4 accepted the program.",
        &["Press reset once if the board does not start the program by itself."],
        None,
    );
    flash_r4(&exe, &args, done, cancel, emit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fuse_values(plan: &BurnPlan) -> Vec<(String, u8)> {
        plan.ops
            .iter()
            .filter_map(|o| match o {
                Operation::WriteFuse { name, value } => Some((name.clone(), *value)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn uno_plan_matches_arduino_core_values() {
        let p = burn_plan("uno-r3", "1e950f").unwrap();
        assert_eq!(p.part, "m328p");
        assert_eq!(
            fuse_values(&p),
            vec![
                ("lock".to_string(), 0x3F),
                ("efuse".to_string(), 0xFD),
                ("hfuse".to_string(), 0xDE),
                ("lfuse".to_string(), 0xFF),
                ("lock".to_string(), 0x0F),
            ]
        );
        assert!(matches!(p.ops.first(), Some(Operation::Erase)));
        assert!(matches!(p.ops.last(), Some(Operation::WriteFuse { name, .. }) if name == "lock"));
    }

    #[test]
    fn mega_plan_matches_arduino_core_values() {
        let p = burn_plan("mega", SIG_2560).unwrap();
        assert_eq!(p.part, "m2560");
        assert_eq!(
            fuse_values(&p),
            vec![
                ("lock".to_string(), 0x3F),
                ("efuse".to_string(), 0xFD),
                ("hfuse".to_string(), 0xD8),
                ("lfuse".to_string(), 0xFF),
                ("lock".to_string(), 0x0F),
            ]
        );
    }

    #[test]
    fn atmega8_plan_matches_manual_repair() {
        let p = burn_plan("uno-r3", SIG_ATMEGA8).unwrap();
        assert_eq!(p.part, "m8");
        assert_eq!(
            fuse_values(&p),
            vec![("hfuse".to_string(), 0xCC), ("lfuse".to_string(), 0xFF)]
        );
        assert!(p.note.is_some());
    }

    #[test]
    fn unsupported_combinations_are_refused() {
        assert!(burn_plan("mega", SIG_328P).is_err());
        assert!(burn_plan("uno-r3", SIG_2560).is_err());
        assert!(burn_plan("nano", SIG_ATMEGA8).is_err());
        assert!(burn_plan("uno-smd", SIG_ATMEGA8).is_err());
        assert!(burn_plan("uno-r3", "000000").is_err());
        assert!(burn_plan("uno-r3", "FFFFFF").is_err());
    }

    #[test]
    fn every_plan_file_is_bundled() {
        let fw = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/firmware");
        for (t, s) in [
            ("uno-r3", SIG_328P),
            ("uno-r3", SIG_ATMEGA8),
            ("mega", SIG_2560),
        ] {
            for o in burn_plan(t, s).unwrap().ops {
                if let Operation::WriteFlash { file } = o {
                    assert!(avrdude::firmware_path(&fw, &file).is_ok(), "{file}");
                }
            }
        }
        for s in [SIG_328P, SIG_328, SIG_328PB, SIG_ATMEGA8, SIG_2560] {
            for ms in BLINK_RATES {
                let (f, _) = blink_for(s, ms).unwrap();
                assert!(avrdude::firmware_path(&fw, &f).is_ok(), "{f}");
            }
            assert!(blink_for(s, 500).is_err());
        }
    }

    #[test]
    fn burn_arguments_are_well_formed() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let plan = burn_plan("uno-r3", SIG_328P).unwrap();
        let job = JobSpec {
            programmer: ISP_PROGRAMMER.into(),
            part: plan.part.into(),
            port: Some("COM4".into()),
            baud: Some(ISP_BAUD),
            operations: plan.ops,
            ..Default::default()
        };
        let a = avrdude::build_args(&r.join("avrdude/avrdude.conf"), &r.join("firmware"), &job)
            .unwrap();
        assert!(a.contains(&"-e".to_string()));
        assert!(a.contains(&"hfuse:w:0xDE:m".to_string()));
        assert!(a.contains(&"lock:w:0x0F:m".to_string()));
        assert!(a.contains(&"-b".to_string()) && a.contains(&"19200".to_string()));
    }

    #[test]
    fn missing_port_never_reaches_the_chip() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let (e, c, f) = (
            r.join("avrdude/avrdude.exe"),
            r.join("avrdude/avrdude.conf"),
            r.join("firmware"),
        );
        let tools = Tools {
            exe: &e,
            conf: &c,
            firmware: &f,
        };
        let cancel = AtomicBool::new(false);
        let dir = std::env::temp_dir().join("art_test_backup_none");
        let req = BurnRequest {
            target_id: "uno-r3",
            port: "COM250",
            expected_signature: SIG_328P,
            backup_dir: Some(&dir),
        };
        let res = burn(&tools, &req, &cancel, &mut |_| {}).unwrap();
        assert!(!res.success);
        assert_eq!(res.title, "Target chip not confirmed");
        assert!(res.backup_path.is_none());
        let blink = BlinkRequest {
            port: "COM250",
            signature: SIG_328P,
            programmer: "arduino",
            baud: 115200,
            rate_ms: 1000,
            backup_dir: None,
        };
        assert!(
            !upload_blink(&tools, &blink, &cancel, &mut |_| {})
                .unwrap()
                .success
        );
    }

    #[test]
    fn r4_commands_follow_the_arduino_platform() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let (fw, dir) = (r.join("firmware"), r.join("r4"));
        let (exe, a) = r4_blink_command("minima", None, 100, &fw, &dir).unwrap();
        assert!(exe.ends_with("dfu-util.exe"));
        assert!(a.contains(&"0x2341:0x0069,:0x0369".to_string()) && a.contains(&"-a0".to_string()));
        assert!(r4_blink_command("wifi", None, 1000, &fw, &dir).is_err());
        assert!(r4_blink_command("wifi", Some("COM3 -x"), 1000, &fw, &dir).is_err());
        let (exe, a) = r4_blink_command("wifi", Some("COM7"), 5000, &fw, &dir).unwrap();
        assert!(exe.ends_with("bossac.exe"));
        assert_eq!(a[0], "--port=COM7");
        assert!(a.iter().any(|x| x.ends_with("blink_r4_wifi_5000.bin")));
        assert!(r4_blink_command("minima", None, 250, &fw, &dir).is_err());
        assert!(r4_blink_command("other", None, 1000, &fw, &dir).is_err());
    }

    #[test]
    fn bundled_r4_tools_start() {
        // Version queries only: this test must never flash a connected board.
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/r4");
        let cancel = AtomicBool::new(false);
        let (out, ok) = avrdude::run(
            &dir.join("dfu-util.exe"),
            &["--version".to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(ok, avrdude::Exit::Success);
        assert!(out.contains("dfu-util"));
        let (out, _) = avrdude::run(
            &dir.join("bossac.exe"),
            &["--help".to_string()],
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(out.contains("bossac") || out.contains("BOSSA"));
    }

    #[test]
    fn backup_names_use_local_date_and_time() {
        assert_eq!(stamp(8, 12, 2026, 12, 16), "08-12-2026-12.16PM");
        assert_eq!(stamp(8, 12, 2026, 0, 5), "08-12-2026-12.05AM");
        assert_eq!(stamp(1, 2, 2027, 9, 30), "01-02-2027-09.30AM");
        assert_eq!(stamp(1, 2, 2027, 23, 59), "01-02-2027-11.59PM");
    }

    #[test]
    fn backups_in_the_same_minute_never_overwrite() {
        let dir = std::env::temp_dir().join(format!("art_bk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = backup_file(&dir, "08-12-2026-12.16PM");
        assert!(a.ends_with("08-12-2026-12.16PM.hex"));
        std::fs::write(&a, b"x").unwrap();
        let b = backup_file(&dir, "08-12-2026-12.16PM");
        assert!(b.ends_with("08-12-2026-12.16PM-2.hex"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn avrdude_accepts_absolute_windows_paths_in_u_option() {
        // The -U value contains a drive-letter colon; avrdude must parse it and fail only at the port.
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let (e, c, f) = (
            r.join("avrdude/avrdude.exe"),
            r.join("avrdude/avrdude.conf"),
            r.join("firmware"),
        );
        let out = std::env::temp_dir().join("art_test_read.hex");
        let job = JobSpec {
            programmer: "arduino".into(),
            part: "m328p".into(),
            port: Some("COM250".into()),
            baud: Some(115200),
            extra_args: vec!["-U".into(), format!("flash:r:{}:i", out.to_string_lossy())],
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        let mut text = String::new();
        let ev = avrdude::run_job(&e, &c, &f, &job, None, &cancel, |o| {
            if let avrdude::Out::Line(l) = o {
                text.push_str(&l)
            }
        })
        .unwrap();
        assert!(!text.to_lowercase().contains("invalid"), "{text}");
        assert!(ev.outcome == Outcome::PortError, "{text}");
    }
}
