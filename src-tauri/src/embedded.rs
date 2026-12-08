//! Tools and firmware are compiled into the program and unpacked on first start,
//! so the single portable EXE works without any files beside it.

use crate::error::AppError;
use std::fs;
use std::path::{Path, PathBuf};

macro_rules! file {
    ($rel:literal) => {
        (
            $rel,
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/", $rel)) as &[u8],
        )
    };
}

pub const FILES: &[(&str, &[u8])] = &[
    file!("avrdude/avrdude.exe"),
    file!("avrdude/avrdude.conf"),
    file!("avrdude/COPYING.txt"),
    file!("firmware/arduinoisp_uno.hex"),
    file!("firmware/blink_atmega8_100.hex"),
    file!("firmware/blink_atmega8_1000.hex"),
    file!("firmware/blink_atmega8_5000.hex"),
    file!("firmware/blink_mega_100.hex"),
    file!("firmware/blink_mega_1000.hex"),
    file!("firmware/blink_mega_5000.hex"),
    file!("firmware/blink_r4_minima_100.bin"),
    file!("firmware/blink_r4_minima_1000.bin"),
    file!("firmware/blink_r4_minima_5000.bin"),
    file!("firmware/blink_r4_wifi_100.bin"),
    file!("firmware/blink_r4_wifi_1000.bin"),
    file!("firmware/blink_r4_wifi_5000.bin"),
    file!("firmware/blink_uno_100.hex"),
    file!("firmware/blink_uno_1000.hex"),
    file!("firmware/blink_uno_5000.hex"),
    file!("firmware/optiboot_atmega328.hex"),
    file!("firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex"),
    file!("firmware/stk500boot_v2_mega2560.hex"),
    file!("r4/BOSSA-LICENSE.txt"),
    file!("r4/COPYING-GPL-2.0.txt"),
    file!("r4/bossac.exe"),
    file!("r4/dfu-util.exe"),
];

/// Writes every missing or changed file into `dir`. Existing correct files are left alone.
pub fn extract(dir: &Path) -> Result<(), AppError> {
    for (rel, bytes) in FILES {
        let target = dir.join(rel);
        if fs::metadata(&target).is_ok_and(|m| m.len() == bytes.len() as u64)
            && fs::read(&target).is_ok_and(|b| b == *bytes)
        {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = target.with_extension("part");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &target)?;
    }
    Ok(())
}

pub fn runtime_dir(base: &Path, version: &str) -> PathBuf {
    base.join("runtime").join(version)
}

/// Removes tool folders unpacked by older versions of this program. They hold only
/// copies of bundled files (never user data), so deleting them loses nothing.
pub fn remove_old_runtimes(base: &Path, version: &str) {
    let Ok(entries) = fs::read_dir(base.join("runtime")) else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name() != version && e.path().is_dir() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                collect(&p, base, out);
            } else {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel != "SOURCES.md" {
                    out.push(rel);
                }
            }
        }
    }

    #[test]
    fn every_resource_file_is_embedded() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources");
        let mut on_disk = Vec::new();
        collect(&base, &base, &mut on_disk);
        on_disk.sort();
        let mut listed: Vec<String> = FILES.iter().map(|(r, _)| r.to_string()).collect();
        listed.sort();
        assert_eq!(on_disk, listed);
    }

    #[test]
    fn old_runtime_folders_are_removed_current_kept() {
        let base = std::env::temp_dir().join(format!("art_rt_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("runtime/0.0.1/avrdude")).unwrap();
        fs::create_dir_all(base.join("runtime/0.0.2")).unwrap();
        fs::write(base.join("backups.txt"), b"keep").unwrap();
        remove_old_runtimes(&base, "0.0.2");
        assert!(!base.join("runtime/0.0.1").exists());
        assert!(base.join("runtime/0.0.2").exists());
        assert!(base.join("backups.txt").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn extraction_is_complete_and_repeatable() {
        let dir = std::env::temp_dir().join(format!("art_extract_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        extract(&dir).unwrap();
        for (rel, bytes) in FILES {
            assert_eq!(fs::read(dir.join(rel)).unwrap(), *bytes, "{rel}");
        }
        // A damaged file is repaired, an intact one is kept.
        fs::write(dir.join("avrdude/avrdude.conf"), b"x").unwrap();
        extract(&dir).unwrap();
        assert_eq!(
            fs::read(dir.join("avrdude/avrdude.conf")).unwrap().len(),
            FILES
                .iter()
                .find(|(r, _)| *r == "avrdude/avrdude.conf")
                .unwrap()
                .1
                .len()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
