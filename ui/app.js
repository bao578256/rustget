"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

let lang = "vi";
let settings = null;
let applied = null; // appearance that was applied when the app started
let ap = null; // appearance being edited in the settings dialog
let scope = "all";
let filter = "all";
let query = "";
const tasks = new Map(); // id -> TaskInfo
const rows = new Map(); // id -> element
const selected = new Set();
const t = (k) => (I18N[lang] && I18N[lang][k]) || I18N.vi[k] || k;

// ---------- icons (24x24 stroke icons) ----------
const P = (d) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const ICONS = {
  grid: P('<rect x="4" y="4" width="6" height="6" rx="1.5"/><rect x="14" y="4" width="6" height="6" rx="1.5"/><rect x="4" y="14" width="6" height="6" rx="1.5"/><rect x="14" y="14" width="6" height="6" rx="1.5"/>'),
  clock: P('<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>'),
  copy: P('<rect x="8.5" y="8.5" width="11" height="11" rx="2"/><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"/>'),
  check: P('<circle cx="12" cy="12" r="8.5"/><path d="m8.5 12.3 2.4 2.4 4.7-5"/>'),
  video: P('<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="m10.5 9.5 4 2.5-4 2.5z"/>'),
  music: P('<path d="M9 17.5V6l10-2v11.5"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>'),
  file: P('<path d="M14 3.5H7.5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V8z"/><path d="M14 3.5V8h4.5M9 13h6M9 16.5h6"/>'),
  box: P('<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/>'),
  archive: P('<rect x="3.5" y="4" width="17" height="4.5" rx="1.2"/><path d="M5 8.5V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5M10 12.5h4"/>'),
  image: P('<rect x="3.5" y="4.5" width="17" height="15" rx="2.5"/><circle cx="9" cy="10" r="1.6"/><path d="m4 17 5-4.5 3.5 3L15.5 13 20 17.5"/>'),
  dots: P('<circle cx="6" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="18" cy="12" r="1.3"/>'),
  globe: P('<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.5 2.5 3.5 5.4 3.5 8.5s-1 6-3.5 8.5c-2.5-2.5-3.5-5.4-3.5-8.5s1-6 3.5-8.5z"/>'),
  gear: P('<circle cx="12" cy="12" r="3"/><path d="M19.4 14.5a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3h0a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9v0a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>'),
  home: P('<path d="M4 11.5 12 4l8 7.5M6 10v9.5h12V10M10 19.5v-5h4v5"/>'),
  list: P('<path d="M5 7h14M5 12h14M5 17h9"/>'),
  sliders: P('<path d="M5 8h9M18 8h1M5 16h2M11 16h8"/><circle cx="16" cy="8" r="2"/><circle cx="9" cy="16" r="2"/>'),
  plus: P('<path d="M12 5v14M5 12h14"/>'),
  play: P('<path d="M7 5.5v13l11-6.5z"/>'),
  pause: P('<path d="M8 5.5v13M16 5.5v13"/>'),
  "play-all": P('<path d="M5 5.5v13l8-6.5zM13.5 5.5v13l7-6.5z"/>'),
  "pause-all": P('<path d="M6 5.5v13M11 5.5v13M16 7.5v9"/>'),
  stop: P('<rect x="6" y="6" width="12" height="12" rx="2.5"/>'),
  "trash-all": P('<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l.8 12.5h9.4L17.5 7M9.5 11l5 5M14.5 11l-5 5"/>'),
  trash: P('<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l.8 12.5h9.4L17.5 7M10 11v5M14 11v5"/>'),
  broom: P('<path d="m14 4 6 6M13 5 4.5 13.5l4 4L17 9M7 15l2 2"/>'),
  search: P('<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4 4"/>'),
  download: P('<path d="M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 19.5h14"/>'),
  folder: P('<path d="M3.5 7.5a2 2 0 0 1 2-2H10l2 2.5h6.5a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>'),
  retry: P('<path d="M4.5 12a7.5 7.5 0 1 0 2.4-5.5M4.5 4.5v4h4"/>'),
  x: P('<path d="m6 6 12 12M18 6 6 18"/>'),
  palette: P('<path d="M12 3.5a8.5 8.5 0 1 0 0 17c1.4 0 2-1 1.5-2.2-.6-1.4.3-2.8 1.8-2.8h1.7a3.5 3.5 0 0 0 3.5-3.5C20.5 6.7 16.7 3.5 12 3.5z"/><circle cx="7.8" cy="11" r="1"/><circle cx="10.5" cy="7.5" r="1"/><circle cx="15" cy="7.8" r="1"/>'),
  window: P('<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M3.5 9.5h17"/>'),
  wrench: P('<path d="M14.5 6.5a4 4 0 0 0 4.9 4.9L9.2 21.6a2.2 2.2 0 0 1-3.1-3.1L16.3 8.3a4 4 0 0 1-1.8-1.8z"/>'),
  info: P('<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8h.01"/>'),
};
function icon(name) { return ICONS[name] || ""; }
function paintIcons(root = document) {
  $$("i[data-ic]", root).forEach((e) => { if (!e.firstChild) e.innerHTML = icon(e.dataset.ic); });
}

// ---------- formatting ----------
function fmtBytes(n) {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return (n >= 100 || i === 0 ? n.toFixed(0) : n.toFixed(1)) + " " + u[i];
}
function fmtEta(s) {
  if (s == null) return "";
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = s % 60;
  const p = (v) => String(v).padStart(2, "0");
  return h ? `${h}:${p(m)}:${p(x)}` : `${m}:${p(x)}`;
}
function fmtDur(s) { return s ? fmtEta(Math.round(s)) : ""; }
function hostOf(u) {
  try { return new URL(u).host; } catch { return u.startsWith("magnet:") ? "magnet" : u; }
}

// ---------- appearance (applied once, at start-up) ----------
function onAccentFor(hex) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    v /= 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4 ? "#111111" : "#ffffff";
}
async function applyAppearance(s) {
  const root = document.documentElement;
  root.dataset.theme = s.theme || "dark";
  root.dataset.layout = s.layout || "omniget";
  const accent = /^#[0-9a-f]{6}$/i.test(s.accent) ? s.accent : "#f97316";
  root.style.setProperty("--accent", accent);
  root.style.setProperty("--on-accent", onAccentFor(accent));
  root.style.setProperty("--dim", String((s.bg_dim ?? 55) / 100));
  const bg = $("#bg");
  if (s.background) {
    try {
      const url = await invoke("background_data", { path: String(s.background) });
      bg.style.backgroundImage = `url("${url}")`;
      bg.style.filter = `blur(${s.bg_blur ?? 8}px)`;
      root.classList.add("has-bg");
    } catch (e) {
      root.classList.remove("has-bg");
      toast(t("bg_error") + ": " + e);
    }
  } else {
    root.classList.remove("has-bg");
    bg.style.backgroundImage = "";
  }
}
const appearanceOf = (s) => ({
  accent: (s.accent || "#f97316").toLowerCase(), theme: s.theme || "dark", layout: s.layout || "omniget",
  background: s.background ? String(s.background) : null, bg_blur: s.bg_blur ?? 8, bg_dim: s.bg_dim ?? 55,
});
const ACCENTS = ["#f97316", "#ffa30f", "#7c6cff", "#3b82f6", "#06b6d4", "#22c55e", "#eab308", "#ec4899", "#ef4444"];

