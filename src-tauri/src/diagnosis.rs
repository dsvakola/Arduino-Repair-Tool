//! Probes a serial port for a bootloader and turns all findings into advice.

use crate::avrdude::{self, JobSpec, Outcome};
use crate::devices::{OtherDevice, OtherKind, PortInfo};
use crate::error::AppError;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone)]
pub struct Attempt {
    pub programmer: &'static str,
    pub part: &'static str,
    pub baud: u32,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub responded: bool,
    pub signature: Option<String>,
    pub chip: Option<String>,
    pub outcome: Outcome,
    pub attempts: u32,
    /// Programmer settings that worked, for later steps.
    pub programmer: Option<String>,
    pub baud: Option<u32>,
    /// Whether the Blink test can be uploaded to this chip.
    pub blink_supported: bool,
}

pub fn chip_name(sig: &str) -> Option<&'static str> {
    match sig.to_ascii_uppercase().as_str() {
        "1E950F" => Some("ATmega328P"),
        "1E9514" => Some("ATmega328"),
        "1E9516" => Some("ATmega328PB"),
        "1E9307" => Some("ATmega8"),
        "1E9406" => Some("ATmega168"),
        "1E940B" => Some("ATmega168P"),
        "1E9801" => Some("ATmega2560"),
        _ => None,
    }
}

/// The board a student would recognise, from the chip found by the bootloader check and
/// the USB identity of the port. A clone's USB chip (CH340, FTDI, CP210x) is named in brackets.
pub fn identified_board(
    usb_guess: Option<&str>,
    signature: &str,
    baud: Option<u32>,
) -> Option<String> {
    let g = usb_guess.unwrap_or("");
    let board = match signature.to_ascii_uppercase().as_str() {
        "1E9801" => "Arduino Mega 2560",
        "1E950F" if g.starts_with("Arduino Uno R3") => "Arduino Uno R3",
        "1E950F" if baud == Some(57600) => "Arduino Nano (old bootloader)",
        "1E950F" if g.starts_with("FTDI") => "Arduino Nano",
        "1E950F" => "Arduino Uno or Nano",
        "1E9307" => "ATmega8 board",
        "1E9514" => "ATmega328 board",
        "1E9516" => "ATmega328PB board",
        "1E9406" | "1E940B" => "ATmega168 board",
        _ => return None,
    };
    let usb_chip = ["CH340", "FTDI", "CP210x"]
        .into_iter()
        .find(|c| g.starts_with(c));
    Some(match usb_chip {
        Some(c) => format!("{board} ({c})"),
        None => board.to_string(),
    })
}

/// Bootloader settings to try, most likely first for the guessed board.
pub fn plan(board_guess: Option<&str>) -> Vec<Attempt> {
    let uno = Attempt {
        programmer: "arduino",
        part: "m328p",
        baud: 115200,
        label: "Uno bootloader (115200 baud)",
    };
    let old_nano = Attempt {
        programmer: "arduino",
        part: "m328p",
        baud: 57600,
        label: "older Nano bootloader (57600 baud)",
    };
    let mega = Attempt {
        programmer: "wiring",
        part: "m2560",
        baud: 115200,
        label: "Mega bootloader (115200 baud)",
    };
    match board_guess {
        Some(g) if g.contains("Mega") => vec![mega, uno, old_nano],
        Some(g) if g.contains("Uno R3") => vec![uno, old_nano, mega],
        Some(g) if g.contains("FTDI") => vec![old_nano, uno, mega],
        // Clone boards (CH340, CP210x, unknown) can be an Uno, a Nano or a Mega.
        _ => vec![uno, mega, old_nano],
    }
}

fn rank(o: &Outcome) -> u8 {
    match o {
        Outcome::PortError => 6,
        Outcome::SignatureZero => 5,
        Outcome::SignatureFF => 4,
        Outcome::NotInSync => 3,
        Outcome::NoResponse => 2,
        _ => 1,
    }
}

pub struct Tools<'a> {
    pub exe: &'a Path,
    pub conf: &'a Path,
    pub firmware: &'a Path,
}

/// Sync attempts per try: a quick first pass over every bootloader, then a patient second
/// pass only when nothing answered, so a healthy board is found in seconds and a slow
/// one is still not misjudged.
const QUICK_ATTEMPTS: u32 = 1;
const PATIENT_ATTEMPTS: u32 = 3;

