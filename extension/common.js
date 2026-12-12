// Shared by the service worker and the popup.
const DEFAULTS = {
  port: 17893,
  intercept: true,     // take over browser downloads (IDM style)
  minSizeMB: 0,        // ignore downloads smaller than this
  sendCookies: false,  // forward login cookies (needs optional permission)
  quality: "best",
};

async function getCfg() {
  const stored = await chrome.storage.sync.get(null);
  return { ...DEFAULTS, ...stored };
}

async function api(path, init) {
  const cfg = await getCfg();
  const r = await fetch(`http://127.0.0.1:${cfg.port}${path}`, {
    ...init,
    signal: AbortSignal.timeout(2500),
  });
  return r.json();
}

async function appAlive() {
  try {
    const j = await api("/ping");
    return j && j.app === "RustGet";
  } catch (_) {
    return false;
  }
}

async function cookieHeader(url) {
  try {
    const has = await chrome.permissions.contains({ permissions: ["cookies"], origins: [new URL(url).origin + "/*"] });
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
  return api("/add", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}

function lastSegment(p) {
  if (!p) return null;
  const s = p.split(/[\\/]/).filter(Boolean).pop();
  return s || null;
}
