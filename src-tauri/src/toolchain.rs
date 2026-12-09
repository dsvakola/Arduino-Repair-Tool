//! The Arduino compiler already installed on this computer (nothing is bundled),
//! the boards the code editor can build for, and reading the compiler's messages.

use serde::Serialize;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A board the code editor can compile for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Board {
    pub id: &'static str,
    pub name: &'static str,
    pub fqbn: &'static str,
    /// Device signature of an AVR board, uploaded through its bootloader with avrdude.
    pub signature: Option<&'static str>,
    /// "minima" or "wifi" for an Uno R4, uploaded with dfu-util or bossac.
    pub r4_variant: Option<&'static str>,
}

const fn avr(id: &'static str, name: &'static str, fqbn: &'static str, sig: &'static str) -> Board {
    Board {
        id,
        name,
        fqbn,
        signature: Some(sig),
        r4_variant: None,
    }
}

const fn r4(id: &'static str, name: &'static str, fqbn: &'static str, v: &'static str) -> Board {
    Board {
        id,
        name,
        fqbn,
        signature: None,
        r4_variant: Some(v),
    }
}

/// Every board the editor offers, in the order shown.
pub const BOARDS: &[Board] = &[
    avr("uno", "Arduino Uno", "arduino:avr:uno", "1E950F"),
    avr(
        "nano",
        "Arduino Nano",
        "arduino:avr:nano:cpu=atmega328",
        "1E950F",
    ),
    avr(
        "nano_old",
        "Arduino Nano (old bootloader)",
        "arduino:avr:nano:cpu=atmega328old",
        "1E950F",
    ),
    avr(
        "mega",
        "Arduino Mega 2560",
        "arduino:avr:mega:cpu=atmega2560",
        "1E9801",
    ),
    avr(
        "atmega8",
        "ATmega8 (MiniCore)",
        "MiniCore:avr:8:clock=16MHz_external,BOD=2v7,LTO=Os_flto,bootloader=uart0",
        "1E9307",
    ),
    avr(
        "atmega328",
        "ATmega328 (MiniCore)",
        "MiniCore:avr:328:variant=modelNonP,clock=16MHz_external,BOD=2v7,LTO=Os_flto,bootloader=uart0",
        "1E9514",
    ),
    avr(
        "atmega328pb",
        "ATmega328PB (MiniCore)",
        "MiniCore:avr:328:variant=modelPB,clock=16MHz_external,BOD=2v7,LTO=Os_flto,bootloader=uart0",
        "1E9516",
    ),
    r4(
        "r4_minima",
        "Arduino Uno R4 Minima",
        "arduino:renesas_uno:minima",
        "minima",
    ),
    r4(
        "r4_wifi",
        "Arduino Uno R4 WiFi",
        "arduino:renesas_uno:unor4wifi",
        "wifi",
    ),
];

pub fn board(id: &str) -> Option<&'static Board> {
    BOARDS.iter().find(|b| b.id == id)
}

/// The board that fits a diagnosis: chip signature, bootloader baud rate, USB name, Uno R4 type.
pub fn default_board(
    signature: Option<&str>,
    baud: Option<u32>,
    board_guess: Option<&str>,
    r4_variant: Option<&str>,
) -> Option<&'static str> {
    match r4_variant {
        Some("minima") => return Some("r4_minima"),
        Some("wifi") => return Some("r4_wifi"),
        _ => {}
    }
    let sig = signature?.to_ascii_uppercase();
    let nano_usb = board_guess.is_some_and(|g| g.contains("Nano") && !g.contains("Uno"));
    match sig.as_str() {
        "1E950F" if baud == Some(57600) => Some("nano_old"),
        "1E950F" if nano_usb => Some("nano"),
        "1E950F" => Some("uno"),
        _ => BOARDS
            .iter()
            .find(|b| b.signature == Some(sig.as_str()))
            .map(|b| b.id),
    }
}

