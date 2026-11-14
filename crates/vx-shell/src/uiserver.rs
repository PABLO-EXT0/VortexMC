//! The localhost UI server (core/uiserver.py): static files of vortexmc/ui plus `/media/`, `/shots/`, `/icon`,
//! `/modicon/`. Only answers its own address (Host check), every response carries the CSP and the hardening headers,
//! screenshots and mod icons need this run's random token.

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue, Method, Response, StatusCode};
use percent_encoding::percent_decode_str;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub const MEDIA_PREFIX: &str = "/media/";
pub const SHOTS_PREFIX: &str = "/shots/";
pub const ICON_PATH: &str = "/icon";
pub const MODICON_PREFIX: &str = "/modicon/";

/// (instance id, file name) -> a real screenshot file.
pub type Shots = Arc<dyn Fn(&str, &str) -> Option<PathBuf> + Send + Sync>;
/// picture URL -> (cached file, content type).
pub type Icons = Arc<dyn Fn(&str) -> Option<(PathBuf, String)> + Send + Sync>;
/// (instance id, jar file name) -> (picture file, content type).
pub type ModIcons = Arc<dyn Fn(&str, &str) -> Option<(PathBuf, String)> + Send + Sync>;

#[derive(Clone, Default)]
pub struct Sources {
    pub media_dir: Option<PathBuf>,
    pub shots: Option<Shots>,
    pub icons: Option<Icons>,
    pub modicons: Option<ModIcons>,
    /// Development and browser-test only (`VORTEXMC_DEV_HTTP_BRIDGE=1`): the bridge over HTTP, see `dev_bridge`.
    pub dev_bridge: Option<DevBridge>,
}

/// The bridge over HTTP for a plain browser (Playwright, the in-app browser) when no webview injects the shim.
/// Off unless the environment asks for it. Every call needs this run's token and a same-origin request, so another
/// web page cannot reach it (it cannot read the token, and its Origin is refused).
#[derive(Clone)]
pub struct DevBridge {
    pub methods: Vec<&'static str>,
    pub call: Arc<dyn Fn(String, Vec<serde_json::Value>) -> serde_json::Value + Send + Sync>,
    pub events: tokio::sync::broadcast::Sender<String>,
}

