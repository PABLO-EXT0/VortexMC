//! Batches that keep going past a failed file, retry of failed files, and urgent (launch) runs beside a background one.

use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_core::events::EventBus;
use vx_core::tasks::TaskManager;
use vx_net::center::DownloadCenter;
use vx_net::downloader::{Downloader, Item, RunOpts};
use vx_net::queue::DownloadQueue;

/// path -> (body, delay before the body is sent). Paths not listed answer 404.
type Routes = Arc<Mutex<HashMap<String, (Vec<u8>, Duration)>>>;

/// A loopback site with one thread per connection, so a slow answer never holds up another request.
fn start_site() -> (String, Routes) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let routes: Routes = Arc::new(Mutex::new(HashMap::new()));
    let r = routes.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let r = r.clone();
            std::thread::spawn(move || serve(c, &r));
        }
    });
    (base, routes)
}

fn serve(mut c: TcpStream, routes: &Routes) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = [0u8; 4096];
    let n = c.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let target = req.split_whitespace().nth(1).unwrap_or("").to_string();
    let path = target.split('?').next().unwrap_or("").to_string();
    let found = routes.lock().unwrap().get(&path).cloned();
    let (status, body, delay) = match found {
        Some((body, delay)) => ("200 OK", body, delay),
        None => ("404 Not Found", b"not here".to_vec(), Duration::ZERO),
    };
    std::thread::sleep(delay);
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = c.write_all(head.as_bytes());
    let _ = c.write_all(&body);
}

fn route(routes: &Routes, path: &str, body: &[u8], delay: Duration) {
    routes
        .lock()
        .unwrap()
        .insert(path.to_string(), (body.to_vec(), delay));
}

/// A downloader with a queue under `root`, as the launcher sets one up. Links must start with `base`.
fn downloader(root: &Path, base: &str) -> Arc<Downloader> {
    vx_net::hosts::allow_loopback_for_tests(true);
    let b = base.to_string();
    let queue = Arc::new(DownloadQueue::new(
        root.join("downloads.db"),
        root,
        None,
        Some(Arc::new(move |u: &str| u.starts_with(&b))),
    ));
    let mut dl = Downloader::new(Arc::new(|| 4), Some(queue), None);
    dl.backoff = Duration::from_millis(10);
    dl.save_every = Duration::ZERO;
    Arc::new(dl)
}

fn center(dl: &Arc<Downloader>) -> Arc<DownloadCenter> {
    let bus = EventBus::new();
    DownloadCenter::new(
        dl.queue.clone().unwrap(),
        dl.clone(),
        TaskManager::new(bus.clone()),
        bus,
        Arc::new(|| json!({"resume": "ask"})),
        None,
    )
}

fn item(base: &str, path: &str, dest: &Path) -> Item {
    Item::new(format!("{base}{path}"), dest.to_path_buf())
}

#[test]
fn a_failed_file_does_not_stop_the_batch() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, routes) = start_site();
    route(&routes, "/a.bin", b"aaaa", Duration::ZERO);
    route(&routes, "/b.bin", b"bbbb", Duration::ZERO);
    let dl = downloader(tmp.path(), &base);
    let dir = tmp.path().join("shared");
    let items = [
        item(&base, "/a.bin", &dir.join("a.bin")),
        item(&base, "/missing.bin", &dir.join("missing.bin")),
        item(&base, "/b.bin", &dir.join("b.bin")),
    ];

    let report = dl.run_report(&items, None, RunOpts::default()).unwrap();
    assert_eq!(report.downloaded, 2);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].name, "missing.bin");
    assert_eq!(report.failed[0].url, format!("{base}/missing.bin"));
    assert!(
        report.failed[0].reason.contains("404"),
        "{:?}",
        report.failed
    );
    assert_eq!(std::fs::read(dir.join("a.bin")).unwrap(), b"aaaa");
    assert_eq!(std::fs::read(dir.join("b.bin")).unwrap(), b"bbbb");

    // the failed row stays in the queue as an error, so the group can be retried
    let view = center(&dl).view();
    assert_eq!(view["failed_count"], 1);
    assert_eq!(view["errors"][0]["name"], "missing.bin");
}

