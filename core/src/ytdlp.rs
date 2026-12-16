//! yt-dlp / FFmpeg integration: locate or install the tools, inspect a link,
//! download with progress.

use crate::http_dl::{self, HttpParams};
use crate::types::{DlError, MediaInfo, Settings, DEFAULT_UA};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

pub const UNKNOWN: u64 = u64::MAX;

#[cfg(windows)]
const YTDLP_FILE: &str = "yt-dlp.exe";
#[cfg(not(windows))]
const YTDLP_FILE: &str = "yt-dlp";

#[cfg(windows)]
const FFMPEG_FILE: &str = "ffmpeg.exe";
#[cfg(not(windows))]
const FFMPEG_FILE: &str = "ffmpeg";

/// Next line as text; invalid UTF-8 is replaced instead of failing the download.
async fn next_line_lossy<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R, buf: &mut Vec<u8>) -> std::io::Result<Option<String>> {
    buf.clear();
    if r.read_until(b'\n', buf).await? == 0 {
        return Ok(None);
    }
    while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
        buf.pop();
    }
    Ok(Some(String::from_utf8_lossy(buf).into_owned()))
}

fn hide(cmd: &mut Command) {
    // Windows pipes use the ANSI code page by default; force UTF-8 so titles with
    // Vietnamese letters are not mangled.
    cmd.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: no flashing console when the GUI app runs a tool.
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub fn bin_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("bin")
}

/// Folders where a tool may live besides PATH: our own data folders (portable
/// or installed, current or from another run), the exe's folder, and the places
/// winget / scoop / chocolatey / package managers put things.
fn search_dirs(data_dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![bin_dir(data_dir)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.to_path_buf());
            v.push(d.join("bin"));
            v.push(d.join(crate::portable::DATA_FOLDER).join("bin"));
        }
    }
    for base in [dirs::data_dir(), dirs::data_local_dir()].into_iter().flatten() {
        v.push(base.join("dev.rustget.app").join("bin"));
    }
    if let Some(home) = dirs::home_dir() {
        v.push(home.join("scoop").join("shims"));
        v.push(home.join(".local").join("bin"));
        v.push(home.join("bin"));
        // Windows: the portable exe is often run from Downloads / Desktop.
        for d in ["Downloads", "Desktop"] {
            v.push(home.join(d).join(crate::portable::DATA_FOLDER).join("bin"));
        }
    }
    if cfg!(windows) {
        if let Some(l) = dirs::data_local_dir() {
            let wg = l.join("Microsoft").join("WinGet");
            v.push(wg.join("Links"));
            // winget packages: Packages/<id>/  and  Packages/<id>/<build>/bin
            if let Ok(rd) = std::fs::read_dir(wg.join("Packages")) {
                for pkg in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                    v.push(pkg.clone());
                    if let Ok(rd2) = std::fs::read_dir(&pkg) {
                        for sub in rd2.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                            v.push(sub.join("bin"));
                            v.push(sub);
                        }
                    }
                }
            }
        }
        for d in [r"C:\ProgramData\chocolatey\bin", r"C:\ffmpeg\bin", r"C:\ffmpeg", r"C:\yt-dlp", r"C:\Program Files\ffmpeg\bin", r"C:\Program Files\yt-dlp"] {
            v.push(PathBuf::from(d));
        }
    } else {
        for d in ["/usr/local/bin", "/usr/bin", "/opt/homebrew/bin", "/snap/bin", "/opt/local/bin"] {
            v.push(PathBuf::from(d));
        }
    }
    v
}

fn find_in_dirs(file: &str, data_dir: &Path) -> Option<PathBuf> {
    search_dirs(data_dir).into_iter().map(|d| d.join(file)).find(|p| p.is_file())
}

/// Settings override (if the file exists) → a copy found in the usual places → "yt-dlp" on PATH.
pub fn ytdlp_path(s: &Settings, data_dir: &Path) -> PathBuf {
    if let Some(p) = s.ytdlp_path.as_ref().filter(|p| p.is_file()) {
        return p.clone();
    }
    find_in_dirs(YTDLP_FILE, data_dir).unwrap_or_else(|| PathBuf::from("yt-dlp"))
}

