//! Guided ISP repair: wiring data for each supported target board and the connection test.

use crate::avrdude::{self, JobResult, JobSpec, Outcome};
use crate::diagnosis::{Diagnosis, NextAction, Severity, Tools, chip_name};
use crate::error::AppError;
use serde::Serialize;
use std::sync::atomic::AtomicBool;

/// ArduinoISP is configured for 19200 baud.
pub const ISP_BAUD: u32 = 19200;
pub const ISP_PROGRAMMER: &str = "stk500v1";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wire {
    /// One of: sck, miso, mosi, reset, gnd.
    pub signal: String,
    pub programmer_pin: String,
    pub target_pin: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IspTarget {
    pub id: String,
    pub name: String,
    pub part: String,
    pub wires: Vec<Wire>,
    pub notes: Vec<String>,
    /// Chip replacement is only advised for a socketed (DIP) chip.
    pub chip_replaceable: bool,
    /// Whether this version can burn a bootloader for this board.
    pub burn_supported: bool,
}

fn w(signal: &str, programmer: &str, target: &str) -> Wire {
    Wire {
        signal: signal.into(),
        programmer_pin: programmer.into(),
        target_pin: target.into(),
    }
}

fn std_wires(reset_label: &str) -> Vec<Wire> {
    vec![
        w("sck", "D13", "D13"),
        w("miso", "D12", "D12"),
        w("mosi", "D11", "D11"),
        w("reset", "D10", reset_label),
        w("gnd", "GND", "GND"),
    ]
}

pub fn targets() -> Vec<IspTarget> {
    vec![
        IspTarget {
            id: "uno-r3".into(),
            name: "Arduino Uno R3 (removable DIP chip)".into(),
            part: "m328p".into(),
            wires: std_wires("RESET"),
            notes: vec![
                "The 6-pin ICSP header next to the main chip can be used instead of D13, D12 and D11 (SCK, MISO and MOSI).".into(),
            ],
            chip_replaceable: true,
            burn_supported: true,
        },
        IspTarget {
            id: "uno-smd".into(),
            name: "Arduino Uno (SMD chip)".into(),
            part: "m328p".into(),
            wires: std_wires("RES"),
            notes: vec![
                "On this board the reset pin is labelled RES.".into(),
                "The SMD chip is not a simple swap, so chip replacement is not advised.".into(),
            ],
            chip_replaceable: false,
            burn_supported: true,
        },
        IspTarget {
            id: "nano".into(),
            name: "Arduino Nano".into(),
            part: "m328p".into(),
            wires: std_wires("RST"),
            notes: vec![
                "Use the header pins on the Nano. The reset pin is labelled RST.".into(),
                "The Nano's chip is soldered, so chip replacement is not advised.".into(),
            ],
            chip_replaceable: false,
            burn_supported: true,
        },
        IspTarget {
            id: "mega".into(),
            name: "Arduino Mega 2560".into(),
            part: "m2560".into(),
            wires: vec![
                w("sck", "D13", "D52 (SCK)"),
                w("miso", "D12", "D50 (MISO)"),
                w("mosi", "D11", "D51 (MOSI)"),
                w("reset", "D10", "RESET"),
                w("gnd", "GND", "GND"),
            ],
            notes: vec![
                "The 6-pin ICSP header near the USB socket carries the same signals.".into(),
            ],
            chip_replaceable: false,
            burn_supported: true,
        },
    ]
}

pub fn target(id: &str) -> Option<IspTarget> {
    targets().into_iter().find(|t| t.id == id)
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

/// The target board that fits a chip, when the chip does not fit the chosen board.
fn board_for_chip(sig: &str) -> Option<&'static str> {
    match sig {
        "1E9801" => Some("Arduino Mega 2560"),
        "1E950F" | "1E9514" | "1E9516" => Some("an Uno or Nano"),
        _ => None,
    }
}

/// Explains the result of reading the target's signature through the programmer board.
pub fn interpret(target: &IspTarget, outcome: &Outcome, signature: Option<&str>) -> Diagnosis {
    let live = signature.filter(|s| *s != "000000" && *s != "FFFFFF");
    if let Some(sig) = live {
        let chip = chip_name(sig).unwrap_or("an unknown chip");
        let cause = format!("The chip reports {chip} (signature {sig}).");
        let plan = crate::repair::burn_plan(&target.id, sig);
        if let Ok(plan) = plan {
            let mut steps = vec![
                "The wiring is correct and the chip answers. You can now burn the bootloader."
                    .to_string(),
            ];
            if let Some(n) = plan.note {
                steps.push(n.into());
            }
            return Diagnosis {
                severity: Severity::Ok,
                title: "Target chip found".into(),
                cause,
                steps,
                next: NextAction::BurnBootloader,
            };
        }
        let mut steps = vec!["The wiring is correct and the chip answers.".to_string()];
        let fits_other = board_for_chip(sig).filter(|_| {
            !matches!(
                (target.part.as_str(), sig),
                ("m328p", "1E950F" | "1E9514" | "1E9516") | ("m2560", "1E9801")
            )
        });
        if let Some(board) = fits_other {
            steps.push(format!(
                "This chip belongs on {board}, not on the board chosen in step 1. Go back to step 1, choose the right board and test again."
            ));
        } else if let Err(e) = crate::repair::burn_plan(&target.id, sig) {
            steps.push(e.to_string());
        }
        return Diagnosis {
            severity: Severity::Warning,
            title: "Target chip found, but it cannot be burned here".into(),
            cause,
            steps,
            next: NextAction::None,
        };
    }
    match outcome {
        Outcome::PortError => d(
            Severity::Warning,
            "Programmer port is busy",
            "The programmer board's port could not be opened.",
            &[
                "Close the Arduino IDE, Serial Monitor and other programs using the board.",
                "Unplug and re-plug the programmer board, then test again.",
            ],
            NextAction::CloseOtherPrograms,
        ),
        Outcome::Cancelled => d(
            Severity::Info,
            "Test cancelled",
            "The connection test was stopped.",
            &["Run the test again when ready."],
            NextAction::None,
        ),
        Outcome::TimedOut => d(
            Severity::Warning,
            "The test took too long",
            "The programmer board stopped answering.",
            &["Unplug the programmer board, plug it in again, then test again."],
            NextAction::CheckWiring,
        ),
        Outcome::SignatureZero | Outcome::SignatureFF => {
            let mut steps = vec![
                "Check every wire again, especially D10 to the target's reset pin and the GND wire.",
                "Make sure the faulty board is powered by its own USB cable: its power LED (ON) must be lit.",
                "Keep the wires short and push them firmly into the headers.",
            ];
            if target.id == "nano" {
                steps.push("Some cheap Nano clones carry an LGT8F328P chip instead of an ATmega328P. That chip cannot be programmed this way and always reads as nothing.");
            }
            if target.chip_replaceable {
                steps.push("If the wiring is correct and it still reads nothing, the chip has failed (heat or a short can do this). On the Uno R3 the chip is removable and can be replaced: see the chip replacement guide below.");
            } else {
                steps.push("If the wiring is correct and it still reads nothing, the chip has failed. This board's chip is soldered (hot-air rework needed), so replacing the whole board is the practical option.");
            }
            d(
                Severity::Error,
                "Target chip does not answer",
                "The programmer board works, but the target chip returned no valid signature.",
                &steps,
                if target.chip_replaceable {
                    NextAction::ReplaceChip
                } else {
                    NextAction::CheckWiring
                },
            )
        }
        _ => d(
            Severity::Error,
            "Programmer board does not answer",
            "The board on the selected port is not running the ISP programmer.",
            &[
                "Select the healthy programmer board's port, not the faulty board.",
                "Load the ISP programmer onto it again (step 2 of this guide), then test again.",
            ],
            NextAction::CheckWiring,
        ),
    }
}

/// Whether the board on `port` runs the ISP programmer sketch. Read-only: nothing is written.
pub fn programmer_ready(
    tools: &Tools,
    port: &str,
    cancel: &AtomicBool,
    on_line: impl FnMut(&str),
) -> Result<Outcome, AppError> {
    let job = JobSpec {
        programmer: ISP_PROGRAMMER.into(),
        part: "m328p".into(),
        port: Some(port.into()),
        baud: Some(ISP_BAUD),
        dry_run: true,
        force: true,
        ..Default::default()
    };
    let ev = run_lines(tools, &job, cancel, on_line)?;
    let JobResult {
        outcome, signature, ..
    } = ev;
    // In sync with the ISP sketch: it answers even with no target wired (signature 0 or FF).
    Ok(match outcome {
        Outcome::PortError | Outcome::Cancelled | Outcome::TimedOut => outcome,
        _ if signature.is_some() => Outcome::Ok,
        _ => Outcome::NotInSync,
    })
}

fn run_lines(
    tools: &Tools,
    job: &JobSpec,
    cancel: &AtomicBool,
    mut on_line: impl FnMut(&str),
) -> Result<JobResult, AppError> {
    avrdude::run_job(
        tools.exe,
        tools.conf,
        tools.firmware,
        job,
        None,
        cancel,
        |o| {
            if let avrdude::Out::Line(l) = o {
                on_line(&l);
            }
        },
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IspTestResult {
    pub signature: Option<String>,
    pub chip: Option<String>,
    pub diagnosis: Diagnosis,
}

pub fn test_target(
    tools: &Tools,
    target_id: &str,
    port: &str,
    cancel: &AtomicBool,
    on_line: impl FnMut(&str),
) -> Result<IspTestResult, AppError> {
    let t = target(target_id).ok_or_else(|| AppError::new("Unknown target board."))?;
    let job = JobSpec {
        programmer: ISP_PROGRAMMER.into(),
        part: t.part.clone(),
        port: Some(port.into()),
        baud: Some(ISP_BAUD),
        operations: vec![],
        no_erase: false,
        dry_run: true,
        force: true,
        extra_args: vec![],
    };
    let ev = run_lines(tools, &job, cancel, on_line)?;
    let JobResult {
        outcome, signature, ..
    } = ev;
    let diagnosis = interpret(&t, &outcome, signature.as_deref());
    Ok(IspTestResult {
        chip: signature.as_deref().and_then(chip_name).map(str::to_string),
        signature,
        diagnosis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_has_the_five_signals() {
        for t in targets() {
            for s in ["sck", "miso", "mosi", "reset", "gnd"] {
                assert!(t.wires.iter().any(|x| x.signal == s), "{} {s}", t.id);
            }
            assert!(
                t.wires.iter().all(|x| !x.programmer_pin.contains('V')),
                "no power wire may be listed"
            );
        }
    }

    #[test]
    fn programmer_side_pins_are_fixed() {
        for t in targets() {
            let pin = |s: &str| {
                t.wires
                    .iter()
                    .find(|x| x.signal == s)
                    .unwrap()
                    .programmer_pin
                    .clone()
            };
            assert_eq!(pin("sck"), "D13");
            assert_eq!(pin("miso"), "D12");
            assert_eq!(pin("mosi"), "D11");
            assert_eq!(pin("reset"), "D10");
        }
    }

    #[test]
    fn smd_uno_reset_is_res() {
        let t = target("uno-smd").unwrap();
        assert_eq!(
            t.wires
                .iter()
                .find(|x| x.signal == "reset")
                .unwrap()
                .target_pin,
            "RES"
        );
    }

    #[test]
    fn only_uno_r3_is_chip_replaceable() {
        let r: Vec<_> = targets()
            .into_iter()
            .filter(|t| t.chip_replaceable)
            .map(|t| t.id)
            .collect();
        assert_eq!(r, vec!["uno-r3"]);
    }

    #[test]
    fn interpretation_cases() {
        let uno = target("uno-r3").unwrap();
        let nano = target("nano").unwrap();
        let ok = interpret(&uno, &Outcome::Ok, Some("1E950F"));
        assert_eq!(ok.next, NextAction::BurnBootloader);
        let m8 = interpret(&uno, &Outcome::Ok, Some("1E9307"));
        assert!(m8.steps.iter().any(|s| s.contains("ATmega8")));
        assert_eq!(m8.next, NextAction::BurnBootloader);
        // ATmega8 is only offered on the Uno R3, where the chip is swapped by hand.
        assert_eq!(
            interpret(&nano, &Outcome::Ok, Some("1E9307")).next,
            NextAction::None
        );
        // A Mega chip read while "Uno" was chosen points the student to step 1.
        let wrong = interpret(&uno, &Outcome::Ok, Some("1E9801"));
        assert_eq!(wrong.next, NextAction::None);
        assert!(wrong.steps.iter().any(|s| s.contains("Mega 2560")));
        assert_eq!(
            interpret(&uno, &Outcome::Ok, Some("1E9514")).next,
            NextAction::BurnBootloader
        );
        assert_eq!(
            interpret(&uno, &Outcome::SignatureZero, Some("000000")).next,
            NextAction::ReplaceChip
        );
        assert_eq!(
            interpret(&nano, &Outcome::SignatureFF, Some("FFFFFF")).next,
            NextAction::CheckWiring
        );
        assert_eq!(
            interpret(&uno, &Outcome::NotInSync, None).title,
            "Programmer board does not answer"
        );
        assert_eq!(
            interpret(&uno, &Outcome::PortError, None).next,
            NextAction::CloseOtherPrograms
        );
    }

    #[test]
    fn unknown_target_is_rejected() {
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
        assert!(test_target(&tools, "nope", "COM250", &cancel, |_| {}).is_err());
        let res = test_target(&tools, "uno-r3", "COM250", &cancel, |_| {}).unwrap();
        assert_eq!(res.diagnosis.next, NextAction::CloseOtherPrograms);
    }

    use std::path::Path;

    /// The wiring diagram is drawn and checked from src/ui/isp-wires.json, so it must list
    /// exactly the wires defined here.
    #[test]
    fn wiring_diagram_data_matches() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/ui/isp-wires.json");
        let text = std::fs::read_to_string(path).expect("isp-wires.json");
        let file: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        let here: Vec<serde_json::Value> = targets()
            .iter()
            .map(|t| serde_json::json!({ "id": t.id, "wires": t.wires }))
            .collect();
        assert_eq!(file, serde_json::Value::Array(here));
    }
}
