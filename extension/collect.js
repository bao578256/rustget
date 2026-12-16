const $ = (id) => document.getElementById(id);
langReady.then(() => {
const q = new URLSearchParams(location.search);
const type = q.get("type") || "links";
const tabId = Number(q.get("tab"));
const NAMES = { links: "allLinks", images: "allImages", videos: "allVideos" };
$("h").textContent = tx(NAMES[type]);
$("q").placeholder = VI ? "Lọc theo từ khóa…" : "Filter…";
$("all").textContent = VI ? "Chọn tất cả" : "Select all";
$("none").textContent = VI ? "Bỏ chọn" : "Select none";
document.title = "RustGet — " + tx(NAMES[type]);

let items = [], pageUrl = "";
const sel = new Set();

function visible() {
  const f = $("q").value.trim().toLowerCase();
  return items.filter((i) => !f || i.url.toLowerCase().includes(f) || (i.label || "").toLowerCase().includes(f));
}
function updateGo() {
  $("go").textContent = `${tx("download")} (${sel.size})`;
  $("go").disabled = sel.size === 0;
}
function render() {
  const box = $("list");
  box.textContent = "";
  for (const it of visible()) {
    const row = document.createElement("label");
    row.className = "item";
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = sel.has(it.url);
    cb.onchange = () => { cb.checked ? sel.add(it.url) : sel.delete(it.url); updateGo(); };
    row.appendChild(cb);
    if (type === "images") {
      const im = document.createElement("img");
      im.src = it.url; im.referrerPolicy = "no-referrer";
      row.appendChild(im);
    }
    const t = document.createElement("div");
    t.className = "t";
    const a = document.createElement("div");
    a.textContent = it.label || it.url;
    const b = document.createElement("div");
    b.className = "muted";
    b.textContent = it.url + (it.w ? `  ·  ${it.w}×${it.h}` : "");
    t.append(a, b);
    row.appendChild(t);
    box.appendChild(row);
  }
  if (!box.children.length) {
    box.innerHTML = '<div class="muted" style="padding:24px;text-align:center"></div>';
    box.firstChild.textContent = VI ? "Không có mục nào." : "Nothing found.";
  }
  updateGo();
}

(async function init() {
  try {
    const tab = await chrome.tabs.get(tabId);
    pageUrl = tab.url || "";
    $("src").textContent = (tab.title || "") + " — " + pageUrl;
    const res = await chrome.scripting.executeScript({ target: { tabId, allFrames: true }, func: pageCollect, args: [type] });
    const seen = new Set();
    for (const it of res.flatMap((r) => r.result || [])) if (!seen.has(it.url)) { seen.add(it.url); items.push(it); }
    if (type === "videos") {
      const key = "m" + tabId;
      for (const e of (await chrome.storage.session.get(key))[key] || []) if (!seen.has(e.url)) { seen.add(e.url); items.push({ url: e.url, label: lastSegment(e.url) }); }
    }
    if (type === "links") {
      // files first: they are what people usually want from "all links"
      const cfg = await getCfg();
      items.sort((a, b) => extMatches(extOf(b.url), cfg.exts) - extMatches(extOf(a.url), cfg.exts));
    }
  } catch (e) {
    $("src").textContent = String(e);
  }
  $("q").oninput = render;
  $("all").onclick = () => { visible().forEach((i) => sel.add(i.url)); render(); };
  $("none").onclick = () => { sel.clear(); render(); };
  $("go").onclick = async () => {
    if (!(await appAlive())) { $("msg").textContent = tx("offlineMsg"); return; }
    $("go").disabled = true;
    const cfg = await getCfg();
    let ok = 0;
    for (const url of sel) {
      const res = await sendToApp({ url, referer: pageUrl, kind: kindFor(url), quality: cfg.quality }).catch(() => null);
      if (res && res.ok) ok++;
    }
    $("msg").textContent = `${tx("sent")}: ${ok}/${sel.size}`;
    sel.clear();
    render();
  };
  render();
})();
});
