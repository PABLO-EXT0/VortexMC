//! HTTP basics (services/net.py): one User-Agent, readable errors, small JSON fetches, a shared runtime.

use crate::hosts::{trusted_url, MAX_REDIRECTS};
use serde_json::{Map, Value};
use sha1::Digest;
use std::sync::LazyLock;
use std::time::Duration;
use vx_core::release_info::{project_url, APP_NAME, VERSION};
use vx_core::{VxError, VxResult};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const READ_TIMEOUT: Duration = Duration::from_secs(30);
pub const BACKOFF: Duration = Duration::from_millis(500);

/// Test hook: a network policy without retries. Tests that exercise a failing download set it so an unreachable host
/// fails at once instead of after the production pauses; production never calls it, so nothing changes there.
static NO_RETRY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[doc(hidden)]
pub fn set_no_retry_for_tests(on: bool) {
    NO_RETRY.store(on, std::sync::atomic::Ordering::SeqCst);
}
pub const MAX_BYTES: usize = 64 * 1024 * 1024;

/// The sites' API terms ask for an identifiable client.
pub static USER_AGENT: LazyLock<String> = LazyLock::new(|| {
    let home = project_url();
    format!(
        "{APP_NAME}/{VERSION}{}",
        if home.is_empty() {
            String::new()
        } else {
            format!(" (+{home})")
        }
    )
});

/// Worker threads for the network runtime. The work is I/O-bound, so two are enough; one per core wastes memory.
pub const RUNTIME_WORKERS: usize = 2;

/// The network runtime (Python's BackgroundLoop): blocking callers use `block_on`.
pub static RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(RUNTIME_WORKERS)
        .enable_all()
        .thread_name("vx-net")
        .build()
        .expect("network runtime")
});

pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    RUNTIME.block_on(f)
}

/// `client` built inside the network runtime (its connection pool and timers belong to that runtime).
pub fn client_rt(max_connections: usize) -> reqwest::Client {
    let _g = RUNTIME.enter();
    client(max_connections)
}

/// A client that never follows redirects (each hop is checked by hand, and a token stays with its host).
pub fn client(max_connections: usize) -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .pool_max_idle_per_host(max_connections.max(1))
        .user_agent(USER_AGENT.as_str())
        .build()
        .expect("http client")
}

/// Python's `describe`.
pub fn describe(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "the connection timed out".into()
    } else if e.is_connect() {
        "could not connect (check your internet connection)".into()
    } else if let Some(s) = e.status() {
        format!("server replied {}", s.as_u16())
    } else {
        let t = e.to_string();
        if t.is_empty() {
            "error".into()
        } else {
            t
        }
    }
}