/// Board list entry sent to the editor.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardInfo {
    pub id: String,
    pub name: String,
    pub fqbn: String,
    pub signature: Option<String>,
    pub r4_variant: Option<String>,
}

impl From<&Board> for BoardInfo {
    fn from(b: &Board) -> Self {
        BoardInfo {
            id: b.id.into(),
            name: b.name.into(),
            fqbn: b.fqbn.into(),
            signature: b.signature.map(str::to_string),
            r4_variant: b.r4_variant.map(str::to_string),
        }
    }
}

/// The folders the search looks at. Taken from the environment, or set by tests.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub path: Option<OsString>,
    pub local_app_data: Option<PathBuf>,
    pub program_files: Option<PathBuf>,
    pub program_files_x86: Option<PathBuf>,
    pub user_profile: Option<PathBuf>,
}

impl Env {
    pub fn from_system() -> Self {
        let dir = |k: &str| std::env::var_os(k).map(PathBuf::from);
        Env {
            path: std::env::var_os("PATH"),
            local_app_data: dir("LOCALAPPDATA"),
            program_files: dir("ProgramFiles"),
            program_files_x86: dir("ProgramFiles(x86)"),
            user_profile: dir("USERPROFILE"),
        }
    }

    /// Where the Arduino IDE keeps installed boards packages and its preferences.
    pub fn arduino15(&self) -> Option<PathBuf> {
        self.local_app_data.as_ref().map(|d| d.join("Arduino15"))
    }

