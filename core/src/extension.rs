//! Browser-extension helper: find Chromium browsers, fetch the extension from
//! GitHub, unpack it and open each browser's extensions page.
//!
//! Chromium does not let an app silently add an unpacked extension (that needs
//! the Web Store or an enterprise policy), so the last step — "Load unpacked" —
//! stays with the user; everything before it is automated.

use crate::http_dl::{self, HttpParams};
use crate::types::{DlError, Settings};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub const REPO: &str = "bao578256/rustget";

#[derive(Debug, Clone, Serialize)]
pub struct BrowserInfo {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    /// Address of the extensions page, e.g. `edge://extensions`.
    pub ext_url: String,
}

pub fn extension_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("extension")
}

pub fn extension_ready(data_dir: &Path) -> bool {
    extension_dir(data_dir).join("manifest.json").is_file()
}

/// (id, display name, extensions-page scheme, Windows paths relative to a base dir, Linux executables)
const BROWSERS: &[(&str, &str, &str, &[&str], &[&str])] = &[
    ("chrome", "Google Chrome", "chrome", &["Google\\Chrome\\Application\\chrome.exe"], &["google-chrome", "google-chrome-stable"]),
    ("edge", "Microsoft Edge", "edge", &["Microsoft\\Edge\\Application\\msedge.exe"], &["microsoft-edge", "microsoft-edge-stable"]),
    ("coccoc", "Cốc Cốc", "coccoc", &["CocCoc\\Browser\\Application\\browser.exe"], &["coccoc"]),
    ("brave", "Brave", "brave", &["BraveSoftware\\Brave-Browser\\Application\\brave.exe"], &["brave-browser", "brave"]),
    ("opera", "Opera", "opera", &["Opera\\opera.exe", "Programs\\Opera\\opera.exe", "Programs\\Opera GX\\opera.exe"], &["opera"]),
    ("vivaldi", "Vivaldi", "vivaldi", &["Vivaldi\\Application\\vivaldi.exe"], &["vivaldi", "vivaldi-stable"]),
    ("chromium", "Chromium", "chrome", &["Chromium\\Application\\chrome.exe"], &["chromium", "chromium-browser"]),
];

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

pub fn detect_browsers() -> Vec<BrowserInfo> {
    let mut out = Vec::new();
    for (id, name, scheme, win, linux) in BROWSERS {
        let mut found: Option<PathBuf> = None;
        if cfg!(windows) {
            let bases: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "ProgramW6432"]
                .iter()
                .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
                .collect();
            'o: for b in &bases {
                for rel in *win {
                    let p = b.join(rel);
                    if p.is_file() {
                        found = Some(p);
                        break 'o;
                    }
                }
            }
        } else {
            found = linux.iter().find_map(|n| which(n));
        }
        if let Some(exe) = found {
            out.push(BrowserInfo {
                id: id.to_string(),
                name: name.to_string(),
                exe,
                ext_url: format!("{scheme}://extensions"),
            });
        }
    }
    out
}

/// Open the browser on its extensions page.
pub fn open_extensions_page(id: &str) -> Result<(), String> {
    let b = detect_browsers().into_iter().find(|b| b.id == id).ok_or("không tìm thấy trình duyệt")?;
    std::process::Command::new(&b.exe)
        .arg(&b.ext_url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Download the newest extension zip published on GitHub and unpack it into
/// `<data>/extension`. Pre-releases count (all 0.x builds are pre-releases).
pub async fn install_extension(s: &Settings, data_dir: &Path) -> Result<PathBuf, DlError> {
    let mut cb = reqwest::Client::builder().user_agent("RustGet").http1_only();
    if let Some(p) = s.proxy.as_deref().filter(|p| !p.trim().is_empty()) {
        cb = cb.proxy(reqwest::Proxy::all(p).map_err(|e| DlError::msg(e.to_string()))?);
    }
    let client = cb.build().map_err(|e| DlError::msg(e.to_string()))?;
    let releases: serde_json::Value = client
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=10"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| DlError::msg(format!("Không lấy được danh sách bản phát hành: {e}")))?
        .json()
        .await
        .map_err(|e| DlError::msg(e.to_string()))?;
    let url = releases
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .flat_map(|r| r["assets"].as_array().cloned().unwrap_or_default())
        .find(|a| {
            let n = a["name"].as_str().unwrap_or("");
            n.contains("_extension_") && n.ends_with(".zip")
        })
        .and_then(|a| a["browser_download_url"].as_str().map(str::to_string))
        .ok_or_else(|| DlError::msg("Chưa có tập tin tiện ích trên GitHub Releases"))?;

    let tmp = data_dir.join("tmp-extension");
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    let zip_path = http_dl::run(
        HttpParams {
            url,
            dir: tmp.clone(),
            filename: Some("extension.zip".into()),
            headers: vec![],
            connections: 1,
            proxy: s.proxy.clone(),
            user_agent: s.user_agent.clone(),
            force: true,
        },
        Arc::new(http_dl::Progress::default()),
        CancellationToken::new(),
    )
    .await?;

    let dest = extension_dir(data_dir);
    let _ = tokio::fs::remove_dir_all(&dest).await;
    tokio::fs::create_dir_all(&dest).await?;
    let d = dest.clone();
    tokio::task::spawn_blocking(move || -> Result<(), DlError> {
        let f = std::fs::File::open(&zip_path)?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| DlError::msg(e.to_string()))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(|e| DlError::msg(e.to_string()))?;
            let Some(rel) = entry.enclosed_name() else { continue }; // blocks ../ paths
            let out = d.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out)?;
            } else {
                if let Some(p) = out.parent() {
                    std::fs::create_dir_all(p)?;
                }
                let mut f = std::fs::File::create(&out)?;
                std::io::copy(&mut entry, &mut f)?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| DlError::msg(e.to_string()))??;
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    if !dest.join("manifest.json").is_file() {
        return Err(DlError::msg("Gói tiện ích không có manifest.json"));
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_does_not_panic_and_urls_are_wellformed() {
        for b in detect_browsers() {
            assert!(b.ext_url.ends_with("://extensions"));
        }
    }

    #[test]
    fn extension_ready_needs_manifest() {
        let d = std::env::temp_dir().join(format!("rg-ext-{}", std::process::id()));
        std::fs::create_dir_all(extension_dir(&d)).unwrap();
        assert!(!extension_ready(&d));
        std::fs::write(extension_dir(&d).join("manifest.json"), "{}").unwrap();
        assert!(extension_ready(&d));
        std::fs::remove_dir_all(&d).ok();
    }
}
