//! Multi-connection HTTP downloader (IDM-style).
//!
//! * The file is cut into many chunks; N workers pull chunks from a shared
//!   queue (work stealing), so a slow connection never holds the others back.
//! * Every worker has its own TCP connection (HTTP/1.1 is forced on purpose:
//!   HTTP/2 would multiplex all requests onto one connection and defeat the
//!   point of splitting).
//! * Progress is stored in `<file>.part.json`, so a paused / crashed download
//!   resumes by skipping completed chunks.
//! * A failed chunk is retried with exponential backoff, continuing from the
//!   byte where it stopped.

use crate::types::DlError;
use crate::util::*;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT_ENCODING, CONTENT_DISPOSITION, CONTENT_RANGE, CONTENT_TYPE, ETAG, RANGE};
use reqwest::{Client, RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

const MIN_MULTI_SIZE: u64 = 1024 * 1024;
const MIN_CHUNK: u64 = 512 * 1024;
const MAX_CHUNK: u64 = 32 * 1024 * 1024;
const WRITE_BUF: usize = 256 * 1024;
const MAX_RETRIES: u32 = 8;

#[derive(Clone)]
pub struct HttpParams {
    pub url: String,
    pub dir: PathBuf,
    /// File name decided earlier (resume) or requested by the caller.
    pub filename: Option<String>,
    pub headers: Vec<(String, String)>,
    pub connections: usize,
    pub proxy: Option<String>,
    pub user_agent: String,
    /// Download even when the server answers with an HTML page.
    pub force: bool,
}

/// Shared, lock-free progress counters read by the manager every tick.
#[derive(Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub downloaded: AtomicU64,
    pub conns: AtomicUsize,
    pub file: Mutex<Option<PathBuf>>,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    total: u64,
    chunk: u64,
    etag: Option<String>,
    done: Vec<bool>,
}

struct Probe {
    total: Option<u64>,
    ranges: bool,
    name: Option<String>,
    final_url: String,
    etag: Option<String>,
    is_html: bool,
}

pub fn build_client(proxy: &Option<String>, ua: &str, conns: usize) -> Result<Client, DlError> {
    let mut b = Client::builder()
        .user_agent(ua)
        .http1_only()
        .redirect(reqwest::redirect::Policy::limited(10))
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .pool_max_idle_per_host(conns.max(1));
    if let Some(p) = proxy.as_deref().filter(|s| !s.trim().is_empty()) {
        b = b.proxy(reqwest::Proxy::all(p)?);
    }
    Ok(b.build()?)
}

fn apply(mut rb: RequestBuilder, headers: &[(String, String)]) -> RequestBuilder {
    for (k, v) in headers {
        rb = rb.header(k.as_str(), v.as_str());
    }
    rb.header(ACCEPT_ENCODING, "identity")
}

/// When we talk straight to the post-redirect URL on another host, the
/// cookies / credentials meant for the original host must not follow.
fn headers_for(original: &str, target: &str, headers: &[(String, String)]) -> Vec<(String, String)> {
    let host = |u: &str| url::Url::parse(u).ok().and_then(|u| u.host_str().map(str::to_owned));
    if host(original) == host(target) {
        return headers.to_vec();
    }
    headers
        .iter()
        .filter(|(k, _)| {
            let k = k.to_ascii_lowercase();
            k != "cookie" && k != "authorization"
        })
        .cloned()
        .collect()
}

async fn probe(client: &Client, p: &HttpParams) -> Result<Probe, DlError> {
    let resp = apply(client.get(&p.url), &p.headers)
        .header(RANGE, "bytes=0-0")
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() && status != StatusCode::RANGE_NOT_SATISFIABLE {
        return Err(DlError::msg(format!("Máy chủ trả về HTTP {}", status.as_u16())));
    }
    let h = resp.headers().clone();
    let final_url = resp.url().to_string();

    let (total, ranges) = if status == StatusCode::PARTIAL_CONTENT {
        let t = h
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|s| s.trim().parse::<u64>().ok());
        (t, t.is_some())
    } else if status == StatusCode::RANGE_NOT_SATISFIABLE {
        (Some(0), false)
    } else {
        (resp.content_length(), false)
    };

    let disp = h
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let ctype = h
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_attachment = disp
        .as_deref()
        .map(|d| d.to_ascii_lowercase().contains("attachment"))
        .unwrap_or(false);
    let name = disp
        .as_deref()
        .and_then(filename_from_disposition)
        .or_else(|| filename_from_url(&final_url))
        .or_else(|| filename_from_url(&p.url));

    Ok(Probe {
        total,
        ranges,
        name,
        final_url,
        etag: h.get(ETAG).and_then(|v| v.to_str().ok()).map(str::to_owned),
        is_html: ctype.starts_with("text/html") && !is_attachment,
    })
}

