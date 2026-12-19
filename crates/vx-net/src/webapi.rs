//! JSON web API client for the content sites (services/webapi.py): one User-Agent, readable errors, caching with
//! ETag revalidation, polite rate limiting. Redirects are not followed, so an API key only goes to its host.

use crate::apicache::ApiCache;
use crate::net::{block_on, client_rt, describe};
use serde_json::{Map, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_core::{VxError, VxResult};

pub const MAX_WAIT: f64 = 5.0;
pub const RETRY_PAUSE: Duration = Duration::from_millis(400);

pub type Headers = Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>;

pub struct WebApi {
    pub name: String,
    pub base: String,
    pub cache: Arc<ApiCache>,
    headers: Headers,
    http: reqwest::Client,
    pause_until: Mutex<Option<Instant>>,
    etags: Mutex<Vec<(String, String)>>,
    /// After a 429 the request is retried once if the server asks for at most this many seconds (Retry-After).
    pub retry_after_cap: f64,
    /// Seconds to wait after a 429 that carries no Retry-After; None = do not retry such a 429.
    pub retry_after_default: Option<f64>,
}

enum Answer {
    Data(Value),
    NotModified,
}

/// A hostile or broken reset header must not panic `Duration` or park the client for hours.
fn reset_delay(v: Option<f64>) -> Duration {
    let v = v.filter(|r| r.is_finite()).unwrap_or(1.0);
    Duration::from_secs_f64(v.clamp(0.0, 3600.0))
}

/// Query pairs as httpx encodes them: lists repeat the key, booleans are lowercase.
fn query_pairs(params: &Map<String, Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (k, v) in params {
        match v {
            Value::Array(a) => out.extend(a.iter().map(|x| (k.clone(), scalar(x)))),
            other => out.push((k.clone(), scalar(other))),
        }
    }
    out
}

fn scalar(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "true" } else { "false" }.into(),
        Value::Null => String::new(),
        other => vx_core::config::rules::py_str(other),
    }
}

impl WebApi {
    pub fn new(name: &str, base: &str, cache: Arc<ApiCache>, headers: Option<Headers>) -> Self {
        Self {
            name: name.into(),
            base: base.trim_end_matches('/').into(),
            cache,
            headers: headers.unwrap_or_else(|| Arc::new(Vec::new)),
            http: client_rt(4),
            pause_until: Mutex::new(None),
            etags: Mutex::new(Vec::new()),
            retry_after_cap: MAX_WAIT,
            retry_after_default: None,
        }
    }

    /// The cache key: `name|path|json.dumps(params, sort_keys=True)` (same key as Python, so caches are shared).
    pub fn key(&self, path: &str, params: &Map<String, Value>) -> String {
        let sorted: std::collections::BTreeMap<&String, &Value> = params.iter().collect();
        let mut m = Map::new();
        for (k, v) in sorted {
            m.insert(k.clone(), v.clone());
        }
        format!(
            "{}|{}|{}",
            self.name,
            path,
            vx_core::pyjson::dumps(&Value::Object(m), vx_core::pyjson::Style::Default)
        )
    }

