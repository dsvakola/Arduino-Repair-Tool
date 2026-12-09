//! Code editor back end: sketch files on disk and building a sketch with the installed compiler.

use crate::avrdude::{self, Exit};
use crate::error::AppError;
use crate::toolchain::{self, Board, Env, Level, Toolchain};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// Largest sketch file the editor opens.
pub const MAX_SKETCH_BYTES: u64 = 2 * 1024 * 1024;
/// Older versions of saved sketches kept in the versions folder.
const KEEP_VERSIONS: usize = 100;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum EditorEvent {
    Stage {
        text: String,
    },
    Line {
        text: String,
        level: Level,
        line: Option<u32>,
        col: Option<u32>,
    },
    Progress {
        task: String,
        percent: u8,
    },
    Done {
        result: EditorResult,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorResult {
    pub success: bool,
    pub cancelled: bool,
    pub title: String,
    pub message: String,
    /// Program size lines printed by the compiler.
    pub summary: Vec<String>,
    pub steps: Vec<String>,
    pub backup_path: Option<String>,
}

impl EditorResult {
    pub fn new(success: bool, title: &str, message: &str) -> Self {
        EditorResult {
            success,
            cancelled: false,
            title: title.into(),
            message: message.into(),
            summary: Vec::new(),
            steps: Vec::new(),
            backup_path: None,
        }
    }
}

/// A sketch read from disk.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SketchFile {
    pub path: String,
    pub name: String,
    pub text: String,
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sketch.ino".into())
}

/// Reads a sketch, refusing very large or non-text files.
pub fn read_sketch(path: &Path) -> Result<SketchFile, AppError> {
    let meta = std::fs::metadata(path)
        .map_err(|e| AppError::new(format!("Cannot open {}: {e}", path.display())))?;
    if meta.len() > MAX_SKETCH_BYTES {
        return Err(AppError::new(
            "This file is too large to be an Arduino sketch.",
        ));
    }
    let bytes = std::fs::read(path)?;
    if bytes.contains(&0) {
        return Err(AppError::new("This file is not a text file."));
    }
    let text = String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n");
    Ok(SketchFile {
        path: path.to_string_lossy().into_owned(),
        name: file_name(path),
        text,
    })
}

/// Saves a sketch safely: the text goes to a temporary file in the same folder, which then
/// replaces the old file in one step. The previous contents are first copied to `versions`.
pub fn write_sketch(path: &Path, text: &str, versions: Option<&Path>) -> Result<(), AppError> {
    let dir = path
        .parent()
        .filter(|d| d.is_dir())
        .ok_or_else(|| AppError::new("The folder of this sketch no longer exists."))?;
    let body = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if let (Some(vdir), Ok(old)) = (versions, std::fs::read(path))
        && old != body.as_bytes()
    {
        keep_version(vdir, path, &old);
    }
    let tmp = dir.join(format!(".{}.saving", file_name(path)));
    std::fs::write(&tmp, body.as_bytes())
        .map_err(|e| AppError::new(format!("Cannot save in {}: {e}", dir.display())))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(AppError::new(format!(
            "Cannot save {}: {e}",
            path.display()
        )));
    }
    Ok(())
}