// ---------- i18n ----------
function applyLang() {
  document.documentElement.lang = lang;
  $$("[data-i18n]").forEach((e) => (e.textContent = t(e.dataset.i18n)));
  $$("[data-i18n-ph]").forEach((e) => (e.placeholder = t(e.dataset.i18nPh)));
  $$("[data-i18n-title]").forEach((e) => (e.title = t(e.dataset.i18nTitle)));
  for (const info of tasks.values()) renderRow(info, true);
  refreshSummary();
  refreshTools();
}

// ---------- toasts ----------
function toast(msg, { url, actions = [], ttl = 6000 } = {}) {
  const el = document.createElement("div");
  el.className = "toast";
  const m = document.createElement("div");
  m.textContent = msg;
  el.appendChild(m);
  if (url) {
    const u = document.createElement("div");
    u.className = "tt-url";
    u.textContent = url;
    el.appendChild(u);
  }
  if (actions.length) {
    const row = document.createElement("div");
    row.className = "tt-actions";
    for (const a of actions) {
      const b = document.createElement("button");
      b.textContent = a.label;
      if (a.primary) b.className = "primary";
      b.addEventListener("click", () => { el.remove(); a.fn && a.fn(); });
      row.appendChild(b);
    }
    el.appendChild(row);
  }
  $("#toasts").appendChild(el);
  if (ttl) setTimeout(() => el.remove(), ttl);
  return el;
}