pub async fn ffmpeg_path(s: &Settings, data_dir: &Path) -> Option<PathBuf> {
    if let Some(p) = s.ffmpeg_path.as_ref().filter(|p| p.is_file()) {
        return Some(p.clone());
    }
    if let Some(p) = find_in_dirs(FFMPEG_FILE, data_dir) {
        return Some(p);
    }
    let mut c = Command::new("ffmpeg");
    c.arg("-version").stdout(Stdio::null()).stderr(Stdio::null());
    hide(&mut c);
    match tokio::time::timeout(std::time::Duration::from_secs(20), c.status()).await {
        Ok(Ok(st)) if st.success() => Some(PathBuf::from("ffmpeg")),
        _ => None,
    }
}

/// Human-readable place of a tool: its full path, or "PATH" for a bare command name.
pub fn describe(p: &Path) -> String {
    if p.components().count() > 1 { p.to_string_lossy().into_owned() } else { "PATH".into() }
}

pub async fn ytdlp_version(path: &Path) -> Option<String> {
    let mut c = Command::new(path);
    c.arg("--version").stdout(Stdio::piped()).stderr(Stdio::null());
    hide(&mut c);
    // A freshly unpacked standalone yt-dlp can take a while on its first start (antivirus scan).
    let out = tokio::time::timeout(std::time::Duration::from_secs(40), c.output()).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if v.is_empty() { None } else { Some(v) }
}

fn ytdlp_release_url() -> &'static str {
    if cfg!(windows) {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe"
    } else if cfg!(target_os = "macos") {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos"
    } else {
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
    }
}

/// Download the latest standalone yt-dlp into `<data>/bin`.
pub async fn install_ytdlp(s: &Settings, data_dir: &Path) -> Result<PathBuf, DlError> {
    let dir = bin_dir(data_dir);
    tokio::fs::create_dir_all(&dir).await?;
    let tmp_dir = dir.join("tmp-ytdlp");
    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    let p = HttpParams {
        url: ytdlp_release_url().into(),
        dir: tmp_dir.clone(),
        filename: Some(YTDLP_FILE.into()),
        headers: vec![],
        connections: 1,
        proxy: s.proxy.clone(),
        user_agent: s.user_agent.clone(),
        force: true,
    };
    let got = http_dl::run(p, Arc::new(http_dl::Progress::default()), CancellationToken::new()).await?;
    let dest = dir.join(YTDLP_FILE);
    let _ = tokio::fs::remove_file(&dest).await;
    tokio::fs::rename(&got, &dest).await?;
    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perm = tokio::fs::metadata(&dest).await?.permissions();
        perm.set_mode(0o755);
        tokio::fs::set_permissions(&dest, perm).await?;
    }
    if ytdlp_version(&dest).await.is_none() {
        return Err(DlError::msg("Đã tải yt-dlp nhưng không chạy được"));
    }
    Ok(dest)
}

/// Self-update (`yt-dlp -U`). Sites change often, so this matters.
pub async fn update_ytdlp(path: &Path) -> Result<String, DlError> {
    let mut c = Command::new(path);
    c.arg("-U").stdout(Stdio::piped()).stderr(Stdio::piped());
    hide(&mut c);
    let out = c.output().await?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(text.trim().to_string())
}