/// The exact MIME map (uiserver.py `extensions_map`), then what Python's `mimetypes` gives for other files the UI ships.
pub fn content_type(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    match ext.as_str() {
        ".html" => "text/html; charset=utf-8",
        ".css" => "text/css; charset=utf-8",
        ".js" | ".mjs" => "text/javascript; charset=utf-8",
        ".json" => "application/json",
        ".svg" => "image/svg+xml",
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".webp" => "image/webp",
        ".gif" => "image/gif",
        ".woff2" => "font/woff2",
        ".woff" => "font/woff",
        ".ico" => "image/x-icon",
        ".txt" => "text/plain",
        ".md" => "text/markdown",
        ".mp3" => "audio/mpeg",
        ".ogg" => "audio/ogg",
        ".wav" => "audio/x-wav",
        ".ttf" => "font/ttf",
        ".otf" => "font/otf",
        ".mp4" => "video/mp4",
        ".webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

/// 22 url-safe characters from 16 random bytes (`secrets.token_urlsafe(16)`).
pub fn new_token() -> String {
    use base64::Engine;
    let bytes: [u8; 16] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

struct State {
    root: PathBuf,
    token: String,
    src: Sources,
}

fn harden(path: &str, mut resp: Response<Body>) -> Response<Body> {
    let h = resp.headers_mut();
    let cache = if path == ICON_PATH || path.starts_with(MODICON_PREFIX) {
        "max-age=86400"
    } else {
        "no-cache"
    };
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "Content-Security-Policy",
        HeaderValue::from_static(vx_core::security::CSP),
    );
    h.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    h.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    resp
}

fn error(code: StatusCode, message: &str) -> Response<Body> {
    let body = format!(
        "<!DOCTYPE HTML>\n<html lang=\"en\">\n    <head>\n        <meta charset=\"utf-8\">\n        <title>Error response</title>\n    </head>\n    <body>\n        <h1>Error response</h1>\n        <p>Error code: {}</p>\n        <p>Message: {}.</p>\n    </body>\n</html>\n",
        code.as_u16(),
        message
    );
    Response::builder()
        .status(code)
        .header(header::CONTENT_TYPE, "text/html;charset=utf-8")
        .header(header::CONTENT_LENGTH, body.len())
        .body(Body::from(body))
        .unwrap()
}

fn http_date(t: SystemTime) -> String {
    let d = time::OffsetDateTime::from(t);
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        DAYS[d.weekday().number_days_from_monday() as usize],
        d.day(),
        MONTHS[u8::from(d.month()) as usize - 1],
        d.year(),
        d.hour(),
        d.minute(),
        d.second()
    )
}

/// SimpleHTTPRequestHandler.send_head for a real file: 200 with Last-Modified, or 304 for an unchanged cache.
async fn send_file(
    path: &Path,
    kind: Option<&str>,
    head: bool,
    req_headers: &HeaderMap,
) -> Response<Body> {
    let meta = match tokio::fs::metadata(path).await {
        Ok(m) if m.is_file() => m,
        _ => return error(StatusCode::NOT_FOUND, "File not found"),
    };
    let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let last = http_date(mtime);
    if let Some(since) = req_headers
        .get(header::IF_MODIFIED_SINCE)
        .and_then(|v| v.to_str().ok())
    {
        if since == last && !req_headers.contains_key(header::IF_NONE_MATCH) {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .body(Body::empty())
                .unwrap();
        }
    }
    let data = match tokio::fs::read(path).await {
        Ok(d) => d,
        Err(_) => return error(StatusCode::NOT_FOUND, "File not found"),
    };
    let b = Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_TYPE,
            kind.unwrap_or_else(|| content_type(path)),
        )
        .header(header::CONTENT_LENGTH, data.len())
        .header(header::LAST_MODIFIED, last);
    b.body(if head {
        Body::empty()
    } else {
        Body::from(data)
    })
    .unwrap()
}

/// `translate_path`: decode, normalise, and drop `.`/`..` and odd segments, so nothing above the root is reachable.
fn translate(root: &Path, raw_path: &str) -> PathBuf {
    let decoded = percent_decode_str(raw_path)
        .decode_utf8_lossy()
        .into_owned();
    let mut out = root.to_path_buf();
    let mut stack: Vec<&str> = Vec::new();
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    for seg in stack {
        if seg.contains('\\') || (cfg!(windows) && seg.contains(':')) {
            continue;
        }
        out.push(seg);
    }
    out
}

async fn handle(st: Arc<State>, req: Request) -> Response<Body> {
    let (req, body) = req.into_parts();
    if st.src.dev_bridge.is_some() && req.method == Method::POST && req.uri.path() == "/__vx_bridge"
    {
        let bytes = axum::body::to_bytes(body, 8 * 1024 * 1024)
            .await
            .unwrap_or_default();
        return harden("/__vx_bridge", dev_call(&st, &req, &bytes).await);
    }
    let path = req.uri.path().to_string();
    let host = req
        .headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let host = host
        .rsplit_once(':')
        .map(|(h, _)| h)
        .unwrap_or(host)
        .to_lowercase();
    if host != "127.0.0.1" && host != "localhost" {
        return harden(&path, error(StatusCode::FORBIDDEN, "Forbidden"));
    }
    let head = match req.method {
        Method::GET => false,
        Method::HEAD => true,
        _ => {
            return harden(
                &path,
                error(
                    StatusCode::NOT_IMPLEMENTED,
                    &format!("Unsupported method ('{}')", req.method),
                ),
            )
        }
    };
    let resp = route(&st, &req, &path, head).await;
    harden(&path, resp)
}

fn three_parts(rest: &str) -> Option<[String; 3]> {
    let decoded = percent_decode_str(rest).decode_utf8_lossy().into_owned();
    let parts: Vec<&str> = decoded.split('/').collect();
    (parts.len() == 3).then(|| {
        [
            parts[0].to_string(),
            parts[1].to_string(),
            parts[2].to_string(),
        ]
    })
}

