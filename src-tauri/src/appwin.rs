//! The About and Help windows, and closing the program as a whole.
//!
//! About is modal: it is owned by the window that opened it, and that window is disabled
//! until About closes, so no click, key or close request reaches it. Help is a normal
//! top-level window next to the main window: single instance, remembers where it was.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent,
};

pub const MAIN: &str = "main";
pub const ABOUT: &str = "about";
pub const HELP: &str = "help";
pub const EDITOR: &str = "editor";

const ABOUT_SIZE: (f64, f64) = (540.0, 560.0);
const HELP_SIZE: (f64, f64) = (980.0, 700.0);
const HELP_MIN: (f64, f64) = (560.0, 400.0);

/// What the Help window should show when it opens, and which window About disabled.
#[derive(Default)]
pub struct WindowState {
    help_section: Mutex<Option<String>>,
    about_owner: Mutex<Option<String>>,
}

/// Section ids are short words with dashes ("wiring-nano"); anything else is ignored.
pub fn clean_section(section: Option<String>) -> Option<String> {
    section.filter(|s| {
        !s.is_empty()
            && s.len() <= 40
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

fn bring_forward<R: Runtime>(w: &WebviewWindow<R>) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

/// Logical rectangle (x, y, width, height) of a window, if it can be read.
fn logical_rect<R: Runtime>(w: &WebviewWindow<R>) -> Option<(f64, f64, f64, f64)> {
    let scale = w.scale_factor().ok()?;
    let pos = w.outer_position().ok()?.to_logical::<f64>(scale);
    let size = w.outer_size().ok()?.to_logical::<f64>(scale);
    Some((pos.x, pos.y, size.width, size.height))
}

// ------------------------------------------------------------------------------- About

pub fn open_about<R: Runtime>(
    app: &AppHandle<R>,
    owner: &Window<R>,
    state: &WindowState,
) -> Result<(), AppError> {
    if let Some(w) = app.get_webview_window(ABOUT) {
        bring_forward(&w);
        return Ok(());
    }
    let owner_win = app
        .get_webview_window(owner.label())
        .ok_or_else(|| AppError::new("The window that asked for About is gone."))?;
    // The page then asks for the height its content needs (about_fit).
    let height = ABOUT_SIZE.1;
    let mut builder = WebviewWindowBuilder::new(app, ABOUT, WebviewUrl::App("about.html".into()))
        .title("About Arduino Repair Tool")
        .inner_size(ABOUT_SIZE.0, height)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .parent(&owner_win)
        .map_err(|e| AppError::new(format!("Cannot open About: {e}")))?;
    // Centred over the window that opened it.
    builder = match logical_rect(&owner_win) {
        Some((x, y, w, h)) => {
            builder.position(x + (w - ABOUT_SIZE.0) / 2.0, y + (h - ABOUT_SIZE.1) / 2.0)
        }
        None => builder.center(),
    };
    builder
        .build()
        .map_err(|e| AppError::new(format!("Cannot open About: {e}")))?;
    // Modal: the owner takes no input until About closes (see on_window_event).
    let _ = owner_win.set_enabled(false);
    if let Ok(mut o) = state.about_owner.lock() {
        *o = Some(owner.label().to_string());
    }
    Ok(())
}

/// Gives the About window the height of its content, at most the screen height, and keeps
/// it centred over the window that opened it.
pub fn about_fit<R: Runtime>(
    app: &AppHandle<R>,
    content: f64,
    viewport: f64,
) -> Result<(), AppError> {
    let Some(about) = app.get_webview_window(ABOUT) else {
        return Ok(());
    };
    let screen_h = about.current_monitor().ok().flatten().map_or(720.0, |m| {
        m.size().to_logical::<f64>(m.scale_factor()).height
    });
    // The page measures in CSS pixels, which differ from window units when Windows'
    // "Text size" setting is above 100 %: scale by what the window shows now.
    let inner = about
        .inner_size()
        .ok()
        .zip(about.scale_factor().ok())
        .map(|(s, f)| s.to_logical::<f64>(f).height);
    let h = fit_height(to_window_units(content, viewport, inner), screen_h);
    let _ = about.set_size(tauri::LogicalSize::new(ABOUT_SIZE.0, h));
    let owner = app
        .state::<WindowState>()
        .about_owner
        .lock()
        .ok()
        .and_then(|o| o.clone())
        .and_then(|l| app.get_webview_window(&l));
    if let Some((x, y, w, oh)) = owner.as_ref().and_then(logical_rect) {
        let top = (y + (oh - h) / 2.0).max(0.0);
        let _ = about.set_position(tauri::LogicalPosition::new(
            x + (w - ABOUT_SIZE.0) / 2.0,
            top,
        ));
    }
    Ok(())
}

/// Content height in CSS pixels turned into window units, using the visible page height
/// (`viewport`, CSS pixels) and the window's inner height (window units).
pub fn to_window_units(content: f64, viewport: f64, inner: Option<f64>) -> f64 {
    match inner {
        Some(i) if viewport.is_finite() && viewport > 50.0 && i.is_finite() && i > 0.0 => {
            content * i / viewport
        }
        _ => content,
    }
}

/// Content height, but at least 300 and never taller than the screen minus the title bar
/// and taskbar; a page taller than that scrolls.
pub fn fit_height(content: f64, screen: f64) -> f64 {
    let max = (screen - 90.0).max(300.0);
    if content.is_finite() {
        content.clamp(300.0, max)
    } else {
        ABOUT_SIZE.1
    }
}

fn about_closed<R: Runtime>(app: &AppHandle<R>) {
    let owner = app
        .state::<WindowState>()
        .about_owner
        .lock()
        .ok()
        .and_then(|mut o| o.take());
    if let Some(w) = owner.and_then(|l| app.get_webview_window(&l)) {
        let _ = w.set_enabled(true);
        let _ = w.set_focus();
    }
}

// -------------------------------------------------------------------------------- Help

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

fn placement_file<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join("help-window.json"))
}

pub fn read_placement(text: &str) -> Option<Placement> {
    let p: Placement = serde_json::from_str(text).ok()?;
    let sane = [p.x, p.y, p.width, p.height].iter().all(|v| v.is_finite())
        && p.width >= HELP_MIN.0
        && p.height >= HELP_MIN.1
        && p.width <= 10_000.0
        && p.height <= 10_000.0;
    sane.then_some(p)
}

/// True when the title bar area of `p` lies on one of the screens (logical rectangles).
pub fn on_a_screen(p: &Placement, screens: &[(f64, f64, f64, f64)]) -> bool {
    let (tx, ty) = (p.x + p.width / 2.0, p.y + 16.0);
    screens
        .iter()
        .any(|&(x, y, w, h)| tx >= x && tx < x + w && ty >= y && ty < y + h)
}

fn screens<R: Runtime>(app: &AppHandle<R>) -> Vec<(f64, f64, f64, f64)> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let s = m.scale_factor();
            let pos = m.position().to_logical::<f64>(s);
            let size = m.size().to_logical::<f64>(s);
            (pos.x, pos.y, size.width, size.height)
        })
        .collect()
}

