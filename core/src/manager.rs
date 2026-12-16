//! Queue + scheduler. Owns every task, persists them, and reports progress.

use crate::http_dl::{self, HttpParams};
use crate::types::*;
use crate::util::*;
use crate::ytdlp::{self, MediaParams, MediaProgress, UNKNOWN};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Manager(pub(crate) Arc<Inner>);

pub(crate) struct Inner {
    pub data_dir: PathBuf,
    pub rt: Handle,
    settings: RwLock<Settings>,
    tasks: Mutex<HashMap<TaskId, Entry>>,
    next_id: AtomicU64,
    events: broadcast::Sender<Event>,
    services: Mutex<Services>,
    tool_lock: tokio::sync::Mutex<()>,
    dirty: AtomicBool,
    #[cfg(feature = "torrent")]
    pub(crate) torrent: crate::torrent::Engine,
}

#[derive(Default)]
struct Services {
    bridge: Option<JoinHandle<()>>,
    clip_stop: Option<Arc<AtomicBool>>,
}

struct Entry {
    info: TaskInfo,
    req: AddRequest,
    order: u64,
    run: Option<Run>,
    last_bytes: u64,
    last_tick: Instant,
    /// True once the link was auto-switched from Http to Media.
    switched: bool,
}

struct Run {
    cancel: CancellationToken,
    prog: RunProg,
}

enum RunProg {
    Http(Arc<http_dl::Progress>),
    Media(Arc<MediaProgress>),
    #[cfg(feature = "torrent")]
    Torrent(Arc<crate::torrent::TorrentProgress>),
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    info: TaskInfo,
    req: AddRequest,
    order: u64,
}

impl Manager {
    /// Must be called inside a tokio runtime.
    pub fn new(data_dir: PathBuf) -> Manager {
        let _ = std::fs::create_dir_all(&data_dir);
        let settings: Settings = std::fs::read_to_string(data_dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let (tx, _) = broadcast::channel(512);

        let mut tasks = HashMap::new();
        let mut max_id = 0;
        if let Ok(txt) = std::fs::read_to_string(data_dir.join("state.json")) {
            if let Ok(recs) = serde_json::from_str::<Vec<Record>>(&txt) {
                for r in recs {
                    let mut info = r.info;
                    // Whatever was running when the app closed is paused now.
                    if matches!(info.status, TaskStatus::Running | TaskStatus::Queued) {
                        info.status = TaskStatus::Paused;
                    }
                    info.speed = 0;
                    info.eta = None;
                    max_id = max_id.max(info.id);
                    tasks.insert(
                        info.id,
                        Entry {
                            info,
                            req: r.req,
                            order: r.order,
                            run: None,
                            last_bytes: 0,
                            last_tick: Instant::now(),
                            switched: false,
                        },
                    );
                }
            }
        }

        let inner = Arc::new(Inner {
            data_dir,
            rt: Handle::current(),
            settings: RwLock::new(settings),
            tasks: Mutex::new(tasks),
            next_id: AtomicU64::new(max_id + 1),
            events: tx,
            services: Mutex::new(Services::default()),
            tool_lock: tokio::sync::Mutex::new(()),
            dirty: AtomicBool::new(false),
            #[cfg(feature = "torrent")]
            torrent: crate::torrent::Engine::default(),
        });
        let m = Manager(inner);
        m.spawn_ticker();
        m
    }

    // -- basics -------------------------------------------------------------

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.0.events.subscribe()
    }

    pub fn data_dir(&self) -> &Path {
        &self.0.data_dir
    }

    pub fn settings(&self) -> Settings {
        self.0.settings.read().unwrap().clone()
    }

    pub(crate) fn emit(&self, ev: Event) {
        let _ = self.0.events.send(ev);
    }

    pub fn list(&self) -> Vec<TaskInfo> {
        let t = self.0.tasks.lock().unwrap();
        let mut v: Vec<(u64, TaskInfo)> = t.values().map(|e| (e.order, e.info.clone())).collect();
        v.sort_by_key(|(o, _)| std::cmp::Reverse(*o));
        v.into_iter().map(|(_, i)| i).collect()
    }

