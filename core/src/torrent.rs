//! Torrent / magnet support on top of `librqbit` (pure Rust BitTorrent client).
//! Enabled with `--features torrent`.
//!
//! A finished torrent is removed from the session (files stay on disk), so the
//! app does not keep seeding in the background. Pausing does the same and
//! resuming re-adds it; librqbit re-checks the pieces that are already there.

use crate::manager::Manager;
use crate::types::*;
use librqbit::api::TorrentIdOrHash;
use librqbit::{AddTorrent, AddTorrentOptions, Session};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Default)]
pub struct TorrentProgress {
    pub total: AtomicU64,
    pub downloaded: AtomicU64,
    pub speed: AtomicU64,
    pub title: Mutex<Option<String>>,
}

#[derive(Default)]
pub struct Engine {
    session: tokio::sync::Mutex<Option<Arc<Session>>>,
}

impl Engine {
    async fn get(&self, s: &Settings) -> Result<Arc<Session>, DlError> {
        let mut g = self.session.lock().await;
        if let Some(sess) = g.as_ref() {
            return Ok(sess.clone());
        }
        let sess = Session::new(s.download_dir.clone())
            .await
            .map_err(|e| DlError::msg(format!("Không khởi tạo được torrent: {e}")))?;
        *g = Some(sess.clone());
        Ok(sess)
    }
}

pub async fn run(
    m: &Manager,
    info: &TaskInfo,
    settings: &Settings,
    prog: Arc<TorrentProgress>,
    cancel: CancellationToken,
) -> Result<PathBuf, DlError> {
    let session = m.0.torrent.get(settings).await?;
    tokio::fs::create_dir_all(&info.dir).await?;
    let opts = AddTorrentOptions {
        output_folder: Some(info.dir.to_string_lossy().to_string()),
        overwrite: true,
        ..Default::default()
    };
    let resp = tokio::select! {
        r = session.add_torrent(AddTorrent::from_url(info.url.clone()), Some(opts)) => {
            r.map_err(|e| DlError::msg(e.to_string()))?
        }
        _ = cancel.cancelled() => return Err(DlError::Cancelled),
    };
    let handle = resp
        .into_handle()
        .ok_or_else(|| DlError::msg("Không đọc được torrent"))?;
    let id = TorrentIdOrHash::Hash(handle.info_hash());

    let outcome: Result<(), DlError> = loop {
        tokio::select! {
            _ = cancel.cancelled() => break Err(DlError::Cancelled),
            _ = tokio::time::sleep(Duration::from_millis(500)) => {}
        }
        if let Some(n) = handle.name() {
            *prog.title.lock().unwrap() = Some(n);
        }
        let st = handle.stats();
        prog.total.store(st.total_bytes, Ordering::Relaxed);
        prog.downloaded.store(st.progress_bytes, Ordering::Relaxed);
        let bps = st
            .live
            .as_ref()
            .map(|l| (l.download_speed.mbps * 1024.0 * 1024.0) as u64)
            .unwrap_or(0);
        prog.speed.store(bps, Ordering::Relaxed);
        if let Some(e) = st.error {
            break Err(DlError::msg(e));
        }
        if st.finished {
            break Ok(());
        }
    };

    let name = handle.name().unwrap_or_else(|| "torrent".to_string());
    // Keep the files, drop the session entry.
    let _ = session.delete(id, false).await;
    outcome?;
    Ok(info.dir.join(name))
}
