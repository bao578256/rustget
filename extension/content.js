// Floating "Download" button on videos + remembers the bypass key.
(() => {
  if (window.__rustgetContent) return;
  window.__rustgetContent = true;
  let cfg = { floatBtn: true, smallBtn: false, bypassKey: "Alt" };
  const load = () => chrome.storage.sync.get(["floatBtn", "smallBtn", "bypassKey"]).then((s) => { cfg = { ...cfg, ...s }; });
  load();
  chrome.storage.onChanged.addListener(load);
  const vi = (navigator.language || "").toLowerCase().startsWith("vi");

  // --- bypass: hold the key while clicking a link to keep the download in the browser
  document.addEventListener("click", (e) => {
    const k = cfg.bypassKey;
    const held = (k === "Alt" && e.altKey) || (k === "Ctrl" && e.ctrlKey) || (k === "Shift" && e.shiftKey);
    if (!held) return;
    const a = e.target.closest && e.target.closest("a[href]");
    if (a) chrome.runtime.sendMessage({ type: "bypass", url: a.href }).catch(() => {});
  }, true);

  // --- floating button
  const host = document.createElement("div");
  host.style.cssText = "all:initial;position:fixed;z-index:2147483647;display:none;";
  const root = host.attachShadow({ mode: "closed" });
  root.innerHTML = `<style>
    button{all:initial;display:flex;align-items:center;gap:6px;font:600 12px "Segoe UI",system-ui,sans-serif;color:#fff;background:#f97316;
      padding:6px 10px;border-radius:999px;cursor:pointer;box-shadow:0 2px 10px rgba(0,0,0,.45)}
    button:hover{background:#fb923c} button.small{padding:7px} button.small span{display:none}
    svg{width:14px;height:14px;fill:none;stroke:#fff;stroke-width:2.4;stroke-linecap:round;stroke-linejoin:round}
  </style><button id="b"><svg viewBox="0 0 24 24"><path d="M12 4v11M7 11l5 5 5-5M5 20h14"/></svg><span></span></button>`;
  const btn = root.getElementById("b");
  let cur = null, hideT = 0;
  const place = () => {
    if (!cur || !cur.isConnected) return (host.style.display = "none");
    const r = cur.getBoundingClientRect();
    if (r.width < 160 || r.height < 90 || r.bottom < 0 || r.top > innerHeight) return (host.style.display = "none");
    host.style.display = "block";
    btn.className = cfg.smallBtn ? "small" : "";
    root.querySelector("span").textContent = vi ? "Tải xuống" : "Download";
    const w = host.offsetWidth || 90;
    host.style.left = Math.max(4, Math.min(innerWidth - w - 4, r.right - w - 10)) + "px";
    host.style.top = Math.max(4, r.top + 10) + "px";
  };
  document.addEventListener("mouseover", (e) => {
    if (!cfg.floatBtn) return;
    const v = e.target.closest && e.target.closest("video");
    if (v) { clearTimeout(hideT); cur = v; if (!host.isConnected) document.documentElement.appendChild(host); place(); }
    else if (e.target !== host) { clearTimeout(hideT); hideT = setTimeout(() => { cur = null; place(); }, 900); }
  }, true);
  addEventListener("scroll", place, true);
  addEventListener("resize", place);
  host.addEventListener("mouseenter", () => clearTimeout(hideT));
  btn.addEventListener("click", (e) => {
    e.preventDefault(); e.stopPropagation();
    if (!cur) return;
    const src = cur.currentSrc || cur.src || "";
    chrome.runtime.sendMessage({ type: "video", pageUrl: location.href, src }).then((res) => {
      btn.style.background = res && res.ok ? "#16a34a" : "#dc2626";
      setTimeout(() => (btn.style.background = ""), 1600);
    }).catch(() => {});
  });
})();