fn choose_chunk(total: u64, conns: usize) -> u64 {
    (total / (conns as u64 * 4).max(1)).clamp(MIN_CHUNK, MAX_CHUNK)
}

fn chunk_range(idx: usize, chunk: u64, total: u64) -> (u64, u64) {
    let start = idx as u64 * chunk;
    (start, (start + chunk).min(total) - 1)
}

fn free_name(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let p = Path::new(&name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(name.clone());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 1..10_000 {
        let c = dir.join(format!("{stem} ({i}){ext}"));
        if !c.exists() {
            return c;
        }
    }
    path.to_path_buf()
}

/// Download `p.url` into `p.dir`. Returns the final path.
pub async fn run(p: HttpParams, prog: Arc<Progress>, cancel: CancellationToken) -> Result<PathBuf, DlError> {
    let conns = p.connections.clamp(1, 64);
    tokio::fs::create_dir_all(&p.dir).await?;
    let client = build_client(&p.proxy, &p.user_agent, conns)?;

    let pr = tokio::select! {
        r = probe(&client, &p) => r?,
        _ = cancel.cancelled() => return Err(DlError::Cancelled),
    };
    if pr.is_html && !p.force {
        return Err(DlError::LooksLikeWebPage);
    }

    let final_path = match &p.filename {
        Some(n) => {
            let fp = p.dir.join(sanitize_filename(n));
            if part_path(&fp).exists() || meta_path(&fp).exists() {
                fp // resume
            } else {
                unique_path(&p.dir, &sanitize_filename(n))
            }
        }
        None => unique_path(
            &p.dir,
            &pr.name.clone().unwrap_or_else(|| "download".to_string()),
        ),
    };
    *prog.file.lock().unwrap() = Some(final_path.clone());

    let total = pr.total.unwrap_or(0);
    prog.total.store(total, Ordering::Relaxed);

    let url = pr.final_url.clone();
    let headers = headers_for(&p.url, &url, &p.headers);

    if pr.ranges && total >= MIN_MULTI_SIZE && conns > 1 {
        multi(&client, &url, &headers, &pr, &final_path, total, conns, &prog, &cancel).await?;
    } else {
        single(&client, &url, &headers, &final_path, &prog, &cancel).await?;
    }
    Ok(final_path)
}

// ---------------------------------------------------------------------------
// Single connection (no range support, tiny file or user asked for 1)
// ---------------------------------------------------------------------------

async fn single(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
    final_path: &Path,
    prog: &Progress,
    cancel: &CancellationToken,
) -> Result<(), DlError> {
    let part = part_path(final_path);
    let mut last_err = DlError::msg("không rõ lỗi");
    for attempt in 0..3u32 {
        if attempt > 0 {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(2 * attempt as u64)) => {},
                _ = cancel.cancelled() => return Err(DlError::Cancelled),
            }
        }
        prog.downloaded.store(0, Ordering::Relaxed);
        match single_once(client, url, headers, &part, prog, cancel).await {
            Ok(()) => {
                let dest = free_name(final_path);
                tokio::fs::rename(&part, &dest).await?;
                *prog.file.lock().unwrap() = Some(dest);
                return Ok(());
            }
            Err(DlError::Cancelled) => return Err(DlError::Cancelled),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

async fn single_once(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
    part: &Path,
    prog: &Progress,
    cancel: &CancellationToken,
) -> Result<(), DlError> {
    prog.conns.store(1, Ordering::Relaxed);
    let resp = apply(client.get(url), headers).send().await?;
    if !resp.status().is_success() {
        return Err(DlError::msg(format!("Máy chủ trả về HTTP {}", resp.status().as_u16())));
    }
    let expected = resp.content_length().unwrap_or(0);
    if expected > 0 {
        prog.total.store(expected, Ordering::Relaxed);
    }
    let mut f = tokio::fs::File::create(part).await?;
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::with_capacity(WRITE_BUF);
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(DlError::Cancelled),
            item = stream.next() => match item {
                Some(Ok(b)) => {
                    prog.downloaded.fetch_add(b.len() as u64, Ordering::Relaxed);
                    buf.extend_from_slice(&b);
                    if buf.len() >= WRITE_BUF {
                        f.write_all(&buf).await?;
                        buf.clear();
                    }
                }
                Some(Err(e)) => return Err(e.into()),
                None => break,
            }
        }
    }
    f.write_all(&buf).await?;
    f.flush().await?;
    let got = prog.downloaded.load(Ordering::Relaxed);
    if expected > 0 && got != expected {
        return Err(DlError::msg(format!("Tải thiếu dữ liệu ({got}/{expected} byte)")));
    }
    prog.total.store(got, Ordering::Relaxed);
    Ok(())
}