    pub fn set_settings(&self, mut s: Settings) -> anyhow::Result<()> {
        s.connections = s.connections.clamp(1, 64);
        s.max_concurrent = s.max_concurrent.clamp(1, 16);
        if !(s.accent.len() == 7 && s.accent.starts_with('#') && s.accent[1..].chars().all(|c| c.is_ascii_hexdigit())) {
            s.accent = Settings::default().accent;
        }
        if !matches!(s.theme.as_str(), "dark" | "black" | "light") {
            s.theme = "dark".into();
        }
        if !matches!(s.layout.as_str(), "omniget" | "prism") {
            s.layout = "omniget".into();
        }
        s.recent_dirs.truncate(8);
        s.bg_blur = s.bg_blur.min(40);
        s.bg_dim = s.bg_dim.min(90);
        if s.bridge_port < 1024 {
            s.bridge_port = Settings::default().bridge_port;
        }
        std::fs::create_dir_all(&s.download_dir).ok();
        std::fs::write(self.0.data_dir.join("settings.json"), serde_json::to_string_pretty(&s)?)?;
        *self.0.settings.write().unwrap() = s;
        self.restart_services();
        self.schedule();
        Ok(())
    }

    /// Remember a save folder (and, optionally, as the folder of a category) without
    /// restarting the background services.
    pub fn remember_dir(&self, category: Option<String>, dir: PathBuf) {
        let snapshot = {
            let mut s = self.0.settings.write().unwrap();
            s.recent_dirs.retain(|d| d != &dir);
            s.recent_dirs.insert(0, dir.clone());
            s.recent_dirs.truncate(8);
            if let Some(c) = category.filter(|c| !c.is_empty()) {
                s.category_dirs.insert(c, dir);
            }
            s.clone()
        };
        if let Ok(j) = serde_json::to_string_pretty(&snapshot) {
            let _ = std::fs::write(self.0.data_dir.join("settings.json"), j);
        }
    }

    pub async fn probe(&self, url: &str, referer: Option<String>) -> Result<crate::probe::ProbeInfo, String> {
        let s = self.settings();
        crate::probe::probe(url, referer, &s.user_agent, &s.proxy).await
    }

    fn persist(&self) {
        let recs: Vec<Record> = {
            let t = self.0.tasks.lock().unwrap();
            t.values()
                .map(|e| Record { info: e.info.clone(), req: e.req.clone(), order: e.order })
                .collect()
        };
        if let Ok(s) = serde_json::to_string(&recs) {
            let tmp = self.0.data_dir.join("state.json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, self.0.data_dir.join("state.json"));
            }
        }
    }

    // -- services (bridge + clipboard) -------------------------------------

    pub fn restart_services(&self) {
        let s = self.settings();
        let mut svc = self.0.services.lock().unwrap();
        if let Some(h) = svc.bridge.take() {
            h.abort();
        }
        if let Some(stop) = svc.clip_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if s.bridge_enabled {
            svc.bridge = Some(crate::bridge::spawn(self.clone(), s.bridge_port));
        }
        if s.clipboard_watch {
            svc.clip_stop = Some(crate::clipboard::spawn(self.clone()));
        }
    }

    pub(crate) fn on_clipboard(&self, url: String) {
        if self.has_active(&url) {
            return;
        }
        if self.settings().clipboard_auto {
            let _ = self.add(AddRequest { url, ..Default::default() });
        } else {
            self.emit(Event::Clipboard { url });
        }
    }

    // -- adding --------------------------------------------------------------

    fn has_active(&self, url: &str) -> bool {
        let t = self.0.tasks.lock().unwrap();
        t.values().any(|e| {
            e.info.url == url && matches!(e.info.status, TaskStatus::Queued | TaskStatus::Running | TaskStatus::Paused)
        })
    }

