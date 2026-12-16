use crate::types::TaskKind;
use percent_encoding::percent_decode_str;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Strip characters Windows (and others) refuse in file names.
pub fn sanitize_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 32 => '_',
            c => c,
        })
        .collect();
    out = out.trim().trim_end_matches(['.', ' ']).to_string();
    if out.is_empty() {
        out = "download".into();
    }
    // Reserved device names on Windows.
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    const RESERVED: [&str; 8] = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "LPT1", "LPT2"];
    if RESERVED.contains(&stem.as_str()) {
        out.insert(0, '_');
    }
    if out.len() > 200 {
        // Keep the extension, cut the stem (on a char boundary).
        let ext = Path::new(&out)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let keep = 200usize.saturating_sub(ext.len());
        let mut cut = keep.min(out.len());
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out = format!("{}{}", &out[..cut], ext);
    }
    out
}

/// `file.zip` -> `file (1).zip` -> `file (2).zip` … until nothing exists
/// at that path (neither the file nor its `.part`).
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !exists_any(&first) {
        return first;
    }
    let p = Path::new(name);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = p
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for i in 1..10_000 {
        let cand = dir.join(format!("{stem} ({i}){ext}"));
        if !exists_any(&cand) {
            return cand;
        }
    }
    first
}

fn exists_any(p: &Path) -> bool {
    p.exists() || part_path(p).exists()
}

pub fn part_path(final_path: &Path) -> PathBuf {
    let mut s = final_path.as_os_str().to_os_string();
    s.push(".part");
    PathBuf::from(s)
}

pub fn meta_path(final_path: &Path) -> PathBuf {
    let mut s = final_path.as_os_str().to_os_string();
    s.push(".part.json");
    PathBuf::from(s)
}

/// Parse `Content-Disposition` (supports `filename*=UTF-8''…` and `filename=`).
pub fn filename_from_disposition(h: &str) -> Option<String> {
    let lower = h.to_ascii_lowercase();
    if let Some(i) = lower.find("filename*=") {
        let rest = &h[i + "filename*=".len()..];
        let val = rest.split(';').next()?.trim().trim_matches('"');
        // charset'lang'value
        let mut parts = val.splitn(3, '\'');
        let _charset = parts.next();
        let _lang = parts.next();
        if let Some(enc) = parts.next() {
            let dec = percent_decode_str(enc).decode_utf8_lossy().to_string();
            if !dec.is_empty() {
                return Some(sanitize_filename(&dec));
            }
        }
    }
    if let Some(i) = lower.find("filename=") {
        let rest = &h[i + "filename=".len()..];
        let rest = rest.trim_start();
        let val = if let Some(stripped) = rest.strip_prefix('"') {
            stripped.split('"').next().unwrap_or("")
        } else {
            rest.split(';').next().unwrap_or("").trim()
        };
        if !val.is_empty() {
            let dec = percent_decode_str(val).decode_utf8_lossy().to_string();
            return Some(sanitize_filename(&dec));
        }
    }
    None
}

pub fn filename_from_url(u: &str) -> Option<String> {
    let parsed = url::Url::parse(u).ok()?;
    let seg = parsed.path_segments()?.rev().find(|s| !s.is_empty())?;
    let dec = percent_decode_str(seg).decode_utf8_lossy().to_string();
    if dec.is_empty() {
        None
    } else {
        Some(sanitize_filename(&dec))
    }
}

const MEDIA_HOSTS: &[&str] = &[
    "youtube.com", "youtu.be", "tiktok.com", "instagram.com", "facebook.com", "fb.watch",
    "twitter.com", "x.com", "vimeo.com", "dailymotion.com", "twitch.tv", "soundcloud.com",
    "bilibili.com", "b23.tv", "reddit.com", "pinterest.com", "bandcamp.com", "mixcloud.com",
    "douyin.com", "kuaishou.com", "ok.ru", "vk.com", "streamable.com",
];

/// Decide how a link should be downloaded when the caller did not say.
pub fn classify(url: &str) -> TaskKind {
    let l = url.trim().to_ascii_lowercase();
    if l.starts_with("magnet:") {
        return TaskKind::Torrent;
    }
    if let Ok(u) = url::Url::parse(&l) {
        if u.path().ends_with(".torrent") {
            return TaskKind::Torrent;
        }
        if let Some(host) = u.host_str() {
            let host = host.trim_start_matches("www.");
            if MEDIA_HOSTS
                .iter()
                .any(|m| host == *m || host.ends_with(&format!(".{m}")))
            {
                return TaskKind::Media;
            }
        }
    }
    TaskKind::Http
}

