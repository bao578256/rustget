"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

let lang = "vi";
let settings = null;
let filter = "all";
const tasks = new Map(); // id -> TaskInfo
const cards = new Map(); // id -> element
const t = (k) => (I18N[lang] && I18N[lang][k]) || I18N.vi[k] || k;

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
function fmtDur(s) {
  if (!s) return "";
  return fmtEta(Math.round(s));
}
function hostOf(u) {
  try { return new URL(u).host; } catch { return u.startsWith("magnet:") ? "magnet" : u; }
}

// ---------- i18n ----------
function applyLang() {
  document.documentElement.lang = lang;
  $$("[data-i18n]").forEach((e) => (e.textContent = t(e.dataset.i18n)));
  $$("[data-i18n-ph]").forEach((e) => (e.placeholder = t(e.dataset.i18nPh)));
  $$("[data-i18n-title]").forEach((e) => (e.title = t(e.dataset.i18nTitle)));
  for (const [id, info] of tasks) renderCard(info, true);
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

// ---------- task cards ----------
function isActive(s) { return s === "running" || s === "queued" || s === "paused"; }

function matchesFilter(info) {
  if (filter === "all") return true;
  if (filter === "active") return isActive(info.status);
  return info.status === filter;
}

function mkBtn(label, fn, cls) {
  const b = document.createElement("button");
  b.textContent = label;
  if (cls) b.className = cls;
  b.addEventListener("click", (e) => { e.stopPropagation(); fn(b); });
  return b;
}

function renderCard(info, force) {
  let el = cards.get(info.id);
  if (!el) {
    el = document.createElement("div");
    el.className = "task";
    el.innerHTML = `
      <div class="kind"></div>
      <div class="t-main">
        <div class="t-title"></div>
        <div class="t-sub"></div>
        <div class="bar"><i></i></div>
        <div class="t-stats"></div>
        <div class="t-err" hidden></div>
      </div>
      <div class="t-actions"></div>`;
    cards.set(info.id, el);
    // newest first
    $("#list").prepend(el);
    force = true;
  }
  el.dataset.kind = info.kind;
  el.dataset.status = info.status;
  el.hidden = !matchesFilter(info);
  $(".kind", el).textContent = t("kind_" + info.kind);
  const title = $(".t-title", el);
  title.textContent = info.title;
  title.title = info.title;
  $(".t-sub", el).textContent = hostOf(info.url);

  const pct = info.total > 0 ? Math.min(100, (info.downloaded / info.total) * 100) : 0;
  const bar = $(".bar", el);
  const indet = info.status === "running" && info.total === 0;
  bar.classList.toggle("indet", indet);
  $("i", bar).style.width = (info.status === "done" ? 100 : pct) + "%";

  const parts = [`<span class="st">${t("st_" + info.status)}</span>`];
  if (info.total > 0) parts.push(`${fmtBytes(info.downloaded)} / ${fmtBytes(info.total)} (${pct.toFixed(1)}%)`);
  else if (info.downloaded > 0) parts.push(fmtBytes(info.downloaded));
  if (info.status === "running") {
    if (info.speed > 0) parts.push(fmtBytes(info.speed) + "/s");
    if (info.eta != null) parts.push(`${t("left")} ${fmtEta(info.eta)}`);
    if (info.kind === "http") parts.push(`${info.connections} ${t("threads")}`);
  }
  $(".t-stats", el).innerHTML = parts.join('<span>·</span>');
  const err = $(".t-err", el);
  err.hidden = !(info.status === "error" && info.error);
  err.textContent = info.error || "";

  // actions: rebuild only when the status changed
  const acts = $(".t-actions", el);
  if (force || acts.dataset.status !== info.status) {
    acts.dataset.status = info.status;
    acts.innerHTML = "";
    const id = info.id;
    if (info.status === "running" || info.status === "queued") {
      acts.appendChild(mkBtn("⏸ " + t("pause"), () => invoke("pause_task", { id })));
    } else if (info.status === "paused") {
      acts.appendChild(mkBtn("▶ " + t("resume"), () => invoke("resume_task", { id }), "primary"));
    } else if (info.status === "error") {
      acts.appendChild(mkBtn("↻ " + t("retry"), () => invoke("resume_task", { id }), "primary"));
    } else if (info.status === "done") {
      acts.appendChild(mkBtn(t("open"), () => invoke("open_task", { id }).catch((e) => toast(String(e)))));
    }
    acts.appendChild(mkBtn("📁", () => invoke("reveal_task", { id }).catch((e) => toast(String(e)))));
    const rm = mkBtn("🗑", (b) => toggleMenu(acts, id));
    rm.title = t("remove");
    acts.appendChild(rm);
  }
}

function toggleMenu(acts, id) {
  const old = $(".menu", acts);
  if (old) { old.remove(); return; }
  $$(".menu").forEach((m) => m.remove());
  const m = document.createElement("div");
  m.className = "menu";
  m.appendChild(mkBtn(t("rm_list"), () => invoke("remove_task", { id, deleteFiles: false })));
  m.appendChild(mkBtn(t("rm_files"), () => invoke("remove_task", { id, deleteFiles: true }), "danger"));
  acts.appendChild(m);
}
document.addEventListener("click", () => $$(".menu").forEach((m) => m.remove()));

function refreshSummary() {
  let speed = 0, active = 0;
  for (const info of tasks.values()) {
    if (info.status === "running") speed += info.speed;
    if (info.status === "running" || info.status === "queued") active++;
  }
  $("#total-speed").textContent = fmtBytes(speed) + "/s";
  const b = $("#badge-active");
  b.hidden = active === 0;
  b.textContent = active;
  const any = [...tasks.values()].some(matchesFilter);
  $("#empty").style.display = tasks.size === 0 || !any ? "block" : "none";
}

function upsert(info) {
  tasks.set(info.id, info);
  renderCard(info);
  refreshSummary();
}

function removeTask(id) {
  tasks.delete(id);
  const el = cards.get(id);
  if (el) { el.remove(); cards.delete(id); }
  refreshSummary();
}

async function reloadAll() {
  const list = await invoke("list_tasks");
  const ids = new Set(list.map((x) => x.id));
  for (const id of [...tasks.keys()]) if (!ids.has(id)) removeTask(id);
  // oldest first so that prepend() leaves the newest on top
  for (const info of [...list].reverse()) upsert(info);
}

// ---------- add ----------
async function addFromBar() {
  const url = $("#url").value.trim();
  if (!url) return;
  if (!/^(https?:\/\/|magnet:\?)/i.test(url)) { toast(t("bad_url")); return; }
  try {
    await invoke("add_task", {
      req: { url, quality: $("#quality").value, connections: Number($("#conns").value) },
    });
    $("#url").value = "";
    $("#preview").hidden = true;
  } catch (e) {
    toast(String(e));
  }
}

async function checkLink() {
  const url = $("#url").value.trim();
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
  for (const n of [1, 2, 4, 8, 16, 32, 64]) {
    const o = document.createElement("option");
    o.value = n;
    o.textContent = n + (n === 1 ? " " : " ") + t("threads");
    sel.appendChild(o);
  }
  sel.value = String(current);
  if (sel.value !== String(current)) {
    const o = document.createElement("option");
    o.value = current; o.textContent = current + " " + t("threads");
    sel.appendChild(o); sel.value = String(current);
  }
}

function loadSettingsForm() {
  $("#s-language").value = settings.language;
  $("#s-dir").value = settings.download_dir;
  fillConns($("#s-conns"), settings.connections);
  $("#s-concurrent").value = settings.max_concurrent;
  $("#s-proxy").value = settings.proxy || "";
  $("#s-clip").checked = settings.clipboard_watch;
  $("#s-clip-auto").checked = settings.clipboard_auto;
  $("#s-bridge").checked = settings.bridge_enabled;
  $("#s-port").value = settings.bridge_port;
  fillConns($("#conns"), settings.connections);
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
    bridge_enabled: $("#s-bridge").checked,
    bridge_port: Number($("#s-port").value) || settings.bridge_port,
  };
  try {
    await invoke("save_settings", { settings: next });
    settings = await invoke("get_settings");
    lang = settings.language;
    loadSettingsForm();
    applyLang();
    toast(t("saved"));
  } catch (e) {
    toast(String(e));
  }
}