// ---------------------------------------------------------------------------
// Multi connection
// ---------------------------------------------------------------------------

struct Shared {
    queue: Mutex<VecDeque<usize>>,
    done: Mutex<Vec<bool>>,
    dirty: AtomicBool,
}

async fn save_meta(path: &Path, total: u64, chunk: u64, etag: &Option<String>, shared: &Shared) {
    let done = shared.done.lock().unwrap().clone();
    let m = Meta { total, chunk, etag: etag.clone(), done };
    if let Ok(s) = serde_json::to_string(&m) {
        let _ = tokio::fs::write(path, s).await;
    }
}

#[allow(clippy::too_many_arguments)]
async fn multi(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
    pr: &Probe,
    final_path: &Path,
    total: u64,
    conns: usize,
    prog: &Arc<Progress>,
    cancel: &CancellationToken,
) -> Result<(), DlError> {
    let part = part_path(final_path);
    let meta_p = meta_path(final_path);

    // Try to resume.
    let mut chunk = choose_chunk(total, conns);
    let mut done: Option<Vec<bool>> = None;
    if let (Ok(meta_txt), Ok(md)) = (
        tokio::fs::read_to_string(&meta_p).await,
        tokio::fs::metadata(&part).await,
    ) {
        if let Ok(m) = serde_json::from_str::<Meta>(&meta_txt) {
            let same_etag = match (&m.etag, &pr.etag) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            };
            if m.total == total
                && same_etag
                && m.chunk > 0
                && md.len() == total
                && m.done.len() as u64 == total.div_ceil(m.chunk)
            {
                chunk = m.chunk;
                done = Some(m.done);
            }
        }
    }
    let n = total.div_ceil(chunk) as usize;
    let done = match done {
        Some(d) => d,
        None => {
            let f = tokio::fs::File::create(&part).await?;
            f.set_len(total).await?;
            vec![false; n]
        }
    };

    let already: u64 = (0..n)
        .filter(|i| done[*i])
        .map(|i| {
            let (s, e) = chunk_range(i, chunk, total);
            e - s + 1
        })
        .sum();
    prog.downloaded.store(already, Ordering::Relaxed);

    let queue: VecDeque<usize> = (0..n).filter(|i| !done[*i]).collect();
    let workers = conns.min(queue.len());
    let shared = Arc::new(Shared {
        queue: Mutex::new(queue),
        done: Mutex::new(done),
        dirty: AtomicBool::new(true),
    });
    prog.conns.store(workers, Ordering::Relaxed);

    let local = cancel.child_token();
    let mut set: JoinSet<Result<(), DlError>> = JoinSet::new();
    for _ in 0..workers {
        let (client, url, headers, part) = (client.clone(), url.to_string(), headers.to_vec(), part.clone());
        let (shared, prog, local) = (shared.clone(), prog.clone(), local.clone());
        set.spawn(async move { worker(client, url, headers, part, chunk, total, shared, prog, local).await });
    }

    // Periodically persist which chunks are done.
    let saver = {
        let (shared, meta_p, etag, stop) = (shared.clone(), meta_p.clone(), pr.etag.clone(), local.clone());
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {
                        if shared.dirty.swap(false, Ordering::Relaxed) {
                            save_meta(&meta_p, total, chunk, &etag, &shared).await;
                        }
                    }
                }
            }
        })
    };

    let mut result: Result<(), DlError> = Ok(());
    while let Some(r) = set.join_next().await {
        let err = match r {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e),
            Err(j) => Some(DlError::msg(j.to_string())),
        };
        if let Some(e) = err {
            if result.is_ok() {
                result = Err(e);
            }
            local.cancel();
        }
    }
    local.cancel();
    let _ = saver.await;
    prog.conns.store(0, Ordering::Relaxed);

    // Always leave an up-to-date meta file behind (pause / error → resume).
    save_meta(&meta_p, total, chunk, &pr.etag, &shared).await;
    result?;

    if !shared.done.lock().unwrap().iter().all(|d| *d) {
        return Err(DlError::msg("Tải chưa đủ các phần"));
    }
    {
        let f = tokio::fs::OpenOptions::new().write(true).open(&part).await?;
        f.sync_all().await?;
    }
    let dest = free_name(final_path);
    tokio::fs::rename(&part, &dest).await?;
    let _ = tokio::fs::remove_file(&meta_p).await;
    *prog.file.lock().unwrap() = Some(dest);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn worker(
    client: Client,
    url: String,
    headers: Vec<(String, String)>,
    part: PathBuf,
    chunk: u64,
    total: u64,
    shared: Arc<Shared>,
    prog: Arc<Progress>,
    cancel: CancellationToken,
) -> Result<(), DlError> {
    let mut file = tokio::fs::OpenOptions::new().write(true).open(&part).await?;
    loop {
        if cancel.is_cancelled() {
            return Err(DlError::Cancelled);
        }
        let idx = shared.queue.lock().unwrap().pop_front();
        let Some(idx) = idx else { return Ok(()) };
        let (start, end) = chunk_range(idx, chunk, total);
        fetch_range(&client, &url, &headers, &mut file, start, end, &prog, &cancel).await?;
        shared.done.lock().unwrap()[idx] = true;
        shared.dirty.store(true, Ordering::Relaxed);
    }
}

