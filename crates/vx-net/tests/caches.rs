//! Ports of tests/test_icon_cache.py and test_prefetch.py (the parts that do not need the content services), plus
//! WebApi ETag revalidation and old API-cache databases.

mod fake;

use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_net::apicache::ApiCache;
use vx_net::icon_cache::IconCache;
use vx_net::prefetch::{Prefetcher, BUDGET, MAX_CONCURRENT};

const PNG: &str = "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360000002000001e221bc330000000049454e44ae426082";
const GOOD: &str = "https://cdn.modrinth.com/data/P7dR8mSH/icon.png";

fn png() -> Vec<u8> {
    hex::decode(PNG).unwrap()
}

fn cache(
    dir: &std::path::Path,
    reply: Result<(u16, String, Vec<u8>), ()>,
) -> (IconCache, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    let c = IconCache::with_fetcher(
        dir,
        Arc::new(move |u: &str| {
            s.lock().unwrap().push(u.to_string());
            reply.clone()
        }),
    );
    (c, seen)
}

fn ok() -> Result<(u16, String, Vec<u8>), ()> {
    Ok((200, "image/png".into(), png()))
}

#[test]
fn a_picture_is_fetched_once_and_kept() {
    let t = tempfile::tempdir().unwrap();
    let (c, seen) = cache(t.path(), ok());
    let (path, kind) = c.get(GOOD).unwrap();
    assert_eq!(kind, "image/png");
    assert_eq!(std::fs::read(&path).unwrap(), png());
    assert_eq!(c.get(GOOD).unwrap().0, path);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn only_the_content_cdns_over_https_are_fetched() {
    let t = tempfile::tempdir().unwrap();
    let (c, seen) = cache(t.path(), ok());
    for u in [
        "http://cdn.modrinth.com/a.png",
        "https://evil.example/a.png",
        "https://cdn.modrinth.com.evil.example/a.png",
        "https://user@cdn.modrinth.com/a.png",
        "file:///etc/passwd",
        "",
    ] {
        assert!(c.get(u).is_none(), "{u}");
    }
    assert!(c
        .get("https://media.forgecdn.net/avatars/1/2/x.png")
        .is_some());
    assert_eq!(
        *seen.lock().unwrap(),
        ["https://media.forgecdn.net/avatars/1/2/x.png"]
    );
}

#[test]
fn what_is_not_a_small_picture_is_refused() {
    for reply in [
        Ok((200, "image/svg+xml".to_string(), b"<svg/>".to_vec())),
        Ok((200, "text/html".into(), b"<html>".to_vec())),
        Ok((200, "image/png".into(), vec![b'0'; 1024 * 1024 + 1])),
        Ok((302, String::new(), vec![])),
        Ok((404, String::new(), vec![])),
    ] {
        let t = tempfile::tempdir().unwrap();
        let (c, _) = cache(t.path(), reply);
        assert!(c.get(GOOD).is_none());
    }
}

#[test]
fn an_old_copy_serves_when_the_site_is_down() {
    let t = tempfile::tempdir().unwrap();
    let (c, _) = cache(t.path(), ok());
    let (path, _) = c.get(GOOD).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1))
        .unwrap();
    let (down, _) = cache(t.path(), Err(()));
    assert_eq!(down.get(GOOD).unwrap().0, path);
}

// --- prefetch -------------------------------------------------------------------------------------------------------
fn r(project: &str) -> Value {
    json!({"source": "modrinth", "project_id": project, "kind": "mod", "mc_version": "1.21.1", "loader": "fabric"})
}

fn prefetcher(cfg: Arc<Mutex<Value>>) -> Arc<Prefetcher> {
    Prefetcher::new(Arc::new(move || cfg.lock().unwrap().clone()))
}

#[test]
fn repeat_requests_for_the_same_thing_are_not_doubled_and_cancel_works() {
    let cfg = Arc::new(Mutex::new(json!({"prefetch": true, "lite": false})));
    let p = prefetcher(cfg);
    let gate = Arc::new(Mutex::new(()));
    let hold = gate.lock().unwrap();
    let ran = Arc::new(AtomicUsize::new(0));
    let (g, n) = (gate.clone(), ran.clone());
    *p.runner.lock().unwrap() = Some(Arc::new(move |_k: &str, _r: &Map<String, Value>| {
        let _w = g.lock().unwrap();
        n.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }));
    assert_eq!(
        p.request("discover", &r("A")).unwrap(),
        json!({"state": "queued"})
    );
    assert_eq!(
        p.request("discover", &r("A")).unwrap(),
        json!({"state": "pending"})
    );
    // two workers are busy with A and B; C waits in line and can be cancelled before it starts
    p.request("discover", &r("B")).unwrap();
    p.request("discover", &r("C")).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert!(p.cancel("discover", &r("C")));
    assert!(!p.cancel("discover", &r("C")));
    assert!(!p.cancel("discover", &json!({"source": "evil"})));
    drop(hold);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(ran.load(Ordering::SeqCst), 2);
    assert_eq!(p.stats()["cancelled"], 1);
}

