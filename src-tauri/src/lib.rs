mod avrdude;
mod devices;
mod error;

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

fn resource(app: &AppHandle, rel: &str) -> Result<PathBuf, AppError> {
    let base = app
        .path()
        .resource_dir()
        .map_err(|e| AppError::new(format!("Cannot find app resources: {e}")))?;
    let p = base.join(rel);
    if p.exists() {
        return Ok(p);
    }
    // Development builds keep resources next to the source.
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join(rel);
    if dev.exists() {
        return Ok(dev);
    }
    Err(AppError::new(format!("Bundled file {rel} is missing.")))
}

#[tauri::command]
async fn run_avrdude(
    app: AppHandle,
    state: State<'_, JobState>,
    job: JobSpec,
    expected_signature: Option<String>,
    on_event: Channel<AvrdudeEvent>,
) -> Result<(), AppError> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::new("Another operation is already running."));
    }
    state.cancel.store(false, Ordering::SeqCst);
    let exe = resource(&app, "avrdude/avrdude.exe")?;
    let conf = resource(&app, "avrdude/avrdude.conf")?;
    let fw = resource(&app, "firmware")?;
    let cancel = state.cancel.clone();
    let running = state.running.clone();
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
    running.store(false, Ordering::SeqCst);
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
        .manage(JobState::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            detect_usb_state,
            run_avrdude,
            cancel_avrdude
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