// ---------- categories & filters ----------
const EXT = {
  video: "mp4 mkv webm avi mov flv wmv m4v ts mpg mpeg 3gp",
  music: "mp3 m4a flac wav ogg aac opus wma",
  docs: "pdf doc docx xls xlsx ppt pptx txt epub csv odt rtf md",
  programs: "exe msi dmg deb rpm appimage apk iso bat sh",
  archives: "zip rar 7z tar gz xz bz2 zst tgz",
  images: "jpg jpeg png gif webp svg bmp ico tiff",
};
const EXT_MAP = new Map();
for (const [cat, list] of Object.entries(EXT)) for (const e of list.split(" ")) EXT_MAP.set(e, cat);
function extOf(s) {
  const m = /\.([a-z0-9]{1,8})(?:$|[?#])/i.exec(s || "");
  return m ? m[1].toLowerCase() : "";
}
function category(info) {
  const e = extOf(info.file) || extOf(info.title) || extOf(info.url);
  const c = EXT_MAP.get(e);
  if (c) return c;
  if (info.kind === "media") return "video";
  return "other";
}
const CAT_ICON = { video: "video", music: "music", docs: "file", programs: "box", archives: "archive", images: "image", other: "dots" };

const isOmni = () => document.documentElement.dataset.layout === "omniget";
const isDone = (s) => s === "done";
function inScope(info) {
  if (scope === "all") return true;
  if (scope === "unfinished") return !isDone(info.status);
  if (scope === "finished") return isDone(info.status);
  return category(info) === scope.slice(4);
}
function inFilter(info) {
  switch (filter) {
    case "active": return info.status === "running";
    case "waiting": return info.status === "queued" || info.status === "paused";
    case "done": return info.status === "done";
    case "error": return info.status === "error";
    default: return true;
  }
}
function inSearch(info) {
  if (!query) return true;
  return (info.title + " " + info.url).toLowerCase().includes(query);
}
const visible = (info) => inScope(info) && inFilter(info) && inSearch(info);

// ---------- rows ----------
function mkIcon(name, title, fn, cls) {
  const b = document.createElement("button");
  b.className = "icon-btn" + (cls ? " " + cls : "");
  b.title = title;
  b.innerHTML = `<i data-ic="${name}"></i>`;
  paintIcons(b);
  b.addEventListener("click", (e) => { e.stopPropagation(); fn(b); });
  return b;
}
function mkBtn(label, fn, cls) {
  const b = document.createElement("button");
  b.textContent = label;
  if (cls) b.className = cls;
  b.addEventListener("click", (e) => { e.stopPropagation(); fn(b); });
  return b;
}

function renderRow(info, force) {
  let el = rows.get(info.id);
  if (!el) {
    el = document.createElement("div");
    el.className = "trow";
    el.dataset.id = info.id;
    el.innerHTML = `
      <div class="c-name"><div class="ficon"></div><div class="tt"><div class="t-title"></div><div class="t-sub"></div></div></div>
      <div class="c-size"></div>
      <div class="c-status"></div>
      <div class="c-prog"><div class="bar"><i></i></div><span class="pct"></span></div>
      <div class="c-speed"></div>
      <div class="c-left"></div>
      <div class="c-act"></div>
      <div class="err-line" hidden></div>`;
    el.addEventListener("click", (e) => selectRow(info.id, e.ctrlKey || e.metaKey || e.shiftKey));
    el.addEventListener("dblclick", () => {
      const cur = tasks.get(info.id);
      if (cur && cur.status === "done") invoke("open_task", { id: info.id }).catch((e) => toast(String(e)));
    });
    rows.set(info.id, el);
    $("#list").prepend(el); // newest first
    force = true;
  }
  el.dataset.status = info.status;
  el.hidden = !visible(info);
  el.classList.toggle("sel", selected.has(info.id));

  const cat = category(info);
  const ic = $(".ficon", el);
  if (ic.dataset.cat !== cat) { ic.dataset.cat = cat; ic.innerHTML = `<i data-ic="${CAT_ICON[cat]}"></i>`; paintIcons(ic); }
  const title = $(".t-title", el);
  title.textContent = info.title;
  title.title = info.title;
  $(".t-sub", el).textContent = hostOf(info.url) + (info.kind === "torrent" ? " · torrent" : "");

  const pct = info.total > 0 ? Math.min(100, (info.downloaded / info.total) * 100) : 0;
  const bar = $(".bar", el);
  bar.classList.toggle("indet", info.status === "running" && info.total === 0);
  $("i", bar).style.width = (info.status === "done" ? 100 : pct) + "%";
  $(".pct", el).textContent = info.status === "done" ? "100%" : info.total > 0 ? pct.toFixed(0) + "%" : "";

  $(".c-size", el).textContent = info.total > 0 ? fmtBytes(info.total) : info.downloaded > 0 ? fmtBytes(info.downloaded) : "—";
  $(".c-status", el).textContent = t("st_" + info.status);
  const running = info.status === "running";
  $(".c-speed", el).textContent = running && info.speed > 0 ? fmtBytes(info.speed) + "/s" : "";
  $(".c-left", el).textContent = running && info.eta != null ? fmtEta(info.eta) : "";

  const err = $(".err-line", el);
  const hasErr = info.status === "error" && !!info.error;
  err.hidden = !hasErr;
  err.textContent = info.error || "";
  el.classList.toggle("has-err", hasErr);

  const acts = $(".c-act", el);
  if (force || acts.dataset.status !== info.status) {
    acts.dataset.status = info.status;
    acts.innerHTML = "";
    const id = info.id;
    if (info.status === "running" || info.status === "queued") {
      acts.appendChild(mkIcon("pause", t("pause"), () => invoke("pause_task", { id })));
    } else if (info.status === "paused") {
      acts.appendChild(mkIcon("play", t("resume"), () => invoke("resume_task", { id })));
    } else if (info.status === "error") {
      acts.appendChild(mkIcon("retry", t("retry"), () => invoke("resume_task", { id })));
    } else if (info.status === "done") {
      acts.appendChild(mkIcon("file", t("open"), () => invoke("open_task", { id }).catch((e) => toast(String(e)))));
    }
    acts.appendChild(mkIcon("folder", t("folder"), () => invoke("reveal_task", { id }).catch((e) => toast(String(e)))));
    acts.appendChild(mkIcon("trash", t("remove"), () => toggleMenu(acts, id)));
  }
}

function toggleMenu(acts, id) {
  const old = $(".menu", acts);
  $$(".menu").forEach((m) => m.remove());
  if (old) return;
  const m = document.createElement("div");
  m.className = "menu";
  m.appendChild(mkBtn(t("rm_list"), () => invoke("remove_task", { id, deleteFiles: false })));
  m.appendChild(mkBtn(t("rm_files"), () => invoke("remove_task", { id, deleteFiles: true }), "danger"));
  acts.appendChild(m);
}
document.addEventListener("click", () => $$(".menu").forEach((m) => m.remove()));

function selectRow(id, additive) {
  if (additive) { selected.has(id) ? selected.delete(id) : selected.add(id); }
  else if (selected.size === 1 && selected.has(id)) selected.clear();
  else { selected.clear(); selected.add(id); }
  for (const [rid, el] of rows) el.classList.toggle("sel", selected.has(rid));
  refreshSummary();
}

// ---------- summary ----------
const speedHist = new Array(60).fill(0);
function drawSpark() {
  const c = $("#spark");
  if (!c) return;
  const ctx = c.getContext("2d");
  const w = c.width, h = c.height;
  ctx.clearRect(0, 0, w, h);
  const max = Math.max(1, ...speedHist);
  const accent = getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#f97316";
  ctx.beginPath();
  speedHist.forEach((v, i) => {
    const x = (i / (speedHist.length - 1)) * w;
    const y = h - 3 - (v / max) * (h - 8);
    i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
  });
  ctx.strokeStyle = accent;
  ctx.lineWidth = 1.6;
  ctx.stroke();
  ctx.lineTo(w, h); ctx.lineTo(0, h); ctx.closePath();
  ctx.globalAlpha = 0.14; ctx.fillStyle = accent; ctx.fill(); ctx.globalAlpha = 1;
}
let curSpeed = 0;
setInterval(() => { speedHist.push(curSpeed); speedHist.shift(); drawSpark(); }, 1000);

function refreshSummary() {
  let speed = 0, active = 0, waiting = 0;
  const n = { all: 0, unfinished: 0, finished: 0, video: 0, music: 0, docs: 0, programs: 0, archives: 0, images: 0, other: 0 };
  const chips = { all: 0, active: 0, waiting: 0, done: 0, error: 0 };
  let shown = 0;
  for (const info of tasks.values()) {
    if (info.status === "running") { speed += info.speed; active++; }
    if (info.status === "queued") waiting++;
    n.all++;
    isDone(info.status) ? n.finished++ : n.unfinished++;
    n[category(info)]++;
    if (inScope(info) && inSearch(info)) {
      chips.all++;
      if (info.status === "running") chips.active++;
      else if (info.status === "queued" || info.status === "paused") chips.waiting++;
      else if (info.status === "done") chips.done++;
      else if (info.status === "error") chips.error++;
    }
    if (visible(info)) shown++;
  }
  curSpeed = speed;
  $("#total-speed").textContent = fmtBytes(speed) + "/s";
  for (const k of Object.keys(n)) { const e = $("#c-" + k); if (e) e.textContent = n[k]; }
  $("#c-dl").textContent = n.unfinished;
  let doneN = 0, doneBytes = 0;
  for (const info of tasks.values()) if (info.status === "done") { doneN++; doneBytes += info.total || info.downloaded || 0; }
  $("#home-stats").innerHTML = doneN ? `<b>${doneN}</b> ${t("files")} · <b>${fmtBytes(doneBytes)}</b> ${t("saved_with")}` : "";
  for (const k of Object.keys(chips)) $("#n-" + k).textContent = chips[k];
  $("#view-count").textContent = `${shown} ${t("items")}`;
  $("#st-counts").textContent = `${active} ${t("active_n")} · ${waiting} ${t("queued_n")}`;
  $("#empty").hidden = shown > 0;
  $("#list").hidden = shown === 0;
  const nav = $(`.nav[data-scope="${scope}"] span`);
  $("#view-title").textContent = nav ? nav.textContent : "";
  const hasSel = [...selected].some((id) => tasks.has(id));
  for (const id of ["btn-resume-sel", "btn-pause-sel", "btn-remove-sel"]) $("#" + id).disabled = !hasSel;
}

function upsert(info) {
  tasks.set(info.id, info);
  renderRow(info);
  refreshSummary();
}
function removeTask(id) {
  tasks.delete(id);
  selected.delete(id);
  const el = rows.get(id);
  if (el) { el.remove(); rows.delete(id); }
  refreshSummary();
}
function rerenderAll() {
  for (const info of tasks.values()) renderRow(info);
  refreshSummary();
}
async function reloadAll() {
  const list = await invoke("list_tasks");
  const ids = new Set(list.map((x) => x.id));
  for (const id of [...tasks.keys()]) if (!ids.has(id)) removeTask(id);
  for (const info of [...list].reverse()) upsert(info); // oldest first so prepend() keeps newest on top
}

// ---------- dialogs ----------
function askConfirm(title, text, okLabel) {
  return new Promise((resolve) => {
    $("#cf-title").textContent = title;
    $("#cf-text").textContent = text;
    $("#cf-yes").textContent = okLabel;
    const dlg = $("#dlg-confirm");
    const done = (v) => { dlg.hidden = true; $("#cf-yes").onclick = $("#cf-no").onclick = null; resolve(v); };
    $("#cf-yes").onclick = () => done(true);
    $("#cf-no").onclick = () => done(false);
    dlg.hidden = false;
  });
}
function openDlg(id) { $("#" + id).hidden = false; }
// The welcome wizard is only closed by finishing / skipping it, so it is marked as seen.
function closeDlgs() {
  $$(".overlay").forEach((o) => {
    if (o.id === "dlg-welcome" || (o.id === "dlg-settings" && isOmni())) return;
    o.hidden = true;
  });
}
function openAdd(prefill) {
  if (prefill) $("#url").value = prefill;
  $("#preview").hidden = true;
  openDlg("dlg-add");
  setTimeout(() => $("#url").focus(), 30);
}
let curView = "home";
let prevView = "home";
function setView(v) {
  if (!isOmni()) { if (v === "settings" || v === "about") openSettings(v === "about" ? "about" : "general"); return; }
  if (v !== "settings" && v !== "about") prevView = v;
  curView = v;
  const page = v === "settings" || v === "about";
  $$(".nav[data-view]").forEach((b) => b.classList.toggle("active", b.dataset.view === v));
  $("#view-home").hidden = v !== "home";
  $("#view-downloads").hidden = v !== "downloads";
  $(".content").classList.toggle("settings-open", page);
  $("#dlg-settings").hidden = !page;
  if (page) { loadSettingsForm(); setPane(v === "about" ? "about" : "general"); refreshTools(); }
  if (v === "home") setTimeout(() => $("#home-url").focus(), 30);
  rerenderAll();
}
function closeSettings() {
  if (isOmni()) setView(prevView || "home");
  else closeDlgs();
}
function openSettings(pane) {
  if (isOmni()) { setView(pane === "about" ? "about" : "settings"); if (pane && pane !== "about") setPane(pane); return; }
  loadSettingsForm();
  initFileDialog();
  initDoneDialog();
  setPane(pane || "general");
  openDlg("dlg-settings");
  refreshTools();
}
function setPane(name) {
  $$(".snav").forEach((b) => b.classList.toggle("active", b.dataset.pane === name));
  $$("section.pane").forEach((p) => p.classList.toggle("active", p.dataset.pane === name));
}

// ---------- add ----------
const urlLines = (txt) => (txt || "").split(/\s*[\r\n]+\s*/).map((l) => l.trim()).filter(Boolean);
function isPlaylistUrl(u) {
  try {
    const x = new URL(u);
    if (!/(^|\.)(youtube\.com|youtu\.be)$/i.test(x.hostname)) return false;
    return x.searchParams.has("list") && (x.pathname === "/playlist" || !x.searchParams.has("v"));
  } catch { return false; }
}
// Add one request; a link that was already downloaded offers "download again".
async function addReq(req) {
  try {
    await invoke("add_task", { req });
    return true;
  } catch (e) {
    const m = String(e);
    if (m.startsWith("DONE|")) {
      toast(`${t("already_done")}: ${m.slice(5)}`, {
        ttl: 9000,
        actions: [{ label: t("download_again"), fn: () => invoke("add_task", { req: { ...req, redownload: true } }).catch((x) => toast(String(x))) }, { label: t("clip_ignore") }],
      });
    } else {
      toast(m);
    }
    return false;
  }
}
async function addUrls(txt, quality, conns, opts = {}) {
  const lines = urlLines(txt);
  const ok = lines.filter((l) => /^(https?:\/\/|magnet:\?)/i.test(l));
  if (!ok.length) { toast(t("bad_url")); return false; }
  const lists = ok.filter(isPlaylistUrl);
  const singles = ok.filter((u) => !isPlaylistUrl(u));
  const q = quality || "best";
  const c = conns || settings.connections;
  // One plain file link → "Download file" dialog (folder, category, note).
  if (!opts.noAsk && settings.confirm_dialog !== false && singles.length === 1 && !lists.length && /^https?:/i.test(singles[0])) {
    if (await askFile({ url: singles[0], quality: q, connections: c })) return true;
  }
  let added = 0;
  for (const url of singles) if (await addReq({ url, quality: q, connections: c })) added++;
  if (added) {
    toast(`${t("added")}${added > 1 ? ` (${added})` : ""}`, { ttl: 3500, actions: isOmni() && curView !== "downloads" ? [{ label: t("view_downloads"), fn: () => setView("downloads") }] : [] });
  }
  if (lists.length) openPlaylist(lists[0], quality, conns);
  return true;
}

// ---------- "Download file" dialog ----------
const FCATS = ["video", "music", "docs", "programs", "archives", "images", "other"];
const FFOLDER = { video: "Video", music: "Music", docs: "Documents", programs: "Programs", archives: "Compressed", images: "Images", other: "Other" };
let fd = null; // { req, info, dirTouched }
const joinPath = (base, name) => String(base).replace(/[\\/]+$/, "") + (String(base).includes("\\") ? "\\" : "/") + name;
const stemOf = (n) => String(n || "download").replace(/\.[^.]*$/, "") || "download";
function catDir(cat) { return (settings.category_dirs && settings.category_dirs[cat]) || joinPath(settings.download_dir, FFOLDER[cat]); }

/** Probe the link and open the dialog. Returns false when the link is not a plain file (caller adds it directly). */
async function askFile(req) {
  let info = null;
  try { info = await invoke("probe_url", { url: req.url, referer: req.referer || null }); } catch (_) { info = { kind: "http", name: "", size: null, resumable: false, mime: null, host: "", probe_failed: true }; }
  if (info.kind !== "http") return false;
  openFileDialog(req, info);
  return true;
}
function openFileDialog(req, info) {
  fd = { req, info, dirTouched: false };
  const name = req.filename || info.name || (() => { try { return decodeURIComponent(new URL(req.url).pathname.split("/").pop()) || ""; } catch (_) { return ""; } })() || t("fd_unknown");
  fd.name = name;
  $("#fd-url").value = req.url;
  $("#fd-name").textContent = name;
  $("#fd-size").textContent = info.size ? fmtBytes(info.size) : "—";
  const chips = $("#fd-chips");
  chips.textContent = "";
  const chip = (txt, cls) => { const s = document.createElement("span"); s.textContent = txt; if (cls) s.className = cls; chips.appendChild(s); };
  if (!info.probe_failed) chip(info.resumable ? "✓ " + t("fd_resumable") : t("fd_not_resumable"), info.resumable ? "ok" : "");
  if (info.mime) chip(info.mime);
  if (info.host) chip(info.host);
  const sel = $("#fd-cat");
  sel.textContent = "";
  for (const c of FCATS) { const o = document.createElement("option"); o.value = c; o.textContent = t("cat_" + c); sel.appendChild(o); }
  sel.value = EXT_MAP.get(extOf(name)) || EXT_MAP.get(extOf(req.url)) || "other";
  $("#fd-note").value = req.note || "";
  $("#fd-own").checked = false;
  $("#fd-remember").checked = false;
  $("#fd-hist-list").hidden = true;
  applyFdCat(true);
  openDlg("dlg-file");
}
function applyFdCat(force) {
  if (!fd) return;
  const cat = $("#fd-cat").value;
  $("#fd-remember-l").textContent = `${t("fd_remember")} ${t("cat_" + cat)}`;
  if (force || !fd.dirTouched) $("#fd-dir").value = (fd.req.dir && force && fd.req.dir) || catDir(cat);
  refreshFree();
}
async function refreshFree() {
  const dir = $("#fd-dir").value.trim();
  $("#fd-free").textContent = "";
  if (!dir) return;
  const n = await invoke("free_space", { dir }).catch(() => null);
  if (n != null && $("#fd-dir").value.trim() === dir) $("#fd-free").textContent = `${fmtBytes(n)} ${t("fd_free")}`;
}
async function startFileDownload(later) {
  if (!fd) return;
  let dir = $("#fd-dir").value.trim() || settings.download_dir;
  const cat = $("#fd-cat").value;
  if ($("#fd-own").checked) dir = joinPath(dir, stemOf(fd.name).replace(/[<>:"/\\|?*]+/g, "_"));
  const base = $("#fd-dir").value.trim() || settings.download_dir;
  const req = { ...fd.req, ask: false, dir, filename: fd.req.filename || fd.info.name || undefined, note: $("#fd-note").value.trim() || undefined, paused: !!later };
  if (!(await addReq(req))) return;
  invoke("remember_dir", { category: $("#fd-remember").checked ? cat : null, dir: base }).catch(() => {});
  settings.recent_dirs = [base, ...(settings.recent_dirs || []).filter((d) => d !== base)].slice(0, 8);
  if ($("#fd-remember").checked) settings.category_dirs = { ...(settings.category_dirs || {}), [cat]: base };
  $("#dlg-file").hidden = true;
  toast(`${t("added")}${later ? " ⏸" : ""}`, { ttl: 3000 });
  fd = null;
}
function initFileDialog() {
  $("#fd-cat").addEventListener("change", () => applyFdCat(false));
  $("#fd-dir").addEventListener("input", () => { if (fd) fd.dirTouched = true; refreshFree(); });
  $("#fd-browse").addEventListener("click", async () => {
    const d = await invoke("pick_folder").catch(() => null);
    if (d) { $("#fd-dir").value = d; if (fd) fd.dirTouched = true; refreshFree(); }
  });
  $("#fd-copy").addEventListener("click", () => navigator.clipboard && navigator.clipboard.writeText($("#fd-url").value).then(() => toast(t("copied") || "OK", { ttl: 1500 })).catch(() => {}));
  $("#fd-hist").addEventListener("click", (e) => {
    e.stopPropagation();
    const box = $("#fd-hist-list");
    box.textContent = "";
    for (const d of settings.recent_dirs || []) {
      const b = document.createElement("button");
      b.textContent = d;
      b.title = d;
      b.onclick = () => { $("#fd-dir").value = d; if (fd) fd.dirTouched = true; box.hidden = true; refreshFree(); };
      box.appendChild(b);
    }
    box.hidden = box.hidden ? !box.children.length : true;
  });
  document.addEventListener("click", () => { $("#fd-hist-list").hidden = true; });
  $("#fd-go").addEventListener("click", () => startFileDownload(false));
  $("#fd-later").addEventListener("click", () => startFileDownload(true));
}

// ---------- "Download complete" dialog ----------
const startedAt = new Map();
let ddTask = null;
function maybeShowDone(prev, info) {
  if (settings.done_dialog === false) return;
  if (!prev || prev.status === "done" || info.status !== "done" || !info.file) return;
  // Only for the last running download, so a batch does not open dozens of dialogs.
  for (const x of tasks.values()) if (x.id !== info.id && (x.status === "running" || x.status === "queued")) return;
  ddTask = info;
  const secs = Math.max(1, Math.round((Date.now() - (startedAt.get(info.id) || Date.now() - 1000)) / 1000));
  const size = info.total || info.downloaded || 0;
  const name = String(info.file).split(/[\\/]/).pop();
  $("#dd-name").textContent = name;
  $("#dd-sub").textContent = `${fmtBytes(size)} · ${t("dd_finished_in")} ${secs}s · ${t("dd_average")} ${fmtBytes(size / secs)}/s`;
  $("#dd-path").textContent = String(info.file);
  $("#dd-extract").hidden = !/\.zip$/i.test(name);
  $("#dd-never").checked = false;
  openDlg("dlg-done");
}
function closeDone() {
  if ($("#dd-never").checked && settings.done_dialog !== false) {
    settings.done_dialog = false;
    invoke("save_settings", { settings }).catch(() => {});
    $("#s-done") && ($("#s-done").checked = false);
  }
  $("#dlg-done").hidden = true;
}
function initDoneDialog() {
  $("#dlg-done [data-close]").addEventListener("click", closeDone);
  $("#dd-open").addEventListener("click", () => { if (ddTask) invoke("open_task", { id: ddTask.id }).catch((e) => toast(String(e))); closeDone(); });
  $("#dd-folder").addEventListener("click", () => { if (ddTask) invoke("reveal_task", { id: ddTask.id }).catch((e) => toast(String(e))); closeDone(); });
  $("#dd-copy").addEventListener("click", () => navigator.clipboard && navigator.clipboard.writeText($("#dd-path").textContent).catch(() => {}));
  $("#dd-extract").addEventListener("click", async () => {
    if (!ddTask) return;
    try { toast(`${t("dd_extracted")} ${await invoke("extract_task", { id: ddTask.id })}`, { ttl: 6000 }); } catch (e) { toast(String(e), { ttl: 6000 }); }
  });
}

// ---------- playlist picker ----------
let plInfo = null;
let plSel = new Set();
let plConns = 0;
function plRefresh() {
  const n = plSel.size;
  $("#pl-count").textContent = `${n} / ${plInfo ? plInfo.entries.length : 0} ${t("pl_selected")}`;
  $("#pl-go").disabled = n === 0;
  $("#pl-go").textContent = n ? `${t("download")} (${n})` : t("download");
  $$("#pl-list .pl-item input").forEach((cb) => (cb.checked = plSel.has(Number(cb.dataset.i))));
}
async function openPlaylist(url, quality, conns) {
  plInfo = null; plSel = new Set(); plConns = conns || 0;
  $("#pl-title").textContent = "Playlist";
  $("#pl-loading").hidden = false; $("#pl-loading").textContent = t("pl_loading");
  $("#pl-body").hidden = true;
  $("#pl-go").disabled = true;
  $("#pl-quality").innerHTML = $("#quality").innerHTML;
  $("#pl-quality").value = quality || "best";
  openDlg("dlg-playlist");
  try {
    plInfo = await invoke("analyze_playlist", { url });
  } catch (e) {
    $("#dlg-playlist").hidden = true;
    toast(String(e), { ttl: 9000 });
    return;
  }
  $("#pl-title").textContent = plInfo.title + (plInfo.uploader ? ` · ${plInfo.uploader}` : "");
  const list = $("#pl-list");
  list.innerHTML = "";
  plInfo.entries.forEach((e, i) => {
    plSel.add(i);
    const row = document.createElement("label");
    row.className = "pl-item";
    row.innerHTML = '<input type="checkbox" checked><span class="n"></span><span class="t"></span><span class="d"></span>';
    const cb = $("input", row);
    cb.dataset.i = i;
    $(".n", row).textContent = i + 1;
    $(".t", row).textContent = e.title;
    $(".t", row).title = e.title;
    $(".d", row).textContent = fmtDur(e.duration);
    cb.addEventListener("change", () => { cb.checked ? plSel.add(i) : plSel.delete(i); plRefresh(); });
    list.appendChild(row);
  });
  $("#pl-loading").hidden = true;
  $("#pl-body").hidden = false;
  plRefresh();
}
async function plDownload() {
  if (!plInfo || !plSel.size) return;
  const q = $("#pl-quality").value;
  const dir = $("#pl-folder").checked ? plInfo.folder : undefined;
  const picks = [...plSel].sort((a, b) => a - b).map((i) => plInfo.entries[i]);
  $("#pl-go").disabled = true;
  try {
    for (const e of picks) await invoke("add_task", { req: { url: e.url, quality: q, connections: plConns || settings.connections, dir } });
    $("#dlg-playlist").hidden = true;
    toast(`${t("added")} (${picks.length})`, { ttl: 4000, actions: isOmni() && curView !== "downloads" ? [{ label: t("view_downloads"), fn: () => setView("downloads") }] : [] });
  } catch (e) {
    toast(String(e));
    $("#pl-go").disabled = false;
  }
}
async function addFromDialog() {
  if (await addUrls($("#url").value, $("#quality").value, Number($("#conns").value))) {
    $("#url").value = "";
    $("#dlg-add").hidden = true;
  }
}

async function checkLink() {
  const url = urlLines($("#url").value)[0] || "";
  if (!/^https?:\/\//i.test(url)) { toast(t("bad_url")); return; }
  const pv = $("#preview");
  pv.hidden = false;
  pv.textContent = t("checking");
  try {
    const info = await invoke("analyze_url", { url });
    pv.innerHTML = "";
    if (info.thumbnail) {
      const img = document.createElement("img");
      img.src = info.thumbnail;
      img.referrerPolicy = "no-referrer";
      pv.appendChild(img);
    }
    const d = document.createElement("div");
    const ti = document.createElement("div");
    ti.className = "pv-title";
    ti.textContent = info.title;
    d.appendChild(ti);
    const meta = [];
    if (info.uploader) meta.push(`${t("by")}: ${info.uploader}`);
    if (info.duration) meta.push(`${t("duration")}: ${fmtDur(info.duration)}`);
    if (info.heights.length) meta.push(`${t("heights")}: ${info.heights.map((h) => h + "p").join(", ")}`);
    const mm = document.createElement("div");
    mm.className = "muted";
    mm.textContent = meta.join("  ·  ");
    d.appendChild(mm);
    pv.appendChild(d);
  } catch (e) {
    pv.textContent = String(e);
  }
}

// ---------- settings ----------
function fillConns(sel, current) {
  sel.innerHTML = "";
  const list = [1, 2, 4, 8, 16, 32, 64];
  if (!list.includes(current)) list.push(current);
  for (const n of list.sort((a, b) => a - b)) {
    const o = document.createElement("option");
    o.value = n;
    o.textContent = n + " " + t("threads");
    sel.appendChild(o);
  }
  sel.value = String(current);
}

function renderAppearanceForm() {
  $$("#theme-opts button").forEach((b) => b.classList.toggle("active", b.dataset.theme === ap.theme));
  $$("#layout-opts button").forEach((b) => b.classList.toggle("active", b.dataset.layout === ap.layout));
  const sw = $("#swatches");
  sw.innerHTML = "";
  for (const c of ACCENTS) {
    const b = document.createElement("button");
    b.className = "sw" + (c === ap.accent ? " active" : "");
    b.style.background = c;
    b.title = c;
    b.addEventListener("click", () => { ap.accent = c; renderAppearanceForm(); updateRestartNote(); });
    sw.appendChild(b);
  }
  $("#s-accent").value = ap.accent;
  $("#accent-hex").textContent = ap.accent;
  $("#s-blur").value = ap.bg_blur; $("#o-blur").textContent = ap.bg_blur + "px";
  $("#s-dim").value = ap.bg_dim; $("#o-dim").textContent = ap.bg_dim + "%";
  renderBgThumb();
}
async function renderBgThumb() {
  const th = $("#bg-thumb");
  if (!ap.background) { th.style.backgroundImage = ""; th.firstElementChild && (th.firstElementChild.hidden = false); return; }
  if (th.firstElementChild) th.firstElementChild.hidden = true;
  try {
    const url = await invoke("background_data", { path: ap.background });
    th.style.backgroundImage = `url("${url}")`;
  } catch (e) {
    th.style.backgroundImage = "";
    toast(t("bg_error") + ": " + e);
  }
}
function updateRestartNote() {
  const a = applied, b = ap;
  const changed = a.accent !== b.accent.toLowerCase() || a.theme !== b.theme || a.layout !== b.layout || a.background !== b.background || a.bg_blur !== b.bg_blur || a.bg_dim !== b.bg_dim;
  $("#restart-note").hidden = !changed;
}

function loadSettingsForm() {
  $("#s-language").value = settings.language;
  $("#s-dir").value = settings.download_dir;
  fillConns($("#s-conns"), settings.connections);
  $("#s-concurrent").value = settings.max_concurrent;
  $("#s-proxy").value = settings.proxy || "";
  $("#s-clip").checked = settings.clipboard_watch;
  $("#s-autoupd").checked = settings.auto_update_check !== false;
  $("#s-clip-auto").checked = settings.clipboard_auto;
  $("#s-confirm").checked = settings.confirm_dialog !== false;
  $("#s-done").checked = settings.done_dialog !== false;
  $("#s-bridge").checked = settings.bridge_enabled;
  $("#s-port").value = settings.bridge_port;
  fillConns($("#conns"), settings.connections);
  ap = appearanceOf(settings);
  renderAppearanceForm();
  updateRestartNote();
}

function refreshStatus() {
  const b = $("#bridge-state");
  b.textContent = settings.bridge_enabled ? t("bridge_on") : t("bridge_off");
  b.parentElement.classList.toggle("on", !!settings.bridge_enabled);
  $("#st-dir").textContent = String(settings.download_dir || "");
}

async function saveSettings() {
  const next = {
    ...settings,
    language: $("#s-language").value,
    download_dir: $("#s-dir").value.trim() || settings.download_dir,
    connections: Number($("#s-conns").value),
    max_concurrent: Number($("#s-concurrent").value) || 3,
    proxy: $("#s-proxy").value.trim() || null,
    clipboard_watch: $("#s-clip").checked,
    clipboard_auto: $("#s-clip-auto").checked,
    confirm_dialog: $("#s-confirm").checked,
    done_dialog: $("#s-done").checked,
    bridge_enabled: $("#s-bridge").checked,
    bridge_port: Number($("#s-port").value) || settings.bridge_port,
    accent: ap.accent.toLowerCase(), theme: ap.theme, layout: ap.layout, background: ap.background,
    auto_update_check: $("#s-autoupd").checked,
    bg_blur: ap.bg_blur, bg_dim: ap.bg_dim,
  };
  try {
    await invoke("save_settings", { settings: next });
    settings = await invoke("get_settings");
    lang = settings.language;
    loadSettingsForm();
    applyLang();
    refreshStatus();
    toast(t("saved"), { ttl: 2500 });
  } catch (e) {
    toast(String(e));
  }
}

async function refreshTools() {
  try {
    const s = await invoke("tools_status");
    $("#t-ytdlp").textContent = s.ytdlp ? `${t("installed")} (${s.ytdlp})` : t("missing");
    $("#t-ytdlp").title = s.ytdlp ? s.ytdlp_path || "" : "";
    $("#t-ffmpeg").textContent = s.ffmpeg ? t("installed") : t("missing");
    $("#t-ffmpeg").title = s.ffmpeg ? s.ffmpeg_path || "" : "";
    $("#t-torrent").textContent = s.torrent ? t("torrent_on") : t("torrent_off");
    $("#about-ver").textContent = "v" + s.version;
  } catch (_) {}
}

async function runTool(btn, cmd) {
  const old = btn.textContent;
  btn.disabled = true;
  btn.textContent = t("working");
  try {
    toast((await invoke(cmd)) || "OK", { ttl: 8000 });
  } catch (e) {
    toast(String(e), { ttl: 10000 });
  } finally {
    btn.disabled = false;
    btn.textContent = old;
    refreshTools();
  }
}


// ---------- updates ----------
let upd = null;
let bannerDismissed = false;
function showUpdate() {
  const av = !!(upd && upd.available);
  $("#update-banner").hidden = !(av && !bannerDismissed);
  $("#upd-text").textContent = av ? t("upd_available").replace("{v}", upd.latest) : "";
  $("#nav-upd").hidden = !av;
  $("#btn-upd-apply").hidden = !av;
  const st = $("#upd-status");
  if (!upd) st.textContent = t("upd_unknown");
  else st.textContent = av ? t("upd_available").replace("{v}", upd.latest) + ` (${t("upd_current")} ${upd.current})` : `${t("upd_uptodate")} (v${upd.current})`;
}
async function checkUpdate(manual) {
  const btn = $("#btn-upd-check");
  if (manual) { btn.disabled = true; $("#upd-status").textContent = t("upd_checking"); }
  try {
    upd = await invoke("check_update");
    if (manual) bannerDismissed = false;
  } catch (e) {
    if (manual) toast(String(e), { ttl: 8000 });
  }
  btn.disabled = false;
  showUpdate();
}
async function applyUpdate(btn) {
  const olds = [$("#btn-upd-now").textContent, $("#btn-upd-apply").textContent];
  for (const b of [$("#btn-upd-now"), $("#btn-upd-apply")]) { b.disabled = true; b.textContent = t("upd_downloading"); }
  try {
    const r = await invoke("apply_update");
    if (r === "restarting") toast(t("upd_restarting"), { ttl: 8000 });
    else if (r === "page") toast(t("upd_page"), { ttl: 6000 });
  } catch (e) {
    toast(String(e), { ttl: 10000 });
  }
  [$("#btn-upd-now"), $("#btn-upd-apply")].forEach((b, i) => { b.disabled = false; b.textContent = olds[i]; });
}

// ---------- first-run welcome ----------
let wStep = 0;
let wBusy = false;
function wShow(n) {
  wStep = Math.max(0, Math.min(3, n));
  $$("#dlg-welcome .wstep").forEach((s) => s.classList.toggle("active", Number(s.dataset.step) === wStep));
  $$("#w-dots i").forEach((d, i) => d.classList.toggle("on", i === wStep));
  $("#w-back").hidden = wStep === 0;
  $("#w-skip").hidden = wStep === 3;
  $("#w-next").textContent = wStep === 0 ? t("start") : wStep === 3 ? t("finish") : t("next");
  if (wStep === 1) wCheckTools();
  if (wStep === 2) wCheckExt();
}
async function wFinish() {
  closeDlgs();
  $("#dlg-welcome").hidden = true;
  if (!settings.welcomed) {
    try {
      await invoke("save_settings", { settings: { ...settings, welcomed: true } });
      settings = await invoke("get_settings");
    } catch (_) {}
  }
}
function openWelcome() {
  $("#w-language").value = lang;
  wShow(0);
  openDlg("dlg-welcome");
}
let wTools = { ytdlp: false, ffmpeg: false };
async function wCheckTools() {
  try {
    const s = await invoke("tools_status");
    wTools = { ytdlp: !!s.ytdlp, ffmpeg: !!s.ffmpeg };
    $("#w-ytdlp").textContent = s.ytdlp ? `${t("tool_ok")} (${s.ytdlp})` : t("tool_missing");
    $("#w-ffmpeg").textContent = s.ffmpeg ? t("tool_ok") : t("tool_missing");
    $("#w-btn-ytdlp").hidden = !!s.ytdlp;
    $("#w-btn-ffmpeg").hidden = !!s.ffmpeg;
    const missing = [!s.ytdlp && "yt-dlp", !s.ffmpeg && "FFmpeg"].filter(Boolean);
    $("#w-tools-ask").hidden = missing.length === 0;
    $("#w-tools-ask-text").textContent = t("tools_missing_n") + missing.join(", ");
    $("#w-ffmpeg-os").hidden = !(missing.includes("FFmpeg") && !/windows/i.test(navigator.userAgent));
  } catch (_) {}
}
async function wInstall(btn, cmd) {
  const old = btn.textContent;
  btn.disabled = true;
  btn.textContent = t("working");
  try { toast((await invoke(cmd)) || "OK", { ttl: 5000 }); }
  catch (e) { toast(String(e), { ttl: 9000 }); }
  btn.disabled = false;
  btn.textContent = old;
  await wCheckTools();
  refreshTools();
}
let extPath = null;
async function wCheckExt() {
  extPath = await invoke("extension_path").catch(() => null);
  $("#w-ext-state").textContent = extPath ? t("w2_have") : t("w2_none");
  await wShowExtHelp();
}
async function wShowExtHelp() {
  $("#w-ext-help").hidden = !extPath;
  if (!extPath) return;
  $("#w-ext-path").textContent = extPath;
  const box = $("#w-browsers");
  box.innerHTML = "";
  let list = [];
  try { list = await invoke("detect_browsers"); } catch (_) {}
  if (!list.length) { const p = document.createElement("p"); p.className = "muted"; p.textContent = t("no_browser"); box.appendChild(p); return; }
  for (const b of list) {
    const btn = document.createElement("button");
    btn.className = "ghost";
    btn.innerHTML = `<i data-ic="window"></i><span></span>`;
    $("span", btn).textContent = `${t("open_ext_page")} · ${b.name}`;
    paintIcons(btn);
    btn.addEventListener("click", () => invoke("open_browser_extensions", { id: b.id }).catch((e) => toast(String(e))));
    box.appendChild(btn);
  }
}
async function wGetExt(btn) {
  const old = btn.textContent;
  btn.disabled = true;
  btn.textContent = t("working");
  try { extPath = await invoke("install_extension"); }
  catch (e) { toast(String(e), { ttl: 9000 }); }
  btn.disabled = false;
  btn.textContent = old;
  $("#w-ext-state").textContent = extPath ? t("w2_have") : t("w2_none");
  await wShowExtHelp();
}
function wireWelcome() {
  $("#w-next").addEventListener("click", () => (wStep === 3 ? wFinish() : wShow(wStep + 1)));
  $("#w-back").addEventListener("click", () => wShow(wStep - 1));
  $("#w-skip").addEventListener("click", wFinish);
  $("#w-language").addEventListener("change", async (e) => {
    lang = e.target.value;
    applyLang();
    wShow(wStep);
    try {
      await invoke("save_settings", { settings: { ...settings, language: lang } });
      settings = await invoke("get_settings");
    } catch (_) {}
  });
  $("#w-btn-ytdlp").addEventListener("click", (e) => wInstall(e.currentTarget, "install_ytdlp"));
  $("#w-btn-ffmpeg").addEventListener("click", (e) => wInstall(e.currentTarget, "install_ffmpeg"));
  $("#w-btn-all").addEventListener("click", async (e) => {
    const b = e.currentTarget; b.disabled = true;
    if (!wTools.ytdlp) await wInstall($("#w-btn-ytdlp"), "install_ytdlp");
    if (!wTools.ffmpeg) await wInstall($("#w-btn-ffmpeg"), "install_ffmpeg");
    b.disabled = false;
  });
  $("#w-btn-ext").addEventListener("click", (e) => wGetExt(e.currentTarget));
  $("#w-btn-copy").addEventListener("click", async () => {
    try { await navigator.clipboard.writeText(extPath || ""); toast(t("copied"), { ttl: 1800 }); } catch (_) {}
  });
  $("#w-btn-folder").addEventListener("click", () => invoke("open_extension_folder").catch((e) => toast(String(e))));
  $("#btn-show-welcome").addEventListener("click", () => { closeDlgs(); openWelcome(); });
}

// ---------- events from the core ----------
function handleEvent(ev) {
  switch (ev.type) {
    case "task": {
      const { type, ...info } = ev;
      const prev = tasks.get(info.id);
      if (info.status === "running" && !startedAt.has(info.id)) startedAt.set(info.id, Date.now());
      upsert(info);
      maybeShowDone(prev, info);
      break;
    }
    case "ask": askFile(ev.req).then((shown) => { if (!shown) addReq(ev.req); }); break;
    case "removed": removeTask(ev.id); break;
    case "clipboard":
      toast(t("clip_found"), {
        url: ev.url, ttl: 12000,
        actions: [
          { label: t("clip_dl"), primary: true, fn: () => addUrls(ev.url, $("#quality").value, 0, { noAsk: true }) },
          { label: t("clip_ignore") },
        ],
      });
      break;
    case "extension": toast(t("from_browser"), { url: ev.url, ttl: 4000 }); break;
    case "tool":
      toast(`${ev.name}: ${ev.message}`, { ttl: ev.done ? 6000 : 3000 });
      if (ev.done) refreshTools();
      break;
  }
}

const selIds = () => [...selected].filter((id) => tasks.has(id));
const looksLikeUrl = (s) => /^(https?:\/\/|magnet:\?)\S+$/i.test((s || "").trim());

// ---------- wiring ----------
async function init() {
  paintIcons();
  settings = await invoke("get_settings");
  lang = settings.language || "vi";
  applied = appearanceOf(settings);
  await applyAppearance(settings);
  loadSettingsForm();
  initFileDialog();
  initDoneDialog();
  refreshStatus();
  applyLang();

  $$(".nav[data-scope]").forEach((b) => b.addEventListener("click", () => {
    scope = b.dataset.scope;
    $$(".nav[data-scope]").forEach((x) => x.classList.toggle("active", x === b));
    rerenderAll();
  }));
  $$(".nav[data-view]").forEach((b) => b.addEventListener("click", () => setView(b.dataset.view)));
  $$(".chip").forEach((b) => b.addEventListener("click", () => {
    filter = b.dataset.filter;
    $$(".chip").forEach((x) => x.classList.toggle("active", x === b));
    rerenderAll();
  }));
  $("#search").addEventListener("input", (e) => { query = e.target.value.trim().toLowerCase(); rerenderAll(); });

  $("#btn-open-add").addEventListener("click", () => openAdd());
  $("#btn-empty-add").addEventListener("click", () => openAdd());
  $("#btn-add").addEventListener("click", addFromDialog);
  $("#btn-check").addEventListener("click", checkLink);
  $("#url").addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); addFromDialog(); } });
  $("#btn-pause-all").addEventListener("click", () => invoke("pause_all"));
  $("#btn-resume-all").addEventListener("click", () => invoke("resume_all"));
  $("#btn-clear").addEventListener("click", () => invoke("clear_finished"));
  $("#btn-cancel-all").addEventListener("click", async () => {
    const n = [...tasks.values()].filter((x) => x.status !== "done").length;
    if (n && (await askConfirm(t("cancel_all"), `${t("cancel_all_q")} (${n})`, t("cancel_all")))) invoke("cancel_all");
  });
  $("#btn-remove-all").addEventListener("click", async () => {
    if (tasks.size && (await askConfirm(t("remove_all"), `${t("remove_all_q")} (${tasks.size})`, t("remove_all")))) invoke("remove_all");
  });
  $("#btn-pause-sel").addEventListener("click", () => selIds().forEach((id) => invoke("pause_task", { id })));
  $("#btn-resume-sel").addEventListener("click", () => selIds().forEach((id) => invoke("resume_task", { id })));
  $("#btn-remove-sel").addEventListener("click", () => selIds().forEach((id) => invoke("remove_task", { id, deleteFiles: false })));

  $("#btn-settings").addEventListener("click", () => openSettings());
  $$("[data-close]").forEach((b) => b.addEventListener("click", () => (b.closest("#dlg-settings") ? closeSettings() : closeDlgs())));
  $$(".overlay").forEach((o) => o.addEventListener("mousedown", (e) => { if (e.target === o) closeDlgs(); }));
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") closeDlgs(); });
  $$(".snav").forEach((b) => b.addEventListener("click", () => setPane(b.dataset.pane)));
  $("#btn-save").addEventListener("click", saveSettings);
  $("#pl-all").addEventListener("click", () => { plSel = new Set(plInfo.entries.map((_, i) => i)); plRefresh(); });
  $("#pl-none").addEventListener("click", () => { plSel = new Set(); plRefresh(); });
  $("#pl-go").addEventListener("click", plDownload);
  $("#btn-upd-check").addEventListener("click", () => checkUpdate(true));
  $("#btn-upd-now").addEventListener("click", (e) => applyUpdate(e.currentTarget));
  $("#btn-upd-apply").addEventListener("click", (e) => applyUpdate(e.currentTarget));
  $("#btn-upd-x").addEventListener("click", () => { bannerDismissed = true; showUpdate(); });
  $("#home-url").addEventListener("keydown", async (e) => {
    if (e.key !== "Enter") return;
    if (await addUrls(e.target.value)) e.target.value = "";
  });
  $("#h-many").addEventListener("click", () => openAdd($("#home-url").value.trim() || undefined));
  $("#h-adv").addEventListener("click", () => openAdd($("#home-url").value.trim() || undefined));
  $$("#layout-opts button").forEach((b) => b.addEventListener("click", () => { ap.layout = b.dataset.layout; renderAppearanceForm(); updateRestartNote(); }));
  $("#btn-pick").addEventListener("click", async () => {
    const p = await invoke("pick_folder");
    if (p) $("#s-dir").value = p;
  });
  $("#btn-ytdlp").addEventListener("click", (e) => runTool(e.currentTarget, "install_ytdlp"));
  $("#btn-ffmpeg").addEventListener("click", (e) => runTool(e.currentTarget, "install_ffmpeg"));

  // appearance controls: edited here, applied after a restart
  $$("#theme-opts button").forEach((b) => b.addEventListener("click", () => { ap.theme = b.dataset.theme; renderAppearanceForm(); updateRestartNote(); }));
  $("#s-accent").addEventListener("input", (e) => { ap.accent = e.target.value; renderAppearanceForm(); updateRestartNote(); });
  $("#s-blur").addEventListener("input", (e) => { ap.bg_blur = Number(e.target.value); $("#o-blur").textContent = ap.bg_blur + "px"; updateRestartNote(); });
  $("#s-dim").addEventListener("input", (e) => { ap.bg_dim = Number(e.target.value); $("#o-dim").textContent = ap.bg_dim + "%"; updateRestartNote(); });
  $("#btn-bg-pick").addEventListener("click", async () => {
    const p = await invoke("pick_image");
    if (p) { ap.background = p; renderAppearanceForm(); updateRestartNote(); }
  });
  $("#btn-bg-clear").addEventListener("click", () => { ap.background = null; renderAppearanceForm(); updateRestartNote(); });
  $("#btn-restart").addEventListener("click", async () => {
    await saveSettings();
    invoke("restart_app");
  });

  // paste / drop a link anywhere
  document.addEventListener("paste", (e) => {
    if (/^(INPUT|TEXTAREA|SELECT)$/.test((e.target.tagName || ""))) return;
    const txt = (e.clipboardData && e.clipboardData.getData("text")) || "";
    if (looksLikeUrl(txt)) {
      e.preventDefault();
      if (isOmni() && curView === "home") addUrls(txt); else openAdd(txt.trim());
    }
  });
  document.addEventListener("dragover", (e) => e.preventDefault());
  document.addEventListener("drop", (e) => {
    e.preventDefault();
    const txt = e.dataTransfer.getData("text/uri-list") || e.dataTransfer.getData("text/plain") || "";
    const first = txt.split(/\r?\n/).find((l) => looksLikeUrl(l));
    if (first) openAdd(first.trim());
  });

  wireWelcome();
  if (isOmni()) { $(".content").appendChild($("#dlg-settings")); setView("home"); }
  showUpdate();
  if (settings.auto_update_check !== false) setTimeout(() => checkUpdate(false), 2500);
  await listen("rg-event", (e) => handleEvent(e.payload));
  await listen("rg-resync", () => reloadAll());
  await reloadAll();
  refreshSummary();
  drawSpark();
  if (!settings.welcomed) openWelcome();
}

init().catch((e) => {
  document.body.insertAdjacentText("afterbegin", "Init error: " + e);
});