fn host_label(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .map(|u| match (u.host_str(), u.port()) {
            (Some(h), Some(p)) => format!("{h}:{p}"),
            (Some(h), None) => h.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

/// A JSON web API call. Outages (no connection, 429, 5xx) are errors; other statuses are the caller's. Redirects
/// are not followed, so a bearer token only goes to its host. Returns (status, body object or {}).
pub fn api_call(
    method: reqwest::Method,
    url: &str,
    label: &str,
    token: Option<&str>,
    build: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
) -> VxResult<(u16, Map<String, Value>)> {
    block_on(async {
        let mut req = client(1)
            .request(method, url)
            .header("Accept", "application/json");
        if let Some(t) = token {
            req = req.header("Authorization", format!("Bearer {t}"));
        }
        let res = build(req)
            .send()
            .await
            .map_err(|e| VxError::network(format!("Could not reach {label}: {}", describe(&e))))?;
        let status = res.status().as_u16();
        if status == 429 {
            return Err(VxError::rate_limited(format!(
                "{label} is rate limiting requests. Wait a minute and try again."
            )));
        }
        if status >= 500 {
            return Err(VxError::network(format!(
                "{label} is having problems (error {status}). Try again later."
            )));
        }
        let bytes = res
            .bytes()
            .await
            .map_err(|e| VxError::network(format!("Could not reach {label}: {}", describe(&e))))?;
        if bytes.is_empty() {
            return Ok((status, Map::new()));
        }
        match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(m)) => Ok((status, m)),
            Ok(_) => Ok((status, Map::new())),
            Err(_) if (200..300).contains(&status) => {
                Err(VxError::network(format!("{label} sent invalid data")))
            }
            Err(_) => Ok((status, Map::new())),
        }
    })
}

async fn get_once(
    c: &reqwest::Client,
    start: &str,
    limit: usize,
    bearer: Option<&str>,
) -> Result<Vec<u8>, Failure> {
    let mut url = start.to_string();
    for _ in 0..=MAX_REDIRECTS {
        url = trusted_url(&url).map_err(Failure::Vx)?;
        let mut req = c.get(&url);
        if let Some(token) = bearer {
            let host = url::Url::parse(&url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string));
            if matches!(host.as_deref(), Some("api.github.com" | "github.com")) {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
        }
        let mut res = req.send().await.map_err(Failure::Http)?;
        if res.status().is_redirection() && res.headers().contains_key("location") {
            let loc = res
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            url = url::Url::parse(&url)
                .and_then(|b| b.join(&loc))
                .map(|u| u.to_string())
                .unwrap_or(loc);
            continue;
        }
        let status = res.status().as_u16();
        if status >= 300 {
            return Err(Failure::Status(status));
        }
        let mut out = Vec::new();
        while let Some(chunk) = res.chunk().await.map_err(Failure::Http)? {
            out.extend_from_slice(&chunk);
            if out.len() > limit {
                return Err(Failure::Vx(
                    VxError::network(format!("{} sent more data than expected", host_label(&url)))
                        .with_details(serde_json::json!({"url": url})),
                ));
            }
        }
        return Ok(out);
    }
    Err(Failure::Vx(
        VxError::network(format!("{} redirected too many times", host_label(&url)))
            .with_details(serde_json::json!({"url": url})),
    ))
}

enum Failure {
    Http(reqwest::Error),
    Status(u16),
    Vx(VxError),
}

/// A small file from a trusted site. Every redirect hop is checked; outages are retried with a growing pause.
pub fn fetch_bytes(url: &str, attempts: u32, limit: usize) -> VxResult<Vec<u8>> {
    fetch_bytes_with_bearer(url, attempts, limit, None)
}

/// Like [`fetch_bytes`], optionally attaching a bearer token on GitHub API/web hops only.
pub fn fetch_bytes_with_bearer(
    url: &str,
    attempts: u32,
    limit: usize,
    bearer: Option<&str>,
) -> VxResult<Vec<u8>> {
    let host = host_label(url);
    let attempts = if NO_RETRY.load(std::sync::atomic::Ordering::SeqCst) {
        1
    } else {
        attempts
    };
    block_on(async {
        let c = client(1);
        let mut reason = String::from("error");
        for attempt in 0..attempts {
            if attempt > 0 {
                tokio::time::sleep(BACKOFF * 2u32.pow(attempt - 1)).await;
            }
            match get_once(&c, url, limit, bearer).await {
                Ok(b) => return Ok(b),
                Err(Failure::Vx(e)) => return Err(e), // a refusal or an oversized answer is final, as in Python
                Err(Failure::Status(s)) => {
                    reason = format!("server replied {s}");
                    if s < 500 && s != 429 {
                        break;
                    }
                }
                Err(Failure::Http(e)) => reason = describe(&e),
            }
        }
        Err(
            VxError::network(format!("Could not reach {host}: {reason}"))
                .with_details(serde_json::json!({"url": url})),
        )
    })
}

/// Parsed JSON and its raw bytes. Bad JSON or a wrong sha1 are network errors.
pub fn fetch_json(url: &str, sha1: Option<&str>) -> VxResult<(Value, Vec<u8>)> {
    let raw = fetch_bytes(url, 2, MAX_BYTES)?;
    let host = host_label(url);
    if let Some(want) = sha1 {
        if hex::encode(sha1::Sha1::digest(&raw)) != want {
            return Err(
                VxError::network(format!("{host} sent a file with the wrong checksum"))
                    .with_details(serde_json::json!({"url": url})),
            );
        }
    }
    let v = serde_json::from_slice(&raw).map_err(|_| {
        VxError::network(format!("{host} sent invalid data"))
            .with_details(serde_json::json!({"url": url}))
    })?;
    Ok((v, raw))
}
