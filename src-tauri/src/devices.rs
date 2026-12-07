//! Detects what Windows sees when an Arduino board is plugged in.

use serde::Serialize;

/// One USB or serial device relevant to Arduino boards, as reported by Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDevice {
    pub name: String,
    pub hardware_id: String,
    pub is_port: bool,
    /// Windows configuration-manager problem code (0 = none, 43 = descriptor request failed).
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
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UsbState {
    /// Nothing relevant is connected (charge-only cable, dead USB chip, unplugged).
    NoDevice,
    /// The board is seen but Windows could not read its descriptor.
    DescriptorFailed { name: String },
    /// One or more serial ports are present.
    Ports { ports: Vec<PortInfo> },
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

/// Turns the raw Windows device list into a diagnosis-ready state.
pub fn classify(devices: &[RawDevice]) -> UsbState {
    let mut ports: Vec<PortInfo> = Vec::new();
    for d in devices.iter().filter(|d| d.is_port && d.problem == 0) {
        if let Some(port) = extract_com_port(&d.name) {
            let (vid, pid) = parse_vid_pid(&d.hardware_id);
            ports.push(PortInfo {
                port,
                name: d.name.clone(),
                vid,
                pid,
                board_guess: board_guess(vid, pid).map(str::to_string),
            });
        }
    }
    if !ports.is_empty() {
        ports.sort_by(|a, b| a.port.len().cmp(&b.port.len()).then(a.port.cmp(&b.port)));
        return UsbState::Ports { ports };
    }
    if let Some(d) = devices
        .iter()
        .find(|d| d.problem == PROBLEM_FAILED_POST_START)
    {
        return UsbState::DescriptorFailed {
            name: d.name.clone(),
        };
    }
    UsbState::NoDevice
}

/// Whether a raw device is worth keeping: any serial port, or a failed USB device.
pub fn is_relevant(hardware_id: &str, is_port: bool, problem: u32) -> bool {
    if is_port {
        return true;
    }
    let (vid, _) = parse_vid_pid(hardware_id);
    problem == PROBLEM_FAILED_POST_START
        && (hardware_id.to_ascii_uppercase().starts_with("USB\\")
            && (vid.is_none() || vid == Some(0) || vid.is_some_and(is_arduino_vid)))
}

#[cfg(windows)]
pub fn enumerate() -> Result<Vec<RawDevice>, crate::error::AppError> {
    use crate::error::AppError;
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
            if !is_relevant(&hardware_id, is_port, problem.0) {
                continue;
            }
            let name = property(set, &data, SPDRP_FRIENDLYNAME)
                .or_else(|| property(set, &data, SPDRP_DEVICEDESC))
                .unwrap_or_default();
            out.push(RawDevice {
                name,
                hardware_id,
                is_port,
                problem: problem.0,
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

    fn port(name: &str, hw: &str) -> RawDevice {
        RawDevice {
            name: name.into(),
            hardware_id: hw.into(),
            is_port: true,
            problem: 0,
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
    fn no_devices_means_no_device() {
        assert_eq!(classify(&[]), UsbState::NoDevice);
    }

    #[test]
    fn port_is_detected_with_board_guess() {
        let s = classify(&[port("Arduino Uno (COM3)", "USB\\VID_2341&PID_0043")]);
        match s {
            UsbState::Ports { ports } => {
                assert_eq!(ports[0].port, "COM3");
                assert_eq!(ports[0].board_guess.as_deref(), Some("Arduino Uno R3"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn descriptor_failure_detected() {
        let d = RawDevice {
            name: "Unknown USB Device (Device Descriptor Request Failed)".into(),
            hardware_id: "USB\\VID_0000&PID_0002".into(),
            is_port: false,
            problem: PROBLEM_FAILED_POST_START,
        };
        assert!(matches!(classify(&[d]), UsbState::DescriptorFailed { .. }));
    }

    #[test]
    fn ports_sorted_naturally() {
        let s = classify(&[
            port("A (COM10)", "USB\\VID_1A86&PID_7523"),
            port("B (COM3)", ""),
        ]);
        match s {
            UsbState::Ports { ports } => assert_eq!(ports[0].port, "COM3"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn relevance_filter() {
        assert!(is_relevant("", true, 0));
        assert!(is_relevant("USB\\VID_0000&PID_0002", false, 43));
        assert!(!is_relevant("USB\\VID_046D&PID_C52B", false, 43));
        assert!(!is_relevant("PCI\\VEN_8086", false, 0));
    }

    #[test]
    fn live_enumeration_does_not_fail() {
        // Runs against the real machine; only checks that enumeration works.
        #[cfg(windows)]
        assert!(enumerate().is_ok());
    }
}
