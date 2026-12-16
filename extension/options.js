const $ = (id) => document.getElementById(id);
langReady.then(() => {
const S = (vi, en) => (VI ? vi : en);
const text = {
  h: [S("Tích hợp trình duyệt RustGet", "RustGet browser integration")],
  sub: [S("Các tùy chọn lưu trong trình duyệt; kết nối với ứng dụng RustGet qua cổng cục bộ.", "Options are stored in the browser; the RustGet app is reached over a local port.")],
  sync: [S("Đồng bộ từ RustGet", "Sync from RustGet")],
  "t-lang": [S("Ngôn ngữ", "Language")],
  "t-int": [S("Bắt tải xuống", "Capture downloads")], "d-int": [S("Chuyển các tải xuống phù hợp của trình duyệt sang RustGet.", "Hand matching browser downloads to RustGet.")],
  "t-ask": [S("Hỏi trong RustGet trước khi tải", "Ask in RustGet before downloading")], "d-ask": [S("Mở hộp thoại chọn thư mục, danh mục và ghi chú.", "Opens the dialog for folder, category and note.")],
  "t-float": [S("Hiện nút “Tải xuống” trên video", "Show “Download” button on videos")], "d-float": [S("Nút nổi xuất hiện khi rê chuột lên video.", "A floating button appears when you hover a video.")],
  "t-small": [S("Nút nhỏ", "Small button")], "d-small": [S("Chỉ hiện biểu tượng tròn để che ít video hơn.", "Just a round icon, to cover less of the video.")],
  "t-key": [S("Phím bỏ qua", "Bypass key")], "d-key": [S("Giữ phím này khi bấm liên kết để trình duyệt tự tải.", "Hold this key while clicking a link to let the browser download it.")],
  "t-ext": [S("Loại tập tin cần bắt", "File types to capture")], "d-ext": [S("Đuôi tập tin cách nhau bằng khoảng trắng. Cho phép ký tự đại diện (vd: R0*).", "Extensions separated by spaces. Wildcards allowed (e.g. R0*).")],
  "t-mime": [S("Loại MIME cần bắt", "MIME types to capture")], "d-mime": [S("Mỗi dòng một mục. Mục kết thúc bằng / - hoặc * là tiền tố.", "One per line. Entries ending in / - or * are prefixes.")],
  "t-min": [S("Kích thước tối thiểu (KB)", "Minimum size (KB)")], "d-min": [S("Tập tin nhỏ hơn (khi biết kích thước) ở lại trình duyệt. 0 = không giới hạn.", "Smaller downloads (when the size is known) stay in the browser. 0 = no limit.")],
  "t-q": [S("Chất lượng video mặc định", "Default video quality")],
  "t-ck": [S("Gửi cookie đăng nhập", "Send login cookies")], "d-ck": [S("Để tải được tập tin cần đăng nhập. Cần cấp quyền cookie.", "Needed for files behind a login. Requires the cookies permission.")],
  "t-port": [S("Cổng của ứng dụng", "App port")], reset: [S("Khôi phục mặc định", "Reset to defaults")],
};
for (const [id, [v]] of Object.entries(text)) $(id).textContent = v;

const FIELDS = ["intercept", "askDialog", "floatBtn", "smallBtn", "sendCookies"];
const VALUES = ["lang", "bypassKey", "exts", "mimes", "minSizeKB", "quality", "port"];
let saveT = 0;

function fill(cfg) {
  FIELDS.forEach((k) => ($(k).checked = !!cfg[k]));
  VALUES.forEach((k) => ($(k).value = cfg[k]));
}
async function refresh() {
  const p = await ping();
  $("status").textContent = p ? `${S("Đã kết nối", "Connected")} · RustGet v${p.version}` : S("Chưa kết nối với ứng dụng RustGet", "RustGet app not reachable");
  $("info").textContent = p ? `${S("Thư mục tải", "Download folder")}: ${p.download_dir} · ${S("Số kết nối", "Connections")}: ${p.connections}` : "";
}
function save(k, v) {
  chrome.storage.sync.set({ [k]: v });
}

(async function init() {
  fill(await getCfg());
  await refresh();
  FIELDS.forEach((k) => $(k).addEventListener("change", async (e) => {
    if (k === "sendCookies" && e.target.checked) {
      const ok = await chrome.permissions.request({ permissions: ["cookies"] });
      if (!ok) { e.target.checked = false; return; }
    }
    save(k, e.target.checked);
  }));
  VALUES.forEach((k) => $(k).addEventListener("input", (e) => {
    let v = e.target.value;
    if (k === "minSizeKB") v = Math.max(0, Number(v) || 0);
    if (k === "port") v = Number(v) || DEFAULTS.port;
    clearTimeout(saveT);
    saveT = setTimeout(() => { save(k, v); if (k === "port") refresh(); if (k === "lang") setTimeout(() => location.reload(), 150); }, 300);
  }));
  $("sync").onclick = refresh;
  $("reset").onclick = async () => {
    await chrome.storage.sync.clear();
    fill(DEFAULTS);
    refresh();
  };
})();
});
