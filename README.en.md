<div align="center">

<img src="ui/logo.svg" width="96" alt="RustGet">

# RustGet

**A download manager written in Rust: IDM-style multi-connection downloads, video through yt-dlp, a queue, clipboard capture and a browser extension.**

[Tiếng Việt](README.md) · English

[**⬇ Download the latest release**](../../releases/latest) · [Install](#install) · [Browser extension](#browser-extension) · [Build from source](#build-from-source)

</div>

---

## Features

- **IDM-style multi-connection downloads, 1 to 64 connections per file.** The file is cut into chunks and workers pull chunks from a shared queue, so one slow connection never holds the rest back.
- **Resumable** even after the app is closed or the power goes out. Network errors retry with backoff.
- **Video and audio** from YouTube, TikTok, Facebook, Instagram, Bilibili and thousands more through [yt-dlp](https://github.com/yt-dlp/yt-dlp). Pick a quality (Best, 4K, 1080p, 720p…) or extract MP3/M4A.
- **Queue** with a limit on simultaneous downloads, pause/resume one or all.
- **Clipboard monitor**: copy a link anywhere and the app asks (or downloads right away).
- **Browser extension** for Chrome, Edge, Cốc Cốc, Brave, Opera and any Chromium browser: takes over browser downloads like IDM, context menu, "download this page's video".
- **Torrent / magnet** (pure Rust, via `librqbit`).
- **Vietnamese and English UI**, lives in the system tray.
- **Portable build**: a single file, no install, no admin rights.

## Downloads

Open [**Releases**](../../releases/latest) and pick the right file (replace `X.Y.Z` with the version):

| OS | File | Use it when |
|---|---|---|
| **Windows 64-bit** | `RustGet_X.Y.Z_x64_setup.exe` | You want it installed (Start Menu, uninstaller) |
| | `RustGet_X.Y.Z_x64_portable.exe` | You want to run it right away or carry it on a USB stick |
| **Windows 32-bit** | `RustGet_X.Y.Z_x86_setup.exe` | Installed |
| | `RustGet_X.Y.Z_x86_portable.exe` | Run without installing |
| **Linux, any distro** | `RustGet_X.Y.Z_linux_x64.AppImage` | Easiest, runs on most distributions |
| Debian / Ubuntu / Mint | `RustGet_X.Y.Z_linux_x64.deb` | Install with the package manager |
| Fedora / openSUSE / RHEL | `RustGet_X.Y.Z_linux_x64.rpm` | Install with the package manager |
| Linux (any, self-packaged) | `RustGet_X.Y.Z_linux_x64_portable.tar.gz` | Extract and run, data stays next to it |
| Linux ARM64 (Raspberry Pi 4/5…) | `RustGet_X.Y.Z_linux_arm64.*` | Same formats as above |
| Browser | `RustGet_extension_X.Y.Z.zip` | Extension for Chrome, Edge, Cốc Cốc… |

Every release ships a `SHA256SUMS.txt` so you can verify your download.

## Install

### Windows

Requires **Windows 10 or 11** (32-bit or 64-bit) with Microsoft Edge WebView2, which is already present on an up-to-date Windows 10/11. Not sure which one you have? **Settings → System → About → System type**.

- **Setup**: run `..._setup.exe` and follow the wizard. It installs for your user without admin rights, or for all users if you choose so.
- **Portable**: copy `..._portable.exe` anywhere and run it. All data (settings, download list, yt-dlp, FFmpeg) lives in a `RustGetData` folder next to the file. To remove it, delete the file and that folder.

> **SmartScreen says "Windows protected your PC"?** The binaries are not code-signed (certificates cost money). Choose **More info → Run anyway**, and compare the SHA-256 with `SHA256SUMS.txt` if you like.

### Linux

**AppImage (recommended, works on any distro):**

```bash
chmod +x RustGet_*_linux_x64.AppImage
./RustGet_*_linux_x64.AppImage
```

If it complains about FUSE (Ubuntu 22.04+ does not ship `libfuse2`), install it (`sudo apt install libfuse2`, or `libfuse2t64` on Ubuntu 24.04) or run without FUSE:

```bash
./RustGet_*_linux_x64.AppImage --appimage-extract-and-run
```

**Debian, Ubuntu, Linux Mint:** `sudo apt install ./RustGet_*_linux_x64.deb`

**Fedora / RHEL:** `sudo dnf install ./RustGet_*_linux_x64.rpm` · **openSUSE:** `sudo zypper install ./RustGet_*_linux_x64.rpm`

To uninstall the deb/rpm: the package name is `rust-get` (`sudo apt remove rust-get`, `sudo dnf remove rust-get`).

**Portable `.tar.gz`** (Arch, Void, Alpine glibc, NixOS and others):

```bash
tar xzf RustGet_*_linux_x64_portable.tar.gz
./RustGet/rustget
```

It uses your system's WebKitGTK, so install it first: Arch `sudo pacman -S webkit2gtk-4.1 gtk3 libayatana-appindicator`, Debian/Ubuntu `sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora `sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. The `portable.txt` file in the folder makes the app keep its data in `RustGet/RustGetData`; delete it to use `~/.local/share` instead.

**System tray on GNOME:** GNOME hides tray icons by default; install the *AppIndicator and KStatusNotifierItem Support* extension.

### First run

1. Go to **Settings → Tools → yt-dlp → Install / Update** (the app also fetches yt-dlp when you start your first video download).
2. For high-quality video+audio merging or MP3 conversion install **FFmpeg**: on Windows press *Install* next to FFmpeg in the same section; on Linux use your package manager (`sudo apt install ffmpeg`).
3. Update yt-dlp regularly. Sites change often and an old yt-dlp slowly breaks.

## Usage

- **Paste a link** into the top box and press **Download**. Quality and connection count sit right next to it. The 🔍 button shows the title, thumbnail and available resolutions of a video.
- **Plain files** (zip, iso, exe…) use multi-connection downloading; **video links** go to yt-dlp. If a file link turns out to be a web page, the app switches to yt-dlp by itself.
- **Connections**: 16 is a sensible default. Some servers throttle or block many connections; if that happens, try 4 to 8.
- Closing the window only **hides it in the tray**, so the extension and clipboard monitor keep working. Quit from the tray menu.

## Browser extension

For **Chrome, Edge, Cốc Cốc, Brave, Opera** and other Chromium browsers.

1. Unzip `RustGet_extension_X.Y.Z.zip` (or use the `extension/` folder of the source) and keep the folder somewhere permanent.
2. Open the browser's extensions page: Chrome `chrome://extensions`, Edge `edge://extensions`, **Cốc Cốc `coccoc://extensions`**, Brave `brave://extensions`, Opera `opera://extensions`.
3. Turn on **Developer mode** → **Load unpacked** → pick the unzipped folder.
4. Start RustGet (it can sit in the tray). Click the RustGet toolbar icon: a green dot means connected.

From then on files the browser is about to download are handed to RustGet (switch it off in the popup), right-click a link or video and choose **Download with RustGet**, and on a video page press **Download this page's video**. For sites that need a login, turn on *Send login cookies* in the popup. If you change the port in the app's settings (default `17893`), change it in the popup too.

## Security and privacy

- The app talks to the extension through a local server that **listens on `127.0.0.1` only**, checks the `Host` header (DNS-rebinding protection) and **only accepts requests from an extension origin** (`chrome-extension://…`). Ordinary web pages get a 403.
- Cookies sent by the extension are stored in `state.json` in the data folder so a download can resume after a restart. When a download redirects to another domain, cookies and `Authorization` are **not** forwarded.
- Another extension that may reach `127.0.0.1` can also call this port. If that worries you, turn off *Let the browser extension send links…* in Settings.
- No telemetry, no analytics, no ads. Outgoing connections are only: the files you download, and yt-dlp / FFmpeg downloads from GitHub when you ask for them.
- Only download what you are allowed to, and respect each site's terms and copyright law. RustGet does not circumvent DRM.

## Build from source

Layout:

```
core/        rustget-core: download engine (http_dl), yt-dlp, queue (manager), clipboard, extension bridge, torrent
src-tauri/   Tauri v2 shell (commands, tray, events)
ui/          plain HTML/CSS/JS front end, no build step (vi/en)
extension/   browser extension (Manifest V3)
```

You need [Rust](https://rustup.rs) (stable) and tauri-cli: `cargo install tauri-cli --version "^2" --locked`.

**Windows:** install *Microsoft C++ Build Tools* ("Desktop development with C++"). Building torrent support for 32-bit also needs NASM.

**Debian/Ubuntu:**

```bash
sudo apt install libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev build-essential pkg-config
```

**Fedora:** `sudo dnf install webkit2gtk4.1-devel openssl-devel libxdo-devel libappindicator-gtk3-devel librsvg2-devel gcc pkgconf-pkg-config`
**Arch:** `sudo pacman -S webkit2gtk-4.1 base-devel openssl xdotool libappindicator-gtk3 librsvg`

Common commands:

```bash
cargo test -p rustget-core                         # engine, queue and bridge tests
cargo tauri dev                                    # run in development
cargo tauri build --features torrent               # package (torrent enabled)
cargo tauri build --bundles nsis                   # Windows: setup.exe only
cargo tauri build --bundles appimage,deb,rpm       # Linux
```

The Windows portable build is simply `target/release/rustget.exe` (rename it to `RustGet_X.Y.Z_x64_portable.exe`; a file name containing `portable` switches the app to portable mode). Windows builds use `crt-static` (see `.cargo/config.toml`), so no Visual C++ Redistributable is needed.

## Releasing (for maintainers)

Releases are produced by GitHub Actions ([`.github/workflows/release.yml`](.github/workflows/release.yml)): Windows 64/32-bit (setup + portable), Linux x64 + ARM64 (AppImage, deb, rpm, portable tar.gz), the extension zip and `SHA256SUMS.txt`.

1. Bump the version in **both** `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Add a new section at the top of [`CHANGELOG.md`](CHANGELOG.md) like `## [X.Y.Z] - YYYY-MM-DD`; it is copied into the release description.
3. Commit and push the tag:

   ```bash
   git commit -am "Release X.Y.Z"
   git tag vX.Y.Z
   git push origin main --tags
   ```

4. Watch the **Actions** tab. When it finishes, the release appears under **Releases**. The tag must be exactly `vX.Y.Z`; if it differs from the version in `Cargo.toml` the workflow stops immediately.

The 32-bit Windows job tries to build with torrent support; if that step fails the workflow rebuilds **without torrent** and logs a warning. *Settings → Tools → Torrent* in the app shows whether the running build has it.

## Current limitations

- Not yet: automatic video sniffing on every page like IDM's panel (use the button and context menu instead), playlist downloads (single videos only), scheduling, speed limits, code signing.
- No macOS build in the automated release yet.
- Torrent: stops sharing once the download finishes (no background seeding).
- The extension is not on the Chrome Web Store / Edge Add-ons; load it manually as above.

## License

[MIT](LICENSE). RustGet runs [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense) and, if you install it, [FFmpeg](https://ffmpeg.org) (GPL builds from BtbN) as separate programs; neither is part of this source tree.
