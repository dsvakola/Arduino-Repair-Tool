//! Guided ISP repair: wiring data for each supported target board and the connection test.

use crate::avrdude::{self, AvrdudeEvent, JobSpec, Outcome};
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
    /// One of: sck, miso, mosi, reset, gnd, power.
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
    /// Optional 5 V wire, only when the target has no USB cable of its own.
    pub power_wire: Wire,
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

fn power() -> Wire {
    w("power", "5V", "5V")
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
            power_wire: power(),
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
            power_wire: power(),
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
            power_wire: power(),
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
            power_wire: power(),
            notes: vec![
                "The 6-pin ICSP header near the USB socket carries the same signals.".into(),
            ],
            chip_replaceable: false,
            burn_supported: false,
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

/// Explains the result of reading the target's signature through the programmer board.
pub fn interpret(target: &IspTarget, outcome: &Outcome, signature: Option<&str>) -> Diagnosis {
    let live = signature.filter(|s| *s != "000000" && *s != "FFFFFF");
    if let Some(sig) = live {
        let chip = chip_name(sig).unwrap_or("an AVR chip");
        let mut steps = vec![
            "The wiring is correct and the chip answers. You can now burn the bootloader."
                .to_string(),
        ];
        if sig == "1E9307" {
            steps.push("This chip is an ATmega8, not an ATmega328P. The MiniCore ATmega8 bootloader will be used, with its limits: 8 KB flash, 1 KB RAM, PWM only on pins 9, 10 and 11.".into());
        }
        if !target.burn_supported {
            steps = vec![
                "The wiring is correct and the chip answers.".to_string(),
                "Burning the bootloader for this board is not available in this version of the tool.".into(),
            ];
        }
        return Diagnosis {
            severity: Severity::Ok,
            title: "Target chip found".into(),
            cause: format!("The chip reports {chip} (signature {sig})."),
            steps,
            next: if target.burn_supported {
                NextAction::BurnBootloader
            } else {
                NextAction::None
            },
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
        Outcome::SignatureZero | Outcome::SignatureFF => {
            let mut steps = vec![
                "Check every wire again, especially D10 to the target's reset pin and the common GND.",
                "Make sure the target board is powered: its own USB cable, or the 5 V wire (never both).",
                "Keep the wires short and push them firmly into the headers.",
            ];
            if target.chip_replaceable {
                steps.push("If the wiring is correct and it still reads nothing, the chip has failed (heat or a short can do this). On the Uno R3 the chip is removable and can be replaced.");
            } else {
                steps.push("If the wiring is correct and it still reads nothing, the chip has failed. This board's chip is soldered, so replacing the whole board is the practical option.");
            }
            d(
                Severity::Error,
                "Target chip does not answer",
                "The programmer works, but the target chip returned no valid signature.",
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
    let ev = avrdude::run_job(
        tools.exe,
        tools.conf,
        tools.firmware,
        &job,
        None,
        cancel,
        on_line,
    )?;
    let AvrdudeEvent::Done {
        outcome, signature, ..
    } = ev
    else {
        return Err(AppError::new("The connection test ended without a result."));
    };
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
            assert_eq!(t.power_wire.signal, "power");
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
}