#[test]
fn at_most_two_run_at_once() {
    let cfg = Arc::new(Mutex::new(json!({"prefetch": true, "lite": false})));
    let p = prefetcher(cfg);
    let (now, peak) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (a, b) = (now.clone(), peak.clone());
    *p.runner.lock().unwrap() = Some(Arc::new(move |_: &str, _: &Map<String, Value>| {
        let n = a.fetch_add(1, Ordering::SeqCst) + 1;
        b.fetch_max(n, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(60));
        a.fetch_sub(1, Ordering::SeqCst);
        Ok(())
    }));
    for i in 0..6 {
        p.request("discover", &r(&format!("P{i}"))).unwrap();
    }
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(peak.load(Ordering::SeqCst), MAX_CONCURRENT);
}

#[test]
fn per_minute_budget() {
    let cfg = Arc::new(Mutex::new(json!({"prefetch": true, "lite": false})));
    let p = prefetcher(cfg);
    let states: Vec<String> = (0..BUDGET + 2)
        .map(|n| {
            p.request("discover", &r(&format!("P{n}"))).unwrap()["state"]
                .as_str()
                .unwrap()
                .to_string()
        })
        .collect();
    assert!(states[..BUDGET]
        .iter()
        .all(|s| s == "queued" || s == "pending"));
    assert_eq!(states[BUDGET..], ["skipped", "skipped"]);
    assert_eq!(p.stats()["skipped"], 2);
}

#[test]
fn disabled_by_setting_or_lite_mode_and_while_rate_limited() {
    let cfg = Arc::new(Mutex::new(json!({"prefetch": false, "lite": false})));
    let p = prefetcher(cfg.clone());
    assert_eq!(
        p.request("discover", &r("A")).unwrap(),
        json!({"state": "skipped", "reason": "off"})
    );
    *cfg.lock().unwrap() = json!({"prefetch": true, "lite": true});
    assert_eq!(p.request("discover", &r("A")).unwrap()["reason"], "lite");
    *cfg.lock().unwrap() = json!({"prefetch": true, "lite": false});
    *p.backing_off.lock().unwrap() = Some(Arc::new(|| true));
    assert_eq!(p.request("discover", &r("A")).unwrap()["reason"], "backoff");
}

#[test]
fn bad_requests_are_refused() {
    let p = prefetcher(Arc::new(Mutex::new(json!({"prefetch": true}))));
    for (kind, rf) in [
        ("download", json!({"id": "x"})),
        (
            "discover",
            json!({"source": "evil", "project_id": "A", "kind": "mod"}),
        ),
        (
            "discover",
            json!({"source": "modrinth", "project_id": "../x", "kind": "mod"}),
        ),
        (
            "discover",
            json!({"source": "modrinth", "project_id": "A", "kind": "exe"}),
        ),
        (
            "discover",
            json!({"source": "modrinth", "project_id": "A", "kind": "mod", "loader": "a/b"}),
        ),
        ("instance", json!({"id": "../../etc"})),
        ("instance", json!({})),
        ("instance", json!("nope")),
    ] {
        assert_eq!(
            p.request(kind, &rf).unwrap_err().code,
            "validation",
            "{kind} {rf}"
        );
    }
}

#[test]
fn etag_revalidation_sends_if_none_match_and_keeps_the_cached_body() {
    let s = server!();
    s.file("/v2/project/AAA/version", br#"[{"id": "a1"}]"#);
    s.etag("/v2/project/AAA/version", "\"abc\"");
    let t = tempfile::tempdir().unwrap();
    let api = vx_net::webapi::WebApi::new(
        "Modrinth",
        &format!("{}/v2", s.base),
        Arc::new(ApiCache::new(t.path().join("etag.sqlite"))),
        None,
    );
    let params: Map<String, Value> = json!({"loaders": ""}).as_object().unwrap().clone();
    api.get("project/AAA/version", Some(&params), 0.05).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let (data, stale) = api.get("project/AAA/version", Some(&params), 0.05).unwrap();
    let seen: Vec<Value> = s.state()["seen"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| {
            x[0].as_str()
                .unwrap()
                .starts_with("/v2/project/AAA/version")
        })
        .cloned()
        .collect();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[1][1]["if-none-match"], "\"abc\"");
    assert!(!stale && data.is_array());
    api.get("project/AAA/version", Some(&params), 60.0).unwrap();
    let n = s.state()["seen"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| {
            x[0].as_str()
                .unwrap()
                .starts_with("/v2/project/AAA/version")
        })
        .count();
    assert_eq!(n, 2);
    // Python and Rust build the same cache key
    assert_eq!(
        api.key(
            "project/AAA/version",
            &json!({"b": 1, "a": "x"}).as_object().unwrap().clone()
        ),
        "Modrinth|project/AAA/version|{\"a\": \"x\", \"b\": 1}"
    );
}