fn saved_placement<R: Runtime>(app: &AppHandle<R>) -> Option<Placement> {
    let text = std::fs::read_to_string(placement_file(app)?).ok()?;
    read_placement(&text).filter(|p| on_a_screen(p, &screens(app)))
}

fn save_placement<R: Runtime>(w: &Window<R>) {
    let Some(file) = placement_file(w.app_handle()) else {
        return;
    };
    let maximized = w.is_maximized().unwrap_or(false);
    if w.is_minimized().unwrap_or(false) {
        return;
    }
    let (Ok(scale), Ok(pos), Ok(size)) = (w.scale_factor(), w.outer_position(), w.inner_size())
    else {
        return;
    };
    let pos = pos.to_logical::<f64>(scale);
    let size = size.to_logical::<f64>(scale);
    let mut p = Placement {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        maximized,
    };
    if maximized {
        // Keep the last normal size: only remember that it was maximised.
        if let Some(old) = std::fs::read_to_string(&file)
            .ok()
            .as_deref()
            .and_then(read_placement)
        {
            p = Placement {
                maximized: true,
                ..old
            };
        }
    }
    if let (Some(dir), Ok(json)) = (file.parent(), serde_json::to_string_pretty(&p)) {
        let _ = std::fs::create_dir_all(dir);
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}

pub fn open_help<R: Runtime>(
    app: &AppHandle<R>,
    section: Option<String>,
    state: &WindowState,
) -> Result<(), AppError> {
    let section = clean_section(section);
    if let Some(w) = app.get_webview_window(HELP) {
        if let Some(s) = &section {
            let _ = app.emit_to(HELP, "help-section", s);
        }
        bring_forward(&w);
        return Ok(());
    }
    if let Ok(mut s) = state.help_section.lock() {
        *s = section;
    }
    let mut builder = WebviewWindowBuilder::new(app, HELP, WebviewUrl::App("help.html".into()))
        .title("Help - Arduino Repair Tool")
        .min_inner_size(HELP_MIN.0, HELP_MIN.1)
        .resizable(true);
    let saved = saved_placement(app);
    builder = match saved {
        Some(p) => builder
            .inner_size(p.width, p.height)
            .position(p.x, p.y)
            .maximized(p.maximized),
        None => {
            // Cascaded: a little right of and below the main window.
            let size = app
                .get_webview_window(MAIN)
                .and_then(|w| w.current_monitor().ok().flatten())
                .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
                .map(|s| {
                    (
                        (s.width * 0.8).min(HELP_SIZE.0),
                        (s.height * 0.85).min(HELP_SIZE.1),
                    )
                })
                .unwrap_or(HELP_SIZE);
            let b = builder.inner_size(size.0, size.1);
            match app.get_webview_window(MAIN).as_ref().and_then(logical_rect) {
                Some((x, y, _, _)) => b.position(x + 60.0, y + 60.0),
                None => b.center(),
            }
        }
    };
    builder
        .build()
        .map_err(|e| AppError::new(format!("Cannot open the Help: {e}")))?;
    Ok(())
}

/// The section the Help window should open at (asked once by the Help page when it loads).
pub fn take_help_section(state: &WindowState) -> Option<String> {
    state.help_section.lock().ok().and_then(|mut s| s.take())
}

// ------------------------------------------------------------------------- Closing

/// Asked by the main window when the user closes it. Returns true when it may close now.
pub fn request_quit<R: Runtime>(app: &AppHandle<R>) -> bool {
    if let Some(w) = app.get_webview_window(ABOUT) {
        bring_forward(&w);
        return false;
    }
    if let Some(w) = app.get_webview_window(EDITOR) {
        // The editor asks about unsaved changes, then ends the program (exit_app).
        bring_forward(&w);
        let _ = app.emit_to(EDITOR, "quit-request", ());
        return false;
    }
    if let Some(w) = app.get_webview_window(HELP) {
        let _ = w.destroy();
    }
    true
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    match (window.label(), event) {
        (ABOUT, WindowEvent::Destroyed) => about_closed(window.app_handle()),
        (HELP, WindowEvent::CloseRequested { .. }) => save_placement(window),
        (MAIN, WindowEvent::Destroyed) => {
            // Help belongs to the main window; the editor has already been asked.
            if let Some(w) = window.app_handle().get_webview_window(HELP) {
                save_placement(&w.as_ref().window());
                let _ = w.destroy();
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_are_plain_ids() {
        assert_eq!(
            clean_section(Some("wiring-nano".into())),
            Some("wiring-nano".into())
        );
        assert_eq!(clean_section(Some("".into())), None);
        assert_eq!(clean_section(Some("x\"><script>".into())), None);
        assert_eq!(clean_section(Some("a".repeat(41))), None);
        assert_eq!(clean_section(None), None);
    }

    #[test]
    fn css_pixels_become_window_units() {
        assert_eq!(
            to_window_units(600.0, 500.0, Some(625.0)),
            750.0,
            "text size 125 %"
        );
        assert_eq!(to_window_units(600.0, 600.0, Some(600.0)), 600.0);
        assert_eq!(
            to_window_units(600.0, 0.0, Some(600.0)),
            600.0,
            "no page height yet"
        );
        assert_eq!(to_window_units(600.0, 500.0, None), 600.0);
    }

    #[test]
    fn about_fits_the_screen() {
        assert_eq!(fit_height(380.0, 1080.0), 380.0);
        assert_eq!(fit_height(100.0, 1080.0), 300.0);
        assert_eq!(fit_height(2000.0, 768.0), 678.0);
        assert_eq!(fit_height(f64::NAN, 768.0), ABOUT_SIZE.1);
    }

    #[test]
    fn placement_is_checked() {
        let ok = r#"{"x":100,"y":50,"width":900,"height":650}"#;
        let p = read_placement(ok).expect("valid");
        assert!(!p.maximized);
        assert!(
            read_placement(r#"{"x":0,"y":0,"width":100,"height":650}"#).is_none(),
            "too small"
        );
        assert!(read_placement("not json").is_none());
        assert!(read_placement(r#"{"x":0,"y":0,"width":1e9,"height":650}"#).is_none());
    }

    #[test]
    fn placement_must_be_on_a_screen() {
        let screens = [(0.0, 0.0, 1920.0, 1080.0), (1920.0, 0.0, 1280.0, 1024.0)];
        let on = |x, y| {
            on_a_screen(
                &Placement {
                    x,
                    y,
                    width: 900.0,
                    height: 650.0,
                    maximized: false,
                },
                &screens,
            )
        };
        assert!(on(100.0, 50.0));
        assert!(on(2000.0, 10.0), "second screen");
        assert!(!on(5000.0, 10.0), "screen that was unplugged");
        assert!(!on(100.0, -200.0), "title bar above the screen");
    }
}
