mod avrdude;
mod devices;
mod diagnosis;
mod editor;
mod embedded;
mod error;
mod isp;
mod repair;
mod toolchain;

use error::AppError;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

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
    /// Boards named by an earlier check, by port and USB identity, so the port list keeps
    /// showing "Arduino Mega 2560 (CH340)" instead of the generic USB-chip name.
    known: Mutex<HashMap<String, String>>,
}

fn known_key(p: &devices::PortInfo) -> String {
    format!("{}|{:?}|{:?}", p.port, p.vid, p.pid)
}

/// Remembers the board found on a port and writes its name into the port list.
fn learn_board(
    state: &JobState,
    usb: &mut devices::UsbState,
    port: &mut devices::PortInfo,
    probe: &diagnosis::ProbeResult,
) {
    let Some(sig) = probe.signature.as_deref().filter(|_| probe.responded) else {
        return;
    };
    let Some(name) = diagnosis::identified_board(port.board_guess.as_deref(), sig, probe.baud)
    else {
        return;
    };
    if let Ok(mut k) = state.known.lock() {
        k.insert(known_key(port), name.clone());
    }
    for p in usb.ports.iter_mut().filter(|p| p.port == port.port) {
        p.board_guess = Some(name.clone());
    }
    port.board_guess = Some(name);
}

