//! Look at a link before downloading it: file name, size, resume support, type.

use crate::http_dl::build_client;
use crate::types::TaskKind;
use crate::util::{classify, filename_from_disposition, filename_from_url};
use reqwest::header::{ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE, REFERER};
use serde::Serialize;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct ProbeInfo {
    /// `http` | `media` | `torrent`
    pub kind: String,
    pub name: String,
    pub size: Option<u64>,
    pub resumable: bool,
    pub mime: Option<String>,
    pub host: String,
    pub final_url: String,
}

pub async fn probe(url: &str, referer: Option<String>, ua: &str, proxy: &Option<String>) -> Result<ProbeInfo, String> {
    let url = url.trim();
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.to_string())).unwrap_or_default();
    let kind = classify(url);
    if kind != TaskKind::Http {
        let k = if kind == TaskKind::Torrent { "torrent" } else { "media" };
        return Ok(ProbeInfo { kind: k.into(), name: String::new(), size: None, resumable: false, mime: None, host, final_url: url.into() });
    }
    let client = build_client(proxy, ua, 1).map_err(|e| e.to_string())?;
    let mut rb = client.get(url).header(RANGE, "bytes=0-0").header(ACCEPT_ENCODING, "identity").timeout(Duration::from_secs(15));
    if let Some(r) = referer.as_deref().filter(|r| !r.is_empty()) {
        rb = rb.header(REFERER, r);
    }
    let resp = rb.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let h = resp.headers();
    let partial = status.as_u16() == 206;
    let size = if partial {
        h.get(CONTENT_RANGE).and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit('/').next()).and_then(|v| v.parse::<u64>().ok())
    } else {
        h.get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok())
    };
    let resumable = partial || h.get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()).map(|v| v.eq_ignore_ascii_case("bytes")).unwrap_or(false);
    let mime = h.get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(|v| v.split(';').next().unwrap_or("").trim().to_string()).filter(|v| !v.is_empty());
    let final_url = resp.url().to_string();
    let name = h
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(filename_from_disposition)
        .or_else(|| filename_from_url(&final_url))
        .or_else(|| filename_from_url(url))
        .unwrap_or_default();
    Ok(ProbeInfo { kind: "http".into(), name, size, resumable, mime, host, final_url })
}
