//! Portable mode: keep settings, queue state and helper tools (yt-dlp, FFmpeg)
//! next to the executable instead of the per-user app-data folder.
//!
//! Portable mode is on when either
//!  * the executable's file name contains "portable"
//!    (e.g. `RustGet_0.1.0_x64_portable.exe`), or
//!  * a marker file named `portable`, `portable.txt` or `rustget.portable`
//!    sits in the same folder as the executable.

use std::path::{Path, PathBuf};

pub const DATA_FOLDER: &str = "RustGetData";
const MARKERS: [&str; 3] = ["portable", "portable.txt", "rustget.portable"];

/// `Some(<exe folder>/RustGetData)` when `exe` should run in portable mode.
pub fn data_dir_for(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let name = exe.file_name()?.to_string_lossy().to_ascii_lowercase();
    let by_name = name.contains("portable");
    let by_marker = MARKERS.iter().any(|m| dir.join(m).is_file());
    if by_name || by_marker {
        Some(dir.join(DATA_FOLDER))
    } else {
        None
    }
}

/// Portable data dir of the running executable, if any.
pub fn current() -> Option<PathBuf> {
    // AppImage: current_exe() points inside a read-only squashfs mount, so the
    // marker lookup must use the real location of the .AppImage file.
    let exe = match std::env::var_os("APPIMAGE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => std::env::current_exe().ok()?,
    };
    data_dir_for(&exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_name() {
        let p = data_dir_for(Path::new("/x/RustGet_0.1.0_x64_Portable.exe")).unwrap();
        assert_eq!(p, Path::new("/x").join(DATA_FOLDER));
    }

    #[test]
    fn by_marker_and_default() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("rustget");
        assert!(data_dir_for(&exe).is_none());
        std::fs::write(d.path().join("portable.txt"), b"").unwrap();
        assert_eq!(data_dir_for(&exe).unwrap(), d.path().join(DATA_FOLDER));
    }
}
