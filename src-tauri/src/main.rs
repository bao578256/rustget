// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rustget_core::{AddRequest, Event, MediaInfo, Manager, Settings, TaskId, TaskInfo, TaskStatus};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager as _, State, WindowEvent};
use tauri_plugin_opener::OpenerExt;

type M<'a> = State<'a, Manager>;

#[tauri::command]
fn list_tasks(m: M) -> Vec<TaskInfo> {
    m.list()
}

#[tauri::command]
fn add_task(m: M, req: AddRequest) -> Result<TaskId, String> {
    m.add(req)
}

#[tauri::command]
fn pause_task(m: M, id: TaskId) {
    m.pause(id)
}

#[tauri::command]
fn resume_task(m: M, id: TaskId) {
    m.resume(id)
}

#[tauri::command]
fn remove_task(m: M, id: TaskId, delete_files: bool) {
    m.remove(id, delete_files)
}

#[tauri::command]
fn pause_all(m: M) {
    m.pause_all()
}

#[tauri::command]
fn resume_all(m: M) {
    m.resume_all()
}

#[tauri::command]
fn cancel_all(m: M) {
    m.cancel_all()
}

#[tauri::command]
fn remove_all(m: M) {
    m.remove_all()
}

#[tauri::command]
fn clear_finished(m: M) {
    m.clear_finished()
}

#[tauri::command]
fn get_settings(m: M) -> Settings {
    m.settings()
}

#[tauri::command]
fn save_settings(m: M, settings: Settings) -> Result<(), String> {
    m.set_settings(settings).map_err(|e| e.to_string())
}

#[tauri::command]
async fn analyze_url(m: M<'_>, url: String) -> Result<MediaInfo, String> {
    m.analyze(&url, &AddRequest::default()).await
}

#[tauri::command]
async fn analyze_playlist(m: M<'_>, url: String) -> Result<rustget_core::ytdlp::PlaylistInfo, String> {
    m.analyze_playlist(&url).await
}

#[tauri::command]
async fn tools_status(m: M<'_>) -> Result<serde_json::Value, String> {
    Ok(m.tools_status().await)
}

#[tauri::command]
async fn install_ytdlp(m: M<'_>) -> Result<String, String> {
    m.install_ytdlp().await
}

#[tauri::command]
async fn install_ffmpeg(m: M<'_>) -> Result<String, String> {
    m.install_ffmpeg().await
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |p| {
        let _ = tx.send(p);
    });
    rx.await
        .ok()
        .flatten()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
async fn pick_image(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .pick_file(move |p| {
            let _ = tx.send(p);
        });
    rx.await
        .ok()
        .flatten()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
}

/// Read the wallpaper and hand it to the UI as a data: URL.
#[tauri::command]
async fn background_data(path: String) -> Result<String, String> {
    use base64::Engine as _;
    let p = std::path::PathBuf::from(&path);
    let mime = match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        _ => return Err("unsupported image type".into()),
    };
    let meta = tokio::fs::metadata(&p).await.map_err(|e| e.to_string())?;
    if meta.len() > 30 * 1024 * 1024 {
        return Err("image is larger than 30 MB".into());
    }
    let bytes = tokio::fs::read(&p).await.map_err(|e| e.to_string())?;
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[tauri::command]
async fn check_update(m: M<'_>) -> Result<rustget_core::update::UpdateInfo, String> {
    rustget_core::update::check(&m.settings()).await.map_err(|e| e.to_string())
}

fn spawn_detached(mut c: std::process::Command) -> std::io::Result<()> {
    use std::process::Stdio;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0008); // CREATE_NO_WINDOW | DETACHED_PROCESS
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

/// Download the newest build and swap it in. Returns what happened:
/// `"restarting"` (the app is about to exit and relaunch / run the installer),
/// `"page"` (opened the release page) or `"current"` (nothing to do).
#[tauri::command]
async fn apply_update(app: AppHandle, m: M<'_>) -> Result<String, String> {
    use rustget_core::update;
    let s = m.settings();
    let info = update::check(&s).await.map_err(|e| e.to_string())?;
    if !info.available {
        return Ok("current".into());
    }
    let appimage = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from);
    let portable = rustget_core::portable::current().is_some();
    if info.asset_url.is_none() {
        app.opener().open_url(&info.page_url, None::<&str>).map_err(|e| e.to_string())?;
        return Ok("page".into());
    }
    let got = update::download(&s, m.data_dir(), &info).await.map_err(|e| e.to_string())?;

    if cfg!(windows) && portable {
        // Put the new exe next to the old one, then let a tiny script swap them
        // once this process has exited (the data folder is shared, so nothing is lost).
        let old = std::env::current_exe().map_err(|e| e.to_string())?;
        let new = old.with_file_name(got.file_name().ok_or("tên tập tin không hợp lệ")?);
        std::fs::copy(&got, &new).map_err(|e| e.to_string())?;
        let bat = std::env::temp_dir().join("rustget-update.bat");
        let script = format!(
            "@echo off\r\nping 127.0.0.1 -n 4 >nul\r\ndel /f /q \"{}\"\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
            old.display(),
            new.display()
        );
        std::fs::write(&bat, script).map_err(|e| e.to_string())?;
        let mut c = std::process::Command::new("cmd");
        c.arg("/C").arg(&bat);
        spawn_detached(c).map_err(|e| e.to_string())?;
    } else if cfg!(windows) {
        spawn_detached(std::process::Command::new(&got)).map_err(|e| e.to_string())?;
    } else if let Some(img) = appimage {
        let tmp = img.with_extension("AppImage.new");
        std::fs::copy(&got, &tmp).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, &img).map_err(|e| e.to_string())?;
        let mut c = std::process::Command::new("sh");
        c.args(["-c", "sleep 1; exec \"$0\"", &img.to_string_lossy()]);
        spawn_detached(c).map_err(|e| e.to_string())?;
    } else {
        app.opener().open_url(&info.page_url, None::<&str>).map_err(|e| e.to_string())?;
        return Ok("page".into());
    }
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        h.exit(0);
    });
    Ok("restarting".into())
}