/// Windows only: fetch an FFmpeg build and keep `ffmpeg.exe` / `ffprobe.exe`.
pub async fn install_ffmpeg(s: &Settings, data_dir: &Path) -> Result<PathBuf, DlError> {
    if !cfg!(windows) {
        return Err(DlError::msg(
            "Hãy cài FFmpeg bằng trình quản lý gói của hệ điều hành (apt, brew, …)",
        ));
    }
    let dir = bin_dir(data_dir);
    let tmp_dir = dir.join("tmp-ffmpeg");
    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    let p = HttpParams {
        url: "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip".into(),
        dir: tmp_dir.clone(),
        filename: Some("ffmpeg.zip".into()),
        headers: vec![],
        connections: 16,
        proxy: s.proxy.clone(),
        user_agent: s.user_agent.clone(),
        force: true,
    };
    let zip_path = http_dl::run(p, Arc::new(http_dl::Progress::default()), CancellationToken::new()).await?;
    let out_dir = dir.clone();
    let zp = zip_path.clone();
    tokio::task::spawn_blocking(move || -> Result<(), DlError> {
        let f = std::fs::File::open(&zp)?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| DlError::msg(e.to_string()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| DlError::msg(e.to_string()))?;
            let name = entry.name().replace('\\', "/");
            let file_name = match name.rsplit('/').next() {
                Some(n) if name.contains("/bin/") && (n == "ffmpeg.exe" || n == "ffprobe.exe") => n.to_string(),
                _ => continue,
            };
            let mut out = std::fs::File::create(out_dir.join(file_name))?;
            std::io::copy(&mut entry, &mut out)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| DlError::msg(e.to_string()))??;
    let _ = tokio::fs::remove_dir_all(&tmp_dir).await;
    let dest = dir.join(FFMPEG_FILE);
    if !dest.exists() {
        return Err(DlError::msg("Không tìm thấy ffmpeg.exe trong gói đã tải"));
    }
    Ok(dest)
}

#[derive(Clone, Default)]
pub struct MediaParams {
    pub url: String,
    pub dir: PathBuf,
    /// best | 2160 | 1440 | 1080 | 720 | 480 | mp3 | m4a
    pub quality: String,
    pub connections: usize,
    pub proxy: Option<String>,
    pub user_agent: String,
    pub referer: Option<String>,
    pub cookies: Option<String>,
    pub ytdlp: PathBuf,
    pub ffmpeg: Option<PathBuf>,
}

#[derive(Default)]
pub struct MediaProgress {
    pub total: AtomicU64,
    pub downloaded: AtomicU64,
    pub speed: AtomicU64,
    pub eta: AtomicU64,
    pub title: Mutex<Option<String>>,
    pub file: Mutex<Option<PathBuf>>,
}

fn common_args(
    args: &mut Vec<String>,
    proxy: &Option<String>,
    ua: &str,
    referer: &Option<String>,
    cookies: &Option<String>,
    ffmpeg: &Option<PathBuf>,
) {
    args.push("--no-playlist".into());
    args.push("--no-warnings".into());
    args.extend(["--encoding".into(), "utf-8".into()]);
    if let Some(p) = proxy.as_deref().filter(|s| !s.trim().is_empty()) {
        args.extend(["--proxy".into(), p.into()]);
    }
    // yt-dlp impersonates its own clients; a custom UA breaks YouTube formats.
    if !ua.is_empty() && ua != DEFAULT_UA {
        args.extend(["--user-agent".into(), ua.into()]);
    }
    if let Some(r) = referer.as_deref().filter(|s| !s.is_empty()) {
        args.extend(["--referer".into(), r.into()]);
    }
    if let Some(c) = cookies.as_deref().filter(|s| !s.is_empty()) {
        args.extend(["--add-header".into(), format!("Cookie:{c}")]);
    }
    if let Some(f) = ffmpeg {
        // A bare "ffmpeg" means "on PATH": yt-dlp finds it by itself.
        if f.components().count() > 1 {
            args.extend(["--ffmpeg-location".into(), f.to_string_lossy().into()]);
        }
    }
}

pub fn format_args(quality: &str, have_ffmpeg: bool) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    match quality {
        "mp3" if have_ffmpeg => s(&["-f", "bestaudio/best", "-x", "--audio-format", "mp3", "--audio-quality", "0"]),
        "m4a" if have_ffmpeg => s(&["-f", "bestaudio[ext=m4a]/bestaudio/best", "-x", "--audio-format", "m4a"]),
        "mp3" | "m4a" => s(&["-f", "bestaudio/best"]),
        q => {
            let h: Option<u32> = q.parse().ok();
            if !have_ffmpeg {
                // No ffmpeg → cannot merge video+audio, pick a single muxed file.
                return match h {
                    Some(h) => vec!["-f".into(), format!("b[height<={h}]/b")],
                    None => s(&["-f", "b"]),
                };
            }
            let sel = match h {
                Some(h) => format!("bv*[height<={h}]+ba/b[height<={h}]/b"),
                None => "bv*+ba/b".to_string(),
            };
            vec!["-f".into(), sel, "--merge-output-format".into(), "mp4".into()]
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlaylistEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlaylistInfo {
    pub title: String,
    pub uploader: Option<String>,
    pub entries: Vec<PlaylistEntry>,
    /// Suggested sub-folder for the whole playlist.
    pub folder: PathBuf,
}

/// Quick listing of a playlist (no per-video lookups).
pub async fn list_playlist(p: &MediaParams) -> Result<PlaylistInfo, DlError> {
    let mut args: Vec<String> = vec!["--dump-single-json".into(), "--flat-playlist".into(), "--playlist-end".into(), "500".into()];
    common_args(&mut args, &p.proxy, &p.user_agent, &p.referer, &p.cookies, &None);
    args.retain(|a| a != "--no-playlist");
    args.push("--".into());
    args.push(p.url.clone());
    let mut c = Command::new(&p.ytdlp);
    c.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    hide(&mut c);
    let out = c.output().await.map_err(spawn_err)?;
    if !out.status.success() {
        return Err(DlError::msg(last_error(&String::from_utf8_lossy(&out.stderr))));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| DlError::msg(e.to_string()))?;
    let entries: Vec<PlaylistEntry> = v["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e["id"].as_str().unwrap_or("").to_string();
            let url = match e["url"].as_str() {
                Some(u) if u.starts_with("http") => u.to_string(),
                _ if !id.is_empty() && e["ie_key"].as_str().map(|k| k.eq_ignore_ascii_case("youtube")).unwrap_or(true) => format!("https://www.youtube.com/watch?v={id}"),
                _ => return None,
            };
            Some(PlaylistEntry {
                title: e["title"].as_str().unwrap_or(&url).to_string(),
                duration: e["duration"].as_f64(),
                id,
                url,
            })
        })
        .collect();
    if entries.is_empty() {
        return Err(DlError::msg("Danh sách phát trống hoặc không truy cập được"));
    }
    Ok(PlaylistInfo {
        title: v["title"].as_str().unwrap_or("Playlist").to_string(),
        uploader: v["uploader"].as_str().or(v["channel"].as_str()).map(str::to_owned),
        entries,
        folder: PathBuf::new(),
    })
}

/// Ask yt-dlp what is behind a link (title, thumbnail, available heights).
pub async fn analyze(p: &MediaParams) -> Result<MediaInfo, DlError> {
    let mut args: Vec<String> = vec!["--dump-single-json".into()];
    common_args(&mut args, &p.proxy, &p.user_agent, &p.referer, &p.cookies, &None);
    args.push("--".into());
    args.push(p.url.clone());
    let mut c = Command::new(&p.ytdlp);
    c.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    hide(&mut c);
    let out = c.output().await.map_err(spawn_err)?;
    if !out.status.success() {
        return Err(DlError::msg(last_error(&String::from_utf8_lossy(&out.stderr))));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| DlError::msg(e.to_string()))?;
    let mut heights: Vec<u32> = v["formats"]
        .as_array()
        .map(|a| a.iter().filter_map(|f| f["height"].as_u64().map(|h| h as u32)).collect())
        .unwrap_or_default();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    Ok(MediaInfo {
        title: v["title"].as_str().unwrap_or("").to_string(),
        uploader: v["uploader"].as_str().map(str::to_owned),
        duration: v["duration"].as_f64(),
        thumbnail: v["thumbnail"].as_str().map(str::to_owned),
        heights,
    })
}

fn spawn_err(e: std::io::Error) -> DlError {
    if e.kind() == std::io::ErrorKind::NotFound {
        DlError::msg("Chưa có yt-dlp. Vào Cài đặt → Công cụ để cài đặt.")
    } else {
        DlError::msg(e.to_string())
    }
}

fn last_error(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .unwrap_or("yt-dlp báo lỗi không rõ")
        .trim()
        .trim_start_matches("ERROR:")
        .trim()
        .to_string()
}

fn num(s: &str) -> Option<u64> {
    s.trim().parse::<f64>().ok().filter(|f| f.is_finite() && *f >= 0.0).map(|f| f as u64)
}

/// Parse one `RGPROG|downloaded|total|estimate|speed|eta` line.
pub fn parse_progress(line: &str, prog: &MediaProgress) -> bool {
    let Some(rest) = line.strip_prefix("RGPROG|") else { return false };
    let f: Vec<&str> = rest.split('|').collect();
    if f.len() < 5 {
        return false;
    }
    if let Some(d) = num(f[0]) {
        prog.downloaded.store(d, Ordering::Relaxed);
    }
    if let Some(t) = num(f[1]).or_else(|| num(f[2])) {
        prog.total.store(t, Ordering::Relaxed);
    }
    prog.speed.store(num(f[3]).unwrap_or(0), Ordering::Relaxed);
    prog.eta.store(num(f[4]).unwrap_or(UNKNOWN), Ordering::Relaxed);
    true
}

async fn kill_tree(child: &mut tokio::process::Child) {
    #[cfg(windows)]
    if let Some(pid) = child.id() {
        // The PyInstaller build spawns a child of its own; kill the tree.
        let mut k = Command::new("taskkill");
        k.args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide(&mut k);
        let _ = k.status().await;
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
}

pub async fn download(p: MediaParams, prog: Arc<MediaProgress>, cancel: CancellationToken) -> Result<PathBuf, DlError> {
    match download_once(&p, &prog, &cancel, false).await {
        Err(DlError::Msg(m)) if m.contains("format is not available") => {
            // Our format selector found nothing: let yt-dlp choose by itself.
            download_once(&p, &prog, &cancel, true).await
        }
        r => r,
    }
}

async fn download_once(p: &MediaParams, prog: &Arc<MediaProgress>, cancel: &CancellationToken, default_fmt: bool) -> Result<PathBuf, DlError> {
    tokio::fs::create_dir_all(&p.dir).await?;
    let mut args: Vec<String> = vec![
        "--quiet".into(),
        "--progress".into(),
        "--newline".into(),
        "--progress-template".into(),
        "download:RGPROG|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),
        "--print".into(),
        "before_dl:RGTITLE|%(title)s".into(),
        "--print".into(),
        "after_move:RGFILE|%(filepath)s".into(),
        "-P".into(),
        p.dir.to_string_lossy().into(),
        "-o".into(),
        "%(title).150B.%(ext)s".into(),
        "--concurrent-fragments".into(),
        p.connections.clamp(1, 16).to_string(),
    ];
    if cfg!(windows) {
        args.push("--windows-filenames".into());
    }
    common_args(&mut args, &p.proxy, &p.user_agent, &p.referer, &p.cookies, &p.ffmpeg);
    if default_fmt {
        if p.ffmpeg.is_some() {
            args.extend(["--merge-output-format".into(), "mp4".into()]);
        }
    } else {
        args.extend(format_args(&p.quality, p.ffmpeg.is_some()));
    }
    args.push("--".into());
    args.push(p.url.clone());

    let mut c = Command::new(&p.ytdlp);
    c.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    hide(&mut c);
    let mut child = c.spawn().map_err(spawn_err)?;
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");

    let err_buf = Arc::new(Mutex::new(String::new()));
    let eb = err_buf.clone();
    let err_task = tokio::spawn(async move {
        let mut rd = BufReader::new(stderr);
        let mut raw = Vec::new();
        while let Ok(Some(l)) = next_line_lossy(&mut rd, &mut raw).await {
            let mut b = eb.lock().unwrap();
            b.push_str(&l);
            b.push('\n');
            if b.len() > 16_384 {
                let cut = b.len() - 8_192;
                let cut = (cut..b.len()).find(|i| b.is_char_boundary(*i)).unwrap_or(0);
                *b = b[cut..].to_string();
            }
        }
    });

    let mut rd = BufReader::new(stdout);
    let mut raw = Vec::new();
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                kill_tree(&mut child).await;
                err_task.abort();
                return Err(DlError::Cancelled);
            }
            line = next_line_lossy(&mut rd, &mut raw) => match line {
                Ok(Some(l)) => {
                    if parse_progress(&l, &prog) {
                    } else if let Some(t) = l.strip_prefix("RGTITLE|") {
                        *prog.title.lock().unwrap() = Some(t.trim().to_string());
                    } else if let Some(f) = l.strip_prefix("RGFILE|") {
                        *prog.file.lock().unwrap() = Some(PathBuf::from(f.trim()));
                    }
                }
                Ok(None) => break,
                Err(e) => return Err(DlError::msg(e.to_string())),
            }
        }
    }
    let status = child.wait().await?;
    let _ = err_task.await;
    if !status.success() {
        let e = err_buf.lock().unwrap().clone();
        return Err(DlError::msg(last_error(&e)));
    }
    let file = prog.file.lock().unwrap().clone();
    let file = file.ok_or_else(|| DlError::msg("yt-dlp xong nhưng không báo tên tập tin"))?;
    let total = prog.total.load(Ordering::Relaxed).max(prog.downloaded.load(Ordering::Relaxed));
    prog.total.store(total, Ordering::Relaxed);
    prog.downloaded.store(total, Ordering::Relaxed);
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lossy_lines_survive_invalid_utf8() {
        // "RGTITLE|Ti\xe1ng" is cp1252-style output, not valid UTF-8.
        let mut data: &[u8] = b"RGTITLE|Ti\xe1ng Vi\r\nsecond\n";
        let mut raw = Vec::new();
        let a = next_line_lossy(&mut data, &mut raw).await.unwrap().unwrap();
        assert!(a.starts_with("RGTITLE|Ti") && a.contains('\u{FFFD}'));
        assert_eq!(next_line_lossy(&mut data, &mut raw).await.unwrap().unwrap(), "second");
        assert!(next_line_lossy(&mut data, &mut raw).await.unwrap().is_none());
    }

    #[test]
    fn progress_lines() {
        let p = MediaProgress::default();
        assert!(parse_progress("RGPROG|1000|NA|4000|250.5|12", &p));
        assert_eq!(p.downloaded.load(Ordering::Relaxed), 1000);
        assert_eq!(p.total.load(Ordering::Relaxed), 4000);
        assert_eq!(p.speed.load(Ordering::Relaxed), 250);
        assert_eq!(p.eta.load(Ordering::Relaxed), 12);
        assert!(parse_progress("RGPROG|NA|NA|NA|NA|NA", &p));
        assert_eq!(p.eta.load(Ordering::Relaxed), UNKNOWN);
        assert!(!parse_progress("[download] 3%", &p));
    }

    #[test]
    fn formats() {
        assert!(format_args("720", true).contains(&"bv*[height<=720]+ba/b[height<=720]/b".to_string()));
        assert_eq!(format_args("1080", false), vec!["-f", "b[height<=1080]/b"]);
        assert!(format_args("mp3", true).contains(&"--audio-format".to_string()));
        assert_eq!(format_args("mp3", false), vec!["-f", "bestaudio/best"]);
    }

    #[test]
    fn error_extraction() {
        let s = "WARNING: x\nERROR: [youtube] abc: Video unavailable\n";
        assert_eq!(last_error(s), "[youtube] abc: Video unavailable");
    }

    /// End-to-end against a fake yt-dlp script (unix only).
    #[cfg(unix)]
    #[tokio::test]
    async fn fake_ytdlp_roundtrip() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let script = d.path().join("fake-ytdlp");
        std::fs::write(
            &script,
            "#!/bin/sh\necho 'RGTITLE|Demo'\necho 'RGPROG|10|100|NA|5|3'\necho 'RGPROG|100|100|NA|50|0'\necho \"RGFILE|$PWD/Demo.mp4\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let prog = Arc::new(MediaProgress::default());
        let p = MediaParams {
            url: "https://example.com/v".into(),
            dir: d.path().join("out"),
            quality: "best".into(),
            connections: 4,
            ytdlp: script,
            ..Default::default()
        };
        let f = download(p, prog.clone(), CancellationToken::new()).await.unwrap();
        assert!(f.ends_with("Demo.mp4"));
        assert_eq!(prog.title.lock().unwrap().as_deref(), Some("Demo"));
        assert_eq!(prog.downloaded.load(Ordering::Relaxed), 100);
    }
}

#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn finds_tool_in_exe_data_folder_and_ignores_missing_override() {
        let tmp = std::env::temp_dir().join(format!("rg-find-{}", std::process::id()));
        let bin = bin_dir(&tmp);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(YTDLP_FILE), b"x").unwrap();
        let mut s = Settings::default();
        s.ytdlp_path = Some(tmp.join("gone").join("yt-dlp"));
        assert_eq!(ytdlp_path(&s, &tmp), bin.join(YTDLP_FILE));
        assert_eq!(describe(Path::new("yt-dlp")), "PATH");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