    /// (parsed JSON, stale). ttl 0 never reads the cache.
    pub fn get(
        &self,
        path: &str,
        params: Option<&Map<String, Value>>,
        ttl: f64,
    ) -> VxResult<(Value, bool)> {
        let params: Map<String, Value> = params
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, v)| !v.is_null() && v.as_str() != Some(""))
            .collect();
        let key = self.key(path, &params);
        let cached = if ttl > 0.0 {
            self.cache.get(&key, ttl)
        } else {
            None
        };
        if let Some((v, true)) = &cached {
            return Ok((v.clone(), false));
        }
        let etag = if cached.is_some() {
            self.cache.etag(&key)
        } else {
            None
        };
        let data = match self.request(
            reqwest::Method::GET,
            path,
            Some(&params),
            None,
            etag.as_deref(),
            Some(&key),
        ) {
            Ok(Answer::NotModified) => {
                self.cache.touch(&key);
                return Ok((cached.unwrap().0, false));
            }
            Ok(Answer::Data(d)) => d,
            Err(e) if e.code == "not_found" => return Err(e),
            Err(e) if e.is_network() => {
                if let Some((v, _)) = cached {
                    tracing::info!("{}: serving a stale cached answer for {path}", self.name);
                    return Ok((v, true));
                }
                return Err(e);
            }
            Err(e) => return Err(e),
        };
        if ttl > 0.0 {
            let tag = {
                let mut tags = self.etags.lock().unwrap();
                tags.iter()
                    .position(|(k, _)| *k == key)
                    .map(|i| tags.remove(i).1)
            };
            self.cache.put(&key, &data, tag.as_deref());
        }
        Ok((data, false))
    }

    pub fn post(&self, path: &str, body: &Value) -> VxResult<Value> {
        match self.request(reqwest::Method::POST, path, None, Some(body), None, None)? {
            Answer::Data(d) => Ok(d),
            Answer::NotModified => Ok(Value::Object(Map::new())),
        }
    }

    /// True while the site has asked us to slow down (prefetching stays quiet then).
    pub fn is_backing_off(&self) -> bool {
        self.pause_until
            .lock()
            .unwrap()
            .is_some_and(|t| t > Instant::now())
    }

    /// Waits out a short pause. A longer one is refused here, so no request is sent that the site would answer with 429.
    fn wait_turn(&self) -> VxResult<()> {
        if let Some(t) = *self.pause_until.lock().unwrap() {
            let delay = t.saturating_duration_since(Instant::now());
            if delay.as_secs_f64() > MAX_WAIT {
                return Err(VxError::rate_limited(format!(
                    "{} is rate limiting requests. Wait a minute and try again.",
                    self.name
                )));
            }
            if !delay.is_zero() {
                std::thread::sleep(delay);
            }
        }
        Ok(())
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        params: Option<&Map<String, Value>>,
        body: Option<&Value>,
        etag: Option<&str>,
        key: Option<&str>,
    ) -> VxResult<Answer> {
        let url = format!("{}/{}", self.base, path.trim_start_matches('/'));
        let name = self.name.clone();
        let unreachable = |e: &reqwest::Error| {
            VxError::network(format!("Could not reach {name}: {}", describe(e)))
        };
        let mut res = None;
        for attempt in 0..2 {
            self.wait_turn()?;
            let mut req = self
                .http
                .request(method.clone(), &url)
                .header("Accept", "application/json");
            for (k, v) in (self.headers)() {
                req = req.header(k, v);
            }
            if let Some(t) = etag {
                req = req.header("If-None-Match", t);
            }
            if let Some(p) = params {
                req = req.query(&query_pairs(p));
            }
            if let Some(b) = body {
                req = req.json(b);
            }
            let r = match block_on(async { req.send().await }) {
                Ok(r) => r,
                Err(e)
                    if method == reqwest::Method::GET
                        && attempt == 0
                        && (e.is_connect() || e.is_request() || e.is_body()) =>
                {
                    std::thread::sleep(RETRY_PAUSE);
                    continue;
                }
                Err(e) => return Err(unreachable(&e)),
            };
            let num = |h: &str| {
                r.headers()
                    .get(h)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<f64>().ok())
            };
            if num("x-ratelimit-remaining").is_some_and(|n| n <= 1.0) {
                // Modrinth: slow down before we are refused
                *self.pause_until.lock().unwrap() =
                    Some(Instant::now() + reset_delay(num("x-ratelimit-reset")));
            }
            let wait = num("retry-after").or(self.retry_after_default);
            if r.status().as_u16() == 429
                && attempt == 0
                && wait.is_some_and(|w| w <= self.retry_after_cap)
            {
                std::thread::sleep(Duration::from_secs_f64(wait.unwrap().max(0.0)));
                continue;
            }
            res = Some(r);
            break;
        }
        let Some(res) = res else {
            return Err(VxError::network(format!("Could not reach {}", self.name)));
        };
        let status = res.status().as_u16();
        if status == 304 && etag.is_some() {
            return Ok(Answer::NotModified);
        }
        if let (Some(k), Some(tag), 200) = (
            key,
            res.headers().get("etag").and_then(|v| v.to_str().ok()),
            status,
        ) {
            let mut tags = self.etags.lock().unwrap();
            tags.retain(|(x, _)| x != k);
            tags.push((k.to_string(), tag.chars().take(200).collect()));
            if tags.len() > 200 {
                tags.remove(0);
            }
        }
        let n = &self.name;
        match status {
            429 => {
                return Err(VxError::network(format!(
                    "{n} is rate limiting requests. Wait a minute and try again."
                )))
            }
            s if s >= 500 => {
                return Err(VxError::network(format!(
                    "{n} is having problems (error {s}). Try again later."
                )))
            }
            404 => return Err(VxError::not_found(format!("{n} has no such item"))),
            401 | 403 => {
                return Err(VxError::network(format!(
                    "{n} refused the request (error {status}). Try again later."
                )))
            }
            s if s >= 300 => {
                return Err(VxError::network(format!(
                    "{n} rejected the request (error {s})"
                )))
            }
            _ => {}
        }
        let bytes = block_on(async { res.bytes().await }).map_err(|e| unreachable(&e))?;
        if bytes.is_empty() {
            return Ok(Answer::Data(Value::Object(Map::new())));
        }
        serde_json::from_slice(&bytes)
            .map(Answer::Data)
            .map_err(|_| VxError::network(format!("{n} sent invalid data")))
    }
}

#[cfg(test)]
mod reset_tests {
    use super::*;

    #[test]
    fn reset_delay_is_clamped() {
        assert_eq!(reset_delay(Some(-5.0)), Duration::ZERO);
        assert_eq!(reset_delay(Some(1e300)), Duration::from_secs(3600));
        assert_eq!(reset_delay(Some(f64::NAN)), Duration::from_secs(1));
        assert_eq!(reset_delay(None), Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_pause_is_refused_before_any_request_is_sent() {
        let api = WebApi::new(
            "Test",
            "https://example.invalid",
            Arc::new(ApiCache::new(
                std::env::temp_dir().join("vx-net-webapi-test.db"),
            )),
            None,
        );
        *api.pause_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(120));
        let e = api.wait_turn().unwrap_err();
        assert_eq!(e.code, "rate_limited");
        *api.pause_until.lock().unwrap() = Some(Instant::now() + Duration::from_millis(1));
        assert!(api.wait_turn().is_ok());
    }
}
