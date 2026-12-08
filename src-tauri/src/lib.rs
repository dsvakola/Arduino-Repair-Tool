mod avrdude;
mod devices;
mod diagnosis;
mod embedded;
mod error;
mod isp;
mod repair;

use error::AppError;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
}

#[derive(Default)]
struct JobState {
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let info = app.package_info();
    AppInfo {
        name: info.name.clone(),
        version: info.version.to_string(),
    }
}

#[tauri::command]
async fn detect_usb_state() -> Result<devices::UsbState, AppError> {
    tauri::async_runtime::spawn_blocking(devices::detect)
        .await
        .map_err(|e| AppError::new(format!("Detection stopped unexpectedly: {e}")))?
}

/// Folder the bundled tools were unpacked into, or the reason that failed.
struct RuntimeDir(Result<PathBuf, String>);

fn resource(app: &AppHandle, rel: &str) -> Result<PathBuf, AppError> {
    let dir = match &app.state::<RuntimeDir>().0 {
        Ok(d) => d.clone(),
        Err(e) => return Err(AppError::new(e.clone())),
    };
    let p = dir.join(rel);
    if p.exists() {
        Ok(p)
    } else {
        Err(AppError::new(format!("Bundled file {rel} is missing.")))
    }
}

#[tauri::command]
fn get_notice() -> &'static str {
    include_str!("../../NOTICE")
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum DiagEvent {
    Stage { text: String },
    Line { text: String },
    Done { report: Box<DiagReport> },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagReport {
    usb: devices::UsbState,
    port: Option<devices::PortInfo>,
    device: Option<devices::OtherDevice>,
    probe: Option<diagnosis::ProbeResult>,
    r4: Option<diagnosis::R4Info>,
    diagnosis: diagnosis::Diagnosis,
}

/// Releases the "busy" flag even if the job fails or panics.
struct RunGuard(Arc<AtomicBool>);

impl Drop for RunGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn begin(state: &JobState) -> Result<RunGuard, AppError> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::new("Another operation is already running."));
    }
    state.cancel.store(false, Ordering::SeqCst);
    Ok(RunGuard(state.running.clone()))
}

#[tauri::command]
async fn run_diagnosis(
    app: AppHandle,
    state: State<'_, JobState>,
    port: Option<String>,
    exclude: Option<String>,
    on_event: Channel<DiagEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let report = tauri::async_runtime::spawn_blocking(move || -> Result<DiagReport, AppError> {
        let stage = |t: &str| {
            let _ = ch.send(DiagEvent::Stage { text: t.into() });
        };
        stage("Looking for the board on USB...");
        let usb = devices::detect()?;
        let mut report = DiagReport {
            usb: usb.clone(),
            port: None,
            device: None,
            probe: None,
            r4: None,
            diagnosis: diagnosis::diagnose_nothing(),
        };
        match devices::pick(&usb, port.as_deref(), exclude.as_deref()) {
            devices::Pick::Nothing => {}
            devices::Pick::Several(_) => {
                let tools = diagnosis::Tools {
                    exe: &exe,
                    conf: &conf,
                    firmware: &fw,
                };
                let mut lines = Vec::new();
                for p in usb.ports.iter().filter(|p| p.usb) {
                    let name = match p.board_guess.as_deref() {
                        Some(g) => format!("{} ({g})", p.port),
                        None => p.port.clone(),
                    };
                    if exclude
                        .as_deref()
                        .is_some_and(|x| x.eq_ignore_ascii_case(&p.port))
                    {
                        lines.push(format!("{name}: the programmer board, not checked."));
                        continue;
                    }
                    let r4 = p.board_guess.as_deref().and_then(diagnosis::r4_info);
                    if r4.is_some() {
                        lines.push(diagnosis::board_line(&name, None, r4.as_ref()));
                        continue;
                    }
                    let probe = diagnosis::probe(
                        &tools,
                        &p.port,
                        p.board_guess.as_deref(),
                        &cancel,
                        stage,
                        |l| {
                            let _ = ch.send(DiagEvent::Line { text: l.into() });
                        },
                    )?;
                    lines.push(diagnosis::board_line(&name, Some(&probe), None));
                    if probe.outcome == avrdude::Outcome::Cancelled {
                        break;
                    }
                }
                for o in &usb.others {
                    lines.push(format!(
                        "{}: {}",
                        o.name,
                        diagnosis::diagnose_other(o).title
                    ));
                }
                report.diagnosis = diagnosis::diagnose_several(&lines);
            }
            devices::Pick::Missing(k) => report.diagnosis = diagnosis::diagnose_missing(&k),
            devices::Pick::Other(dev) => {
                if dev.kind == devices::OtherKind::R4MinimaBootloader && dev.problem == 0 {
                    report.r4 = Some(diagnosis::R4Info {
                        variant: "minima".into(),
                        bootloader_mode: true,
                    });
                }
                report.diagnosis = diagnosis::diagnose_other(&dev);
                report.device = Some(dev);
            }
            devices::Pick::Port(p) => {
                let r4 = p.board_guess.as_deref().and_then(diagnosis::r4_info);
                if let Some(info) = r4 {
                    report.diagnosis = diagnosis::diagnose_r4(Some(&p.port), &info);
                    report.r4 = Some(info);
                } else {
                    let tools = diagnosis::Tools {
                        exe: &exe,
                        conf: &conf,
                        firmware: &fw,
                    };
                    let probe = diagnosis::probe(
                        &tools,
                        &p.port,
                        p.board_guess.as_deref(),
                        &cancel,
                        stage,
                        |l| {
                            let _ = ch.send(DiagEvent::Line { text: l.into() });
                        },
                    )?;
                    report.diagnosis = diagnosis::diagnose(&p, Some(&probe));
                    report.probe = Some(probe);
                }
                report.port = Some(p);
            }
        }
        Ok(report)
    })
    .await
    .map_err(|e| AppError::new(format!("Diagnosis stopped unexpectedly: {e}")))??;
    let _ = on_event.send(DiagEvent::Done {
        report: Box::new(report),
    });
    Ok(())
}

