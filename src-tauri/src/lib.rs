mod avrdude;
mod devices;
mod diagnosis;
mod embedded;
mod error;
mod isp;
mod repair;

use avrdude::{AvrdudeEvent, JobSpec};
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
        let chosen = match &usb {
            devices::UsbState::Ports { ports } => port
                .as_deref()
                .and_then(|p| ports.iter().find(|x| x.port == p))
                .or_else(|| ports.first())
                .cloned(),
            _ => None,
        };
        let r4 = chosen
            .as_ref()
            .and_then(|p| p.board_guess.as_deref())
            .and_then(diagnosis::r4_info);
        let probe = match &chosen {
            Some(p) if r4.is_none() => {
                let tools = diagnosis::Tools {
                    exe: &exe,
                    conf: &conf,
                    firmware: &fw,
                };
                Some(diagnosis::probe(
                    &tools,
                    &p.port,
                    p.board_guess.as_deref(),
                    &cancel,
                    stage,
                    |l| {
                        let _ = ch.send(DiagEvent::Line { text: l.into() });
                    },
                )?)
            }
            _ => None,
        };
        let diagnosis = match (&r4, &chosen) {
            (Some(info), Some(p)) => diagnosis::diagnose_r4(&p.port, info),
            _ => diagnosis::diagnose(&usb, chosen.as_ref(), probe.as_ref()),
        };
        Ok(DiagReport {
            usb,
            port: chosen,
            probe,
            r4,
            diagnosis,
        })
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
    on_event: Channel<repair::RepairEvent>,
) -> Result<(), AppError> {
    let fw = resource(&app, "firmware")?;
    let r4 = resource(&app, "r4")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        repair::upload_blink_r4(&fw, &r4, &variant, port.as_deref(), &cancel, &mut |e| {
            let _ = ch.send(e);
        })
    })
    .await
    .map_err(|e| AppError::new(format!("The upload stopped unexpectedly: {e}")))??;
    let _ = on_event.send(repair::RepairEvent::Done { result });
    Ok(())
}

#[tauri::command]
async fn run_avrdude(
    app: AppHandle,
    state: State<'_, JobState>,
    job: JobSpec,
    expected_signature: Option<String>,
    on_event: Channel<AvrdudeEvent>,
) -> Result<(), AppError> {
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let _guard = begin(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        avrdude::run_job(
            &exe,
            &conf,
            &fw,
            &job,
            expected_signature.as_deref(),
            &cancel,
            |l| {
                let _ = ch.send(AvrdudeEvent::Line {
                    text: l.to_string(),
                });
            },
        )
    })
    .await;
    let done =
        result.map_err(|e| AppError::new(format!("Operation stopped unexpectedly: {e}")))??;
    let _ = on_event.send(done);
    Ok(())
}

#[tauri::command]
fn cancel_avrdude(state: State<'_, JobState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(JobState::default())
        .setup(|app| {
            let dir = app
                .path()
                .app_local_data_dir()
                .map_err(|e| format!("Cannot find the app data folder: {e}"))
                .map(|b| embedded::runtime_dir(&b, &app.package_info().version.to_string()))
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
            run_avrdude,
            cancel_avrdude
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