/// Is this clipboard text a link we should react to?
pub fn looks_like_link(text: &str) -> bool {
    let t = text.trim();
    if t.len() > 4096 || t.contains(char::is_whitespace) {
        return false;
    }
    if t.starts_with("magnet:?") {
        return true;
    }
    match url::Url::parse(t) {
        Ok(u) => matches!(u.scheme(), "http" | "https") && u.host_str().is_some(),
        Err(_) => false,
    }
}

pub fn eta(total: u64, done: u64, speed: u64) -> Option<u64> {
    if total == 0 || speed == 0 || done >= total {
        return None;
    }
    Some((total - done) / speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_and_names() {
        assert_eq!(sanitize_filename("a/b:c?.txt"), "a_b_c_.txt");
        assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_filename("  "), "download");
        assert_eq!(sanitize_filename("Tiếng Việt.mp4"), "Tiếng Việt.mp4");
    }

    #[test]
    fn disposition() {
        assert_eq!(
            filename_from_disposition("attachment; filename=\"a b.zip\"").as_deref(),
            Some("a b.zip")
        );
        assert_eq!(
            filename_from_disposition("attachment; filename*=UTF-8''Vi%E1%BB%87t.pdf").as_deref(),
            Some("Việt.pdf")
        );
        assert_eq!(filename_from_disposition("inline"), None);
    }

    #[test]
    fn url_name() {
        assert_eq!(
            filename_from_url("https://x.com/dir/file%20one.iso?token=1").as_deref(),
            Some("file one.iso")
        );
    }

    #[test]
    fn classification() {
        assert_eq!(classify("https://www.youtube.com/watch?v=1"), TaskKind::Media);
        assert_eq!(classify("https://m.facebook.com/x"), TaskKind::Media);
        assert_eq!(classify("https://example.com/a.zip"), TaskKind::Http);
        assert_eq!(classify("magnet:?xt=urn:btih:abc"), TaskKind::Torrent);
        assert_eq!(classify("https://x.org/a.torrent"), TaskKind::Torrent);
        assert!(looks_like_link("https://example.com/a"));
        assert!(!looks_like_link("hello world https://a.b"));
    }

    #[test]
    fn unique() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.txt"), b"x").unwrap();
        assert_eq!(unique_path(d.path(), "a.txt"), d.path().join("a (1).txt"));
        assert_eq!(unique_path(d.path(), "b.txt"), d.path().join("b.txt"));
    }
}

/// Free bytes on the volume that holds `dir` (or its nearest existing parent).
pub fn free_space(dir: &Path) -> Option<u64> {
    let mut p = dir.to_path_buf();
    while !p.exists() {
        if !p.pop() {
            return None;
        }
    }
    free_space_impl(&p)
}

#[cfg(unix)]
fn free_space_impl(p: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
}

#[cfg(windows)]
fn free_space_impl(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };
    if ok != 0 { Some(avail) } else { None }
}

#[cfg(not(any(unix, windows)))]
fn free_space_impl(_p: &Path) -> Option<u64> {
    None
}

/// Unpack a .zip into `<folder of the zip>/<zip name without extension>` and return that folder.
pub fn extract_zip(file: &Path) -> Result<PathBuf, String> {
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "extracted".into());
    let out = file.parent().unwrap_or_else(|| Path::new(".")).join(stem);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        // enclosed_name() rejects "../" and absolute paths (zip-slip).
        let Some(rel) = entry.enclosed_name() else { continue };
        let dest = out.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let mut w = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut w).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod dialog_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn free_space_reports_something_for_missing_subfolder() {
        let p = std::env::temp_dir().join("rg-does-not-exist-xyz").join("sub");
        assert!(free_space(&p).unwrap_or(0) > 0);
    }

    #[test]
    fn extract_zip_unpacks_and_skips_escaping_paths() {
        let dir = std::env::temp_dir().join(format!("rg-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("pack.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("a/b.txt", o).unwrap();
            w.write_all(b"hi").unwrap();
            w.start_file("../evil.txt", o).unwrap();
            w.write_all(b"no").unwrap();
            w.finish().unwrap();
        }
        let out = extract_zip(&zp).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("a/b.txt")).unwrap(), "hi");
        assert!(!dir.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
