// Every command of the app is listed here, so each window may call only the commands its
// capability file (capabilities/*.json) allows.
const COMMANDS: &[&str] = &[
    "app_info",
    "get_notice",
    "detect_usb_state",
    "run_diagnosis",
    "list_isp_targets",
    "run_isp_test",
    "get_burn_plan",
    "run_burn",
    "run_blink",
    "run_blink_r4",
    "load_isp_programmer",
    "check_isp_programmer",
    "open_backups_folder",
    "cancel_avrdude",
    "open_editor",
    "editor_target",
    "list_boards",
    "toolchain_info",
    "sketch_open",
    "sketch_save",
    "sketch_save_as",
    "clipboard_text",
    "verify_sketch",
    "upload_sketch",
    "cancel_editor_job",
    "open_about",
    "about_fit",
    "open_help",
    "help_section",
    "request_quit",
    "exit_app",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run the build script");
}