/// Shows the boards named by earlier checks in a fresh port list.
fn apply_known(state: &JobState, usb: &mut devices::UsbState) {
    let Ok(k) = state.known.lock() else {
        return;
    };
    for p in usb.ports.iter_mut() {
        if let Some(name) = k.get(&known_key(p)) {
            p.board_guess = Some(name.clone());
        }
    }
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
async fn detect_usb_state(state: State<'_, JobState>) -> Result<devices::UsbState, AppError> {
    let mut usb = tauri::async_runtime::spawn_blocking(devices::detect)
        .await
        .map_err(|e| AppError::new(format!("Detection stopped unexpectedly: {e}")))??;
    apply_known(&state, &mut usb);
    Ok(usb)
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
    let app2 = app.clone();
    let report = tauri::async_runtime::spawn_blocking(move || -> Result<DiagReport, AppError> {
        let state = app2.state::<JobState>();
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
                    let mut named = p.clone();
                    learn_board(&state, &mut report.usb, &mut named, &probe);
                    let name = match named.board_guess.as_deref() {
                        Some(g) => format!("{} ({g})", p.port),
                        None => name,
                    };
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
            devices::Pick::Port(mut p) => {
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
                    learn_board(&state, &mut report.usb, &mut p, &probe);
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

/// The board the code editor uploads to, as found by the last diagnosis.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditorTarget {
    port: Option<String>,
    signature: Option<String>,
    chip: Option<String>,
    programmer: Option<String>,
    baud: Option<u32>,
    r4_variant: Option<String>,
    board_guess: Option<String>,
    /// Filled in by the back end: the board that fits the diagnosis.
    #[serde(default)]
    board_id: Option<String>,
}

#[derive(Default)]
struct EditorState {
    target: Mutex<Option<EditorTarget>>,
    /// Sketch files the user picked in an Open or Save dialog; only these may be written.
    allowed: Mutex<HashSet<PathBuf>>,
    cancel: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
}

fn lock_err<T>(_: T) -> AppError {
    AppError::new("Internal state is unavailable. Restart the program.")
}

/// Size of the editor window that fits the screen of the main window at any display scaling.
fn editor_size(app: &AppHandle) -> ((f64, f64), (f64, f64)) {
    let screen = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .map(|m| {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            (s.width, s.height)
        })
        .unwrap_or((1280.0, 720.0));
    let size = ((screen.0 * 0.9).min(1100.0), (screen.1 * 0.85).min(780.0));
    let min = (size.0.min(640.0), size.1.min(420.0));
    (size, min)
}

#[tauri::command]
async fn open_editor(
    app: AppHandle,
    state: State<'_, EditorState>,
    mut target: EditorTarget,
) -> Result<(), AppError> {
    target.board_id = toolchain::default_board(
        target.signature.as_deref(),
        target.baud,
        target.board_guess.as_deref(),
        target.r4_variant.as_deref(),
    )
    .map(str::to_string);
    *state.target.lock().map_err(lock_err)? = Some(target.clone());
    if let Some(w) = app.get_webview_window("editor") {
        let _ = app.emit_to("editor", "editor-target", &target);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let (size, min) = editor_size(&app);
    WebviewWindowBuilder::new(&app, "editor", WebviewUrl::App("editor.html".into()))
        .title("Code Editor - Arduino Repair Tool")
        .inner_size(size.0, size.1)
        .min_inner_size(min.0, min.1)
        .resizable(true)
        .center()
        .build()
        .map_err(|e| AppError::new(format!("Cannot open the code editor: {e}")))?;
    Ok(())
}

#[tauri::command]
fn editor_target(state: State<'_, EditorState>) -> Result<Option<EditorTarget>, AppError> {
    Ok(state.target.lock().map_err(lock_err)?.clone())
}

#[tauri::command]
fn list_boards() -> Vec<toolchain::BoardInfo> {
    toolchain::BOARDS.iter().map(Into::into).collect()
}

#[tauri::command]
async fn toolchain_info() -> Result<Option<toolchain::ToolchainInfo>, AppError> {
    tauri::async_runtime::spawn_blocking(|| {
        toolchain::detect(&toolchain::Env::from_system()).map(|t| t.info())
    })
    .await
    .map_err(|e| AppError::new(format!("The search stopped unexpectedly: {e}")))
}

/// Folder the Open and Save dialogs start in: the sketchbook, when there is one.
fn sketch_dir() -> Option<PathBuf> {
    toolchain::Env::from_system().sketchbook()
}

fn allow(state: &EditorState, p: &Path) -> Result<(), AppError> {
    state
        .allowed
        .lock()
        .map_err(lock_err)?
        .insert(p.to_path_buf());
    Ok(())
}

fn is_allowed(state: &EditorState, p: &Path) -> Result<bool, AppError> {
    Ok(state.allowed.lock().map_err(lock_err)?.contains(p))
}

#[tauri::command]
async fn sketch_open(
    window: WebviewWindow,
    state: State<'_, EditorState>,
) -> Result<Option<editor::SketchFile>, AppError> {
    let mut dlg = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Open sketch")
        .add_filter("Arduino sketch", &["ino", "pde"])
        .add_filter("C and C++ files", &["h", "hpp", "c", "cpp"]);
    if let Some(d) = sketch_dir() {
        dlg = dlg.set_directory(d);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_pick_file())
        .await
        .map_err(|e| AppError::new(format!("The Open dialog stopped unexpectedly: {e}")))?;
    let Some(fp) = picked else {
        return Ok(None);
    };
    let path = fp
        .into_path()
        .map_err(|e| AppError::new(format!("Cannot use this file: {e}")))?;
    let file = editor::read_sketch(&path)?;
    allow(&state, &path)?;
    Ok(Some(file))
}

fn versions_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_local_data_dir()
        .ok()
        .map(|d| d.join("sketch-versions"))
}

#[tauri::command]
async fn sketch_save(
    app: AppHandle,
    state: State<'_, EditorState>,
    path: String,
    text: String,
) -> Result<(), AppError> {
    let p = PathBuf::from(&path);
    if !is_allowed(&state, &p)? {
        return Err(AppError::new(
            "This file was not opened in the editor. Use Save As.",
        ));
    }
    let versions = versions_dir(&app);
    tauri::async_runtime::spawn_blocking(move || {
        editor::write_sketch(&p, &text, versions.as_deref())
    })
    .await
    .map_err(|e| AppError::new(format!("Saving stopped unexpectedly: {e}")))?
}

#[tauri::command]
async fn sketch_save_as(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, EditorState>,
    suggested: String,
    text: String,
) -> Result<Option<editor::SketchFile>, AppError> {
    let stem = toolchain::sketch_name(suggested.trim_end_matches(".ino"));
    let mut dlg = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Save sketch as")
        .set_file_name(format!("{stem}.ino"))
        .add_filter("Arduino sketch", &["ino"]);
    if let Some(d) = sketch_dir() {
        dlg = dlg.set_directory(d);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dlg.blocking_save_file())
        .await
        .map_err(|e| AppError::new(format!("The Save dialog stopped unexpectedly: {e}")))?;
    let Some(fp) = picked else {
        return Ok(None);
    };
    let mut path = fp
        .into_path()
        .map_err(|e| AppError::new(format!("Cannot use this file: {e}")))?;
    if path.extension().is_none() {
        path.set_extension("ino");
    }
    let versions = versions_dir(&app);
    let (p, t) = (path.clone(), text.clone());
    tauri::async_runtime::spawn_blocking(move || editor::write_sketch(&p, &t, versions.as_deref()))
        .await
        .map_err(|e| AppError::new(format!("Saving stopped unexpectedly: {e}")))??;
    allow(&state, &path)?;
    Ok(Some(editor::SketchFile {
        name: editor::file_name(&path),
        path: path.to_string_lossy().into_owned(),
        text,
    }))
}

/// Text on the Windows clipboard, for the editor's Paste menu item.
#[tauri::command]
fn clipboard_text() -> Result<String, AppError> {
    read_clipboard()
}

#[cfg(windows)]
fn read_clipboard() -> Result<String, AppError> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    // SAFETY: the clipboard is opened and closed around the read; the global memory block is
    // locked while the UTF-16 text is copied out and its terminating zero is searched for.
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return Ok(String::new());
        }
        OpenClipboard(None)
            .map_err(|_| AppError::new("The clipboard is in use by another program."))?;
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h: HANDLE| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *p.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(g);
            Some(s)
        });
        let _ = CloseClipboard();
        Ok(text.unwrap_or_default())
    }
}

