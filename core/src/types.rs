use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type TaskId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    /// Direct file download, split across several connections (IDM-style).
    Http,
    /// Video / audio / course pages handled through yt-dlp.
    Media,
    /// Magnet link or .torrent.
    Torrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Queued,
    Running,
    Paused,
    Done,
    Error,
}

/// Snapshot of a task, sent to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskInfo {
    pub id: TaskId,
    pub kind: TaskKind,
    pub url: String,
    pub title: String,
    pub dir: PathBuf,
    pub status: TaskStatus,
    pub total: u64,
    pub downloaded: u64,
    /// Bytes per second.
    pub speed: u64,
    /// Seconds remaining, when known.
    pub eta: Option<u64>,
    pub connections: usize,
    pub error: Option<String>,
    pub file: Option<PathBuf>,
    pub created_at: u64,
    /// Optional note typed in the "Download file" dialog.
    #[serde(default)]
    pub note: Option<String>,
}

/// What the UI / extension / clipboard hands over when it wants a download.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AddRequest {
    pub url: String,
    /// Force a kind; `None` = detect automatically.
    #[serde(default)]
    pub kind: Option<TaskKind>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// 1..=64. `None` = use the setting.
    #[serde(default)]
    pub connections: Option<usize>,
    #[serde(default)]
    pub referer: Option<String>,
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    /// yt-dlp format preset: best | 2160 | 1440 | 1080 | 720 | 480 | mp3 | m4a
    #[serde(default)]
    pub quality: Option<String>,
    /// Do not start right away.
    #[serde(default)]
    pub paused: bool,
    /// Download again even if the same link was already downloaded.
    #[serde(default)]
    pub redownload: bool,
    /// Free-text note shown in the list.
    #[serde(default)]
    pub note: Option<String>,
    /// Do not add: show the "Download file" dialog in the app first (browser extension).
    #[serde(default)]
    pub ask: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub download_dir: PathBuf,
    pub max_concurrent: usize,
    /// Connections per file, 1..=64.
    pub connections: usize,
    pub clipboard_watch: bool,
    /// Start downloads from the clipboard without asking.
    pub clipboard_auto: bool,
    pub bridge_enabled: bool,
    pub bridge_port: u16,
    pub language: String,
    pub proxy: Option<String>,
    pub user_agent: String,
    pub ytdlp_path: Option<PathBuf>,
    pub ffmpeg_path: Option<PathBuf>,
    /// Appearance (applied when the app starts): accent colour `#rrggbb`.
    pub accent: String,
    /// `dark` | `black` | `light`.
    pub theme: String,
    /// Optional wallpaper image shown behind the UI.
    pub background: Option<PathBuf>,
    /// Wallpaper blur in px (0..=40) and darkening in percent (0..=90).
    pub bg_blur: u32,
    pub bg_dim: u32,
    /// The first-run welcome screen was completed / skipped.
    pub welcomed: bool,
    /// `omniget` | `prism` layout (applied at start-up).
    pub layout: String,
    /// Look for a newer release when the app starts.
    pub auto_update_check: bool,
    /// Show the "Download file" dialog before a single link is downloaded.
    pub confirm_dialog: bool,
    /// Show the "Download complete" dialog when the last running download finishes.
    pub done_dialog: bool,
    /// Folder remembered per category (video, music, …).
    pub category_dirs: std::collections::BTreeMap<String, PathBuf>,
    /// Recently used save folders, newest first.
    pub recent_dirs: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: dirs::download_dir()
                .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                .unwrap_or_else(|| PathBuf::from(".")),
            max_concurrent: 3,
            connections: 16,
            clipboard_watch: true,
            clipboard_auto: false,
            bridge_enabled: true,
            bridge_port: 17893,
            language: "vi".into(),
            proxy: None,
            user_agent: DEFAULT_UA.into(),
            ytdlp_path: None,
            ffmpeg_path: None,
            accent: "#f97316".into(),
            theme: "dark".into(),
            background: None,
            bg_blur: 8,
            bg_dim: 55,
            welcomed: false,
            layout: "omniget".into(),
            auto_update_check: true,
            confirm_dialog: true,
            done_dialog: true,
            category_dirs: Default::default(),
            recent_dirs: Vec::new(),
        }
    }
}

pub const DEFAULT_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Events pushed to whoever embeds the core (the Tauri shell).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A task changed or made progress.
    Task(TaskInfo),
    /// A task was removed.
    Removed { id: TaskId },
    /// A link was found on the clipboard (when auto-download is off).
    Clipboard { url: String },
    /// The browser extension wants the "Download file" dialog for this request.
    Ask { req: AddRequest },
    /// The browser extension asked for a download and it was added.
    Extension { url: String },
    /// The browser extension asked to bring the window to the front.
    Show,
    /// Install / update progress of helper tools (yt-dlp, ffmpeg).
    Tool { name: String, message: String, done: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFormat {
    pub id: String,
    pub ext: String,
    pub height: Option<u32>,
    pub note: String,
    pub filesize: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub title: String,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub heights: Vec<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum DlError {
    #[error("{0}")]
    Msg(String),
    #[error("máy chủ trả về trang web, không phải tập tin")]
    LooksLikeWebPage,
    #[error("đã tạm dừng")]
    Cancelled,
}

impl DlError {
    pub fn msg(s: impl Into<String>) -> Self {
        DlError::Msg(s.into())
    }
}

impl From<reqwest::Error> for DlError {
    fn from(e: reqwest::Error) -> Self {
        DlError::Msg(e.to_string())
    }
}

impl From<std::io::Error> for DlError {
    fn from(e: std::io::Error) -> Self {
        DlError::Msg(e.to_string())
    }
}