#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart();
}

#[tauri::command]
fn detect_browsers() -> Vec<rustget_core::extension::BrowserInfo> {
    rustget_core::extension::detect_browsers()
}

/// Fetch the extension from GitHub; returns the folder it was unpacked into.
#[tauri::command]
async fn install_extension(m: M<'_>) -> Result<String, String> {
    let s = m.settings();
    rustget_core::extension::install_extension(&s, m.data_dir())
        .await
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn extension_path(m: M) -> Option<String> {
    let d = rustget_core::extension::extension_dir(m.data_dir());
    rustget_core::extension::extension_ready(m.data_dir()).then(|| d.to_string_lossy().to_string())
}

#[tauri::command]
fn open_browser_extensions(id: String) -> Result<(), String> {
    rustget_core::extension::open_extensions_page(&id)
}

#[tauri::command]
fn open_extension_folder(app: AppHandle, m: M) -> Result<(), String> {
    let d = rustget_core::extension::extension_dir(m.data_dir());
    app.opener().open_path(d.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

fn task_path(m: &Manager, id: TaskId) -> Option<(TaskInfo, std::path::PathBuf)> {
    let t = m.list().into_iter().find(|t| t.id == id)?;
    let p = match (&t.file, t.status) {
        (Some(f), TaskStatus::Done) if f.exists() => f.clone(),
        _ => t.dir.clone(),
    };
    Some((t, p))
}

#[tauri::command]
async fn probe_url(m: M<'_>, url: String, referer: Option<String>) -> Result<rustget_core::probe::ProbeInfo, String> {
    m.probe(&url, referer).await
}

#[tauri::command]
fn free_space(dir: String) -> Option<u64> {
    rustget_core::util::free_space(std::path::Path::new(&dir))
}

#[tauri::command]
fn remember_dir(m: M, category: Option<String>, dir: String) {
    m.remember_dir(category, std::path::PathBuf::from(dir));
}

#[tauri::command]
fn extract_task(m: M, id: TaskId) -> Result<String, String> {
    let (t, _) = task_path(&m, id).ok_or("không tìm thấy tác vụ")?;
    let f = t.file.filter(|f| f.is_file()).ok_or("chưa có tập tin")?;
    if !f.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false) {
        return Err("Hiện chỉ giải nén được tập tin .zip".into());
    }
    rustget_core::util::extract_zip(&f).map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn open_task(app: AppHandle, m: M, id: TaskId) -> Result<(), String> {
    let (_, p) = task_path(&m, id).ok_or("không tìm thấy tác vụ")?;
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_task(app: AppHandle, m: M, id: TaskId) -> Result<(), String> {
    let (t, p) = task_path(&m, id).ok_or("không tìm thấy tác vụ")?;
    if t.status == TaskStatus::Done && p.is_file() {
        app.opener().reveal_item_in_dir(p).map_err(|e| e.to_string())
    } else {
        app.opener().open_path(t.dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("chỉ mở liên kết http(s)".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            list_tasks,
            add_task,
            pause_task,
            resume_task,
            remove_task,
            pause_all,
            resume_all,
            clear_finished,
            cancel_all,
            remove_all,
            get_settings,
            save_settings,
            analyze_url,
            analyze_playlist,
            tools_status,
            install_ytdlp,
            install_ffmpeg,
            pick_folder,
            pick_image,
            background_data,
            restart_app,
            check_update,
            apply_update,
            detect_browsers,
            install_extension,
            extension_path,
            open_browser_extensions,
            open_extension_folder,
            probe_url,
            free_space,
            remember_dir,
            extract_task,
            open_task,
            reveal_task,
            open_url,
        ])
        .setup(|app| {
            // Portable build / marker file → keep everything next to the exe.
            let portable = rustget_core::portable::current();
            let data_dir = match &portable {
                Some(d) => d.clone(),
                None => app.path().app_data_dir()?,
            };

            // The window is created here rather than in tauri.conf.json so that, in
            // portable mode, the WebView keeps its cache and cookies next to the exe
            // too (otherwise they would land in %LOCALAPPDATA% / ~/.local/share).
            let mut win = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
                .title("RustGet")
                .inner_size(1080.0, 700.0)
                .min_inner_size(860.0, 520.0)
                .center();
            if portable.is_some() {
                let web = data_dir.join("webview");
                std::fs::create_dir_all(&web)?;
                win = win.data_directory(web);
            }
            win.build()?;

            let manager = tauri::async_runtime::block_on(async { Manager::new(data_dir) });
            manager.restart_services(); // browser-extension bridge + clipboard watcher
            let mut rx = manager.subscribe();
            app.manage(manager);

            // core events → UI
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match rx.recv().await {
                        Ok(ev) => {
                            if matches!(&ev, Event::Show | Event::Ask { .. }) {
                                show_main(&handle);
                            }
                            let _ = handle.emit("rg-event", &ev);
                        }
                        Err(RecvError::Lagged(_)) => {
                            let _ = handle.emit("rg-resync", ());
                        }
                        Err(RecvError::Closed) => break,
                    }
                }
            });

            // tray: keep running (bridge + clipboard) when the window is closed
            let show = MenuItem::with_id(app, "show", "Mở RustGet", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Thoát", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("RustGet")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => {
                        if let Some(m) = app.try_state::<Manager>() {
                            m.pause_all();
                        }
                        app.exit(0)
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running RustGet");
}
