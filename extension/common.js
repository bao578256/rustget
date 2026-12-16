// Shared by the service worker, popup, options and picker pages.
const DEFAULT_EXTS =
  "0?? 3GP 7Z AAC ACE AIF AIFF APK APPIMAGE ARJ ASF AVI BIN BZ2 CAB DEB DMG EXE FLAC FLV GZ GZIP IMG ISO LZH M4A M4V MKV MOV MP3 MP4 MPA MPE MPEG MPG MSI MSIX MSU OGG OGV OPUS PDF PKG PPT PPTX QT R00 R01 RA RAR RM RMVB RPM SEA SIT SITX TAR TGZ TIF TIFF TORRENT WAV WEBM WMA WMV XZ Z ZIP ZST";
const DEFAULT_MIMES = [
  "application/octet-stream", "application/zip", "application/x-msdownload", "application/x-rar-compressed",
  "application/x-7z-compressed", "application/vnd.rar", "application/x-iso9660-image", "application/x-bittorrent",
  "application/x-tar", "application/gzip", "application/x-gzip", "application/x-xz", "application/x-bzip2",
  "application/vnd.android.package-archive", "application/x-debian-package", "application/x-apple-diskimage",
  "application/pdf", "video/", "audio/",
].join("\n");

const DEFAULTS = {
  port: 17893,
  intercept: true,      // hand matching browser downloads to RustGet
  askDialog: true,      // open RustGet's "Download file" dialog (folder, category, note) first
  floatBtn: true,       // "Download" button on videos
  smallBtn: false,      // round icon only
  bypassKey: "Alt",     // hold while clicking a link to let the browser download it
  exts: DEFAULT_EXTS,
  mimes: DEFAULT_MIMES,
  minSizeKB: 0,         // ignore known sizes below this
  sendCookies: false,   // forward login cookies (needs optional permission)
  quality: "best",
  lang: "vi",           // vi | en
};

async function getCfg() {
  const stored = await chrome.storage.sync.get(null);
  return { ...DEFAULTS, ...stored };
}

async function api(path, init) {
  const cfg = await getCfg();
  const r = await fetch(`http://127.0.0.1:${cfg.port}${path}`, { ...init, signal: AbortSignal.timeout(2500) });
  return r.json();
}

/** Returns the /ping answer when the RustGet app is running, otherwise null. */
async function ping() {
  try {
    const j = await api("/ping");
    return j && j.app === "RustGet" ? j : null;
  } catch (_) {
    return null;
  }
}
async function appAlive() {
  return !!(await ping());
}

async function cookieHeader(url) {
  try {
    const has = await chrome.permissions.contains({ permissions: ["cookies"] });
    if (!has) return null;
    const list = await chrome.cookies.getAll({ url });
    return list.length ? list.map((c) => `${c.name}=${c.value}`).join("; ") : null;
  } catch (_) {
    return null;
  }
}

async function sendToApp(payload) {
  const cfg = await getCfg();
  const body = { user_agent: navigator.userAgent, ...payload };
  if (cfg.sendCookies && !body.cookies) {
    const c = await cookieHeader(body.url);
    if (c) body.cookies = c;
  }
  return api("/add", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
}

function lastSegment(p) {
  if (!p) return null;
  return p.split(/[\\/]/).filter(Boolean).pop() || null;
}

function extOf(urlOrName) {
  try {
    const p = /^https?:/i.test(urlOrName) ? new URL(urlOrName).pathname : urlOrName;
    const m = /\.([A-Za-z0-9_?]{1,12})$/.exec(decodeURIComponent(p).split(/[\\/]/).pop() || "");
    return m ? m[1].toLowerCase() : "";
  } catch (_) {
    return "";
  }
}

function globToRegex(g) {
  return new RegExp("^" + g.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".") + "$", "i");
}
function extMatches(ext, list) {
  if (!ext) return false;
  return list.split(/[\s,;]+/).filter(Boolean).some((g) => globToRegex(g.replace(/^\./, "")).test(ext));
}
function mimeMatches(mime, list) {
  mime = (mime || "").toLowerCase().split(";")[0].trim();
  if (!mime) return false;
  return list.split(/\s+/).filter(Boolean).some((e) => {
    e = e.toLowerCase();
    return /[\/\-*]$/.test(e) ? mime.startsWith(e.replace(/\*$/, "")) : mime === e;
  });
}