#[test]
fn run_reports_the_failures_as_an_error_with_details() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, routes) = start_site();
    route(&routes, "/ok.bin", b"ok", Duration::ZERO);
    let dl = downloader(tmp.path(), &base);
    let dir = tmp.path().join("shared");

    // one failure keeps the original message
    let one = [
        item(&base, "/ok.bin", &dir.join("ok.bin")),
        item(&base, "/gone1.bin", &dir.join("gone1.bin")),
    ];
    let err = dl.run(&one, None, RunOpts::default()).unwrap_err();
    assert_eq!(err.code, "network");
    assert!(err.message.starts_with("Could not download gone1.bin"));
    assert_eq!(err.details["failed_count"], 1);
    assert_eq!(err.details["downloaded"], 1);
    assert_eq!(err.details["failed"][0]["name"], "gone1.bin");

    // several failures get one summary line; the list keeps names and reasons
    let many = [
        item(&base, "/gone2.bin", &dir.join("gone2.bin")),
        item(&base, "/gone3.bin", &dir.join("gone3.bin")),
        item(&base, "/ok.bin", &dir.join("ok2.bin")),
    ];
    let err = dl.run(&many, None, RunOpts::default()).unwrap_err();
    assert_eq!(
        err.message,
        "2 files could not be downloaded. The rest finished."
    );
    assert_eq!(err.details["failed_count"], 2);
    assert_eq!(err.details["failed"].as_array().unwrap().len(), 2);
    assert!(err.details["failed"][1]["reason"]
        .as_str()
        .unwrap()
        .contains("404"));
}

#[test]
fn a_link_that_is_not_trusted_fails_only_its_own_file() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, routes) = start_site();
    route(&routes, "/good.bin", b"good", Duration::ZERO);
    let dl = downloader(tmp.path(), &base);
    let dir = tmp.path().join("shared");
    let items = [
        Item::new("https://evil.example/x.bin", dir.join("evil.bin")),
        item(&base, "/good.bin", &dir.join("good.bin")),
    ];
    let report = dl.run_report(&items, None, RunOpts::default()).unwrap();
    assert_eq!(report.downloaded, 1);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].name, "evil.bin");
    assert!(!report.failed[0].reason.is_empty());
    assert_eq!(std::fs::read(dir.join("good.bin")).unwrap(), b"good");
    assert!(!dir.join("evil.bin").exists());
}

#[test]
fn retry_failed_downloads_the_files_that_failed() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, routes) = start_site();
    route(&routes, "/a.bin", b"aaaa", Duration::ZERO);
    let dl = downloader(tmp.path(), &base);
    let center = center(&dl);
    let dir = tmp.path().join("shared");
    let items = [
        item(&base, "/a.bin", &dir.join("a.bin")),
        item(&base, "/late.bin", &dir.join("late.bin")),
    ];
    assert!(dl.run(&items, None, RunOpts::default()).is_err());
    assert_eq!(center.view()["failed_count"], 1);

    // the server has the file now; retrying fetches just that one
    route(&routes, "/late.bin", b"late", Duration::ZERO);
    let started = center.retry_failed(None).unwrap();
    assert!(started["id"].is_string(), "{started}");
    // the retry runs as a task: wait for the file rather than the queue (the row is "queued" while it runs)
    let deadline = Instant::now() + Duration::from_secs(10);
    while !dir.join("late.bin").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(std::fs::read(dir.join("late.bin")).unwrap(), b"late");
    assert_eq!(center.view()["failed_count"], 0);
    assert_eq!(std::fs::read(dir.join("a.bin")).unwrap(), b"aaaa");
    assert!(center.retry_failed(None).unwrap().is_null());
}

#[test]
fn urgent_run_proceeds_while_a_background_run_holds_the_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let (base, routes) = start_site();
    route(&routes, "/slow.bin", b"slow", Duration::from_millis(1500));
    route(&routes, "/quick.bin", b"quick", Duration::ZERO);
    let dl = downloader(tmp.path(), &base);
    let dir = tmp.path().join("shared");

    let bg_dl = dl.clone();
    let bg_items = vec![item(&base, "/slow.bin", &dir.join("slow.bin"))];
    let background = std::thread::spawn(move || bg_dl.run(&bg_items, None, RunOpts::default()));
    std::thread::sleep(Duration::from_millis(300));

    let started = Instant::now();
    let quick = [item(&base, "/quick.bin", &dir.join("quick.bin"))];
    let n = dl
        .run_urgent(&quick, None, RunOpts::default())
        .expect("urgent run");
    assert_eq!(n, 1);
    assert!(
        started.elapsed() < Duration::from_millis(1200),
        "urgent run waited for the background batch"
    );
    assert_eq!(std::fs::read(dir.join("quick.bin")).unwrap(), b"quick");

    assert_eq!(background.join().unwrap().unwrap(), 1);
    assert_eq!(std::fs::read(dir.join("slow.bin")).unwrap(), b"slow");
}