#[test]
fn webapi_errors_and_stale_answers() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let api = vx_net::webapi::WebApi::new(
        "Modrinth",
        &format!("{}/v2", s.base),
        Arc::new(ApiCache::new(t.path().join("c.sqlite"))),
        None,
    );
    assert_eq!(
        api.get("missing", None, 0.0).unwrap_err().message,
        "Modrinth has no such item"
    );
    s.file("/v2/x", b"{\"v\": 1}");
    assert_eq!(api.get("x", None, 0.01).unwrap().0["v"], 1);
    std::thread::sleep(Duration::from_millis(30));
    s.faults("/v2/x", json!([503]));
    let (v, stale) = api.get("x", None, 0.01).unwrap();
    assert!(stale && v["v"] == 1);
    s.faults("/v2/y", json!([401]));
    assert!(api
        .get("y", None, 0.0)
        .unwrap_err()
        .message
        .contains("refused the request (error 401)"));
}

#[test]
fn a_429_is_retried_once_when_the_client_allows_it_and_never_looped() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let mut api = vx_net::webapi::WebApi::new(
        "CurseForge",
        &format!("{}/v1", s.base),
        Arc::new(ApiCache::new(t.path().join("c.sqlite"))),
        None,
    );
    s.file("/v1/a", b"{\"v\": 1}");
    s.faults("/v1/a", json!([429]));
    // default client: a 429 without Retry-After is not retried
    assert!(api
        .get("a", None, 0.0)
        .unwrap_err()
        .message
        .contains("rate limiting"));
    // proxy-style client: wait (0 s here) and retry once
    api.retry_after_default = Some(0.0);
    s.faults("/v1/a", json!([429]));
    assert_eq!(api.get("a", None, 0.0).unwrap().0["v"], 1);
    // a second 429 is an error, not a loop
    s.faults("/v1/a", json!([429, 429]));
    assert!(api
        .get("a", None, 0.0)
        .unwrap_err()
        .message
        .contains("rate limiting"));
}

#[test]
fn old_api_cache_databases_get_the_etag_column() {
    let t = tempfile::tempdir().unwrap();
    let db = t.path().join("old.sqlite");
    let con = rusqlite::Connection::open(&db).unwrap();
    con.execute(
        "CREATE TABLE api_cache (key TEXT PRIMARY KEY, body TEXT NOT NULL, fetched REAL NOT NULL)",
        [],
    )
    .unwrap();
    con.execute(
        "INSERT INTO api_cache VALUES ('k', '{\"a\": 1}', ?)",
        [vx_core::now()],
    )
    .unwrap();
    drop(con);
    let c = ApiCache::new(&db);
    assert_eq!(c.get("k", 60.0), Some((json!({"a": 1}), true)));
    c.put("k", &json!({"a": 2}), Some("\"e\""));
    assert_eq!(c.etag("k").as_deref(), Some("\"e\""));
}

#[test]
fn a_damaged_api_cache_is_rebuilt() {
    let t = tempfile::tempdir().unwrap();
    let db = t.path().join("c.sqlite");
    std::fs::write(&db, b"this is not a database at all, not even close............................................").unwrap();
    let c = ApiCache::new(&db);
    c.put("k", &json!(1), None);
    assert_eq!(c.get("k", 60.0), Some((json!(1), true)));
}

#[test]
fn a_damaged_download_queue_is_rebuilt() {
    let t = tempfile::tempdir().unwrap();
    let db = t.path().join("downloads.sqlite");
    std::fs::write(&db, vec![b'x'; 4096]).unwrap();
    let q = vx_net::queue::DownloadQueue::new(&db, t.path(), None, None);
    assert!(q.rows().is_empty());
    q.track(
        &[vx_net::queue::Tracked {
            url: "https://cdn.modrinth.com/a".into(),
            dest: t.path().join("shared/a"),
            size: Some(1),
            algo: Some("sha1"),
            digest: Some("a".repeat(40)),
        }],
        "x",
        None,
    );
    assert_eq!(q.rows().len(), 1);
}