pub fn probe(
    tools: &Tools,
    port: &str,
    board_guess: Option<&str>,
    cancel: &AtomicBool,
    mut on_stage: impl FnMut(&str),
    mut on_line: impl FnMut(&str),
) -> Result<ProbeResult, AppError> {
    let mut worst = Outcome::Failed;
    let mut attempts = 0;
    let tries = plan(board_guess);
    let total = tries.len();
    let silent = |outcome: Outcome, attempts: u32| ProbeResult {
        responded: false,
        signature: None,
        chip: None,
        outcome,
        attempts,
        programmer: None,
        baud: None,
        blink_supported: false,
    };
    for (pass, sync_attempts) in [QUICK_ATTEMPTS, PATIENT_ATTEMPTS].into_iter().enumerate() {
        for (i, a) in tries.iter().enumerate() {
            on_stage(&format!(
                "{port}: trying {} of {total}{}: {}",
                i + 1,
                if pass == 0 { "" } else { " again, more slowly" },
                a.label
            ));
            let extra_args = if a.programmer == "arduino" {
                vec!["-x".to_string(), format!("attempts={sync_attempts}")]
            } else {
                vec![]
            };
            let job = JobSpec {
                programmer: a.programmer.into(),
                part: a.part.into(),
                port: Some(port.into()),
                baud: Some(a.baud),
                dry_run: true,
                extra_args,
                ..Default::default()
            };
            attempts += 1;
            let ev = avrdude::run_job(
                tools.exe,
                tools.conf,
                tools.firmware,
                &job,
                None,
                cancel,
                |o| {
                    if let avrdude::Out::Line(l) = o {
                        on_line(&l);
                    }
                },
            )?;
            let avrdude::JobResult { outcome, signature } = ev;
            if outcome == Outcome::Cancelled {
                return Ok(silent(outcome, attempts));
            }
            let alive = signature
                .as_deref()
                .is_some_and(|s| s != "000000" && s != "FFFFFF");
            if alive {
                let sig = signature.unwrap_or_default();
                let blink = crate::repair::blink_for(&sig).is_ok();
                return Ok(ProbeResult {
                    responded: true,
                    chip: chip_name(&sig).map(str::to_string),
                    signature: Some(sig),
                    outcome: Outcome::Ok,
                    attempts,
                    programmer: Some(a.programmer.into()),
                    baud: Some(a.baud),
                    blink_supported: blink,
                });
            }
            if rank(&outcome) > rank(&worst) {
                worst = outcome;
            }
            if worst == Outcome::PortError {
                // The port itself is the problem; other speeds will not help.
                return Ok(silent(worst, attempts));
            }
        }
    }
    Ok(silent(worst, attempts))
}

