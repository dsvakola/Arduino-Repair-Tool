//! Detects what Windows sees when an Arduino board is plugged in.

use crate::error::AppError;
use serde::Serialize;

/// One USB or serial device relevant to Arduino boards, as reported by Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDevice {
    pub name: String,
    pub hardware_id: String,
    pub is_port: bool,
    /// Windows configuration-manager problem code (0 = none, 28 = no driver, 43 = descriptor failed).
    pub problem: u32,
}

/// Windows problem code for "device reported problems" / descriptor request failed.
pub const PROBLEM_FAILED_POST_START: u32 = 43;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortInfo {
    pub port: String,
    pub name: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub board_guess: Option<String>,
    /// USB serial port (a board). Built-in and Bluetooth ports are listed but never chosen automatically.
    pub usb: bool,
}

/// A board that Windows sees but that offers no usable serial port.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OtherKind {
    /// Uno R4 Minima waiting in its DFU bootloader (no COM port in this mode).
    R4MinimaBootloader,
    /// The USB chip (ATmega16U2/8U2) of an Uno or Mega lost its firmware and sits in DFU mode.
    UsbChipDfu,
    /// A USB-serial chip whose Windows driver is missing or failed.
    DriverProblem,
    /// "Device Descriptor Request Failed": the USB chip or its data lines are not working.
    DescriptorFailed,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OtherDevice {
    /// Stable choice key for the port list, for example `usb:r4MinimaBootloader:0`.
    pub key: String,
    pub kind: OtherKind,
    pub name: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub problem: u32,
}

/// Everything relevant that Windows sees. Both lists empty means no board at all.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsbState {
    pub ports: Vec<PortInfo>,
    pub others: Vec<OtherDevice>,
}

pub fn parse_vid_pid(hardware_id: &str) -> (Option<u16>, Option<u16>) {
    let up = hardware_id.to_ascii_uppercase();
    let grab = |key: &str| -> Option<u16> {
        let i = up.find(key)? + key.len();
        u16::from_str_radix(up.get(i..i + 4)?, 16).ok()
    };
    (grab("VID_"), grab("PID_"))
}

pub fn extract_com_port(name: &str) -> Option<String> {
    let start = name.rfind("(COM")? + 1;
    let end = name[start..].find(')')? + start;
    let port = &name[start..end];
    let digits = &port[3..];
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| port.to_string())
}

pub fn board_guess(vid: Option<u16>, pid: Option<u16>) -> Option<&'static str> {
    match (vid?, pid?) {
        (0x2341, 0x0043) | (0x2341, 0x0001) | (0x2A03, 0x0043) | (0x2341, 0x0243) => {
            Some("Arduino Uno R3")
        }
        (0x2341, 0x0042) | (0x2341, 0x0010) | (0x2A03, 0x0042) | (0x2341, 0x0044) => {
            Some("Arduino Mega")
        }
        (0x2341, 0x0069) => Some("Arduino Uno R4 Minima"),
        (0x2341, 0x0369) => Some("Arduino Uno R4 Minima (bootloader mode)"),
        (0x2341, 0x1002) => Some("Arduino Uno R4 WiFi"),
        (0x2341, 0x006D) => Some("Arduino Uno R4 WiFi (bootloader mode)"),
        (0x1A86, 0x7523) | (0x1A86, 0x7522) => Some("CH340 board (clone Uno or Nano)"),
        (0x0403, 0x6001) => Some("FTDI board (Nano or similar)"),
        (0x10C4, 0xEA60) => Some("CP210x board"),
        _ => None,
    }
}

fn is_arduino_vid(vid: u16) -> bool {
    matches!(vid, 0x2341 | 0x2A03 | 0x1A86 | 0x0403 | 0x10C4)
}

/// Board-related USB devices that have no serial port, recognised by their USB identity.
pub fn other_kind(hardware_id: &str, is_port: bool, problem: u32) -> Option<OtherKind> {
    if !hardware_id.to_ascii_uppercase().starts_with("USB\\") {
        return None;
    }
    let (vid, pid) = parse_vid_pid(hardware_id);
    match (vid, pid) {
        (Some(0x2341), Some(0x0369)) => return Some(OtherKind::R4MinimaBootloader),
        // Atmel DFU bootloader of the ATmega16U2 (Uno R3, Mega R3) and ATmega8U2 (older boards).
        (Some(0x03EB), Some(0x2FEF | 0x2FF7)) => return Some(OtherKind::UsbChipDfu),
        _ => {}
    }
    if problem == PROBLEM_FAILED_POST_START
        && (vid.is_none() || vid == Some(0) || vid.is_some_and(is_arduino_vid))
    {
        return Some(OtherKind::DescriptorFailed);
    }
    if problem != 0 && vid.is_some_and(is_arduino_vid) {
        return Some(OtherKind::DriverProblem);
    }
    if is_port && problem != 0 {
        return Some(OtherKind::DriverProblem);
    }
    None
}

