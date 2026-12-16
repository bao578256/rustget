const $ = (id) => document.getElementById(id);
langReady.then(() => {
for (const [id, k] of [["l-cap", "capture"], ["l-cap2", "captureSub"], ["l-media", "media"], ["l-none", "noMedia"], ["l-none2", "noMediaSub"],
  ["l-links", "allLinks"], ["l-images", "allImages"], ["l-videos", "allVideos"], ["l-open", "open"], ["sub", "title"]]) $(id).textContent = tx(k);
$("gear").title = tx("settings");

let tab = null, alive = false;
const say = (m) => { $("msg").textContent = m; };

async function mediaItems() {
  const out = [];
  const seen = new Set();
  const push = (e) => { if (!seen.has(e.url)) { seen.add(e.url); out.push(e); } };
  const key = "m" + tab.id;
  ((await chrome.storage.session.get(key))[key] || []).forEach(push);
  try {
    const res = await chrome.scripting.executeScript({ target: { tabId: tab.id, allFrames: true }, func: pageCollect, args: ["videos"] });
    res.flatMap((r) => r.result || []).forEach((v) => push({ url: v.url, label: v.label, ext: extOf(v.url), kind: kindFor(v.url) }));
  } catch (_) {}
  return out;
}

function render(items) {
  $("n").textContent = items.length;
  $("empty").hidden = items.length > 0;
  $("list").hidden = items.length === 0;
  const list = $("list");
  list.textContent = "";
  for (const it of items) {
    const row = document.createElement("div");
    row.className = "it";
    const t = document.createElement("div");
    t.className = "t";
    const name = document.createElement("div");
    name.textContent = lastSegment((() => { try { return new URL(it.url).pathname; } catch (_) { return it.url; } })()) || it.label || it.url;
    const sub = document.createElement("div");
    sub.className = "muted";
    sub.textContent = (() => { try { return new URL(it.url).host; } catch (_) { return ""; } })() + (it.size ? ` · ${(it.size / 1048576).toFixed(1)} MB` : "");
    t.append(name, sub);
    const tag = document.createElement("span");
    tag.className = "tag";
    tag.textContent = it.ext || "media";
    const b = document.createElement("button");
    b.className = "primary";
    b.textContent = "↓";
    b.title = tx("download");
    b.disabled = !alive;
    b.onclick = async () => {
      const res = await sendToApp({ url: it.url, referer: tab.url, kind: it.kind, quality: (await getCfg()).quality }).catch(() => null);
      say(res && res.ok ? tx("sent") : (res && res.error) || tx("fail"));
    };
    row.append(t, tag, b);
    list.appendChild(row);
  }
}

(async function init() {
  [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const cfg = await getCfg();
  $("intercept").checked = cfg.intercept;
  $("intercept").onchange = (e) => chrome.storage.sync.set({ intercept: e.target.checked });
  const p = await ping();
  alive = !!p;
  $("badge").classList.toggle("on", alive);
  $("badge").textContent = alive ? `${tx("connected")} · v${p.version}` : tx("offline");
  if (!alive) say(tx("offlineMsg"));
  if (tab && /^https?:/i.test(tab.url || "")) render(await mediaItems());
  else render([]);

  document.querySelectorAll(".grid button").forEach((b) => {
    b.onclick = () => {
      if (!tab) return;
      chrome.tabs.create({ url: chrome.runtime.getURL(`collect.html?type=${b.dataset.t}&tab=${tab.id}`) });
      window.close();
    };
  });
  $("open").onclick = async () => {
    if (!alive) return say(tx("offlineMsg"));
    await api("/show", { method: "POST" }).catch(() => {});
    window.close();
  };
  $("gear").onclick = () => { chrome.runtime.openOptionsPage(); window.close(); };
})();
});