/// One line per connected board, for the "several boards" report.
pub fn board_line(name: &str, probe: Option<&ProbeResult>, r4: Option<&R4Info>) -> String {
    if let Some(info) = r4 {
        return format!(
            "{name}: Uno R4 {}{}.",
            if info.variant == "wifi" {
                "WiFi"
            } else {
                "Minima"
            },
            if info.bootloader_mode {
                " in bootloader mode"
            } else {
                ", running a program"
            }
        );
    }
    match probe {
        Some(p) if p.responded => {
            let chip = p.chip.as_deref().unwrap_or("unknown chip");
            let extra = if p.chip.as_deref() == Some("ATmega8") {
                " (ATmega8 board, uses MiniCore in the IDE)"
            } else {
                ""
            };
            format!(
                "{name}: healthy, {chip}{extra}, signature {}.",
                p.signature.as_deref().unwrap_or("")
            )
        }
        Some(p) if p.outcome == Outcome::PortError => {
            format!("{name}: port busy (close the Arduino IDE or Serial Monitor).")
        }
        Some(p) if p.outcome == Outcome::Cancelled => format!("{name}: check cancelled."),
        Some(_) => format!("{name}: no bootloader answers (needs the ISP repair)."),
        None => format!("{name}: not checked."),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Ok,
    Warning,
    Error,
    Info,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NextAction {
    None,
    UploadTest,
    IspRepair,
    ChangeCable,
    CloseOtherPrograms,
    CheckWiring,
    ReplaceChip,
    BurnBootloader,
    ChooseBoard,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub severity: Severity,
    pub title: String,
    pub cause: String,
    pub steps: Vec<String>,
    pub next: NextAction,
}

fn d(severity: Severity, title: &str, cause: &str, steps: &[&str], next: NextAction) -> Diagnosis {
    Diagnosis {
        severity,
        title: title.into(),
        cause: cause.into(),
        steps: steps.iter().map(|s| s.to_string()).collect(),
        next,
    }
}

/// No board at all: Windows sees nothing on USB.
pub fn diagnose_nothing() -> Diagnosis {
    d(
        Severity::Error,
        "No board detected",
        "Windows sees nothing on USB. The most common cause is a charge-only cable.",
        &[
            "Try a different USB cable, one that is known to transfer data (it works for copying files from a phone).",
            "Try another USB port, directly on the computer (no hub).",
            "Look for a lit power LED (ON) on the board. If it is off, check the board for damage or a short.",
            "If a known-good cable and port show nothing, the USB chip or its connection is faulty. The main chip can still be repaired through the ISP repair tab.",
        ],
        NextAction::ChangeCable,
    )
}

/// More than one board is connected and none was chosen.
pub fn diagnose_several(lines: &[String]) -> Diagnosis {
    let mut steps = lines.to_vec();
    steps.push(
        "To repair or upload to one of them, choose it in the Port list (or unplug the others) and press Diagnose again.".into(),
    );
    Diagnosis {
        severity: Severity::Info,
        title: format!("{} boards are connected", lines.len()),
        cause: "Each board was checked. Nothing was written to any of them.".into(),
        steps,
        next: NextAction::ChooseBoard,
    }
}

/// The board the user chose has gone.
pub fn diagnose_missing(key: &str) -> Diagnosis {
    let name = if key.starts_with("usb:") {
        "The selected board"
    } else {
        key
    };
    d(
        Severity::Warning,
        "The selected board is no longer connected",
        &format!("{name} is not present any more."),
        &[
            "Check that the board is still plugged in.",
            "Press Refresh, choose the board again (or Automatic) and run the check.",
        ],
        NextAction::ChooseBoard,
    )
}

/// A board Windows sees that has no usable serial port.
pub fn diagnose_other(dev: &OtherDevice) -> Diagnosis {
    match dev.kind {
        OtherKind::R4MinimaBootloader if dev.problem != 0 => d(
            Severity::Warning,
            "Uno R4 Minima in bootloader mode, driver missing",
            "The board is in bootloader mode, but Windows has no driver for this mode, so nothing can be uploaded yet.",
            &[
                "Install the Arduino IDE 2 (it installs the Uno R4 drivers), or the \"Arduino UNO R4 Boards\" package in an IDE that is already installed.",
                "Unplug the board, plug it in again, press reset twice quickly, then run the check again.",
            ],
            NextAction::None,
        ),
        OtherKind::R4MinimaBootloader => diagnose_r4(
            None,
            &R4Info {
                variant: "minima".into(),
                bootloader_mode: true,
            },
        ),
        OtherKind::UsbChipDfu => d(
            Severity::Error,
            "The USB chip has lost its program",
            "Windows sees the board's USB chip (ATmega16U2) in its factory update mode (DFU) instead of a serial port. Its firmware is erased or it was put into update mode, so the computer cannot talk to the main chip.",
            &[
                "Unplug the board for 10 seconds and plug it in again. If a jumper wire or a short touches the two small pads near the USB socket, remove it.",
                "If the board still shows up in update mode, the USB chip's firmware must be reloaded with Atmel FLIP or dfu-programmer. This tool does not do that.",
                "The main chip (ATmega328P or ATmega2560) is not affected. It can still be checked and repaired with the ISP repair tab, and the board can still be programmed through ISP.",
            ],
            NextAction::IspRepair,
        ),
        OtherKind::DriverProblem => d(
            Severity::Warning,
            "Driver missing for the board's USB chip",
            &format!(
                "Windows sees \"{}\" but has no working driver for it, so no COM port appears.",
                if dev.name.is_empty() {
                    "a USB-serial device"
                } else {
                    &dev.name
                }
            ),
            &[
                "Clone boards use a CH340 chip: install the CH340/CH341 driver from the chip maker WCH (wch-ic.com, file CH341SER.EXE).",
                "Boards with an FTDI chip need the FTDI VCP driver (ftdichip.com); CP210x boards need the Silicon Labs driver.",
                "After installing, unplug the board, plug it in again and run the check.",
            ],
            NextAction::None,
        ),
        OtherKind::DescriptorFailed => d(
            Severity::Error,
            "USB device could not be identified",
            "Windows reports \"Device Descriptor Request Failed\". The board's USB chip or its data lines are not working.",
            &[
                "Try another cable and another USB port to rule them out.",
                "Check the USB chip area for solder bridges, heat damage or a loose part.",
                "If the fault remains, the USB side is damaged. The main chip can still be programmed through the ISP repair tab using a healthy board.",
            ],
            NextAction::IspRepair,
        ),
    }
}

pub fn diagnose(port: &PortInfo, probe: Option<&ProbeResult>) -> Diagnosis {
    let name = port.port.as_str();
    let Some(p) = probe else {
        return d(
            Severity::Info,
            "Port found",
            &format!("{name} is present. Bootloader check was not run."),
            &["Run the check again to test the bootloader."],
            NextAction::None,
        );
    };
    if p.responded {
        let chip = p.chip.clone().unwrap_or_else(|| "an AVR chip".into());
        let sig = p.signature.clone().unwrap_or_default();
        let board = identified_board(port.board_guess.as_deref(), &sig, p.baud);
        let mut steps = vec![if p.blink_supported {
            "Upload the Blink test to confirm the board runs a sketch.".to_string()
        } else {
            "The Blink test is not available for this chip, but the bootloader works.".to_string()
        }];
        if p.chip.as_deref() == Some("ATmega8") {
            steps.push(ATMEGA8_LIMITS.into());
        }
        return Diagnosis {
            severity: Severity::Ok,
            title: "Board is healthy".into(),
            cause: match board {
                Some(b) => format!(
                    "The bootloader on {name} answered. Board: {b}, chip {chip} (signature {sig})."
                ),
                None => {
                    format!("The bootloader on {name} answered. Chip: {chip} (signature {sig}).")
                }
            },
            steps,
            next: if p.blink_supported {
                NextAction::UploadTest
            } else {
                NextAction::None
            },
        };
    }
    match p.outcome {
        Outcome::PortError => d(
            Severity::Warning,
            "Port is busy or unavailable",
            &format!("{name} could not be opened."),
            &[
                "Close the Arduino IDE, Serial Monitor and any other program using the board.",
                "Unplug the board, plug it in again and re-run the check.",
            ],
            NextAction::CloseOtherPrograms,
        ),
        Outcome::Cancelled => d(
            Severity::Info,
            "Check cancelled",
            "The bootloader check was stopped.",
            &["Run the check again when ready."],
            NextAction::None,
        ),
        Outcome::TimedOut => d(
            Severity::Warning,
            "The check took too long",
            &format!("The programmer tool stopped answering while talking to {name}."),
            &[
                "Unplug the board, plug it in again and re-run the check.",
                "If it happens again, try another USB port.",
            ],
            NextAction::None,
        ),
        _ => d(
            Severity::Error,
            "Board is detected but the main chip does not answer",
            &format!(
                "{name} exists, so the USB side works, but no bootloader replied. The main chip is dead or has no bootloader."
            ),
            &[
                "Burn the bootloader with a healthy board used as an ISP programmer. The ISP repair tab walks you through the wiring.",
                "If the chip then reads as 0x000000 or does not respond at all, it has failed. On an Uno R3 with a removable (DIP) chip it can be replaced.",
            ],
            NextAction::IspRepair,
        ),
    }
}

pub const ATMEGA8_LIMITS: &str = "This board has an ATmega8, not an ATmega328P: 8 KB flash, 1 KB RAM, PWM only on pins 9, 10 and 11. Many sketches will not fit. In the Arduino IDE install MiniCore and choose board \"ATmega8\", 16 MHz external, 115200 baud; the \"Arduino Uno\" setting is refused because the chip is different.";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct R4Info {
    /// "minima" or "wifi".
    pub variant: String,
    pub bootloader_mode: bool,
}

pub fn r4_info(board_guess: &str) -> Option<R4Info> {
    if !board_guess.contains("Uno R4") {
        return None;
    }
    Some(R4Info {
        variant: if board_guess.contains("WiFi") {
            "wifi"
        } else {
            "minima"
        }
        .into(),
        bootloader_mode: board_guess.contains("bootloader mode"),
    })
}

/// The Uno R4 has no AVR chip, so it is judged by what Windows sees.
pub fn diagnose_r4(port: Option<&str>, info: &R4Info) -> Diagnosis {
    let port = port.unwrap_or("The board");
    if info.bootloader_mode {
        return d(
            Severity::Ok,
            "Uno R4 is in bootloader mode",
            &format!(
                "{port} is in bootloader mode. The USB side and the bootloader work; the board is waiting for a program."
            ),
            &["Upload the Blink test to restore a working program."],
            NextAction::UploadTest,
        );
    }
    d(
        Severity::Info,
        "Uno R4 detected",
        &format!(
            "{port} is present and the board is running a program. The Uno R4 has no AVR chip, so the bootloader check used for other boards does not apply."
        ),
        &[
            "If uploads fail or the program misbehaves, press the reset button twice quickly. The L LED pulses and the board enters bootloader mode (the Minima then has no COM port; that is normal).",
            "Then run the check again and upload the Blink test.",
            "If the board never shows up, or never enters bootloader mode, its USB side or main chip is damaged. The Uno R4 cannot be repaired with the ISP method.",
        ],
        NextAction::None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port() -> PortInfo {
        PortInfo {
            port: "COM3".into(),
            name: "Arduino Uno (COM3)".into(),
            vid: Some(0x2341),
            pid: Some(0x43),
            board_guess: Some("Arduino Uno R3".into()),
            usb: true,
        }
    }

    fn probe_result(responded: bool, outcome: Outcome, chip: Option<&str>) -> ProbeResult {
        ProbeResult {
            responded,
            signature: responded.then(|| "1E950F".to_string()),
            chip: chip.map(str::to_string),
            outcome,
            attempts: 1,
            programmer: None,
            baud: None,
            blink_supported: responded,
        }
    }

    fn other(kind: OtherKind, problem: u32) -> OtherDevice {
        OtherDevice {
            key: "usb:x:0".into(),
            kind,
            name: "x".into(),
            vid: None,
            pid: None,
            problem,
        }
    }

    #[test]
    fn no_device_advises_cable() {
        let r = diagnose_nothing();
        assert_eq!(r.next, NextAction::ChangeCable);
        assert_eq!(r.severity, Severity::Error);
    }

    #[test]
    fn other_devices_get_their_own_advice() {
        assert_eq!(
            diagnose_other(&other(OtherKind::DescriptorFailed, 43)).next,
            NextAction::IspRepair
        );
        assert_eq!(
            diagnose_other(&other(OtherKind::UsbChipDfu, 28)).next,
            NextAction::IspRepair
        );
        let drv = diagnose_other(&other(OtherKind::DriverProblem, 28));
        assert!(drv.steps.iter().any(|s| s.contains("CH340")));
        assert_eq!(
            diagnose_other(&other(OtherKind::R4MinimaBootloader, 0)).next,
            NextAction::UploadTest
        );
        assert_eq!(
            diagnose_other(&other(OtherKind::R4MinimaBootloader, 28)).next,
            NextAction::None
        );
    }

    #[test]
    fn several_boards_are_never_guessed() {
        let r = diagnose_several(&["COM3: healthy".into(), "COM8: healthy".into()]);
        assert_eq!(r.next, NextAction::ChooseBoard);
        assert!(r.title.starts_with("2 boards"));
        assert_eq!(diagnose_missing("COM9").next, NextAction::ChooseBoard);
    }

    #[test]
    fn healthy_board() {
        let p = probe_result(true, Outcome::Ok, Some("ATmega328P"));
        let r = diagnose(&port(), Some(&p));
        assert_eq!(r.severity, Severity::Ok);
        assert_eq!(r.next, NextAction::UploadTest);
        assert!(r.cause.contains("ATmega328P"));
    }

    #[test]
    fn atmega8_gets_limits_warning() {
        let mut p = probe_result(true, Outcome::Ok, Some("ATmega8"));
        p.signature = Some("1E9307".into());
        let r = diagnose(&port(), Some(&p));
        assert!(r.steps.iter().any(|s| s.contains("8 KB flash")));
    }

    #[test]
    fn silent_chip_goes_to_isp() {
        let p = probe_result(false, Outcome::NotInSync, None);
        assert_eq!(diagnose(&port(), Some(&p)).next, NextAction::IspRepair);
    }

    #[test]
    fn busy_port_is_reported() {
        let p = probe_result(false, Outcome::PortError, None);
        assert_eq!(
            diagnose(&port(), Some(&p)).next,
            NextAction::CloseOtherPrograms
        );
    }

    #[test]
    fn plan_order_follows_board() {
        assert_eq!(plan(Some("Arduino Mega"))[0].part, "m2560");
        assert_eq!(plan(Some("Arduino Uno R3"))[0].baud, 115200);
        assert_eq!(plan(Some("FTDI board (Nano or similar)"))[0].baud, 57600);
        // A CH340 board may be a Mega clone: the Mega bootloader is asked second, not last.
        assert_eq!(
            plan(Some("CH340 board (clone Uno or Nano)"))[1].part,
            "m2560"
        );
    }

    #[test]
    fn r4_detection_and_advice() {
        assert_eq!(r4_info("Arduino Uno R3"), None);
        let i = r4_info("Arduino Uno R4 WiFi (bootloader mode)").unwrap();
        assert_eq!((i.variant.as_str(), i.bootloader_mode), ("wifi", true));
        let m = r4_info("Arduino Uno R4 Minima").unwrap();
        assert_eq!((m.variant.as_str(), m.bootloader_mode), ("minima", false));
        assert_eq!(diagnose_r4(Some("COM4"), &i).next, NextAction::UploadTest);
        assert_eq!(diagnose_r4(Some("COM4"), &m).next, NextAction::None);
    }

    #[test]
    fn chip_names() {
        assert_eq!(chip_name("1e9307"), Some("ATmega8"));
        assert_eq!(chip_name("000000"), None);
    }

    #[test]
    fn board_lines_name_the_chip() {
        let mut p = probe_result(true, Outcome::Ok, Some("ATmega8"));
        p.signature = Some("1E9307".into());
        assert!(board_line("COM8", Some(&p), None).contains("MiniCore"));
        let r4 = R4Info {
            variant: "wifi".into(),
            bootloader_mode: false,
        };
        assert!(board_line("COM12", None, Some(&r4)).contains("Uno R4 WiFi"));
        let dead = probe_result(false, Outcome::NotInSync, None);
        assert!(board_line("COM3", Some(&dead), None).contains("ISP"));
    }

    #[test]
    fn probing_a_missing_port_reports_port_error() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let exe = r.join("avrdude/avrdude.exe");
        let conf = r.join("avrdude/avrdude.conf");
        let fw = r.join("firmware");
        let tools = Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        let cancel = AtomicBool::new(false);
        let res = probe(&tools, "COM250", None, &cancel, |_| {}, |_| {}).unwrap();
        assert!(!res.responded);
        assert_eq!(res.outcome, Outcome::PortError);
        assert_eq!(res.attempts, 1);
    }

    #[test]
    fn boards_are_named_from_the_chip() {
        let ch340 = Some("CH340 board (clone Uno or Nano)");
        assert_eq!(
            identified_board(ch340, "1e9801", Some(115200)).as_deref(),
            Some("Arduino Mega 2560 (CH340)")
        );
        assert_eq!(
            identified_board(ch340, "1E950F", Some(115200)).as_deref(),
            Some("Arduino Uno or Nano (CH340)")
        );
        assert_eq!(
            identified_board(ch340, "1E950F", Some(57600)).as_deref(),
            Some("Arduino Nano (old bootloader) (CH340)")
        );
        assert_eq!(
            identified_board(Some("Arduino Uno R3"), "1E950F", Some(115200)).as_deref(),
            Some("Arduino Uno R3")
        );
        assert_eq!(
            identified_board(Some("FTDI board (Nano or similar)"), "1E950F", Some(115200))
                .as_deref(),
            Some("Arduino Nano (FTDI)")
        );
        assert_eq!(
            identified_board(None, "1E9307", None).as_deref(),
            Some("ATmega8 board")
        );
        assert_eq!(identified_board(ch340, "123456", None), None);
    }
}