#[cfg(not(windows))]
fn read_clipboard() -> Result<String, AppError> {
    Ok(String::new())
}

fn begin_editor(state: &EditorState) -> Result<RunGuard, AppError> {
    if state.running.swap(true, Ordering::SeqCst) {
        return Err(AppError::new(
            "The editor is already compiling or uploading.",
        ));
    }
    state.cancel.store(false, Ordering::SeqCst);
    Ok(RunGuard(state.running.clone()))
}

/// Folder for the temporary sketch copy and build output.
fn editor_work_dir() -> PathBuf {
    std::env::temp_dir()
        .join("in.edu.vsa.arduinorepairtool")
        .join("editor")
}

/// The sketch file on disk, when the editor text came from one the user opened or saved.
fn sketch_source(state: &EditorState, path: Option<String>) -> Result<Option<PathBuf>, AppError> {
    Ok(match path.map(PathBuf::from) {
        Some(p) if is_allowed(state, &p)? => Some(p),
        _ => None,
    })
}

/// Compiles the sketch with the installed compiler. Returns the result and the program file.
fn compile_for_editor(
    board: &'static toolchain::Board,
    name: &str,
    text: &str,
    source: Option<&Path>,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(editor::EditorEvent),
) -> Result<editor::Built, AppError> {
    let env = toolchain::Env::from_system();
    let Some(tc) = toolchain::detect(&env) else {
        let mut r =
            editor::EditorResult::new(false, "No Arduino compiler found", toolchain::NO_TOOLCHAIN);
        r.steps
            .push("Download: https://www.arduino.cc/en/software".into());
        return Ok(editor::Built {
            result: r,
            program: None,
        });
    };
    let req = editor::BuildRequest {
        toolchain: &tc,
        env: &env,
        board,
        name,
        text,
        source,
        work: &editor_work_dir(),
    };
    editor::build(&req, cancel, emit)
}

fn find_board(board_id: &str) -> Result<&'static toolchain::Board, AppError> {
    toolchain::board(board_id)
        .ok_or_else(|| AppError::new("Unknown board. Choose a board in the list."))
}

