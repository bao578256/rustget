//! Clipboard watcher: when a link is copied anywhere on the system, either
//! start the download right away or ask the UI (depends on the setting).

use crate::manager::Manager;
use crate::util::looks_like_link;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Returns the stop flag of the watcher thread.
pub fn spawn(m: Manager) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::Builder::new()
        .name("clipboard-watch".into())
        .spawn(move || {
            let mut cb: Option<arboard::Clipboard> = None;
            let mut last: Option<String> = None;
            let mut first = true;
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(600));
                if cb.is_none() {
                    cb = arboard::Clipboard::new().ok();
                    if cb.is_none() {
                        std::thread::sleep(Duration::from_secs(3));
                        continue;
                    }
                }
                let text = match cb.as_mut().unwrap().get_text() {
                    Ok(t) => t,
                    Err(_) => continue, // empty / not text
                };
                if last.as_deref() == Some(text.as_str()) {
                    continue;
                }
                last = Some(text.clone());
                if first {
                    // Whatever was copied before launch is not a request.
                    first = false;
                    continue;
                }
                let t = text.trim().to_string();
                if looks_like_link(&t) {
                    m.on_clipboard(t);
                }
            }
        })
        .ok();
    stop
}
