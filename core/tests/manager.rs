use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use rustget_core::{AddRequest, Manager, TaskStatus};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
struct S {
    data: Arc<Vec<u8>>,
    inflight: Arc<AtomicUsize>,
}

async fn file(State(s): State<S>, h: HeaderMap) -> impl IntoResponse {
    s.inflight.fetch_add(1, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(150)).await;
    s.inflight.fetch_sub(1, Ordering::SeqCst);
    let total = s.data.len();
    let r = h.get(header::RANGE).and_then(|v| v.to_str().ok()).unwrap_or("bytes=0-");
    let mut it = r.trim_start_matches("bytes=").split('-');
    let a: usize = it.next().unwrap().parse().unwrap();
    let b: usize = it.next().and_then(|x| x.parse().ok()).unwrap_or(total - 1).min(total - 1);
    (
        StatusCode::PARTIAL_CONTENT,
        [(header::CONTENT_RANGE, format!("bytes {a}-{b}/{total}"))],
        s.data[a..=b].to_vec(),
    )
}

async fn serve() -> (String, S) {
    let s = S { data: Arc::new((0..3_000_000u32).map(|i| (i % 251) as u8).collect()), inflight: Default::default() };
    let app = Router::new().route("/a.bin", get(file)).route("/b.bin", get(file)).route("/c.bin", get(file)).with_state(s.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (format!("http://{addr}"), s)
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

async fn wait_all_done(m: &Manager, n: usize) {
    for _ in 0..200 {
        let l = m.list();
        if l.len() == n && l.iter().all(|t| t.status == TaskStatus::Done) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timeout: {:?}", m.list().iter().map(|t| (&t.title, t.status, &t.error)).collect::<Vec<_>>());
}

#[tokio::test(flavor = "multi_thread")]
async fn queue_limit_completion_and_persistence() {
    let (base, _s) = serve().await;
    let data = tempfile::tempdir().unwrap();
    let dl = tempfile::tempdir().unwrap();
    let m = Manager::new(data.path().to_path_buf());
    let mut st = m.settings();
    st.download_dir = dl.path().to_path_buf();
    st.max_concurrent = 1;
    st.connections = 4;
    st.clipboard_watch = false;
    st.bridge_enabled = false;
    m.set_settings(st).unwrap();

    for n in ["a", "b", "c"] {
        m.add(AddRequest { url: format!("{base}/{n}.bin"), ..Default::default() }).unwrap();
    }
    // duplicate is rejected
    assert!(m.add(AddRequest { url: format!("{base}/a.bin"), ..Default::default() }).is_err());
    // invalid link rejected
    assert!(m.add(AddRequest { url: "ftp://x/y".into(), ..Default::default() }).is_err());

    tokio::time::sleep(Duration::from_millis(300)).await;
    let running = m.list().iter().filter(|t| t.status == TaskStatus::Running).count();
    assert_eq!(running, 1, "max_concurrent=1 must hold");
    wait_all_done(&m, 3).await;
    for n in ["a.bin", "b.bin", "c.bin"] {
        assert_eq!(std::fs::metadata(dl.path().join(n)).unwrap().len(), 3_000_000);
    }
    drop(m);

    // state survives a restart
    let m2 = Manager::new(data.path().to_path_buf());
    assert_eq!(m2.list().len(), 3);
    assert!(m2.list().iter().all(|t| t.status == TaskStatus::Done));
    m2.clear_finished();
    assert!(m2.list().is_empty());
    assert!(dl.path().join("a.bin").exists(), "clear_finished keeps files");
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_resume_through_manager() {
    let (base, _s) = serve().await;
    let data = tempfile::tempdir().unwrap();
    let dl = tempfile::tempdir().unwrap();
    let m = Manager::new(data.path().to_path_buf());
    let mut st = m.settings();
    st.download_dir = dl.path().to_path_buf();
    st.clipboard_watch = false;
    st.bridge_enabled = false;
    st.connections = 2;
    m.set_settings(st).unwrap();
    let id = m.add(AddRequest { url: format!("{base}/a.bin"), ..Default::default() }).unwrap();
    tokio::time::sleep(Duration::from_millis(250)).await;
    m.pause(id);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(m.list()[0].status, TaskStatus::Paused);
    m.resume(id);
    wait_all_done(&m, 1).await;
    assert_eq!(std::fs::metadata(dl.path().join("a.bin")).unwrap().len(), 3_000_000);
    // remove + delete_files
    m.remove(id, true);
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(!dl.path().join("a.bin").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn bridge_accepts_extension_only() {
    let (base, _s) = serve().await;
    let data = tempfile::tempdir().unwrap();
    let dl = tempfile::tempdir().unwrap();
    let port = free_port();
    let m = Manager::new(data.path().to_path_buf());
    let mut st = m.settings();
    st.download_dir = dl.path().to_path_buf();
    st.clipboard_watch = false;
    st.bridge_port = port;
    m.set_settings(st).unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;

    let c = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{port}");
    let body = serde_json::json!({"url": format!("{base}/b.bin"), "referer": "https://example.com/"});

    // plain web page origin → refused
    let r = c.post(format!("{url}/add")).header("Origin", "https://evil.example").json(&body).send().await.unwrap();
    assert_eq!(r.status(), 403);
    // rebinding-style Host → refused
    let r = c.get(format!("{url}/ping")).header("Host", "evil.example").send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert!(m.list().is_empty());
    // extension origin → accepted, CORS echoes the origin
    let r = c.post(format!("{url}/add")).header("Origin", "chrome-extension://abcdef").json(&body).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["access-control-allow-origin"], "chrome-extension://abcdef");
    let j: serde_json::Value = r.json().await.unwrap();
    assert_eq!(j["ok"], true);
    // preflight
    let r = c.request(reqwest::Method::OPTIONS, format!("{url}/add")).header("Origin", "chrome-extension://abcdef").send().await.unwrap();
    assert_eq!(r.status(), 204);
    // ping works
    let j: serde_json::Value = c.get(format!("{url}/ping")).send().await.unwrap().json().await.unwrap();
    assert_eq!(j["app"], "RustGet");
    wait_all_done(&m, 1).await;
}