/// Copies the old contents of a sketch into the versions folder (best effort; saving goes on
/// even when this fails) and keeps only the newest versions.
fn keep_version(vdir: &Path, path: &Path, old: &[u8]) {
    if std::fs::create_dir_all(vdir).is_err() {
        return;
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sketch".into());
    let stamp = crate::repair::local_stamp();
    let first = vdir.join(format!("{stem}_{stamp}.ino"));
    let target = if first.exists() {
        (2..1000)
            .map(|n| vdir.join(format!("{stem}_{stamp}-{n}.ino")))
            .find(|p| !p.exists())
            .unwrap_or(first)
    } else {
        first
    };
    if std::fs::write(&target, old).is_err() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(vdir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            if !m.is_file() {
                return None;
            }
            Some((m.modified().ok()?, e.path()))
        })
        .collect();
    if files.len() > KEEP_VERSIONS {
        files.sort();
        for (_, p) in &files[..files.len() - KEEP_VERSIONS] {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Extra files of a multi-file sketch that are copied next to the main .ino.
fn is_sketch_part(p: &Path) -> bool {
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "ino" | "pde" | "h" | "hpp" | "hh" | "c" | "cpp" | "cc" | "cxx" | "s" | "tpp" | "ipp"
    )
}

/// Writes the editor text as `<work>/sketch/<name>/<name>.ino`, plus the other source files
/// of the sketch folder when the sketch was opened from disk. Returns the .ino path.
pub fn prepare_sketch(
    work: &Path,
    name: &str,
    text: &str,
    source: Option<&Path>,
) -> Result<PathBuf, AppError> {
    let name = toolchain::sketch_name(name);
    let root = work.join("sketch");
    if root.exists() {
        std::fs::remove_dir_all(&root)?;
    }
    let dir = root.join(&name);
    std::fs::create_dir_all(&dir)?;
    let ino = dir.join(format!("{name}.ino"));
    std::fs::write(&ino, text)?;
    if let Some(src) = source
        && let Some(src_dir) = src.parent()
        && let Ok(rd) = std::fs::read_dir(src_dir)
    {
        for e in rd.flatten() {
            let p = e.path();
            if p == src || !p.is_file() || !is_sketch_part(&p) {
                continue;
            }
            if p.metadata().is_ok_and(|m| m.len() <= MAX_SKETCH_BYTES) {
                std::fs::copy(&p, dir.join(e.file_name()))?;
            }
        }
    }
    Ok(ino)
}

/// The program file the compiler made: .hex for AVR boards, .bin for the Uno R4.
pub fn program_file(build: &Path, ino: &Path, board: &Board) -> Option<PathBuf> {
    let base = file_name(ino);
    let ext = if board.r4_variant.is_some() {
        "bin"
    } else {
        "hex"
    };
    let p = build.join(format!("{base}.{ext}"));
    p.is_file().then_some(p)
}

/// What a build produced.
pub struct Built {
    pub result: EditorResult,
    pub program: Option<PathBuf>,
}

/// A compile may print nothing for a long time (the first build of a board compiles its core).
const COMPILE_IDLE: Duration = Duration::from_secs(10 * 60);
const COMPILE_TOTAL: Duration = Duration::from_secs(20 * 60);

pub struct BuildRequest<'a> {
    pub toolchain: &'a Toolchain,
    pub env: &'a Env,
    pub board: &'a Board,
    pub name: &'a str,
    pub text: &'a str,
    pub source: Option<&'a Path>,
    pub work: &'a Path,
}

/// Compiles the sketch, streaming the compiler output.
pub fn build(
    req: &BuildRequest,
    cancel: &AtomicBool,
    emit: &mut dyn FnMut(EditorEvent),
) -> Result<Built, AppError> {
    let board = req.board;
    if !toolchain::core_installed(req.toolchain, req.env, board.fqbn) {
        let mut r = EditorResult::new(
            false,
            "Boards package missing",
            &toolchain::missing_core_hint(board),
        );
        r.steps.push(format!(
            "Compiler used: {}",
            req.toolchain.info().description
        ));
        return Ok(Built {
            result: r,
            program: None,
        });
    }
    let ino = prepare_sketch(req.work, req.name, req.text, req.source)?;
    let ino_name = file_name(&ino);
    let build_dir = req.work.join("build").join(board.id);
    std::fs::create_dir_all(&build_dir)?;
    emit(EditorEvent::Stage {
        text: format!(
            "Compiling {ino_name} for the {} with {}...",
            board.name,
            req.toolchain.info().description
        ),
    });
    let args = toolchain::compile_args(req.toolchain, req.env, board.fqbn, &ino, &build_dir);
    let mut summary = Vec::new();
    let mut errors = 0u32;
    let (out, exit) = avrdude::run_with_limits(
        &req.toolchain.exe,
        &args,
        cancel,
        COMPILE_IDLE,
        COMPILE_TOTAL,
        |o| {
            if let avrdude::Out::Line(text) = o {
                let d = toolchain::parse_diagnostic(&text, &ino_name);
                if d.level == Level::Error {
                    errors += 1;
                }
                if toolchain::is_size_line(&text) {
                    summary.push(text.trim().to_string());
                }
                emit(EditorEvent::Line {
                    text,
                    level: d.level,
                    line: d.line,
                    col: d.col,
                });
            }
        },
    )?;
    let program = program_file(&build_dir, &ino, board);
    let mut r = match exit {
        Exit::Cancelled => {
            let mut r = EditorResult::new(false, "Cancelled", "The compile was stopped.");
            r.cancelled = true;
            r
        }
        Exit::TimedOut => EditorResult::new(
            false,
            "The compile took too long",
            "The compiler stopped answering and was closed.",
        ),
        Exit::Success if program.is_some() => EditorResult::new(
            true,
            "Done compiling",
            "The sketch compiled without errors.",
        ),
        Exit::Success => EditorResult::new(
            false,
            "No program was made",
            "The compiler finished but made no program file.",
        ),
        Exit::Failure => {
            let lo = out.to_ascii_lowercase();
            let mut r = EditorResult::new(
                false,
                "Compilation error",
                &if errors > 0 {
                    format!(
                        "The compiler found {errors} error{}. Click an error in the output to go to its line.",
                        if errors == 1 { "" } else { "s" }
                    )
                } else {
                    "The compiler reported a problem. Read the output below.".to_string()
                },
            );
            if lo.contains("platform not installed")
                || lo.contains("not found") && (lo.contains("platform") || lo.contains("board"))
            {
                r.steps.push(toolchain::missing_core_hint(board));
            }
            r
        }
    };
    r.summary = summary;
    Ok(Built {
        program: program.filter(|_| r.success),
        result: r,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("art-editor-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_is_atomic_and_keeps_the_old_version() {
        let d = temp("save");
        let file = d.join("Blink.ino");
        let versions = d.join("versions");
        write_sketch(&file, "void setup() {}\n", Some(&versions)).unwrap();
        assert!(!versions.exists(), "a new file has no old version");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "void setup() {}\r\n"
        );
        write_sketch(&file, "void loop() {}\n", Some(&versions)).unwrap();
        let kept: Vec<_> = std::fs::read_dir(&versions).unwrap().flatten().collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            std::fs::read_to_string(kept[0].path()).unwrap(),
            "void setup() {}\r\n"
        );
        // Saving the same text again keeps no extra version.
        write_sketch(&file, "void loop() {}\n", Some(&versions)).unwrap();
        assert_eq!(std::fs::read_dir(&versions).unwrap().count(), 1);
        assert!(
            std::fs::read_dir(&d)
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().ends_with(".saving")),
            "no temporary file is left behind"
        );
        let back = read_sketch(&file).unwrap();
        assert_eq!(back.text, "void loop() {}\n");
        assert_eq!(back.name, "Blink.ino");
        assert!(write_sketch(&d.join("gone").join("x.ino"), "", None).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn binary_files_are_refused() {
        let d = temp("bin");
        let f = d.join("x.ino");
        std::fs::write(&f, [0x4d, 0x5a, 0, 0]).unwrap();
        assert!(read_sketch(&f).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sketch_folder_holds_the_text_and_its_other_files() {
        let d = temp("prep");
        let src_dir = d.join("Robot");
        std::fs::create_dir_all(&src_dir).unwrap();
        let src = src_dir.join("Robot.ino");
        std::fs::write(&src, "old text on disk").unwrap();
        std::fs::write(src_dir.join("motors.h"), "#pragma once").unwrap();
        std::fs::write(src_dir.join("notes.txt"), "not code").unwrap();
        let work = d.join("work");
        let ino = prepare_sketch(&work, "Robot", "new text", Some(&src)).unwrap();
        assert_eq!(ino, work.join("sketch").join("Robot").join("Robot.ino"));
        assert_eq!(std::fs::read_to_string(&ino).unwrap(), "new text");
        assert!(ino.with_file_name("motors.h").is_file());
        assert!(!ino.with_file_name("notes.txt").exists());
        // A second build starts from a clean folder.
        let ino2 = prepare_sketch(&work, "my sketch", "x", None).unwrap();
        assert!(!ino.exists());
        assert_eq!(file_name(&ino2), "my_sketch.ino");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Compiles Blink with the compiler installed on this computer, when there is one.
    #[test]
    fn real_compile_when_a_toolchain_is_installed() {
        let env = Env::from_system();
        let Some(tc) = toolchain::detect(&env) else {
            eprintln!("no Arduino compiler installed; skipped");
            return;
        };
        let Some(board) = toolchain::board("uno") else {
            return;
        };
        if !toolchain::core_installed(&tc, &env, board.fqbn) {
            return;
        }
        let work = temp("compile");
        let cancel = AtomicBool::new(false);
        let mut lines = Vec::new();
        let ok = BuildRequest {
            toolchain: &tc,
            env: &env,
            board,
            name: "Blink",
            text: "void setup() { pinMode(LED_BUILTIN, OUTPUT); }\nvoid loop() { digitalWrite(LED_BUILTIN, HIGH); delay(1000); }\n",
            source: None,
            work: &work,
        };
        let built = build(&ok, &cancel, &mut |e| lines.push(e)).unwrap();
        assert!(built.result.success, "{:?}", built.result);
        assert!(built.program.as_ref().is_some_and(|p| p.is_file()));
        assert_eq!(built.result.summary.len(), 2);

        let bad = BuildRequest {
            text: "void setup() {}\nvoid loop() {\n  delay(1)\n}\n",
            ..ok
        };
        let mut errs = Vec::new();
        let built = build(&bad, &cancel, &mut |e| {
            if let EditorEvent::Line {
                level: Level::Error,
                line,
                ..
            } = e
            {
                errs.push(line);
            }
        })
        .unwrap();
        assert!(!built.result.success);
        assert!(built.program.is_none());
        assert!(errs.contains(&Some(4)), "{errs:?}");
        let _ = std::fs::remove_dir_all(&work);
    }
}