/// Turns the raw Windows device list into a diagnosis-ready state.
pub fn classify(devices: &[RawDevice]) -> UsbState {
    let mut state = UsbState::default();
    for d in devices {
        if d.is_port && d.problem == 0 {
            if let Some(port) = extract_com_port(&d.name) {
                let (vid, pid) = parse_vid_pid(&d.hardware_id);
                state.ports.push(PortInfo {
                    port,
                    name: d.name.clone(),
                    vid,
                    pid,
                    board_guess: board_guess(vid, pid).map(str::to_string),
                    usb: vid.is_some(),
                });
            }
            continue;
        }
        let Some(kind) = other_kind(&d.hardware_id, d.is_port, d.problem) else {
            continue;
        };
        let (vid, pid) = parse_vid_pid(&d.hardware_id);
        // A composite device shows up once per interface: keep one entry per identity.
        if state
            .others
            .iter()
            .any(|o| o.kind == kind && o.vid == vid && o.pid == pid)
        {
            continue;
        }
        let n = state.others.iter().filter(|o| o.kind == kind).count();
        let key_kind = serde_json::to_value(kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default();
        state.others.push(OtherDevice {
            key: format!("usb:{key_kind}:{n}"),
            kind,
            name: d.name.clone(),
            vid,
            pid,
            problem: d.problem,
        });
    }
    state
        .ports
        .sort_by(|a, b| a.port.len().cmp(&b.port.len()).then(a.port.cmp(&b.port)));
    state
}

/// Whether a raw device is worth keeping: any serial port, or a board-related USB device.
pub fn is_relevant(hardware_id: &str, is_port: bool, problem: u32) -> bool {
    is_port || other_kind(hardware_id, is_port, problem).is_some()
}

/// The board a diagnosis should look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Port(PortInfo),
    Other(OtherDevice),
}

/// Shown whenever a command is asked to work without a port the user chose.
pub const CHOOSE_PORT: &str = "Select a COM port first.";

fn gone(key: &str) -> AppError {
    let name = if key.starts_with("usb:") {
        "The selected board"
    } else {
        key
    };
    AppError::new(format!(
        "{name} is not connected any more. Press Refresh and select a COM port again."
    ))
}

/// The board the user selected. There is no automatic choice: an empty selection, a port
/// that is not present and the programmer board (`exclude`) are refused.
pub fn pick(
    state: &UsbState,
    wanted: Option<&str>,
    exclude: Option<&str>,
) -> Result<Pick, AppError> {
    let w = wanted
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .ok_or_else(|| AppError::new(CHOOSE_PORT))?;
    if exclude.is_some_and(|x| x.eq_ignore_ascii_case(w)) {
        return Err(AppError::new(
            "This is the programmer board. Select the port of the board that was repaired.",
        ));
    }
    if let Some(p) = state.ports.iter().find(|p| p.port.eq_ignore_ascii_case(w)) {
        return Ok(Pick::Port(p.clone()));
    }
    if let Some(o) = state.others.iter().find(|o| o.key == w) {
        return Ok(Pick::Other(o.clone()));
    }
    Err(gone(w))
}

/// Checks that `port` was chosen and is a serial port present in `state`.
pub fn check_port(state: &UsbState, port: &str) -> Result<(), AppError> {
    let port = port.trim();
    if port.is_empty() {
        return Err(AppError::new(CHOOSE_PORT));
    }
    if state
        .ports
        .iter()
        .any(|p| p.port.eq_ignore_ascii_case(port))
    {
        Ok(())
    } else {
        Err(gone(port))
    }
}

/// Checks `port` against the boards connected right now.
pub fn require_port(port: &str) -> Result<(), AppError> {
    if port.trim().is_empty() {
        return Err(AppError::new(CHOOSE_PORT));
    }
    check_port(&detect()?, port)
}

