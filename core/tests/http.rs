use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use rustget_core::http_dl::{run, HttpParams, Progress};
use rustget_core::types::DlError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
struct S {
    data: Arc<Vec<u8>>,
    delay_ms: u64,
    ranges: bool,
    requests: Arc<AtomicUsize>,
    fail_every: usize,
}

fn make_data(n: usize) -> Vec<u8> {
    let mut x: u32 = 12345;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 24) as u8
        })
        .collect()
}

async fn file(State(s): State<S>, h: HeaderMap) -> Response {
    let n = s.requests.fetch_add(1, Ordering::SeqCst);
    if s.delay_ms > 0 {
        tokio::time::sleep(Duration::from_millis(s.delay_ms)).await;
    }
    if s.fail_every > 0 && n % s.fail_every == 3 {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let total = s.data.len();
    let disp = [(header::CONTENT_DISPOSITION, "attachment; filename*=UTF-8''T%E1%BB%87p%20th%E1%BB%AD.bin")];
    if s.ranges {
        if let Some(r) = h.get(header::RANGE).and_then(|v| v.to_str().ok()) {
            let spec = r.trim_start_matches("bytes=");
            let mut it = spec.split('-');
            let a: usize = it.next().unwrap().parse().unwrap();
            let b: usize = it.next().unwrap().parse().unwrap();
            let b = b.min(total - 1);
            return (
                StatusCode::PARTIAL_CONTENT,
                disp,
                [(header::CONTENT_RANGE, format!("bytes {a}-{b}/{total}"))],
                s.data[a..=b].to_vec(),
            )
                .into_response();
        }
    }
    (StatusCode::OK, disp, s.data.to_vec()).into_response()
}

async fn html() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/html")], "<html>hi</html>")
}

async fn serve(s: S) -> String {
    let app = Router::new().route("/f", get(file)).route("/page", get(html)).with_state(s);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

fn params(url: String, dir: &std::path::Path, conns: usize) -> HttpParams {
    HttpParams {
        url,
        dir: dir.to_path_buf(),
        filename: None,
        headers: vec![],
        connections: conns,
        proxy: None,
        user_agent: "test".into(),
        force: false,
    }
}

fn state(len: usize, delay: u64, ranges: bool, fail_every: usize) -> S {
    S { data: Arc::new(make_data(len)), delay_ms: delay, ranges, requests: Default::default(), fail_every }
}

#[tokio::test(flavor = "multi_thread")]
async fn multi_connection_download_matches() {
    let s = state(9 * 1024 * 1024 + 123, 0, true, 0);
    let base = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let prog = Arc::new(Progress::default());
    let out = run(params(format!("{base}/f"), dir.path(), 32), prog.clone(), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(out.file_name().unwrap().to_string_lossy(), "Tệp thử.bin");
    assert_eq!(std::fs::read(&out).unwrap(), *s.data);
    assert_eq!(prog.downloaded.load(Ordering::Relaxed), s.data.len() as u64);
    assert!(s.requests.load(Ordering::SeqCst) > 10, "expected many ranged requests");
    // no leftovers
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_then_resume() {
    let s = state(24 * 1024 * 1024, 120, true, 0);
    let base = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let prog = Arc::new(Progress::default());
    let cancel = CancellationToken::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        c2.cancel();
    });
    let r = run(params(format!("{base}/f"), dir.path(), 4), prog.clone(), cancel).await;
    assert!(matches!(r, Err(DlError::Cancelled)), "{r:?}");
    let first_part = prog.downloaded.load(Ordering::Relaxed);
    let file = prog.file.lock().unwrap().clone().unwrap();
    assert!(rustget_core::util::meta_path(&file).exists());

    // resume with the decided file name
    let before = s.requests.load(Ordering::SeqCst);
    let mut p = params(format!("{base}/f"), dir.path(), 4);
    p.filename = file.file_name().map(|n| n.to_string_lossy().to_string());
    let prog2 = Arc::new(Progress::default());
    let out = run(p, prog2.clone(), CancellationToken::new()).await.unwrap();
    assert_eq!(out, file);
    assert_eq!(std::fs::read(&out).unwrap(), *s.data);
    let total_chunks = s.requests.load(Ordering::SeqCst) - before;
    assert!(prog2.downloaded.load(Ordering::Relaxed) == s.data.len() as u64);
    assert!(first_part > 0, "first run should have saved some bytes");
    // resumed run must not re-request everything (24MiB / 1.5MiB chunk = 16 chunks + 1 probe)
    assert!(total_chunks < 17, "resume re-downloaded everything: {total_chunks} requests");
}

#[tokio::test(flavor = "multi_thread")]
async fn retries_transient_errors() {
    let s = state(6 * 1024 * 1024, 0, true, 5);
    let base = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let out = run(params(format!("{base}/f"), dir.path(), 8), Arc::new(Progress::default()), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), *s.data);
}

#[tokio::test(flavor = "multi_thread")]
async fn falls_back_without_range_support() {
    let s = state(3 * 1024 * 1024, 0, false, 0);
    let base = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let out = run(params(format!("{base}/f"), dir.path(), 16), Arc::new(Progress::default()), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), *s.data);
}

#[tokio::test(flavor = "multi_thread")]
async fn html_page_is_reported_and_name_collision_handled() {
    let s = state(2 * 1024 * 1024, 0, true, 0);
    let base = serve(s.clone()).await;
    let dir = tempfile::tempdir().unwrap();
    let r = run(params(format!("{base}/page"), dir.path(), 4), Arc::new(Progress::default()), CancellationToken::new()).await;
    assert!(matches!(r, Err(DlError::LooksLikeWebPage)));

    let a = run(params(format!("{base}/f"), dir.path(), 4), Arc::new(Progress::default()), CancellationToken::new()).await.unwrap();
    let b = run(params(format!("{base}/f"), dir.path(), 4), Arc::new(Progress::default()), CancellationToken::new()).await.unwrap();
    assert_ne!(a, b);
    assert!(b.file_name().unwrap().to_string_lossy().contains("(1)"));
}