#[tauri::command]
async fn verify_sketch(
    state: State<'_, EditorState>,
    board_id: String,
    name: String,
    text: String,
    path: Option<String>,
    on_event: Channel<editor::EditorEvent>,
) -> Result<(), AppError> {
    let board = find_board(&board_id)?;
    let source = sketch_source(&state, path)?;
    let _guard = begin_editor(&state)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let built = tauri::async_runtime::spawn_blocking(move || {
        compile_for_editor(board, &name, &text, source.as_deref(), &cancel, &mut |e| {
            let _ = ch.send(e);
        })
    })
    .await
    .map_err(|e| AppError::new(format!("The compile stopped unexpectedly: {e}")))??;
    let _ = on_event.send(editor::EditorEvent::Done {
        result: built.result,
    });
    Ok(())
}

fn repair_to_editor(e: repair::RepairEvent) -> Option<editor::EditorEvent> {
    Some(match e {
        repair::RepairEvent::Stage { text } => editor::EditorEvent::Stage { text },
        repair::RepairEvent::Line { text } => editor::EditorEvent::Line {
            text,
            level: toolchain::Level::Plain,
            line: None,
            col: None,
        },
        repair::RepairEvent::Progress { task, percent } => {
            editor::EditorEvent::Progress { task, percent }
        }
        repair::RepairEvent::Done { .. } => return None,
    })
}

/// Explains why the chosen board cannot be uploaded to the diagnosed board, if it cannot.
fn upload_mismatch(board: &toolchain::Board, t: &EditorTarget) -> Option<String> {
    match (board.signature, board.r4_variant) {
        (Some(sig), _) => {
            let found = t.signature.as_deref()?;
            (!found.eq_ignore_ascii_case(sig)).then(|| {
                format!(
                    "The board chosen ({}) does not match the chip found on {} ({}). Choose the right board, or check the board again in the main window.",
                    board.name,
                    t.port.as_deref().unwrap_or("the port"),
                    t.chip.as_deref().unwrap_or(found)
                )
            })
        }
        (None, Some(v)) => (t.r4_variant.as_deref() != Some(v)).then(|| {
            format!(
                "The board chosen ({}) is not the board that was checked. Choose the right board, or check the board again in the main window.",
                board.name
            )
        }),
        (None, None) => Some("This board cannot be uploaded to.".into()),
    }
}