#[cfg(windows)]
pub fn enumerate() -> Result<Vec<RawDevice>, crate::error::AppError> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::core::PCWSTR;

    fn property(
        set: HDEVINFO,
        data: &SP_DEVINFO_DATA,
        prop: SETUP_DI_REGISTRY_PROPERTY,
    ) -> Option<String> {
        let mut buf = vec![0u8; 1024];
        // SAFETY: buffer is valid for its length for the duration of the call.
        unsafe { SetupDiGetDeviceRegistryPropertyW(set, data, prop, None, Some(&mut buf), None) }
            .ok()?;
        let wide: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&w| w != 0)
            .collect();
        Some(String::from_utf16_lossy(&wide))
    }

    // SAFETY: plain SetupAPI enumeration; every handle is destroyed before returning.
    unsafe {
        let set =
            SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_ALLCLASSES)
                .map_err(|e| AppError::new(format!("Cannot list Windows devices: {e}")))?;
        let mut out = Vec::new();
        let mut index = 0;
        loop {
            let mut data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(set, index, &mut data).is_err() {
                break;
            }
            index += 1;
            let hardware_id = property(set, &data, SPDRP_HARDWAREID).unwrap_or_default();
            let class = property(set, &data, SPDRP_CLASS).unwrap_or_default();
            let is_port = class.eq_ignore_ascii_case("Ports");
            let mut status = CM_DEVNODE_STATUS_FLAGS(0);
            let mut problem = CM_PROB(0);
            let _ = CM_Get_DevNode_Status(&mut status, &mut problem, data.DevInst, 0);
            // The problem code is only meaningful when Windows flags a problem.
            let problem = if status.0 & DN_HAS_PROBLEM.0 != 0 {
                problem.0
            } else {
                0
            };
            if !is_relevant(&hardware_id, is_port, problem) {
                continue;
            }
            let name = property(set, &data, SPDRP_FRIENDLYNAME)
                .or_else(|| property(set, &data, SPDRP_DEVICEDESC))
                .unwrap_or_default();
            out.push(RawDevice {
                name,
                hardware_id,
                is_port,
                problem,
            });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        Ok(out)
    }
}

#[cfg(not(windows))]
pub fn enumerate() -> Result<Vec<RawDevice>, crate::error::AppError> {
    Err(crate::error::AppError::new(
        "Device detection is available on Windows only.",
    ))
}

