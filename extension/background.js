importScripts("common.js");

function flash(text, color) {
  chrome.action.setBadgeBackgroundColor({ color });
  chrome.action.setBadgeText({ text });
  setTimeout(() => chrome.action.setBadgeText({ text: "" }), 2500);
}

// ---- links the user explicitly wants the browser to handle ------------------
const bypass = new Map(); // url -> expiry
function bypassed(url) {
  const t = bypass.get(url);
  if (t && t > Date.now()) return true;
  bypass.delete(url);
  return false;
}

// ---- take over browser downloads ------------------------------------------
chrome.downloads.onCreated.addListener(async (item) => {
  try {
    const cfg = await getCfg();
    if (!cfg.intercept) return;
    const url = item.finalUrl || item.url;
    if (!/^https?:/i.test(url || "")) return;          // blob:, data:, file: stay in the browser
    if (item.byExtensionId) return;                    // started by another extension
    if (bypassed(item.url) || bypassed(url)) return;
    const ext = extOf(item.filename || "") || extOf(url);
    if (!extMatches(ext, cfg.exts) && !mimeMatches(item.mime, cfg.mimes)) return;
    if (cfg.minSizeKB > 0 && item.fileSize > 0 && item.fileSize < cfg.minSizeKB * 1024) return;
    if (!(await appAlive())) return;                   // app not running → browser carries on

    await chrome.downloads.cancel(item.id).catch(() => {});
    await chrome.downloads.erase({ id: item.id }).catch(() => {});

    const res = await sendToApp({ url, referer: item.referrer || undefined, filename: lastSegment(item.filename) || undefined, kind: "http", ask: !!cfg.askDialog });
    flash(res && res.ok ? "✓" : "!", res && res.ok ? "#16a34a" : "#dc2626");
  } catch (e) {
    console.warn("RustGet intercept failed", e);
  }
});

// ---- media sniffing (per tab) ---------------------------------------------
const MEDIA_MIME = /^(video\/|audio\/|application\/(vnd\.apple\.mpegurl|x-mpegurl|dash\+xml))/i;
const SKIP_EXT = ["ts", "m4s", "aac", "vtt", "srt"];   // tiny stream segments
async function addSniffed(tabId, entry) {
  const key = "m" + tabId;
  const cur = (await chrome.storage.session.get(key))[key] || [];
  if (cur.some((e) => e.url === entry.url)) return;
  cur.push(entry);
  await chrome.storage.session.set({ [key]: cur.slice(-40) });
  chrome.action.setBadgeBackgroundColor({ tabId, color: "#f97316" });
  chrome.action.setBadgeText({ tabId, text: String(Math.min(cur.length, 99)) });
}
chrome.webRequest.onHeadersReceived.addListener(
  (d) => {
    if (d.tabId < 0 || d.statusCode >= 400) return;
    const hdr = (n) => (d.responseHeaders.find((h) => h.name.toLowerCase() === n) || {}).value || "";
    const mime = hdr("content-type").split(";")[0].trim();
    const ext = extOf(d.url);
    const isMedia = MEDIA_MIME.test(mime) || MEDIA_EXT.includes(ext);
    if (!isMedia || SKIP_EXT.includes(ext)) return;
    const size = Number(hdr("content-range").split("/")[1] || hdr("content-length")) || 0;
    if (size && size < 200 * 1024 && !STREAM_EXT.includes(ext)) return; // ads pixels, segments …
    addSniffed(d.tabId, { url: d.url, mime, size, ext, kind: kindFor(d.url) }).catch(() => {});
  },
  { urls: ["http://*/*", "https://*/*"], types: ["media", "xmlhttprequest", "other"] },
  ["responseHeaders"]
);
chrome.tabs.onUpdated.addListener((tabId, info) => {
  if (info.status === "loading" && info.url) {
    chrome.storage.session.remove("m" + tabId);
    chrome.action.setBadgeText({ tabId, text: "" });
  }
});
chrome.tabs.onRemoved.addListener((tabId) => chrome.storage.session.remove("m" + tabId));

// ---- messages from content script / pages -----------------------------------
chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  (async () => {
    if (msg.type === "bypass") {
      bypass.set(msg.url, Date.now() + 8000);
      return reply({ ok: true });
    }
    if (msg.type === "video") {
      if (!(await appAlive())) return reply({ ok: false, error: tx("offlineMsg") });
      const cfg = await getCfg();
      const direct = /^https?:/i.test(msg.src || "") && MEDIA_EXT.includes(extOf(msg.src)) && !STREAM_EXT.includes(extOf(msg.src));
      const res = direct
        ? await sendToApp({ url: msg.src, referer: msg.pageUrl, kind: "http" })
        : await sendToApp({ url: msg.pageUrl, kind: "media", quality: cfg.quality });
      return reply(res);
    }
    reply({ ok: false });
  })().catch((e) => reply({ ok: false, error: String(e) }));
  return true;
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