async fn picture(found: Option<(PathBuf, String)>, head: bool) -> Response<Body> {
    let Some((file, kind)) = found else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    match tokio::fs::read(&file).await {
        Ok(data) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, kind)
            .header(header::CONTENT_LENGTH, data.len())
            .body(if head {
                Body::empty()
            } else {
                Body::from(data)
            })
            .unwrap(),
        Err(_) => error(StatusCode::NOT_FOUND, "Not found"),
    }
}

async fn route(st: &State, req: &Parts, path: &str, head: bool) -> Response<Body> {
    let hdrs = &req.headers;
    if let Some(dev) = &st.src.dev_bridge {
        if let Some(r) = dev_route(st, dev, req, path).await {
            return r;
        }
    }
    if path == ICON_PATH && !head {
        if hdrs.get("Sec-Fetch-Site").and_then(|v| v.to_str().ok()) == Some("cross-site") {
            return error(StatusCode::FORBIDDEN, "Forbidden");
        }
        let url = req
            .uri
            .query()
            .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("u=")))
            .map(|v| {
                percent_decode_str(&v.replace('+', " "))
                    .decode_utf8_lossy()
                    .into_owned()
            })
            .unwrap_or_default();
        let found = st.src.icons.as_ref().and_then(|f| f(&url));
        return picture(found, false).await;
    }
    if let Some(rest) = path.strip_prefix(MODICON_PREFIX).filter(|_| !head) {
        let found = match (three_parts(rest), &st.src.modicons) {
            (Some([tok, iid, jar]), Some(f)) if ct_eq(&tok, &st.token) => f(&iid, &jar),
            _ => None,
        };
        return picture(found, false).await;
    }
    if let Some(name) = path.strip_prefix(MEDIA_PREFIX) {
        return match &st.src.media_dir {
            Some(dir) if vx_core::config::background_name_ok(name) => {
                send_file(&dir.join(name), None, head, hdrs).await
            }
            _ => error(StatusCode::NOT_FOUND, "File not found"),
        };
    }
    if let Some(rest) = path.strip_prefix(SHOTS_PREFIX) {
        let found = match (three_parts(rest), &st.src.shots) {
            (Some([tok, iid, file]), Some(f)) if ct_eq(&tok, &st.token) => f(&iid, &file),
            _ => None,
        };
        return match found {
            Some(p) => send_file(&p, None, head, hdrs).await,
            None => error(StatusCode::NOT_FOUND, "File not found"),
        };
    }
    let target = translate(&st.root, path);
    if target.is_dir() {
        if !path.ends_with('/') {
            let q = req.uri.query().map(|q| format!("?{q}")).unwrap_or_default();
            return Response::builder()
                .status(StatusCode::MOVED_PERMANENTLY)
                .header(header::LOCATION, format!("{path}/{q}"))
                .header(header::CONTENT_LENGTH, 0)
                .body(Body::empty())
                .unwrap();
        }
        let index = target.join("index.html");
        if index.is_file() {
            return send_file(&index, None, head, hdrs).await;
        }
        return error(StatusCode::NOT_FOUND, "Not found"); // no directory listings
    }
    if path.ends_with('/') {
        return error(StatusCode::NOT_FOUND, "File not found");
    }
    send_file(&target, None, head, hdrs).await
}

