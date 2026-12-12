const vi = (chrome.i18n.getUILanguage() || "").toLowerCase().startsWith("vi");
const T = vi
  ? { on: "Đã kết nối với ứng dụng RustGet", off: "Không thấy ứng dụng RustGet. Hãy mở ứng dụng.", intercept: "Tự động nhận tải xuống của trình duyệt", cookies: "Gửi cookie đăng nhập cho trang tải", min: "Bỏ qua tập tin nhỏ hơn (MB)", port: "Cổng", quality: "Chất lượng video", page: "Tải video của trang này", sent: "Đã gửi tới RustGet", fail: "Không gửi được", denied: "Chưa được cấp quyền cookie" }
  : { on: "Connected to the RustGet app", off: "RustGet app not found. Please start it.", intercept: "Take over browser downloads", cookies: "Send login cookies to the downloader", min: "Ignore files smaller than (MB)", port: "Port", quality: "Video quality", page: "Download this page's video", sent: "Sent to RustGet", fail: "Could not send", denied: "Cookie permission not granted" };

const $ = (id) => document.getElementById(id);
$("l-intercept").textContent = T.intercept;
$("l-cookies").textContent = T.cookies;
$("l-min").textContent = T.min;
$("l-port").textContent = T.port;
$("l-quality").textContent = T.quality;
$("page").textContent = T.page;

async function refreshStatus() {
  const ok = await appAlive();
  $("dot").classList.toggle("on", ok);
  $("status").textContent = ok ? T.on : T.off;
  $("page").disabled = !ok;
}

(async function init() {
  const cfg = await getCfg();
  $("intercept").checked = cfg.intercept;
  $("cookies").checked = cfg.sendCookies;
  $("min").value = cfg.minSizeMB;
  $("port").value = cfg.port;
  $("quality").value = cfg.quality;
  await refreshStatus();

  $("intercept").addEventListener("change", (e) => chrome.storage.sync.set({ intercept: e.target.checked }));
  $("min").addEventListener("change", (e) => chrome.storage.sync.set({ minSizeMB: Math.max(0, Number(e.target.value) || 0) }));
  $("quality").addEventListener("change", (e) => chrome.storage.sync.set({ quality: e.target.value }));
  $("port").addEventListener("change", async (e) => {
    await chrome.storage.sync.set({ port: Number(e.target.value) || DEFAULTS.port });
    refreshStatus();
  });
  $("cookies").addEventListener("change", async (e) => {
    if (e.target.checked) {
      // Must be requested from a user gesture, which this click is.
      const granted = await chrome.permissions.request({
        permissions: ["cookies"],
        origins: ["https://*/*", "http://*/*"],
      });
      if (!granted) {
        e.target.checked = false;
        $("msg").textContent = T.denied;
        return;
      }
    }
    chrome.storage.sync.set({ sendCookies: e.target.checked });
  });
  $("page").addEventListener("click", async () => {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    if (!tab || !/^https?:/i.test(tab.url || "")) return;
    try {
      const cfg2 = await getCfg();
      const res = await sendToApp({ url: tab.url, kind: "media", quality: cfg2.quality });
      $("msg").textContent = res && res.ok ? T.sent : (res && res.error) || T.fail;
    } catch (_) {
      $("msg").textContent = T.fail;
    }
  });
})();