#[tauri::command]
fn list_isp_targets() -> Vec<isp::IspTarget> {
    isp::targets()
}

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
enum IspEvent {
    Line { text: String },
    Done { result: isp::IspTestResult },
}

#[tauri::command]
async fn run_isp_test(
    app: AppHandle,
    state: State<'_, JobState>,
    target_id: String,
    port: String,
    on_event: Channel<IspEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let tools = diagnosis::Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        isp::test_target(&tools, &target_id, &port, &cancel, |l| {
            let _ = ch.send(IspEvent::Line { text: l.into() });
        })
    })
    .await
    .map_err(|e| AppError::new(format!("The test stopped unexpectedly: {e}")))??;
    let _ = on_event.send(IspEvent::Done { result });
    Ok(())
}

fn backup_dir(app: &AppHandle, wanted: bool) -> Result<Option<PathBuf>, AppError> {
    if !wanted {
        return Ok(None);
    }
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::new(format!("Cannot find the app data folder: {e}")))?;
    Ok(Some(base.join("backups")))
}

#[tauri::command]
fn get_burn_plan(target_id: String, signature: String) -> Result<Vec<String>, AppError> {
    repair::describe_plan(&target_id, &signature)
}

#[tauri::command]
async fn run_burn(
    app: AppHandle,
    state: State<'_, JobState>,
    target_id: String,
    port: String,
    signature: String,
    backup: bool,
    on_event: Channel<repair::RepairEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let dir = backup_dir(&app, backup)?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let tools = diagnosis::Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        let req = repair::BurnRequest {
            target_id: &target_id,
            port: &port,
            expected_signature: &signature,
            backup_dir: dir.as_deref(),
        };
        repair::burn(&tools, &req, &cancel, &mut |e| {
            let _ = ch.send(e);
        })
    })
    .await
    .map_err(|e| AppError::new(format!("The burn stopped unexpectedly: {e}")))??;
    let _ = on_event.send(repair::RepairEvent::Done { result });
    Ok(())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn run_blink(
    app: AppHandle,
    state: State<'_, JobState>,
    port: String,
    signature: String,
    programmer: String,
    baud: u32,
    rate_ms: u32,
    backup: bool,
    on_event: Channel<repair::RepairEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let dir = backup_dir(&app, backup)?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let tools = diagnosis::Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        let req = repair::BlinkRequest {
            port: &port,
            signature: &signature,
            programmer: &programmer,
            baud,
            rate_ms,
            backup_dir: dir.as_deref(),
        };
        repair::upload_blink(&tools, &req, &cancel, &mut |e| {
            let _ = ch.send(e);
        })
    })
    .await
    .map_err(|e| AppError::new(format!("The upload stopped unexpectedly: {e}")))??;
    let _ = on_event.send(repair::RepairEvent::Done { result });
    Ok(())
}