const STREAM_EXT = ["m3u8", "mpd"];
const MEDIA_EXT = ["mp4", "webm", "mkv", "mov", "m4v", "flv", "avi", "mp3", "m4a", "ogg", "opus", "wav", "aac", "flac", ...STREAM_EXT];
/** How RustGet should fetch a link: streams go through yt-dlp, files over HTTP. */
function kindFor(url) {
  return STREAM_EXT.includes(extOf(url)) ? "media" : "http";
}

// Runs inside the page (via chrome.scripting) — must stay self-contained.
function pageCollect(type) {
  const out = new Map();
  const abs = (u) => { try { return new URL(u, document.baseURI).href; } catch (_) { return null; } };
  const add = (u, label, extra) => {
    u = u && abs(u);
    if (u && /^https?:/i.test(u) && !out.has(u)) out.set(u, { url: u, label: (label || "").trim().slice(0, 120), ...extra });
  };
  if (type === "links") {
    document.querySelectorAll("a[href]").forEach((a) => add(a.href, a.textContent || a.title));
  } else if (type === "images") {
    document.querySelectorAll("img").forEach((i) => {
      let best = i.currentSrc || i.src;
      if (i.srcset) {
        const c = i.srcset.split(",").map((s) => s.trim().split(/\s+/));
        c.sort((a, b) => parseFloat(b[1] || "0") - parseFloat(a[1] || "0"));
        if (c[0] && c[0][0]) best = c[0][0];
      }
      add(best, i.alt, { w: i.naturalWidth, h: i.naturalHeight });
    });
    document.querySelectorAll("a[href]").forEach((a) => { if (/\.(png|jpe?g|gif|webp|avif|bmp|svg)(\?|#|$)/i.test(a.href)) add(a.href, a.title || a.textContent); });
  } else {
    document.querySelectorAll("video, audio").forEach((v) => {
      add(v.currentSrc || v.src, v.title || document.title);
      v.querySelectorAll("source").forEach((s) => add(s.src, document.title));
    });
  }
  return [...out.values()];
}

// ---- tiny i18n ---------------------------------------------------------------
// Language: Vietnamese unless the user picked English in the options page.
let VI = true;
const langReady = chrome.storage.sync.get("lang").then(({ lang }) => { VI = lang !== "en"; }).catch(() => {});
const TX = {
  title: ["Trình quản lý tải xuống", "Download manager"],
  connected: ["Đã kết nối", "Connected"],
  offline: ["Chưa kết nối", "Not connected"],
  capture: ["Bắt tải xuống", "Capture downloads"],
  captureSub: ["Mở các tập tin phù hợp trong RustGet", "Matching files open in RustGet"],
  media: ["Media trên trang này", "Media on this page"],
  noMedia: ["Chưa phát hiện media", "No media detected yet"],
  noMediaSub: ["Hãy phát video hoặc âm thanh trên trang, nó sẽ hiện ở đây.", "Play a video or audio on the page and it will show up here."],
  allLinks: ["Tất cả liên kết", "All links"],
  allImages: ["Tất cả ảnh", "All images"],
  allVideos: ["Tất cả video", "All videos"],
  open: ["Mở RustGet", "Open RustGet"],
  settings: ["Cài đặt", "Settings"],
  download: ["Tải xuống", "Download"],
  sent: ["Đã gửi tới RustGet", "Sent to RustGet"],
  fail: ["Không gửi được", "Could not send"],
  offlineMsg: ["Hãy mở ứng dụng RustGet trước.", "Start the RustGet app first."],
  pageVideo: ["Tải video của trang này", "Download this page's video"],
};
const tx = (k) => TX[k][VI ? 0 : 1];