    pub fn add(&self, req: AddRequest) -> Result<TaskId, String> {
        let url = req.url.trim().to_string();
        let ok = url.starts_with("magnet:?") || url::Url::parse(&url).map(|u| matches!(u.scheme(), "http" | "https")).unwrap_or(false);
        if !ok {
            return Err("Liên kết không hợp lệ (cần http, https hoặc magnet)".into());
        }
        if self.has_active(&url) {
            return Err("Liên kết này đã có trong danh sách".into());
        }
        if !req.redownload {
            // Same link already downloaded and the file is still there → do not fetch it again.
            let done = self.0.tasks.lock().unwrap().values().find_map(|e| {
                (e.info.url == url && e.info.status == TaskStatus::Done)
                    .then(|| e.info.file.clone())
                    .flatten()
                    .filter(|f| f.exists())
            });
            if let Some(f) = done {
                let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                return Err(format!("DONE|{name}"));
            }
        }
        let s = self.settings();
        let kind = req.kind.unwrap_or_else(|| classify(&url));
        #[cfg(not(feature = "torrent"))]
        if kind == TaskKind::Torrent {
            return Err("Bản build này chưa bật torrent (build với --features torrent)".into());
        }
        let connections = req.connections.unwrap_or(s.connections).clamp(1, 64);
        let dir = req.dir.clone().unwrap_or_else(|| s.download_dir.clone());
        let title = req
            .filename
            .clone()
            .or_else(|| if kind == TaskKind::Http { filename_from_url(&url) } else { None })
            .unwrap_or_else(|| url.clone());
        let id = self.0.next_id.fetch_add(1, Ordering::SeqCst);
        let info = TaskInfo {
            id,
            kind,
            url: url.clone(),
            title,
            dir,
            status: if req.paused { TaskStatus::Paused } else { TaskStatus::Queued },
            total: 0,
            downloaded: 0,
            speed: 0,
            eta: None,
            connections,
            error: None,
            file: None,
            created_at: now_secs(),
            note: req.note.clone().filter(|n| !n.trim().is_empty()),
        };
        let mut req = req;
        req.url = url;
        let snapshot = info.clone();
        self.0.tasks.lock().unwrap().insert(
            id,
            Entry {
                info,
                req,
                order: id,
                run: None,
                last_bytes: 0,
                last_tick: Instant::now(),
                switched: false,
            },
        );
        self.emit(Event::Task(snapshot));
        self.persist();
        self.schedule();
        Ok(id)
    }

    // -- controls --------------------------------------------------------------

    pub fn pause(&self, id: TaskId) {
        let snap = {
            let mut t = self.0.tasks.lock().unwrap();
            let Some(e) = t.get_mut(&id) else { return };
            match e.info.status {
                TaskStatus::Running => {
                    // Status first: the finishing task must see "paused", not "error".
                    e.info.status = TaskStatus::Paused;
                    if let Some(r) = &e.run {
                        r.cancel.cancel();
                    }
                }
                TaskStatus::Queued => e.info.status = TaskStatus::Paused,
                _ => return,
            }
            e.info.speed = 0;
            e.info.eta = None;
            e.info.clone()
        };
        self.emit(Event::Task(snap));
        self.persist();
        self.schedule();
    }

    pub fn resume(&self, id: TaskId) {
        let snap = {
            let mut t = self.0.tasks.lock().unwrap();
            let Some(e) = t.get_mut(&id) else { return };
            if !matches!(e.info.status, TaskStatus::Paused | TaskStatus::Error) {
                return;
            }
            e.info.status = TaskStatus::Queued;
            e.info.error = None;
            e.info.clone()
        };
        self.emit(Event::Task(snap));
        self.persist();
        self.schedule();
    }

    pub fn pause_all(&self) {
        let ids: Vec<TaskId> = self.list().into_iter().map(|i| i.id).collect();
        for id in ids {
            self.pause(id);
        }
    }

    pub fn resume_all(&self) {
        let ids: Vec<TaskId> = self.list().into_iter().map(|i| i.id).collect();
        for id in ids.into_iter().rev() {
            self.resume(id);
        }
    }