#[tauri::command]
async fn run_blink_r4(
    app: AppHandle,
    state: State<'_, JobState>,
    variant: String,
    port: Option<String>,
    rate_ms: u32,
    on_event: Channel<repair::RepairEvent>,
) -> Result<(), AppError> {
    let fw = resource(&app, "firmware")?;
    let r4 = resource(&app, "r4")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        repair::upload_blink_r4(
            &fw,
            &r4,
            &variant,
            port.as_deref(),
            rate_ms,
            &cancel,
            &mut |e| {
                let _ = ch.send(e);
            },
        )
    })
    .await
    .map_err(|e| AppError::new(format!("The upload stopped unexpectedly: {e}")))??;
    let _ = on_event.send(repair::RepairEvent::Done { result });
    Ok(())
}

#[tauri::command]
async fn load_isp_programmer(
    app: AppHandle,
    state: State<'_, JobState>,
    port: String,
    on_event: Channel<repair::RepairEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let tools = diagnosis::Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        repair::load_isp_programmer(&tools, &port, &cancel, &mut |e| {
            let _ = ch.send(e);
        })
    })
    .await
    .map_err(|e| AppError::new(format!("Loading stopped unexpectedly: {e}")))??;
    let _ = on_event.send(repair::RepairEvent::Done { result });
    Ok(())
}

/// Read-only check that the board on `port` runs the ISP programmer sketch.
#[tauri::command]
async fn check_isp_programmer(
    app: AppHandle,
    state: State<'_, JobState>,
    port: String,
) -> Result<avrdude::Outcome, AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let tools = diagnosis::Tools {
            exe: &exe,
            conf: &conf,
            firmware: &fw,
        };
        isp::programmer_ready(&tools, &port, &cancel, |_| {})
    })
    .await
    .map_err(|e| AppError::new(format!("The check stopped unexpectedly: {e}")))?
}

/// Opens the folder holding the chip backups in Explorer.
#[tauri::command]
fn open_backups_folder(app: AppHandle) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    let dir = backup_dir(&app, true)?.ok_or_else(|| AppError::new("No backups folder."))?;
    std::fs::create_dir_all(&dir)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::new(format!("Cannot open the backups folder: {e}")))
}

#[tauri::command]
fn cancel_avrdude(state: State<'_, JobState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Keeps a second copy of the program from driving the same boards at the same time.
/// Returns false when another copy is already running (that copy is brought to the front).
#[cfg(windows)]
fn first_instance() -> bool {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::w;
    // SAFETY: plain Win32 calls with static strings; the mutex handle is kept for the
    // life of the process on purpose, so Windows releases it when the program exits.
    unsafe {
        let Ok(_mutex) = CreateMutexW(None, false, w!("Local\\in.edu.vsa.arduinorepairtool"))
        else {
            return true;
        };
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        if let Ok(hwnd) = FindWindowW(None, w!("Arduino Repair Tool")) {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        false
    }
}

#[cfg(not(windows))]
fn first_instance() -> bool {
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !first_instance() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(JobState::default())
        .setup(|app| {
            let version = app.package_info().version.to_string();
            let dir = app
                .path()
                .app_local_data_dir()
                .map_err(|e| format!("Cannot find the app data folder: {e}"))
                .inspect(|b| embedded::remove_old_runtimes(b, &version))
                .map(|b| embedded::runtime_dir(&b, &version))
                .and_then(|d| {
                    embedded::extract(&d)
                        .map(|()| d)
                        .map_err(|e| format!("Cannot prepare the programmer tools: {e}"))
                });
            app.manage(RuntimeDir(dir));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_notice,
            detect_usb_state,
            run_diagnosis,
            list_isp_targets,
            run_isp_test,
            get_burn_plan,
            run_burn,
            run_blink,
            run_blink_r4,
            load_isp_programmer,
            check_isp_programmer,
            open_backups_folder,
            cancel_avrdude
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
