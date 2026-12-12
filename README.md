<div align="center">

<img src="ui/logo.svg" width="96" alt="RustGet">

# RustGet

**Trình tải xuống viết bằng Rust: tải đa luồng như IDM, tải video qua yt-dlp, hàng đợi, bắt link từ clipboard và tiện ích cho trình duyệt.**

Tiếng Việt · [English](README.en.md)

[**⬇ Tải bản mới nhất**](../../releases/latest) · [Hướng dẫn cài đặt](#cài-đặt) · [Tiện ích trình duyệt](#tiện-ích-trình-duyệt) · [Build từ mã nguồn](#build-từ-mã-nguồn)

</div>

---

## Tính năng

- **Tải đa luồng kiểu IDM, 1 đến 64 luồng mỗi tập tin.** Tập tin được chia thành nhiều đoạn, các luồng lấy đoạn từ hàng đợi chung nên luồng chậm không kéo cả tập tin chậm theo.
- **Tiếp tục khi bị gián đoạn**, kể cả sau khi tắt app hay mất điện. Lỗi mạng tự thử lại có lùi thời gian.
- **Tải video và âm thanh** từ YouTube, TikTok, Facebook, Instagram, Bilibili và hàng nghìn trang khác nhờ [yt-dlp](https://github.com/yt-dlp/yt-dlp). Chọn chất lượng (Tốt nhất, 4K, 1080p, 720p…) hoặc chỉ lấy MP3/M4A.
- **Hàng đợi**: giới hạn số tập tin tải cùng lúc, tạm dừng/tiếp tục từng cái hoặc tất cả.
- **Theo dõi clipboard**: sao chép link ở bất kỳ đâu, app hỏi (hoặc tự tải).
- **Tiện ích cho Chrome, Edge, Cốc Cốc, Brave, Opera** và mọi trình duyệt nhân Chromium: nhận tải xuống của trình duyệt như IDM, menu chuột phải, nút tải video của trang.
- **Torrent / magnet** (Rust thuần, qua `librqbit`).
- **Giao diện tiếng Việt** (có thể đổi sang English), chạy nền ở khay hệ thống.
- **Bản portable**: một tập tin duy nhất, không cần cài, không cần quyền quản trị.

## Tải về

Vào trang [**Releases**](../../releases/latest) và chọn đúng tập tin (thay `X.Y.Z` bằng số phiên bản):

| Hệ điều hành | Tập tin | Dùng khi |
|---|---|---|
| **Windows 64-bit** | `RustGet_X.Y.Z_x64_setup.exe` | Muốn cài vào máy (có Start Menu, gỡ cài đặt) |
| | `RustGet_X.Y.Z_x64_portable.exe` | Muốn chạy ngay, mang theo USB |
| **Windows 32-bit** | `RustGet_X.Y.Z_x86_setup.exe` | Cài vào máy |
| | `RustGet_X.Y.Z_x86_portable.exe` | Chạy ngay, không cài |
| **Linux, mọi bản phân phối** | `RustGet_X.Y.Z_linux_x64.AppImage` | Cách dễ nhất, chạy được trên hầu hết distro |
| Debian / Ubuntu / Mint | `RustGet_X.Y.Z_linux_x64.deb` | Cài bằng trình quản lý gói |
| Fedora / openSUSE / RHEL | `RustGet_X.Y.Z_linux_x64.rpm` | Cài bằng trình quản lý gói |
| Linux (tự đóng gói) | `RustGet_X.Y.Z_linux_x64_portable.tar.gz` | Giải nén và chạy, dữ liệu nằm cạnh |
| Linux ARM64 (Raspberry Pi 4/5…) | `RustGet_X.Y.Z_linux_arm64.*` | Cùng các định dạng như trên |
| Trình duyệt | `RustGet_extension_X.Y.Z.zip` | Tiện ích cho Chrome, Edge, Cốc Cốc… |

Mỗi bản phát hành có kèm `SHA256SUMS.txt` để kiểm tra tập tin tải về.

## Cài đặt

### Windows

Yêu cầu: **Windows 10 hoặc 11** (32-bit hoặc 64-bit). Máy cần có Microsoft Edge WebView2, vốn đã có sẵn trên Windows 10/11 đã cập nhật.

Không chắc máy mình là 32 hay 64-bit? Vào **Settings → System → About → System type**.

- **Setup**: chạy `..._setup.exe` và làm theo hướng dẫn. Cài cho riêng bạn không cần quyền quản trị, hoặc cho mọi người dùng nếu bạn chọn như vậy.
- **Portable**: chép `..._portable.exe` vào thư mục bất kỳ rồi chạy. Mọi dữ liệu (cài đặt, danh sách tải, yt-dlp, FFmpeg) nằm trong thư mục `RustGetData` cạnh tập tin đó. Muốn gỡ bỏ, xóa tập tin và thư mục này.

> **SmartScreen cảnh báo "Windows protected your PC"?** Bộ cài chưa được ký số (chứng chỉ ký số có phí). Chọn **More info → Run anyway**. Bạn có thể đối chiếu SHA-256 với `SHA256SUMS.txt`.

### Linux

**AppImage (khuyên dùng, chạy trên mọi distro):**

```bash
chmod +x RustGet_*_linux_x64.AppImage
./RustGet_*_linux_x64.AppImage
```

Nếu báo thiếu FUSE (Ubuntu 22.04 trở lên không có sẵn `libfuse2`), cài nó (`sudo apt install libfuse2`, hoặc `libfuse2t64` trên Ubuntu 24.04) hoặc chạy không cần FUSE:

```bash
./RustGet_*_linux_x64.AppImage --appimage-extract-and-run
```

**Debian, Ubuntu, Linux Mint:**

```bash
sudo apt install ./RustGet_*_linux_x64.deb
```

**Fedora, openSUSE, RHEL:**

```bash
sudo dnf install ./RustGet_*_linux_x64.rpm     # Fedora / RHEL
sudo zypper install ./RustGet_*_linux_x64.rpm  # openSUSE
```

Gỡ cài đặt gói deb/rpm: tên gói là `rust-get` (`sudo apt remove rust-get`, `sudo dnf remove rust-get`).

**Portable `.tar.gz`** (Arch, Void, Alpine glibc, NixOS và các distro khác):

```bash
tar xzf RustGet_*_linux_x64_portable.tar.gz
./RustGet/rustget
```

Bản này dùng WebKitGTK của hệ thống, hãy cài trước: Arch `sudo pacman -S webkit2gtk-4.1 gtk3 libayatana-appindicator`, Debian/Ubuntu `sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora `sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. Tập tin `portable.txt` trong thư mục khiến app lưu dữ liệu vào `RustGet/RustGetData`; xóa tập tin này nếu muốn lưu vào `~/.local/share` như bình thường.

**Khay hệ thống trên GNOME:** GNOME mặc định không hiển thị biểu tượng khay, cần tiện ích *AppIndicator and KStatusNotifierItem Support*.

### Lần chạy đầu tiên

1. Vào **Cài đặt → Công cụ → yt-dlp → Cài đặt / Cập nhật** (app cũng tự tải yt-dlp khi bạn tải video đầu tiên).
2. Muốn ghép hình + tiếng chất lượng cao hoặc đổi sang MP3: cài **FFmpeg**. Trên Windows bấm *Cài đặt* cạnh FFmpeg trong cùng mục. Trên Linux dùng trình quản lý gói (`sudo apt install ffmpeg`).
3. Cập nhật yt-dlp định kỳ: các trang web thay đổi thường xuyên, yt-dlp cũ sẽ dần hỏng.

## Cách dùng

- **Dán link** vào ô trên cùng rồi bấm **Tải xuống**. Chọn chất lượng và số luồng ngay cạnh ô nhập. Nút 🔍 hiện tên, ảnh bìa và các độ phân giải có sẵn của video.
- **Tập tin thường** (zip, iso, exe…) được tải đa luồng. **Link video** được giao cho yt-dlp. Nếu link tập tin hóa ra là một trang web, app tự chuyển sang yt-dlp.
- **Số luồng**: 16 là mức hợp lý. Một số máy chủ giới hạn hoặc chặn khi dùng quá nhiều kết nối, khi đó hãy giảm xuống 4 đến 8.
- Đóng cửa sổ chỉ **thu về khay hệ thống** để tiện ích trình duyệt và clipboard tiếp tục hoạt động. Thoát hẳn bằng menu của biểu tượng khay.

## Tiện ích trình duyệt

Dành cho **Chrome, Edge, Cốc Cốc, Brave, Opera** và các trình duyệt Chromium khác.

1. Giải nén `RustGet_extension_X.Y.Z.zip` (hoặc dùng thư mục `extension/` trong mã nguồn) và để thư mục ở nơi cố định.
2. Mở trang tiện ích của trình duyệt: Chrome `chrome://extensions`, Edge `edge://extensions`, **Cốc Cốc `coccoc://extensions`**, Brave `brave://extensions`, Opera `opera://extensions`.
3. Bật **Chế độ nhà phát triển** → **Tải tiện ích đã giải nén** → chọn thư mục vừa giải nén.
4. Mở RustGet (có thể để dưới khay). Bấm biểu tượng RustGet trên trình duyệt: chấm xanh nghĩa là đã kết nối.

Từ đó: tập tin trình duyệt định tải sẽ được chuyển cho RustGet (tắt được trong popup), chuột phải vào link hoặc video chọn **Tải bằng RustGet**, và ở trang video bấm **Tải video của trang này**. Với trang cần đăng nhập, bật *Gửi cookie đăng nhập* trong popup. Nếu đổi cổng trong Cài đặt của app (mặc định `17893`), đổi cùng số trong popup.

## Bảo mật và quyền riêng tư

- App nói chuyện với tiện ích qua máy chủ cục bộ **chỉ nghe `127.0.0.1`**, kiểm tra header `Host` (chống DNS rebinding) và **chỉ nhận yêu cầu từ origin của tiện ích** (`chrome-extension://…`). Trang web thường nhận 403.
- Cookie do tiện ích gửi được lưu trong `state.json` của thư mục dữ liệu để tiếp tục tải sau khi mở lại app. Khi tải bị chuyển hướng sang tên miền khác, cookie và `Authorization` **không** bị gửi theo.
- Một tiện ích khác có quyền truy cập `127.0.0.1` cũng gọi được cổng này. Nếu lo ngại, tắt *Cho phép tiện ích trình duyệt…* trong Cài đặt.
- App không thu thập dữ liệu, không có thống kê, không có quảng cáo. Kết nối ra ngoài chỉ gồm: tập tin bạn tải, tải/cập nhật yt-dlp và FFmpeg từ GitHub khi bạn yêu cầu.
- Chỉ tải nội dung bạn có quyền tải và tuân thủ điều khoản của từng trang web cũng như luật bản quyền. RustGet không vượt DRM.

## Build từ mã nguồn

Cấu trúc:

```
core/        rustget-core: engine tải (http_dl), yt-dlp, hàng đợi (manager), clipboard, cầu nối cho tiện ích, torrent
src-tauri/   vỏ Tauri v2 (lệnh, khay hệ thống, sự kiện)
ui/          giao diện HTML/CSS/JS thuần, không cần bước build (vi/en)
extension/   tiện ích trình duyệt (Manifest V3)
```

Công cụ cần có: [Rust](https://rustup.rs) (stable) và tauri-cli: `cargo install tauri-cli --version "^2" --locked`.

**Windows:** cài *Microsoft C++ Build Tools* (workload "Desktop development with C++"). Muốn build torrent cho bản 32-bit cần thêm NASM.

**Debian/Ubuntu:**

```bash
sudo apt install libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev build-essential pkg-config
```

**Fedora:** `sudo dnf install webkit2gtk4.1-devel openssl-devel libxdo-devel libappindicator-gtk3-devel librsvg2-devel gcc pkgconf-pkg-config`
**Arch:** `sudo pacman -S webkit2gtk-4.1 base-devel openssl xdotool libappindicator-gtk3 librsvg`

Các lệnh thường dùng:

```bash
cargo test -p rustget-core                         # test engine, hàng đợi, cầu nối
cargo tauri dev                                    # chạy thử
cargo tauri build --features torrent               # đóng gói (bật torrent)
cargo tauri build --bundles nsis                   # Windows: chỉ bộ cài setup.exe
cargo tauri build --bundles appimage,deb,rpm       # Linux
```

Bản portable trên Windows chính là `target/release/rustget.exe` (đổi tên thành `RustGet_X.Y.Z_x64_portable.exe`; tên có chứa chữ `portable` là app tự chạy ở chế độ portable). Bản Windows build với `crt-static` (xem `.cargo/config.toml`) nên không cần cài Visual C++ Redistributable.

## Phát hành (dành cho người duy trì)

Mọi bản phát hành do GitHub Actions tạo ra ([`.github/workflows/release.yml`](.github/workflows/release.yml)): Windows 64/32-bit (setup + portable), Linux x64 + ARM64 (AppImage, deb, rpm, portable tar.gz), zip tiện ích và `SHA256SUMS.txt`.

1. Tăng phiên bản ở **hai chỗ** cho khớp nhau: `src-tauri/Cargo.toml` và `src-tauri/tauri.conf.json`.
2. Thêm mục mới vào đầu [`CHANGELOG.md`](CHANGELOG.md), dạng `## [X.Y.Z] - YYYY-MM-DD`. Nội dung mục này được chèn vào mô tả Release.
3. Commit rồi đẩy tag:

   ```bash
   git commit -am "Release X.Y.Z"
   git tag vX.Y.Z
   git push origin main --tags
   ```

4. Theo dõi tab **Actions**. Khi xong, bản phát hành xuất hiện ở **Releases**. Tag phải đúng `vX.Y.Z`, nếu lệch với phiên bản trong `Cargo.toml` workflow sẽ dừng ngay.

Bản 32-bit Windows cố build kèm torrent; nếu bước đó lỗi, workflow tự build lại **không có torrent** và ghi cảnh báo trong log. Mục *Cài đặt → Công cụ → Torrent* của app cho biết bản đang chạy có torrent hay không.

## Giới hạn hiện tại

- Chưa có: bắt video tự động trên mọi trang kiểu bảng IDM (dùng nút và menu chuột phải thay thế), tải playlist (hiện chỉ tải từng video), hẹn giờ, giới hạn tốc độ, ký số bộ cài.
- Chưa có bản macOS trong quy trình phát hành tự động.
- Torrent: tải xong là ngừng chia sẻ, không seed nền.
- Tiện ích chưa có trên Chrome Web Store / Edge Add-ons, cần nạp thủ công như hướng dẫn trên.

## Giấy phép

[MIT](LICENSE). RustGet dùng và gọi [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense) và, khi bạn cài, [FFmpeg](https://ffmpeg.org) (bản dựng GPL từ BtbN) như các chương trình riêng biệt; chúng không nằm trong mã nguồn này.