    /// Remove a task. `delete_files` also deletes the downloaded file (or the
    /// partial data of an unfinished one).
    pub fn remove(&self, id: TaskId, delete_files: bool) {
        let removed = self.0.tasks.lock().unwrap().remove(&id);
        let Some(e) = removed else { return };
        if let Some(r) = &e.run {
            r.cancel.cancel();
        }
        let delete = delete_files || e.info.status != TaskStatus::Done;
        if let (true, Some(f)) = (delete, e.info.file.clone()) {
            if e.info.kind == TaskKind::Http {
                let (part, meta) = (part_path(&f), meta_path(&f));
                // Give the workers a moment to release the handle (Windows).
                self.0.rt.spawn(async move {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    let _ = tokio::fs::remove_file(&part).await;
                    let _ = tokio::fs::remove_file(&meta).await;
                    if delete_files {
                        let _ = tokio::fs::remove_file(&f).await;
                    }
                });
            } else if delete_files && e.info.status == TaskStatus::Done {
                let f2 = f.clone();
                self.0.rt.spawn(async move {
                    let _ = tokio::fs::remove_file(f2).await;
                });
            }
        }
        self.emit(Event::Removed { id });
        self.persist();
        self.schedule();
    }

    /// Cancel everything that is not finished (partial data is deleted).
    pub fn cancel_all(&self) {
        let ids: Vec<TaskId> = self.list().into_iter().filter(|i| i.status != TaskStatus::Done).map(|i| i.id).collect();
        for id in ids {
            self.remove(id, false);
        }
    }

    /// Empty the whole list. Finished files stay on disk.
    pub fn remove_all(&self) {
        for id in self.list().into_iter().map(|i| i.id).collect::<Vec<_>>() {
            self.remove(id, false);
        }
    }

    pub fn clear_finished(&self) {
        let ids: Vec<TaskId> = self
            .list()
            .into_iter()
            .filter(|i| matches!(i.status, TaskStatus::Done))
            .map(|i| i.id)
            .collect();
        for id in ids {
            self.remove(id, false);
        }
    }

    // -- scheduler -------------------------------------------------------------

    pub(crate) fn schedule(&self) {
        let max = self.settings().max_concurrent.max(1);
        let to_start: Vec<TaskId> = {
            let mut t = self.0.tasks.lock().unwrap();
            let running = t.values().filter(|e| e.info.status == TaskStatus::Running).count();
            let mut queued: Vec<(u64, TaskId)> = t
                .values()
                .filter(|e| e.info.status == TaskStatus::Queued)
                .map(|e| (e.order, e.info.id))
                .collect();
            queued.sort();
            let ids: Vec<TaskId> = queued.into_iter().take(max.saturating_sub(running)).map(|(_, id)| id).collect();
            for id in &ids {
                if let Some(e) = t.get_mut(id) {
                    e.info.status = TaskStatus::Running;
                    e.info.error = None;
                }
            }
            ids
        };
        for id in to_start {
            self.start(id);
        }
    }

