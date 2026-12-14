//! Update check against GitHub Releases (pre-releases included) and download of
//! the matching installer / portable build.

use crate::extension::REPO;
use crate::http_dl::{self, HttpParams};
use crate::types::{DlError, Settings};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    /// Release page, used when the build cannot be replaced automatically.
    pub page_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub notes: String,
}

/// `"v0.2.1-beta"` → `(0, 2, 1)`.
pub fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let core = v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut it = core.split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next().unwrap_or("0").parse().ok()?;
    let c = it.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c))
}

/// Which release file replaces the running build. `os`/`arch` are
/// `"windows"|"linux"` and `"x64"|"x86"|"arm64"`.
pub fn pick_asset<'a>(names: &'a [String], os: &str, arch: &str, portable: bool, appimage: bool) -> Option<&'a String> {
    let want = match (os, portable, appimage) {
        ("windows", true, _) => format!("_{arch}_portable.exe"),
        ("windows", false, _) => format!("_{arch}_setup.exe"),
        ("linux", _, true) => format!("_linux_{arch}.AppImage"),
        _ => return None,
    };
    names.iter().find(|n| n.ends_with(&want))
}

fn running_os() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "linux") { "linux" } else { "other" }
}
fn running_arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" }
    else if cfg!(target_pointer_width = "32") { "x86" }
    else { "x64" }
}

pub async fn check(s: &Settings) -> Result<UpdateInfo, DlError> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let cur = parse_version(&current).unwrap_or((0, 0, 0));
    let mut cb = reqwest::Client::builder().user_agent("RustGet").http1_only();
    if let Some(p) = s.proxy.as_deref().filter(|p| !p.trim().is_empty()) {
        cb = cb.proxy(reqwest::Proxy::all(p).map_err(|e| DlError::msg(e.to_string()))?);
    }
    let client = cb.build().map_err(|e| DlError::msg(e.to_string()))?;
    let releases: serde_json::Value = client
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=15"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| DlError::msg(format!("Không kiểm tra được cập nhật: {e}")))?
        .json()
        .await
        .map_err(|e| DlError::msg(e.to_string()))?;

    let portable = crate::portable::current().is_some();
    let appimage = std::env::var_os("APPIMAGE").is_some();
    // Newest release that already has its files attached (a release whose
    // build is still running has no assets yet and is not offered).
    let mut best: Option<((u32, u32, u32), &serde_json::Value)> = None;
    for r in releases.as_array().into_iter().flatten() {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(v) = r["tag_name"].as_str().and_then(parse_version) else { continue };
        let has_files = r["assets"].as_array().map(|a| !a.is_empty()).unwrap_or(false);
        if !has_files {
            continue;
        }
        if best.map(|(bv, _)| v > bv).unwrap_or(true) {
            best = Some((v, r));
        }
    }
    let Some((v, rel)) = best else {
        return Ok(UpdateInfo { current: current.clone(), latest: current, available: false, page_url: String::new(), asset_name: None, asset_url: None, notes: String::new() });
    };
    let assets: Vec<(String, String)> = rel["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
        .collect();
    let names: Vec<String> = assets.iter().map(|a| a.0.clone()).collect();
    let picked = pick_asset(&names, running_os(), running_arch(), portable, appimage).cloned();
    let asset_url = picked.as_ref().and_then(|n| assets.iter().find(|a| &a.0 == n).map(|a| a.1.clone()));
    Ok(UpdateInfo {
        latest: format!("{}.{}.{}", v.0, v.1, v.2),
        available: v > cur,
        current,
        page_url: rel["html_url"].as_str().unwrap_or("").to_string(),
        asset_name: picked,
        asset_url,
        notes: rel["body"].as_str().unwrap_or("").chars().take(600).collect(),
    })
}

/// Download the update file into `<data>/updates` and return its path.
pub async fn download(s: &Settings, data_dir: &Path, info: &UpdateInfo) -> Result<PathBuf, DlError> {
    let (Some(url), Some(name)) = (&info.asset_url, &info.asset_name) else {
        return Err(DlError::msg("Không có tập tin cập nhật phù hợp, hãy mở trang tải"));
    };
    let dir = data_dir.join("updates");
    let _ = tokio::fs::remove_dir_all(&dir).await;
    http_dl::run(
        HttpParams {
            url: url.clone(),
            dir: dir.clone(),
            filename: Some(name.clone()),
            headers: vec![],
            connections: 8,
            proxy: s.proxy.clone(),
            user_agent: s.user_agent.clone(),
            force: true,
        },
        Arc::new(http_dl::Progress::default()),
        CancellationToken::new(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.2.1"), Some((0, 2, 1)));
        assert_eq!(parse_version("1.0"), Some((1, 0, 0)));
        assert_eq!(parse_version("v0.3.0-beta.1"), Some((0, 3, 0)));
        assert!(parse_version("abc").is_none());
        assert!(parse_version("0.10.0").unwrap() > parse_version("0.9.9").unwrap());
    }

    #[test]
    fn asset_choice() {
        let n: Vec<String> = ["RustGet_0.3.0_x64_portable.exe", "RustGet_0.3.0_x64_setup.exe", "RustGet_0.3.0_x86_setup.exe", "RustGet_0.3.0_linux_x64.AppImage", "RustGet_0.3.0_linux_x64.deb"]
            .iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_asset(&n, "windows", "x64", true, false).unwrap(), "RustGet_0.3.0_x64_portable.exe");
        assert_eq!(pick_asset(&n, "windows", "x64", false, false).unwrap(), "RustGet_0.3.0_x64_setup.exe");
        assert_eq!(pick_asset(&n, "windows", "x86", false, false).unwrap(), "RustGet_0.3.0_x86_setup.exe");
        assert!(pick_asset(&n, "windows", "x86", true, false).is_none());
        assert_eq!(pick_asset(&n, "linux", "x64", false, true).unwrap(), "RustGet_0.3.0_linux_x64.AppImage");
        assert!(pick_asset(&n, "linux", "x64", false, false).is_none()); // deb/rpm: open the page
    }
}
