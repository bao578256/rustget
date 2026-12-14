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
fn restart_app(app: AppHandle) {
    app.restart();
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
            get_settings,
            save_settings,
            analyze_url,
            tools_status,
            install_ytdlp,
            install_ffmpeg,
            pick_folder,
            pick_image,
            background_data,
            restart_app,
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
                            if let Event::Extension { .. } = &ev {
                                // nothing to do natively; UI shows a toast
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