#[allow(clippy::too_many_arguments)]
async fn fetch_range(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
    file: &mut tokio::fs::File,
    start: u64,
    end: u64,
    prog: &Progress,
    cancel: &CancellationToken,
) -> Result<(), DlError> {
    let mut pos = start;
    let mut attempts = 0u32;
    while pos <= end {
        let before = pos;
        match stream_range(client, url, headers, file, &mut pos, end, prog, cancel).await {
            Ok(()) => {}
            Err(DlError::Cancelled) => return Err(DlError::Cancelled),
            Err(e) => {
                if pos > before {
                    attempts = 0; // made progress, don't punish
                }
                attempts += 1;
                if attempts > MAX_RETRIES {
                    return Err(e);
                }
                let wait = Duration::from_millis((400u64 << attempts.min(5)).min(8000));
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {},
                    _ = cancel.cancelled() => return Err(DlError::Cancelled),
                }
            }
        }
    }
    Ok(())
}

async fn flush(file: &mut tokio::fs::File, buf: &mut Vec<u8>, buf_start: &mut u64, pos: &mut u64) -> Result<(), DlError> {
    if buf.is_empty() {
        return Ok(());
    }
    file.seek(SeekFrom::Start(*buf_start)).await?;
    file.write_all(buf).await?;
    *buf_start += buf.len() as u64;
    *pos = *buf_start;
    buf.clear();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn stream_range(
    client: &Client,
    url: &str,
    headers: &[(String, String)],
    file: &mut tokio::fs::File,
    pos: &mut u64,
    end: u64,
    prog: &Progress,
    cancel: &CancellationToken,
) -> Result<(), DlError> {
    let resp = tokio::select! {
        r = apply(client.get(url), headers).header(RANGE, format!("bytes={}-{}", *pos, end)).send() => r?,
        _ = cancel.cancelled() => return Err(DlError::Cancelled),
    };
    let st = resp.status();
    if st != StatusCode::PARTIAL_CONTENT {
        return Err(DlError::msg(format!("Máy chủ trả về HTTP {} khi xin một đoạn", st.as_u16())));
    }
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::with_capacity(WRITE_BUF);
    let mut buf_start = *pos;
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(DlError::Cancelled),
            item = stream.next() => match item {
                Some(Ok(bytes)) => {
                    let have = buf_start + buf.len() as u64;
                    let remaining = (end + 1).saturating_sub(have);
                    let take = (bytes.len() as u64).min(remaining) as usize;
                    buf.extend_from_slice(&bytes[..take]);
                    prog.downloaded.fetch_add(take as u64, Ordering::Relaxed);
                    if buf.len() >= WRITE_BUF {
                        flush(file, &mut buf, &mut buf_start, pos).await?;
                    }
                    if buf_start + buf.len() as u64 > end {
                        break;
                    }
                }
                Some(Err(e)) => {
                    let _ = flush(file, &mut buf, &mut buf_start, pos).await;
                    return Err(e.into());
                }
                None => break,
            }
        }
    }
    flush(file, &mut buf, &mut buf_start, pos).await?;
    if *pos <= end {
        return Err(DlError::msg("Kết nối bị ngắt sớm"));
    }
    Ok(())
}
