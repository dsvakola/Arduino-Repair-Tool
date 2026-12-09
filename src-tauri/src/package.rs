//! Running from a Microsoft Store (MSIX) package.
//!
//! A packaged app's writes to AppData are kept in the package's own folder
//! (`%LOCALAPPDATA%\Packages\<family>\LocalCache\Roaming|Local\...`). The app itself and the
//! programmer tools it starts see the usual paths, but File Explorer does not, so a folder
//! shown to the user must be translated first.

use std::path::{Path, PathBuf};

/// The package family name when the app runs from an MSIX package.
#[cfg(windows)]
pub fn family_name() -> Option<String> {
    use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_INSUFFICIENT_BUFFER};
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
    use windows::core::PWSTR;
    let mut len: u32 = 0;
    // SAFETY: first call with a null buffer only reports the length needed.
    let first = unsafe { GetCurrentPackageFamilyName(&mut len, None) };
    if first == APPMODEL_ERROR_NO_PACKAGE || first != ERROR_INSUFFICIENT_BUFFER || len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    // SAFETY: the buffer has the length the first call asked for.
    let ok = unsafe { GetCurrentPackageFamilyName(&mut len, Some(PWSTR(buf.as_mut_ptr()))) };
    if ok.is_err() {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

#[cfg(not(windows))]
pub fn family_name() -> Option<String> {
    None
}

/// Where File Explorer finds `path` when the app runs packaged; `path` itself otherwise.
pub fn visible_path(path: &Path) -> PathBuf {
    match (
        family_name(),
        std::env::var_os("APPDATA"),
        std::env::var_os("LOCALAPPDATA"),
    ) {
        (Some(family), Some(roaming), Some(local)) => {
            translate(path, &family, Path::new(&roaming), Path::new(&local))
        }
        _ => path.to_path_buf(),
    }
}

pub fn translate(path: &Path, family: &str, roaming: &Path, local: &Path) -> PathBuf {
    let cache = local.join("Packages").join(family).join("LocalCache");
    if path.starts_with(local.join("Packages")) {
        return path.to_path_buf();
    }
    if let Ok(rest) = path.strip_prefix(roaming) {
        return cache.join("Roaming").join(rest);
    }
    if let Ok(rest) = path.strip_prefix(local) {
        return cache.join("Local").join(rest);
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_data_is_found_in_the_package_folder() {
        let roaming = Path::new(r"C:\Users\u\AppData\Roaming");
        let local = Path::new(r"C:\Users\u\AppData\Local");
        let fam = "VidyasagarAcademy.ArduinoRepairTool_z3tqm701my9nc";
        let pkg = r"C:\Users\u\AppData\Local\Packages\VidyasagarAcademy.ArduinoRepairTool_z3tqm701my9nc\LocalCache";
        assert_eq!(
            translate(
                &roaming.join(r"in.edu.vsa.arduinorepairtool\backups"),
                fam,
                roaming,
                local
            ),
            Path::new(pkg).join(r"Roaming\in.edu.vsa.arduinorepairtool\backups")
        );
        assert_eq!(
            translate(
                &local.join(r"in.edu.vsa.arduinorepairtool\sketch-versions"),
                fam,
                roaming,
                local
            ),
            Path::new(pkg).join(r"Local\in.edu.vsa.arduinorepairtool\sketch-versions")
        );
        let docs = Path::new(r"C:\Users\u\Documents\sketch.ino");
        assert_eq!(translate(docs, fam, roaming, local), docs);
        let already = Path::new(pkg).join("Roaming");
        assert_eq!(translate(&already, fam, roaming, local), already);
    }

    #[test]
    fn not_packaged_during_tests() {
        assert_eq!(family_name(), None);
    }
}