async function refreshTools() {
  try {
    const s = await invoke("tools_status");
    $("#t-ytdlp").textContent = s.ytdlp ? `${t("installed")} (${s.ytdlp})` : t("missing");
    $("#t-ffmpeg").textContent = s.ffmpeg ? t("installed") : t("missing");
    $("#t-torrent").textContent = s.torrent ? t("torrent_on") : t("torrent_off");
    $("#about-ver").textContent = "v" + s.version;
  } catch (_) {}
}

async function runTool(btn, cmd) {
  const old = btn.textContent;
  btn.disabled = true;
  btn.textContent = t("working");
  try {
    const msg = await invoke(cmd);
    toast(msg || "OK", { ttl: 8000 });
  } catch (e) {
    toast(String(e), { ttl: 10000 });
  } finally {
    btn.disabled = false;
    btn.textContent = old;
    refreshTools();
  }
}

// ---------- wiring ----------
function setView(name) {
  $$(".nav").forEach((b) => b.classList.toggle("active", b.dataset.view === name));
  $$(".view").forEach((v) => v.classList.toggle("active", v.id === "view-" + name));
  if (name === "settings") refreshTools();
}

function setFilter(f) {
  filter = f;
  $$(".tab").forEach((b) => b.classList.toggle("active", b.dataset.filter === f));
  for (const info of tasks.values()) renderCard(info);
  refreshSummary();
}