    fn start(&self, id: TaskId) {
        let settings = self.settings();
        let (kind, info, req, cancel, prog) = {
            let mut t = self.0.tasks.lock().unwrap();
            let Some(e) = t.get_mut(&id) else { return };
            let cancel = CancellationToken::new();
            let prog = match e.info.kind {
                TaskKind::Http => RunProg::Http(Arc::new(http_dl::Progress::default())),
                TaskKind::Media => RunProg::Media(Arc::new(MediaProgress::default())),
                #[cfg(feature = "torrent")]
                TaskKind::Torrent => RunProg::Torrent(Arc::new(crate::torrent::TorrentProgress::default())),
                #[cfg(not(feature = "torrent"))]
                TaskKind::Torrent => RunProg::Media(Arc::new(MediaProgress::default())),
            };
            let p2 = match &prog {
                RunProg::Http(p) => RunProg::Http(p.clone()),
                RunProg::Media(p) => RunProg::Media(p.clone()),
                #[cfg(feature = "torrent")]
                RunProg::Torrent(p) => RunProg::Torrent(p.clone()),
            };
            e.run = Some(Run { cancel: cancel.clone(), prog });
            e.last_bytes = e.info.downloaded;
            e.last_tick = Instant::now();
            (e.info.kind, e.info.clone(), e.req.clone(), cancel, p2)
        };
        self.emit(Event::Task(info.clone()));

        let this = self.clone();
        self.0.rt.spawn(async move {
            let res: Result<PathBuf, DlError> = match (kind, prog) {
                (TaskKind::Http, RunProg::Http(p)) => {
                    let filename = info
                        .file
                        .as_ref()
                        .and_then(|f| f.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .or_else(|| req.filename.clone());
                    let params = HttpParams {
                        url: info.url.clone(),
                        dir: info.dir.clone(),
                        filename,
                        headers: build_headers(&req),
                        connections: info.connections,
                        proxy: settings.proxy.clone(),
                        user_agent: req.user_agent.clone().unwrap_or_else(|| settings.user_agent.clone()),
                        force: req.kind == Some(TaskKind::Http),
                    };
                    http_dl::run(params, p, cancel).await
                }
                (TaskKind::Media, RunProg::Media(p)) => this.run_media(&info, &req, &settings, p, cancel).await,
                #[cfg(feature = "torrent")]
                (TaskKind::Torrent, RunProg::Torrent(p)) => crate::torrent::run(&this, &info, &settings, p, cancel).await,
                _ => Err(DlError::msg("loại tác vụ không được hỗ trợ")),
            };
            this.finish(id, res);
        });
    }

    async fn ensure_ytdlp(&self, settings: &Settings) -> Result<PathBuf, DlError> {
        let _g = self.0.tool_lock.lock().await;
        let path = ytdlp::ytdlp_path(settings, &self.0.data_dir);
        if ytdlp::ytdlp_version(&path).await.is_some() {
            return Ok(path);
        }
        self.emit(Event::Tool { name: "yt-dlp".into(), message: "Đang tải yt-dlp…".into(), done: false });
        let r = ytdlp::install_ytdlp(settings, &self.0.data_dir).await;
        match &r {
            Ok(_) => self.emit(Event::Tool { name: "yt-dlp".into(), message: "Đã cài yt-dlp".into(), done: true }),
            Err(e) => self.emit(Event::Tool { name: "yt-dlp".into(), message: e.to_string(), done: true }),
        }
        r
    }

    async fn run_media(
        &self,
        info: &TaskInfo,
        req: &AddRequest,
        settings: &Settings,
        prog: Arc<MediaProgress>,
        cancel: CancellationToken,
    ) -> Result<PathBuf, DlError> {
        let ytdlp = self.ensure_ytdlp(settings).await?;
        let ffmpeg = ytdlp::ffmpeg_path(settings, &self.0.data_dir).await;
        let params = MediaParams {
            url: info.url.clone(),
            dir: info.dir.clone(),
            quality: req.quality.clone().unwrap_or_else(|| "best".into()),
            connections: info.connections,
            proxy: settings.proxy.clone(),
            user_agent: req.user_agent.clone().unwrap_or_else(|| settings.user_agent.clone()),
            referer: req.referer.clone(),
            cookies: req.cookies.clone(),
            ytdlp,
            ffmpeg,
        };
        ytdlp::download(params, prog, cancel).await
    }

    fn finish(&self, id: TaskId, res: Result<PathBuf, DlError>) {
        let snap = {
            let mut t = self.0.tasks.lock().unwrap();
            let Some(e) = t.get_mut(&id) else { return };
            sync_progress(e, 0.0);
            e.run = None;
            e.info.speed = 0;
            e.info.eta = None;
            match res {
                Ok(path) => {
                    e.info.status = TaskStatus::Done;
                    e.info.error = None;
                    if let Some(n) = path.file_name() {
                        e.info.title = n.to_string_lossy().to_string();
                    }
                    e.info.file = Some(path);
                    if e.info.total == 0 || e.info.total < e.info.downloaded {
                        e.info.total = e.info.downloaded;
                    } else {
                        e.info.downloaded = e.info.total;
                    }
                }
                Err(DlError::Cancelled) => {
                    if e.info.status == TaskStatus::Running {
                        e.info.status = TaskStatus::Paused;
                    }
                }
                Err(DlError::LooksLikeWebPage) if e.info.kind == TaskKind::Http && !e.switched => {
                    // A page, not a file → let yt-dlp try to find the media.
                    e.switched = true;
                    e.info.kind = TaskKind::Media;
                    e.info.file = None;
                    e.info.status = TaskStatus::Queued;
                }
                Err(err) => {
                    e.info.status = TaskStatus::Error;
                    e.info.error = Some(err.to_string());
                }
            }
            e.info.clone()
        };
        self.emit(Event::Task(snap));
        self.persist();
        self.schedule();
    }

    // -- progress ticker -------------------------------------------------------

    fn spawn_ticker(&self) {
        let this = self.clone();
        self.0.rt.spawn(async move {
            let mut n: u64 = 0;
            let mut iv = tokio::time::interval(Duration::from_millis(500));
            loop {
                iv.tick().await;
                n += 1;
                let snaps: Vec<TaskInfo> = {
                    let mut t = this.0.tasks.lock().unwrap();
                    let mut v = Vec::new();
                    for e in t.values_mut() {
                        if e.info.status == TaskStatus::Running && e.run.is_some() {
                            let dt = e.last_tick.elapsed().as_secs_f64();
                            e.last_tick = Instant::now();
                            sync_progress(e, dt);
                            v.push(e.info.clone());
                        }
                    }
                    v
                };
                if !snaps.is_empty() {
                    this.0.dirty.store(true, Ordering::Relaxed);
                }
                for s in snaps {
                    this.emit(Event::Task(s));
                }
                if n % 20 == 0 && this.0.dirty.swap(false, Ordering::Relaxed) {
                    this.persist();
                }
            }
        });
    }

    // -- helpers exposed to the UI ----------------------------------------------

    pub async fn analyze_playlist(&self, url: &str) -> Result<ytdlp::PlaylistInfo, String> {
        let s = self.settings();
        let ytdlp = self.ensure_ytdlp(&s).await.map_err(|e| e.to_string())?;
        let p = MediaParams {
            url: url.to_string(),
            proxy: s.proxy.clone(),
            user_agent: s.user_agent.clone(),
            ytdlp,
            ..Default::default()
        };
        let mut info = ytdlp::list_playlist(&p).await.map_err(|e| e.to_string())?;
        info.folder = s.download_dir.join(crate::util::sanitize_filename(&info.title));
        Ok(info)
    }

    pub async fn analyze(&self, url: &str, req: &AddRequest) -> Result<MediaInfo, String> {
        let s = self.settings();
        let ytdlp = self.ensure_ytdlp(&s).await.map_err(|e| e.to_string())?;
        let p = MediaParams {
            url: url.to_string(),
            proxy: s.proxy.clone(),
            user_agent: req.user_agent.clone().unwrap_or_else(|| s.user_agent.clone()),
            referer: req.referer.clone(),
            cookies: req.cookies.clone(),
            ytdlp,
            ..Default::default()
        };
        ytdlp::analyze(&p).await.map_err(|e| e.to_string())
    }

    pub async fn tools_status(&self) -> serde_json::Value {
        let s = self.settings();
        let y = ytdlp::ytdlp_path(&s, &self.0.data_dir);
        let ver = ytdlp::ytdlp_version(&y).await;
        let ff = ytdlp::ffmpeg_path(&s, &self.0.data_dir).await;
        serde_json::json!({
            "ytdlp": ver,
            "ffmpeg": ff.is_some(),
            "ytdlp_path": ytdlp::describe(&y),
            "ffmpeg_path": ff.as_deref().map(ytdlp::describe),
            "torrent": cfg!(feature = "torrent"),
            "bridge_port": s.bridge_port,
            "version": env!("CARGO_PKG_VERSION"),
        })
    }

    pub async fn install_ytdlp(&self) -> Result<String, String> {
        let s = self.settings();
        let _g = self.0.tool_lock.lock().await;
        let path = ytdlp::ytdlp_path(&s, &self.0.data_dir);
        // Already present → self-update, otherwise fresh install.
        if ytdlp::ytdlp_version(&path).await.is_some() && path.starts_with(ytdlp::bin_dir(&self.0.data_dir)) {
            return ytdlp::update_ytdlp(&path).await.map_err(|e| e.to_string());
        }
        ytdlp::install_ytdlp(&s, &self.0.data_dir)
            .await
            .map(|_| "Đã cài yt-dlp".to_string())
            .map_err(|e| e.to_string())
    }

    pub async fn install_ffmpeg(&self) -> Result<String, String> {
        let s = self.settings();
        self.emit(Event::Tool { name: "ffmpeg".into(), message: "Đang tải FFmpeg (khá nặng)…".into(), done: false });
        let r = ytdlp::install_ffmpeg(&s, &self.0.data_dir).await;
        let msg = match &r {
            Ok(_) => "Đã cài FFmpeg".to_string(),
            Err(e) => e.to_string(),
        };
        self.emit(Event::Tool { name: "ffmpeg".into(), message: msg.clone(), done: true });
        r.map(|_| msg).map_err(|e| e.to_string())
    }
}

fn build_headers(req: &AddRequest) -> Vec<(String, String)> {
    let mut h = Vec::new();
    if let Some(r) = req.referer.as_deref().filter(|s| !s.is_empty()) {
        h.push(("Referer".to_string(), r.to_string()));
    }
    if let Some(c) = req.cookies.as_deref().filter(|s| !s.is_empty()) {
        h.push(("Cookie".to_string(), c.to_string()));
    }
    h
}

/// Copy live counters into the task snapshot and smooth the speed.
fn sync_progress(e: &mut Entry, dt: f64) {
    let Some(run) = &e.run else { return };
    match &run.prog {
        RunProg::Http(p) => {
            e.info.downloaded = p.downloaded.load(Ordering::Relaxed);
            e.info.total = p.total.load(Ordering::Relaxed);
            if let Some(f) = p.file.lock().unwrap().clone() {
                if let Some(n) = f.file_name() {
                    e.info.title = n.to_string_lossy().to_string();
                }
                e.info.file = Some(f);
            }
            smooth_speed(e, dt);
        }
        RunProg::Media(p) => {
            e.info.downloaded = p.downloaded.load(Ordering::Relaxed);
            e.info.total = p.total.load(Ordering::Relaxed);
            if let Some(t) = p.title.lock().unwrap().clone() {
                e.info.title = t;
            }
            e.info.speed = p.speed.load(Ordering::Relaxed);
            let eta = p.eta.load(Ordering::Relaxed);
            e.info.eta = if eta == UNKNOWN { None } else { Some(eta) };
        }
        #[cfg(feature = "torrent")]
        RunProg::Torrent(p) => {
            e.info.downloaded = p.downloaded.load(Ordering::Relaxed);
            e.info.total = p.total.load(Ordering::Relaxed);
            e.info.speed = p.speed.load(Ordering::Relaxed);
            if let Some(t) = p.title.lock().unwrap().clone() {
                e.info.title = t;
            }
            e.info.eta = eta(e.info.total, e.info.downloaded, e.info.speed);
        }
    }
}

fn smooth_speed(e: &mut Entry, dt: f64) {
    if dt > 0.05 {
        let delta = e.info.downloaded.saturating_sub(e.last_bytes) as f64;
        let inst = delta / dt;
        let prev = e.info.speed as f64;
        let sp = if prev == 0.0 { inst } else { prev * 0.7 + inst * 0.3 };
        e.info.speed = sp as u64;
        e.last_bytes = e.info.downloaded;
    }
    e.info.eta = eta(e.info.total, e.info.downloaded, e.info.speed);
}