/// A running server. Dropping it stops it.
pub struct UiServer {
    pub base: String,
    pub token: String,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl UiServer {
    /// Bind 127.0.0.1 on a free port and serve `root` on the given runtime.
    pub fn start(
        rt: &tokio::runtime::Handle,
        root: PathBuf,
        src: Sources,
    ) -> std::io::Result<Self> {
        let token = new_token();
        let std_listener = std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
        std_listener.set_nonblocking(true)?;
        let port = std_listener.local_addr()?.port();
        let st = Arc::new(State {
            root,
            token: token.clone(),
            src,
        });
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let app = axum::Router::new().fallback(move |req: Request| handle(st.clone(), req));
        rt.spawn(async move {
            use axum::serve::ListenerExt;
            let listener = tokio::net::TcpListener::from_std(std_listener)
                .expect("listener")
                .tap_io(|tcp| {
                    let _ = tcp.set_nodelay(true); // or every keep-alive response waits for a delayed ACK
                });
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = rx.await;
                })
                .await;
        });
        Ok(Self {
            base: format!("http://127.0.0.1:{port}"),
            token,
            stop: Some(tx),
        })
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for UiServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn dev_ok(st: &State, req: &Parts, token: Option<&str>) -> bool {
    let origin_ok = match req
        .headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
    {
        None => true,
        Some(o) => {
            let host = req
                .headers
                .get(header::HOST)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            o == format!("http://{host}")
        }
    };
    origin_ok && token.is_some_and(|t| ct_eq(t, &st.token))
}

async fn dev_call(st: &State, req: &Parts, body: &[u8]) -> Response<Body> {
    let Some(dev) = st.src.dev_bridge.clone() else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let token = req.headers.get("X-VX-Token").and_then(|v| v.to_str().ok());
    if !dev_ok(st, req, token) {
        return error(StatusCode::FORBIDDEN, "Forbidden");
    }
    let Some(crate::shim::Message::Call { method, args, .. }) = std::str::from_utf8(body)
        .ok()
        .and_then(crate::shim::parse_message)
    else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let out = tokio::task::spawn_blocking(move || (dev.call)(method, args))
        .await
        .unwrap_or_default();
    let text = vx_core::pyjson::dumps(&out, vx_core::pyjson::Style::Default);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_LENGTH, text.len())
        .body(Body::from(text))
        .unwrap()
}

async fn dev_route(st: &State, dev: &DevBridge, req: &Parts, path: &str) -> Option<Response<Body>> {
    let q = req.uri.query().unwrap_or("");
    let qtoken = q.split('&').find_map(|kv| kv.strip_prefix("t="));
    match path {
        "/__vx_shim.js" => {
            let js = crate::shim::http_init_script(&dev.methods, &st.token);
            Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/javascript; charset=utf-8")
                    .body(Body::from(js))
                    .unwrap(),
            )
        }
        "/__vx_events" => {
            if !dev_ok(st, req, qtoken) {
                return Some(error(StatusCode::FORBIDDEN, "Forbidden"));
            }
            let mut rx = dev.events.subscribe();
            let (tx, out) =
                tokio::sync::mpsc::channel::<Result<String, std::convert::Infallible>>(64);
            tokio::spawn(async move {
                let _ = tx.send(Ok(": connected\n\n".into())).await;
                loop {
                    let line = match rx.recv().await {
                        Ok(line) => line,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    };
                    if tx.send(Ok(format!("data: {line}\n\n"))).await.is_err() {
                        break;
                    }
                }
            });
            let stream = Body::from_stream(tokio_stream_from(out));
            Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(stream)
                    .unwrap(),
            )
        }
        "/" | "/index.html" | "/index.dev.html" => {
            // ?mock=1 previews the UI with its own mock backend, exactly as the plain static server does: no shim
            if q.split('&')
                .any(|kv| kv == "mock" || kv.starts_with("mock="))
            {
                return None;
            }
            let file = if path == "/index.dev.html" {
                "index.dev.html"
            } else {
                "index.html"
            };
            let html = tokio::fs::read_to_string(st.root.join(file)).await.ok()?;
            let tag = "<script src=\"/__vx_shim.js\"></script>";
            let html = match html.find("<head>") {
                Some(i) => format!("{}{tag}{}", &html[..i + 6], &html[i + 6..]),
                None => format!("{tag}{html}"),
            };
            Some(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
                    .header(header::CONTENT_LENGTH, html.len())
                    .body(Body::from(html))
                    .unwrap(),
            )
        }
        _ => None,
    }
}

fn tokio_stream_from(
    mut rx: tokio::sync::mpsc::Receiver<Result<String, std::convert::Infallible>>,
) -> impl futures_core::Stream<Item = Result<String, std::convert::Infallible>> {
    futures_util::stream::poll_fn(move |cx| rx.poll_recv(cx))
}
