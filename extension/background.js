importScripts("common.js");

function flash(text, color) {
  chrome.action.setBadgeBackgroundColor({ color });
  chrome.action.setBadgeText({ text });
  setTimeout(() => chrome.action.setBadgeText({ text: "" }), 2500);
}

// ---- take over browser downloads ------------------------------------------
chrome.downloads.onCreated.addListener(async (item) => {
  try {
    const cfg = await getCfg();
    if (!cfg.intercept) return;
    const url = item.finalUrl || item.url;
    if (!/^https?:/i.test(url || "")) return;          // blob:, data:, file: stay in the browser
    if (item.byExtensionId) return;                    // started by another extension
    if (cfg.minSizeMB > 0 && item.fileSize > 0 && item.fileSize < cfg.minSizeMB * 1048576) return;
    if (!(await appAlive())) return;                   // app not running → browser carries on

    await chrome.downloads.cancel(item.id).catch(() => {});
    await chrome.downloads.erase({ id: item.id }).catch(() => {});

    const res = await sendToApp({
      url,
      referer: item.referrer || undefined,
      filename: lastSegment(item.filename) || undefined,
      kind: "http",
    });
    flash(res && res.ok ? "✓" : "!", res && res.ok ? "#16a34a" : "#dc2626");
  } catch (e) {
    console.warn("RustGet intercept failed", e);
  }
});

// ---- context menu ------------------------------------------------------------
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({ id: "rg-link", title: "Tải bằng RustGet", contexts: ["link", "video", "audio", "image"] });
  chrome.contextMenus.create({ id: "rg-page", title: "Tải video của trang này bằng RustGet", contexts: ["page"] });
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  try {
    if (!(await appAlive())) return flash("off", "#6b7280");
    const cfg = await getCfg();
    let payload;
    if (info.menuItemId === "rg-page") {
      payload = { url: info.pageUrl, kind: "media", quality: cfg.quality };
    } else {
      payload = { url: info.linkUrl || info.srcUrl, referer: tab && tab.url, quality: cfg.quality };
    }
    if (!payload.url) return;
    const res = await sendToApp(payload);
    flash(res && res.ok ? "✓" : "!", res && res.ok ? "#16a34a" : "#dc2626");
  } catch (e) {
    flash("!", "#dc2626");
  }
});