function handleEvent(ev) {
  switch (ev.type) {
    case "task": {
      const { type, ...info } = ev;
      upsert(info);
      break;
    }
    case "removed":
      removeTask(ev.id);
      break;
    case "clipboard":
      toast(t("clip_found"), {
        url: ev.url,
        ttl: 12000,
        actions: [
          { label: t("clip_dl"), primary: true, fn: () => invoke("add_task", { req: { url: ev.url, quality: $("#quality").value } }).catch((e) => toast(String(e))) },
          { label: t("clip_ignore") },
        ],
      });
      break;
    case "extension":
      toast(t("from_browser"), { url: ev.url, ttl: 4000 });
      break;
    case "tool":
      toast(`${ev.name}: ${ev.message}`, { ttl: ev.done ? 6000 : 3000 });
      if (ev.done) refreshTools();
      break;
  }
}

async function init() {
  settings = await invoke("get_settings");
  lang = settings.language || "vi";
  loadSettingsForm();
  applyLang();

  $$(".nav").forEach((b) => b.addEventListener("click", () => setView(b.dataset.view)));
  $$(".tab").forEach((b) => b.addEventListener("click", () => setFilter(b.dataset.filter)));
  $("#btn-add").addEventListener("click", addFromBar);
  $("#btn-check").addEventListener("click", checkLink);
  $("#url").addEventListener("keydown", (e) => { if (e.key === "Enter") addFromBar(); });
  $("#btn-pause-all").addEventListener("click", () => invoke("pause_all"));
  $("#btn-resume-all").addEventListener("click", () => invoke("resume_all"));
  $("#btn-clear").addEventListener("click", () => invoke("clear_finished"));
  $("#btn-save").addEventListener("click", saveSettings);
  $("#btn-pick").addEventListener("click", async () => {
    const p = await invoke("pick_folder");
    if (p) $("#s-dir").value = p;
  });
  $("#btn-ytdlp").addEventListener("click", (e) => runTool(e.currentTarget, "install_ytdlp"));
  $("#btn-ffmpeg").addEventListener("click", (e) => runTool(e.currentTarget, "install_ffmpeg"));

  await listen("rg-event", (e) => handleEvent(e.payload));
  await listen("rg-resync", () => reloadAll());
  await reloadAll();
  refreshSummary();
}

init().catch((e) => {
  document.body.insertAdjacentText("afterbegin", "Init error: " + e);
});