pub fn detect() -> Result<UsbState, crate::error::AppError> {
    Ok(classify(&enumerate()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows problem code for "the drivers for this device are not installed".
    const PROBLEM_NO_DRIVER: u32 = 28;

    fn port(name: &str, hw: &str) -> RawDevice {
        RawDevice {
            name: name.into(),
            hardware_id: hw.into(),
            is_port: true,
            problem: 0,
        }
    }

    fn other(name: &str, hw: &str, problem: u32) -> RawDevice {
        RawDevice {
            name: name.into(),
            hardware_id: hw.into(),
            is_port: false,
            problem,
        }
    }

    #[test]
    fn r4_variants_are_recognised() {
        assert_eq!(
            board_guess(Some(0x2341), Some(0x0369)),
            Some("Arduino Uno R4 Minima (bootloader mode)")
        );
        assert_eq!(
            board_guess(Some(0x2341), Some(0x1002)),
            Some("Arduino Uno R4 WiFi")
        );
    }

    #[test]
    fn vid_pid_parsing() {
        assert_eq!(
            parse_vid_pid("USB\\VID_2341&PID_0043&REV_0001"),
            (Some(0x2341), Some(0x0043))
        );
        assert_eq!(parse_vid_pid("ACPI\\PNP0501"), (None, None));
    }

    #[test]
    fn com_port_extraction() {
        assert_eq!(
            extract_com_port("Arduino Uno (COM7)").as_deref(),
            Some("COM7")
        );
        assert_eq!(
            extract_com_port("USB-SERIAL CH340 (COM12)").as_deref(),
            Some("COM12")
        );
        assert_eq!(extract_com_port("Communications Port"), None);
    }

    #[test]
    fn no_devices_means_empty_state() {
        assert_eq!(classify(&[]), UsbState::default());
    }

    #[test]
    fn port_is_detected_with_board_guess() {
        let s = classify(&[port("Arduino Uno (COM3)", "USB\\VID_2341&PID_0043")]);
        assert_eq!(s.ports[0].port, "COM3");
        assert_eq!(s.ports[0].board_guess.as_deref(), Some("Arduino Uno R3"));
        assert!(s.ports[0].usb);
    }

    #[test]
    fn descriptor_failure_detected() {
        let s = classify(&[other(
            "Unknown USB Device (Device Descriptor Request Failed)",
            "USB\\VID_0000&PID_0002",
            PROBLEM_FAILED_POST_START,
        )]);
        assert_eq!(s.others[0].kind, OtherKind::DescriptorFailed);
    }

    #[test]
    fn r4_minima_bootloader_without_port_is_seen() {
        let s = classify(&[other(
            "UNO R4 Minima DFU",
            "USB\\VID_2341&PID_0369&REV_0100",
            0,
        )]);
        assert!(s.ports.is_empty());
        assert_eq!(s.others[0].kind, OtherKind::R4MinimaBootloader);
        assert_eq!(s.others[0].key, "usb:r4MinimaBootloader:0");
    }

    #[test]
    fn erased_16u2_is_seen_with_or_without_driver() {
        for problem in [0, PROBLEM_NO_DRIVER] {
            let s = classify(&[other("ATmega16U2 DFU", "USB\\VID_03EB&PID_2FEF", problem)]);
            assert_eq!(s.others[0].kind, OtherKind::UsbChipDfu);
        }
    }

    #[test]
    fn ch340_without_driver_is_a_driver_problem() {
        let s = classify(&[other(
            "USB2.0-Serial",
            "USB\\VID_1A86&PID_7523&REV_0264",
            PROBLEM_NO_DRIVER,
        )]);
        assert_eq!(s.others[0].kind, OtherKind::DriverProblem);
    }

    #[test]
    fn composite_interfaces_are_listed_once() {
        let s = classify(&[
            other("R4 DFU", "USB\\VID_2341&PID_0369&MI_00", 0),
            other("R4 DFU", "USB\\VID_2341&PID_0369", 0),
        ]);
        assert_eq!(s.others.len(), 1);
    }

    #[test]
    fn healthy_unrelated_devices_are_ignored() {
        assert!(!is_relevant("USB\\VID_046D&PID_C52B", false, 43));
        assert!(!is_relevant("USB\\VID_2341&PID_0043", false, 0));
        assert!(!is_relevant("PCI\\VEN_8086", false, 0));
        assert!(is_relevant("", true, 0));
        assert!(is_relevant("USB\\VID_0000&PID_0002", false, 43));
    }

    #[test]
    fn ports_sorted_naturally() {
        let s = classify(&[
            port("A (COM10)", "USB\\VID_1A86&PID_7523"),
            port("B (COM3)", ""),
        ]);
        assert_eq!(s.ports[0].port, "COM3");
    }

    fn err(r: Result<Pick, AppError>) -> String {
        match r {
            Err(e) => e.to_string(),
            Ok(p) => panic!("expected an error, got {p:?}"),
        }
    }

    #[test]
    fn pick_never_chooses_a_board_by_itself() {
        let one = classify(&[
            port("Communications Port (COM1)", r"ACPI\PNP0501"),
            port("Arduino Uno (COM5)", r"USB\VID_2341&PID_0043"),
        ]);
        // Even with only one board connected, nothing is chosen for the user.
        assert_eq!(err(pick(&one, None, None)), CHOOSE_PORT);
        assert_eq!(err(pick(&one, Some(""), None)), CHOOSE_PORT);
        assert_eq!(err(pick(&one, Some("  "), None)), CHOOSE_PORT);
        assert_eq!(err(pick(&UsbState::default(), None, None)), CHOOSE_PORT);
        assert!(matches!(pick(&one, Some("com5"), None), Ok(Pick::Port(p)) if p.port == "COM5"));
    }

    #[test]
    fn pick_refuses_unknown_ports_and_the_programmer() {
        let two = classify(&[
            port("Arduino Uno (COM5)", r"USB\VID_2341&PID_0043"),
            port("USB-SERIAL CH340 (COM7)", r"USB\VID_1A86&PID_7523"),
        ]);
        assert!(err(pick(&two, Some("COM9"), None)).contains("COM9 is not connected"));
        assert!(err(pick(&two, Some("COM5"), Some("COM5"))).contains("programmer board"));
        assert!(
            matches!(pick(&two, Some("COM7"), Some("COM5")), Ok(Pick::Port(p)) if p.port == "COM7")
        );
        assert!(err(pick(&two, Some("usb:gone:0"), None)).starts_with("The selected board"));
    }

    #[test]
    fn check_port_needs_a_present_port() {
        let s = classify(&[port("Arduino Uno (COM5)", r"USB\VID_2341&PID_0043")]);
        assert!(check_port(&s, "COM5").is_ok());
        assert!(check_port(&s, "com5").is_ok());
        assert_eq!(check_port(&s, "").unwrap_err().to_string(), CHOOSE_PORT);
        assert!(check_port(&s, "COM13").is_err());
        assert_eq!(require_port(" ").unwrap_err().to_string(), CHOOSE_PORT);
        assert!(require_port("COM250").is_err());
    }

    #[test]
    fn other_devices_can_be_picked_by_key() {
        let s = classify(&[other("R4", r"USB\VID_2341&PID_0369", 0)]);
        assert_eq!(err(pick(&s, None, None)), CHOOSE_PORT);
        assert!(matches!(
            pick(&s, Some("usb:r4MinimaBootloader:0"), None),
            Ok(Pick::Other(_))
        ));
    }

    #[test]
    fn live_enumeration_does_not_fail() {
        // Runs against the real machine; only checks that enumeration works.
        #[cfg(windows)]
        assert!(enumerate().is_ok());
    }
}