/// Where an Uno R4 in bootloader mode is right now: Ok(port) (None for the Minima, which has
/// no port in this mode), or Err with what the user must do.
fn r4_bootloader(variant: &str) -> Result<Option<String>, Box<editor::EditorResult>> {
    let not_ready = || {
        let mut r = Box::new(editor::EditorResult::new(
            false,
            "Put the Uno R4 in bootloader mode",
            "The Uno R4 takes a new program only in bootloader mode.",
        ));
        r.steps = vec![
            "Press the reset button on the board twice quickly. The L LED starts to fade in and out.".into(),
            "Then press Upload again (the program is compiled again in a few seconds).".into(),
        ];
        r
    };
    let usb = devices::detect().map_err(|_| not_ready())?;
    match variant {
        "minima" => usb
            .others
            .iter()
            .any(|o| o.kind == devices::OtherKind::R4MinimaBootloader && o.problem == 0)
            .then_some(None)
            .ok_or_else(not_ready),
        _ => usb
            .ports
            .iter()
            .find(|p| {
                p.board_guess
                    .as_deref()
                    .is_some_and(|g| g.contains("Uno R4 WiFi") && g.contains("bootloader mode"))
            })
            .map(|p| Some(p.port.clone()))
            .ok_or_else(not_ready),
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn upload_sketch(
    app: AppHandle,
    state: State<'_, EditorState>,
    jobs: State<'_, JobState>,
    board_id: String,
    name: String,
    text: String,
    path: Option<String>,
    backup: bool,
    on_event: Channel<editor::EditorEvent>,
) -> Result<(), AppError> {
    let board = find_board(&board_id)?;
    let target = state
        .target
        .lock()
        .map_err(lock_err)?
        .clone()
        .ok_or_else(|| AppError::new("Check the board in the main window first."))?;
    if let Some(why) = upload_mismatch(board, &target) {
        return Err(AppError::new(why));
    }
    let source = sketch_source(&state, path)?;
    let avr = if board.signature.is_some() {
        let need = |v: Option<String>| {
            v.ok_or_else(|| AppError::new("Check the board in the main window first."))
        };
        Some((
            need(target.port.clone())?,
            need(target.signature.clone())?,
            need(target.programmer.clone())?,
            target
                .baud
                .ok_or_else(|| AppError::new("Check the board in the main window first."))?,
            resource(&app, "avrdude/avrdude.exe")?,
            resource(&app, "avrdude/avrdude.conf")?,
            resource(&app, "firmware")?,
        ))
    } else {
        None
    };
    let r4_dir = if board.r4_variant.is_some() {
        Some(resource(&app, "r4")?)
    } else {
        None
    };
    let backup_dir = backup_dir(&app, backup && avr.is_some())?;
    let _guard = begin_editor(&state)?;
    // The boards are shared with the main window: no diagnosis or repair while uploading.
    let _board_guard = begin(&jobs)?;
    let cancel = state.cancel.clone();
    let ch = on_event.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || -> Result<editor::EditorResult, AppError> {
            let mut emit = |e: editor::EditorEvent| {
                let _ = ch.send(e);
            };
            let built =
                compile_for_editor(board, &name, &text, source.as_deref(), &cancel, &mut emit)?;
            let (Some(program), true) = (built.program, built.result.success) else {
                return Ok(built.result);
            };
            let summary = built.result.summary;
            let mut on_repair = |e: repair::RepairEvent| {
                if let Some(ev) = repair_to_editor(e) {
                    emit(ev);
                }
            };
            let r = if let Some((port, sig, prog, baud, exe, conf, fw)) = &avr {
                let tools = diagnosis::Tools {
                    exe,
                    conf,
                    firmware: fw,
                };
                let req = repair::ProgramRequest {
                    port,
                    signature: sig,
                    programmer: prog,
                    baud: *baud,
                    hex: &program,
                    backup_dir: backup_dir.as_deref(),
                };
                repair::upload_program(&tools, &req, &cancel, &mut on_repair)?
            } else {
                let variant = board.r4_variant.unwrap_or("minima");
                let port = match r4_bootloader(variant) {
                    Ok(p) => p,
                    Err(mut r) => {
                        r.summary = summary;
                        return Ok(*r);
                    }
                };
                let dir = r4_dir.as_deref().unwrap_or(Path::new("."));
                repair::upload_program_r4(
                    dir,
                    variant,
                    port.as_deref(),
                    &program,
                    &cancel,
                    &mut on_repair,
                )?
            };
            let mut out = editor::EditorResult::new(r.success, &r.title, &r.message);
            out.cancelled = r.outcome == avrdude::Outcome::Cancelled;
            out.steps = r.steps;
            out.backup_path = r.backup_path;
            out.summary = summary;
            Ok(out)
        })
        .await
        .map_err(|e| AppError::new(format!("The upload stopped unexpectedly: {e}")))??;
    let _ = on_event.send(editor::EditorEvent::Done { result });
    Ok(())
}

#[tauri::command]
fn cancel_editor_job(state: State<'_, EditorState>) {
    state.cancel.store(true, Ordering::SeqCst);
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
        .plugin(tauri_plugin_dialog::init())
        .manage(JobState::default())
        .manage(EditorState::default())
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
            cancel_avrdude,
            open_editor,
            editor_target,
            list_boards,
            toolchain_info,
            sketch_open,
            sketch_save,
            sketch_save_as,
            clipboard_text,
            verify_sketch,
            upload_sketch,
            cancel_editor_job
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