    /// The sketchbook folder (user libraries live in its "libraries" folder).
    pub fn sketchbook(&self) -> Option<PathBuf> {
        let from_prefs = self
            .arduino15()
            .and_then(|d| std::fs::read_to_string(d.join("preferences.txt")).ok())
            .and_then(|t| {
                t.lines()
                    .find_map(|l| l.strip_prefix("sketchbook.path="))
                    .map(|p| PathBuf::from(p.trim()))
            })
            .filter(|p| p.is_dir());
        from_prefs.or_else(|| {
            self.user_profile
                .as_ref()
                .map(|u| u.join("Documents").join("Arduino"))
                .filter(|p| p.is_dir())
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolchainKind {
    /// arduino-cli found on PATH.
    ArduinoCli,
    /// The arduino-cli that comes with Arduino IDE 2.
    Ide2,
    /// arduino-builder of Arduino IDE 1.8.
    Ide1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    pub kind: ToolchainKind,
    pub exe: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolchainInfo {
    pub kind: ToolchainKind,
    pub path: String,
    pub description: String,
}

impl Toolchain {
    pub fn info(&self) -> ToolchainInfo {
        let what = match self.kind {
            ToolchainKind::ArduinoCli => "arduino-cli",
            ToolchainKind::Ide2 => "Arduino IDE 2",
            ToolchainKind::Ide1 => "Arduino IDE 1.8",
        };
        ToolchainInfo {
            kind: self.kind,
            path: self.exe.to_string_lossy().into_owned(),
            description: what.into(),
        }
    }

    /// Install folder of Arduino IDE 1.8 (the folder holding arduino-builder.exe).
    fn ide_dir(&self) -> &Path {
        self.exe.parent().unwrap_or(Path::new("."))
    }
}

/// Message shown when no Arduino compiler is installed.
pub const NO_TOOLCHAIN: &str = "No Arduino compiler was found on this computer. Install the Arduino IDE from https://www.arduino.cc/en/software (or arduino-cli), open it once, then try again.";

const IDE2_CLI: &str = r"resources\app\lib\backend\resources\arduino-cli.exe";

/// Finds the Arduino compiler: arduino-cli on PATH, then Arduino IDE 2, then Arduino IDE 1.8.
pub fn detect(env: &Env) -> Option<Toolchain> {
    let found = |kind, exe: PathBuf| exe.is_file().then_some(Toolchain { kind, exe });
    if let Some(path) = &env.path {
        for dir in std::env::split_paths(path) {
            if let Some(t) = found(ToolchainKind::ArduinoCli, dir.join("arduino-cli.exe")) {
                return Some(t);
            }
        }
    }
    let ide2_roots = [
        env.local_app_data
            .as_ref()
            .map(|d| d.join("Programs").join("Arduino IDE")),
        env.program_files.as_ref().map(|d| d.join("Arduino IDE")),
        env.program_files_x86
            .as_ref()
            .map(|d| d.join("Arduino IDE")),
    ];
    for root in ide2_roots.into_iter().flatten() {
        if let Some(t) = found(ToolchainKind::Ide2, root.join(IDE2_CLI)) {
            return Some(t);
        }
    }
    let ide1_roots = [
        env.program_files_x86.as_ref().map(|d| d.join("Arduino")),
        env.program_files.as_ref().map(|d| d.join("Arduino")),
    ];
    for root in ide1_roots.into_iter().flatten() {
        if let Some(t) = found(ToolchainKind::Ide1, root.join("arduino-builder.exe")) {
            return Some(t);
        }
    }
    None
}

fn vendor(fqbn: &str) -> &str {
    fqbn.split(':').next().unwrap_or("")
}

fn arch(fqbn: &str) -> &str {
    fqbn.split(':').nth(1).unwrap_or("")
}

/// Whether the boards package of `fqbn` is installed where the IDE keeps it.
/// The Arduino AVR boards also come with Arduino IDE 1.8 itself.
pub fn core_installed(tc: &Toolchain, env: &Env, fqbn: &str) -> bool {
    let (v, a) = (vendor(fqbn), arch(fqbn));
    if tc.kind == ToolchainKind::Ide1
        && v == "arduino"
        && a == "avr"
        && tc
            .ide_dir()
            .join("hardware")
            .join("arduino")
            .join("avr")
            .is_dir()
    {
        return true;
    }
    let in_packages = env
        .arduino15()
        .is_some_and(|d| d.join("packages").join(v).join("hardware").join(a).is_dir());
    let in_sketchbook = env
        .sketchbook()
        .is_some_and(|d| d.join("hardware").join(v).join(a).is_dir());
    in_packages || in_sketchbook
}

/// What to install when the boards package of a board is missing.
pub fn missing_core_hint(board: &Board) -> String {
    let package = match vendor(board.fqbn) {
        "MiniCore" => "MiniCore (by MCUdude)",
        _ if arch(board.fqbn) == "renesas_uno" => "Arduino UNO R4 Boards",
        _ => "Arduino AVR Boards",
    };
    format!(
        "The boards package for the {} is not installed. In the Arduino IDE open Tools > Board > Boards Manager, install \"{package}\", then try again.",
        board.name
    )
}

/// Command-line arguments that compile `sketch_dir` (a folder holding `<name>/<name>.ino`)
/// for `fqbn`, with the results written to `build_dir`.
pub fn compile_args(
    tc: &Toolchain,
    env: &Env,
    fqbn: &str,
    sketch_ino: &Path,
    build_dir: &Path,
) -> Vec<String> {
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = Vec::new();
    match tc.kind {
        ToolchainKind::ArduinoCli | ToolchainKind::Ide2 => {
            if tc.kind == ToolchainKind::Ide2 {
                // Arduino IDE 2 keeps its settings (extra board URLs, folders) here.
                let conf = env
                    .user_profile
                    .as_ref()
                    .map(|u| u.join(".arduinoIDE").join("arduino-cli.yaml"))
                    .filter(|p| p.is_file());
                if let Some(c) = conf {
                    a.push("--config-file".into());
                    a.push(s(&c));
                }
            }
            a.extend(
                [
                    "compile",
                    "--fqbn",
                    fqbn,
                    "--warnings",
                    "default",
                    "--build-path",
                ]
                .map(String::from),
            );
            a.push(s(build_dir));
            a.push(s(sketch_ino.parent().unwrap_or(sketch_ino)));
        }
        ToolchainKind::Ide1 => {
            let ide = tc.ide_dir();
            a.extend(["-compile", "-logger=human"].map(String::from));
            let mut add = |flag: &str, p: PathBuf| {
                if p.is_dir() {
                    a.push(flag.into());
                    a.push(s(&p));
                }
            };
            add("-hardware", ide.join("hardware"));
            add("-tools", ide.join("tools-builder"));
            add("-tools", ide.join("hardware").join("tools").join("avr"));
            if let Some(d) = env.arduino15() {
                let pk = d.join("packages");
                add("-hardware", pk.clone());
                // Only the tools that can be needed: the whole packages folder may hold
                // gigabytes of other boards' tools and takes a minute to scan.
                add("-tools", pk.join("arduino").join("tools"));
                let v = vendor(fqbn);
                if v != "arduino" {
                    add("-tools", pk.join(v).join("tools"));
                }
            }
            add("-built-in-libraries", ide.join("libraries"));
            if let Some(sb) = env.sketchbook() {
                add("-hardware", sb.join("hardware"));
                add("-libraries", sb.join("libraries"));
            }
            a.extend([
                "-fqbn".to_string(),
                fqbn.to_string(),
                "-build-path".to_string(),
                s(build_dir),
                "-warnings=default".to_string(),
                "-prefs=build.warn_data_percentage=75".to_string(),
                s(sketch_ino),
            ]);
        }
    }
    a
}

/// A sketch name the Arduino tools accept: letters, digits, '_' and '-', starting with
/// a letter or digit, at most 63 characters. Anything else becomes "sketch".
pub fn sketch_name(stem: &str) -> String {
    let mut n: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(63)
        .collect();
    while n.starts_with(['_', '-']) {
        n.remove(0);
    }
    if n.is_empty() { "sketch".into() } else { n }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Error,
    Warning,
    Note,
    Plain,
}

/// One line of compiler output, with the sketch line it points at (when it is in the sketch).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub level: Level,
    pub line: Option<u32>,
    pub col: Option<u32>,
}

/// Reads `file:line:col: error: message`. `line` is set only when `file` is the sketch
/// itself (named `sketch_file`), so a click can jump to it in the editor.
pub fn parse_diagnostic(text: &str, sketch_file: &str) -> Diagnostic {
    let plain = Diagnostic {
        level: Level::Plain,
        line: None,
        col: None,
    };
    let kinds = [
        (": fatal error: ", Level::Error),
        (": error: ", Level::Error),
        (": warning: ", Level::Warning),
        (": note: ", Level::Note),
    ];
    let Some((at, level)) = kinds
        .iter()
        .filter_map(|(k, l)| text.find(k).map(|i| (i, *l)))
        .min_by_key(|(i, _)| *i)
    else {
        return plain;
    };
    let head = &text[..at];
    let mut parts = head.rsplitn(3, ':');
    let last = parts.next().unwrap_or("");
    let mid = parts.next().unwrap_or("");
    let rest = parts.next();
    let num = |s: &str| {
        (!s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    let (file, line, col) = match (num(mid), num(last), rest) {
        (Some(l), Some(c), Some(f)) => (f.to_string(), Some(l), Some(c)),
        // file:line: error: (no column); the file itself may contain a drive colon.
        (_, Some(l), _) => {
            let f = match rest {
                Some(r) => format!("{r}:{mid}"),
                None => mid.to_string(),
            };
            (f, Some(l), None)
        }
        _ => (head.to_string(), None, None),
    };
    let name = file.rsplit(['\\', '/']).next().unwrap_or("").trim();
    let in_sketch = !name.is_empty() && name.eq_ignore_ascii_case(sketch_file);
    Diagnostic {
        level,
        line: line.filter(|_| in_sketch),
        col: col.filter(|_| in_sketch),
    }
}

/// The size summary the compiler prints at the end ("Sketch uses ...", "Global variables use ...").
pub fn is_size_line(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("Sketch uses ") || t.starts_with("Global variables use ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("art-toolchain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn boards_map_to_the_expected_fqbn() {
        let f = |id| board(id).unwrap().fqbn;
        assert_eq!(f("uno"), "arduino:avr:uno");
        assert_eq!(f("nano_old"), "arduino:avr:nano:cpu=atmega328old");
        assert_eq!(f("mega"), "arduino:avr:mega:cpu=atmega2560");
        assert!(f("atmega8").starts_with("MiniCore:avr:8:"));
        assert_eq!(f("r4_minima"), "arduino:renesas_uno:minima");
        assert_eq!(f("r4_wifi"), "arduino:renesas_uno:unor4wifi");
        let ids: std::collections::HashSet<_> = BOARDS.iter().map(|b| b.id).collect();
        assert_eq!(ids.len(), BOARDS.len(), "board ids must be unique");
    }

    #[test]
    fn diagnosis_picks_the_right_board() {
        assert_eq!(
            default_board(Some("1e950f"), Some(115200), Some("Arduino Uno R3"), None),
            Some("uno")
        );
        assert_eq!(
            default_board(Some("1E950F"), Some(57600), None, None),
            Some("nano_old")
        );
        assert_eq!(
            default_board(
                Some("1E950F"),
                Some(115200),
                Some("FTDI board (Nano or similar)"),
                None
            ),
            Some("nano")
        );
        assert_eq!(
            default_board(
                Some("1E950F"),
                Some(115200),
                Some("CH340 board (clone Uno or Nano)"),
                None
            ),
            Some("uno")
        );
        assert_eq!(
            default_board(Some("1E9801"), Some(115200), None, None),
            Some("mega")
        );
        assert_eq!(
            default_board(Some("1E9307"), Some(115200), None, None),
            Some("atmega8")
        );
        assert_eq!(
            default_board(None, None, None, Some("wifi")),
            Some("r4_wifi")
        );
        assert_eq!(default_board(Some("123456"), None, None, None), None);
        assert_eq!(default_board(None, None, None, None), None);
    }

    #[test]
    fn toolchain_search_order() {
        let root = temp("detect");
        let lad = root.join("Local");
        let pf = root.join("PF");
        let pf86 = root.join("PF86");
        let path_dir = root.join("bin");
        std::fs::create_dir_all(&path_dir).unwrap();
        let mut env = Env {
            path: Some(std::env::join_paths([&path_dir]).unwrap()),
            local_app_data: Some(lad.clone()),
            program_files: Some(pf.clone()),
            program_files_x86: Some(pf86.clone()),
            user_profile: Some(root.join("User")),
        };
        assert_eq!(detect(&env), None);

        touch(&pf86.join("Arduino").join("arduino-builder.exe"));
        let t = detect(&env).unwrap();
        assert_eq!(t.kind, ToolchainKind::Ide1);

        touch(&pf.join("Arduino IDE").join(IDE2_CLI));
        assert_eq!(detect(&env).unwrap().kind, ToolchainKind::Ide2);

        let user_ide2 = lad.join("Programs").join("Arduino IDE").join(IDE2_CLI);
        touch(&user_ide2);
        assert_eq!(detect(&env).unwrap().exe, user_ide2);

        touch(&path_dir.join("arduino-cli.exe"));
        assert_eq!(detect(&env).unwrap().kind, ToolchainKind::ArduinoCli);

        env.path = None;
        assert_eq!(detect(&env).unwrap().kind, ToolchainKind::Ide2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ide1_arguments_name_only_the_needed_tools() {
        let root = temp("args");
        let ide = root.join("PF86").join("Arduino");
        touch(&ide.join("arduino-builder.exe"));
        for d in [
            "hardware/arduino/avr",
            "tools-builder",
            "hardware/tools/avr",
            "libraries",
        ] {
            std::fs::create_dir_all(ide.join(d)).unwrap();
        }
        let pk = root.join("Local").join("Arduino15").join("packages");
        for d in [
            "arduino/tools",
            "MiniCore/tools",
            "MiniCore/hardware/avr",
            "esp32/tools",
        ] {
            std::fs::create_dir_all(pk.join(d)).unwrap();
        }
        let sb = root.join("User").join("Documents").join("Arduino");
        std::fs::create_dir_all(sb.join("libraries")).unwrap();
        let env = Env {
            path: None,
            local_app_data: Some(root.join("Local")),
            program_files: None,
            program_files_x86: Some(root.join("PF86")),
            user_profile: Some(root.join("User")),
        };
        let tc = detect(&env).unwrap();
        let ino = root.join("s").join("Blink").join("Blink.ino");
        let b = board("atmega8").unwrap();
        let a = compile_args(&tc, &env, b.fqbn, &ino, &root.join("build"));
        let joined = a.join("|");
        assert!(joined.contains("MiniCore") && joined.contains(b.fqbn));
        assert!(!joined.contains("esp32"), "{joined}");
        assert!(a.contains(&sb.join("libraries").to_string_lossy().into_owned()));
        assert_eq!(a.last().unwrap(), &ino.to_string_lossy().into_owned());
        assert!(core_installed(&tc, &env, b.fqbn));
        assert!(core_installed(&tc, &env, "arduino:avr:uno"));
        assert!(!core_installed(&tc, &env, "arduino:renesas_uno:minima"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cli_arguments_compile_the_sketch_folder() {
        let tc = Toolchain {
            kind: ToolchainKind::ArduinoCli,
            exe: PathBuf::from(r"C:\bin\arduino-cli.exe"),
        };
        let a = compile_args(
            &tc,
            &Env::default(),
            "arduino:avr:uno",
            Path::new(r"C:\t\Blink\Blink.ino"),
            Path::new(r"C:\t\build"),
        );
        assert_eq!(a[0], "compile");
        assert!(a.contains(&"arduino:avr:uno".to_string()));
        assert_eq!(a.last().unwrap(), r"C:\t\Blink");
    }

    #[test]
    fn compiler_messages_are_parsed() {
        let d = parse_diagnostic(
            r"C:\Users\A\Temp\Blink\Blink.ino:10:1: error: expected ';' before '}' token",
            "Blink.ino",
        );
        assert_eq!((d.level, d.line, d.col), (Level::Error, Some(10), Some(1)));
        let d = parse_diagnostic(
            "/tmp/Blink/Blink.ino:7:3: warning: unused variable 'x' [-Wunused-variable]",
            "blink.ino",
        );
        assert_eq!((d.level, d.line, d.col), (Level::Warning, Some(7), Some(3)));
        let d = parse_diagnostic(
            r"C:\Users\A\Temp\Blink\Blink.ino:4:10: fatal error: Servo2.h: No such file or directory",
            "Blink.ino",
        );
        assert_eq!((d.level, d.line), (Level::Error, Some(4)));
        let d = parse_diagnostic(r"C:\core\Arduino.h:12: error: something", "Blink.ino");
        assert_eq!((d.level, d.line), (Level::Error, None));
        let d = parse_diagnostic(r"C:\t\Blink\Blink.ino:12: error: something", "Blink.ino");
        assert_eq!((d.level, d.line, d.col), (Level::Error, Some(12), None));
        let d = parse_diagnostic(
            "Sketch uses 924 bytes (2%) of program storage space.",
            "x.ino",
        );
        assert_eq!(d.level, Level::Plain);
        assert!(is_size_line(
            "Sketch uses 924 bytes (2%) of program storage space."
        ));
    }

    #[test]
    fn sketch_names_are_made_safe() {
        assert_eq!(sketch_name("Blink"), "Blink");
        assert_eq!(sketch_name("my sketch (2)"), "my_sketch__2_");
        assert_eq!(sketch_name("__x"), "x");
        assert_eq!(sketch_name(""), "sketch");
        assert_eq!(sketch_name("मराठी"), "sketch");
    }
}
