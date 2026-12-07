//! Probes a serial port for a bootloader and turns all findings into advice.

use crate::avrdude::{self, JobSpec, Outcome};
use crate::devices::{PortInfo, UsbState};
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

/// Bootloader settings to try, most likely first for the guessed board.
pub fn plan(board_guess: Option<&str>) -> Vec<Attempt> {
    let uno = Attempt {
        programmer: "arduino",
        part: "m328p",
        baud: 115200,
        label: "Uno-style bootloader (115200 baud)",
    };
    let old_nano = Attempt {
        programmer: "arduino",
        part: "m328p",
        baud: 57600,
        label: "Nano-style bootloader (57600 baud)",
    };
    let mega = Attempt {
        programmer: "wiring",
        part: "m2560",
        baud: 115200,
        label: "Mega bootloader (115200 baud)",
    };
    match board_guess {
        Some(g) if g.contains("Mega") => vec![mega, uno, old_nano],
        Some(g) if g.contains("Nano") || g.contains("FTDI") => vec![old_nano, uno, mega],
        _ => vec![uno, old_nano, mega],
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
    for a in plan(board_guess) {
        on_stage(&format!("Asking the bootloader on {port}: {}", a.label));
        let job = JobSpec {
            programmer: a.programmer.into(),
            part: a.part.into(),
            port: Some(port.into()),
            baud: Some(a.baud),
            operations: vec![],
            no_erase: false,
            dry_run: true,
            force: false,
            extra_args: vec![],
        };
        attempts += 1;
        let ev = avrdude::run_job(
            tools.exe,
            tools.conf,
            tools.firmware,
            &job,
            None,
            cancel,
            &mut on_line,
        )?;
        let avrdude::AvrdudeEvent::Done {
            outcome, signature, ..
        } = ev
        else {
            continue;
        };
        if outcome == Outcome::Cancelled {
            return Ok(ProbeResult {
                responded: false,
                signature: None,
                chip: None,
                outcome,
                attempts,
                programmer: None,
                baud: None,
                blink_supported: false,
            });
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
            break; // The port itself is the problem; other speeds will not help.
        }
    }
    Ok(ProbeResult {
        responded: false,
        signature: None,
        chip: None,
        outcome: worst,
        attempts,
        programmer: None,
        baud: None,
        blink_supported: false,
    })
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

pub fn diagnose(usb: &UsbState, port: Option<&PortInfo>, probe: Option<&ProbeResult>) -> Diagnosis {
    match usb {
        UsbState::NoDevice => d(
            Severity::Error,
            "No board detected",
            "Windows sees nothing on USB. The most common cause is a charge-only cable.",
            &[
                "Try a different USB cable, one that is known to transfer data.",
                "Try another USB port, directly on the computer (no hub).",
                "Look for a lit power LED on the board. If it is off, check the board for damage or a short.",
                "If a known-good cable and port show nothing, the USB chip or its connection is faulty. The main chip can still be repaired through the ISP method.",
            ],
            NextAction::ChangeCable,
        ),
        UsbState::DescriptorFailed { .. } => d(
            Severity::Error,
            "USB device could not be identified",
            "Windows reports \"Device Descriptor Request Failed\". The board's USB chip or its data lines are not working.",
            &[
                "Try another cable and another USB port to rule them out.",
                "Check the USB chip area for solder bridges, heat damage or a loose part.",
                "If the fault remains, the USB side is damaged. The main chip can still be programmed through the ISP method using a healthy board.",
            ],
            NextAction::IspRepair,
        ),
        UsbState::Ports { .. } => {
            let name = port.map(|p| p.port.as_str()).unwrap_or("the port");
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
                let mut steps =
                    vec!["Upload the Blink test to confirm the board runs a sketch.".to_string()];
                if p.chip.as_deref() == Some("ATmega8") {
                    steps.push("This board has an ATmega8, not an ATmega328P: 8 KB flash, 1 KB RAM, PWM only on pins 9, 10 and 11. Many sketches will not fit.".into());
                }
                return Diagnosis {
                    severity: Severity::Ok,
                    title: "Board is healthy".into(),
                    cause: format!(
                        "The bootloader on {name} answered. Chip: {chip} (signature {sig})."
                    ),
                    steps,
                    next: NextAction::UploadTest,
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
                _ => d(
                    Severity::Error,
                    "Board is detected but the main chip does not answer",
                    &format!(
                        "{name} exists, so the USB side works, but no bootloader replied. The main chip is dead or has no bootloader."
                    ),
                    &[
                        "Burn the bootloader with a healthy board used as an ISP programmer. The guided repair walks you through the wiring.",
                        "If the chip then reads as 0x000000 or does not respond at all, it has failed. On an Uno R3 with a removable (DIP) chip it can be replaced.",
                    ],
                    NextAction::IspRepair,
                ),
            }
        }
    }
}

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
pub fn diagnose_r4(port: &str, info: &R4Info) -> Diagnosis {
    if info.bootloader_mode {
        return d(
            Severity::Ok,
            "Uno R4 is in bootloader mode",
            &format!(
                "{port} is present and the built-in bootloader answers. The USB side and the bootloader work; the board is waiting for a program."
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
            "If uploads fail or the program misbehaves, press the reset button twice quickly. The L LED pulses and the board enters bootloader mode.",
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

    #[test]
    fn no_device_advises_cable() {
        let r = diagnose(&UsbState::NoDevice, None, None);
        assert_eq!(r.next, NextAction::ChangeCable);
        assert_eq!(r.severity, Severity::Error);
    }

    #[test]
    fn descriptor_failure_offers_isp() {
        let r = diagnose(&UsbState::DescriptorFailed { name: "x".into() }, None, None);
        assert_eq!(r.next, NextAction::IspRepair);
    }

    #[test]
    fn healthy_board() {
        let usb = UsbState::Ports {
            ports: vec![port()],
        };
        let p = probe_result(true, Outcome::Ok, Some("ATmega328P"));
        let r = diagnose(&usb, Some(&port()), Some(&p));
        assert_eq!(r.severity, Severity::Ok);
        assert!(r.cause.contains("ATmega328P"));
    }

    #[test]
    fn atmega8_gets_limits_warning() {
        let usb = UsbState::Ports {
            ports: vec![port()],
        };
        let mut p = probe_result(true, Outcome::Ok, Some("ATmega8"));
        p.signature = Some("1E9307".into());
        let r = diagnose(&usb, Some(&port()), Some(&p));
        assert!(r.steps.iter().any(|s| s.contains("8 KB flash")));
    }

    #[test]
    fn silent_chip_goes_to_isp() {
        let usb = UsbState::Ports {
            ports: vec![port()],
        };
        let p = probe_result(false, Outcome::NotInSync, None);
        let r = diagnose(&usb, Some(&port()), Some(&p));
        assert_eq!(r.next, NextAction::IspRepair);
    }

    #[test]
    fn busy_port_is_reported() {
        let usb = UsbState::Ports {
            ports: vec![port()],
        };
        let p = probe_result(false, Outcome::PortError, None);
        assert_eq!(
            diagnose(&usb, Some(&port()), Some(&p)).next,
            NextAction::CloseOtherPrograms
        );
    }

    #[test]
    fn plan_order_follows_board() {
        assert_eq!(plan(Some("Arduino Mega"))[0].part, "m2560");
        assert_eq!(plan(Some("Arduino Uno R3"))[0].baud, 115200);
        assert_eq!(plan(Some("FTDI board (Nano or similar)"))[0].baud, 57600);
    }

    #[test]
    fn r4_detection_and_advice() {
        assert_eq!(r4_info("Arduino Uno R3"), None);
        let i = r4_info("Arduino Uno R4 WiFi (bootloader mode)").unwrap();
        assert_eq!((i.variant.as_str(), i.bootloader_mode), ("wifi", true));
        let m = r4_info("Arduino Uno R4 Minima").unwrap();
        assert_eq!((m.variant.as_str(), m.bootloader_mode), ("minima", false));
        assert_eq!(diagnose_r4("COM4", &i).next, NextAction::UploadTest);
        assert_eq!(diagnose_r4("COM4", &m).next, NextAction::None);
    }

    #[test]
    fn chip_names() {
        assert_eq!(chip_name("1e9307"), Some("ATmega8"));
        assert_eq!(chip_name("000000"), None);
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
}
