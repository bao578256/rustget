//! Local HTTP endpoint used by the browser extension (Chrome, Edge, Cốc Cốc,
//! Brave, Opera … any Chromium browser).
//!
//! Safety rules, because any web page can try to reach 127.0.0.1:
//!  * bind to loopback only;
//!  * the `Host` header must be 127.0.0.1 / localhost (blocks DNS rebinding);
//!  * a request that carries an `Origin` must come from a browser *extension*
//!    (`chrome-extension://…`, `moz-extension://…`); ordinary web origins get 403.
//!    Browsers always attach `Origin` to cross-site POSTs, so a web page
//!    cannot get around this check.

use crate::manager::Manager;
use crate::types::{AddRequest, Event};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use tokio::task::JoinHandle;

#[derive(Clone)]
struct Ctx {
    m: Manager,
    port: u16,
}

pub fn spawn(m: Manager, port: u16) -> JoinHandle<()> {
    let rt = m.0.rt.clone();
    rt.spawn(async move {
        let app = router(m, port);
        match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(l) => {
                let _ = axum::serve(l, app).await;
            }
            Err(e) => log::error!("bridge: cannot listen on 127.0.0.1:{port}: {e}"),
        }
    })
}

pub fn router(m: Manager, port: u16) -> Router {
    Router::new()
        .route("/ping", get(ping).options(preflight))
        .route("/add", post(add).options(preflight))
        .route("/show", post(show).options(preflight))
        .with_state(Ctx { m, port })
}

/// `Ok(Some(origin))` for an extension, `Ok(None)` for a non-browser client.
fn check(h: &HeaderMap, port: u16) -> Result<Option<String>, StatusCode> {
    let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let ok_host = host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}") || host == "127.0.0.1" || host == "localhost";
    if !ok_host {
        return Err(StatusCode::FORBIDDEN);
    }
    match h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => Ok(None),
        Some(o) if o.starts_with("chrome-extension://") || o.starts_with("moz-extension://") => Ok(Some(o.to_string())),
        Some(_) => Err(StatusCode::FORBIDDEN),
    }
}

fn cors(origin: Option<String>, mut r: Response) -> Response {
    if let Some(o) = origin {
        if let Ok(v) = HeaderValue::from_str(&o) {
            let h = r.headers_mut();
            h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, v);
            h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type"));
            h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, POST, OPTIONS"));
            h.insert("access-control-allow-private-network", HeaderValue::from_static("true"));
            h.insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    r
}

async fn preflight(State(c): State<Ctx>, h: HeaderMap) -> Response {
    match check(&h, c.port) {
        Ok(o) => cors(o, StatusCode::NO_CONTENT.into_response()),
        Err(s) => s.into_response(),
    }
}

async fn ping(State(c): State<Ctx>, h: HeaderMap) -> Response {
    match check(&h, c.port) {
        Ok(o) => cors(o, Json(json!({
            "ok": true, "app": "RustGet", "version": env!("CARGO_PKG_VERSION"),
            "connections": c.m.settings().connections,
            "download_dir": c.m.settings().download_dir,
        })).into_response()),
        Err(s) => s.into_response(),
    }
}

async fn show(State(c): State<Ctx>, h: HeaderMap) -> Response {
    match check(&h, c.port) {
        Ok(o) => {
            c.m.emit(Event::Show);
            cors(o, Json(json!({"ok": true})).into_response())
        }
        Err(s) => s.into_response(),
    }
}

async fn add(State(c): State<Ctx>, h: HeaderMap, Json(mut req): Json<AddRequest>) -> Response {
    let origin = match check(&h, c.port) {
        Ok(o) => o,
        Err(s) => return s.into_response(),
    };
    // The browser already dropped its own copy, so never refuse as "already downloaded".
    req.redownload = true;
    if req.ask && c.m.settings().confirm_dialog {
        // Let the user pick folder / name in the app first.
        c.m.emit(Event::Ask { req });
        return cors(origin, Json(json!({"ok": true, "asked": true})).into_response());
    }
    let url = req.url.clone();
    let body = match c.m.add(req) {
        Ok(id) => {
            c.m.emit(Event::Extension { url });
            json!({"ok": true, "id": id})
        }
        Err(e) => json!({"ok": false, "error": e}),
    };
    cors(origin, Json(body).into_response())
}
