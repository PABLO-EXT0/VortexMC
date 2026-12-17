//! Port of test_download_queue.py, plus a real kill-and-resume across processes.

use serde_json::{json, Value};
use sha1::Digest;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::paths::Paths;
use vx_core::tasks::TaskManager;
use vx_net::center::DownloadCenter;
use vx_net::downloader::{Downloader, Item, RunOpts};
use vx_net::queue::DownloadQueue;

fn sha1(b: &[u8]) -> String {
    hex::encode(sha1::Sha1::digest(b))
}

/// One "run" of the launcher over the same data folder. Make a second one to simulate a restart.
#[allow(dead_code)]
struct Proc {
    paths: Paths,
    audit: Arc<AuditLog>,
    queue: Arc<DownloadQueue>,
    dl: Arc<Downloader>,
    bus: EventBus,
    events: Arc<Mutex<Vec<Value>>>,
    tasks: TaskManager,
    center: Arc<DownloadCenter>,
}

impl Proc {
    fn new(tmp: &Path, base: &str, host_ok: Option<vx_net::queue::HostOk>, resume: &str) -> Self {
        let paths = Paths::new(tmp.join("home"));
        paths.ensure().unwrap();
        let audit = Arc::new(AuditLog::new(paths.audit_file()));
        let b = base.to_string();
        let ok = host_ok.unwrap_or_else(|| Arc::new(move |u: &str| u.starts_with(&b)));
        let queue = Arc::new(DownloadQueue::new(
            paths.downloads_db(),
            paths.root.clone(),
            Some(audit.clone()),
            Some(ok),
        ));
        let mut dl = Downloader::new(
            Arc::new(|| 4),
            Some(queue.clone()),
            Some(paths.staging_dir()),
        );
        dl.backoff = Duration::from_millis(10);
        dl.save_every = Duration::ZERO;
        let dl = Arc::new(dl);
        let bus = EventBus::new();
        let events = Arc::new(Mutex::new(vec![]));
        let e = events.clone();
        bus.subscribe(
            move |_, d| e.lock().unwrap().push(d.clone()),
            Some("downloads"),
        );
        let tasks = TaskManager::new(bus.clone());
        let r = resume.to_string();
        let center = DownloadCenter::new(
            queue.clone(),
            dl.clone(),
            tasks.clone(),
            bus.clone(),
            Arc::new(move || json!({"resume": r})),
            Some(audit.clone()),
        );
        Self {
            paths,
            audit,
            queue,
            dl,
            bus,
            events,
            tasks,
            center,
        }
    }
}

/// The part of `kill_and_resume` that runs in a child process (re-executing this test binary), so it can be killed.
#[test]
fn child_download_for_kill_test() {
    let (Ok(home), Ok(base)) = (
        std::env::var("VX_CHILD_HOME"),
        std::env::var("VX_CHILD_BASE"),
    ) else {
        return;
    };
    vx_net::hosts::allow_loopback_for_tests(true);
    let p = Proc::new(Path::new(&home), &base, None, "ask");
    let b = big();
    let i = Item {
        url: format!("{base}/big.bin"),
        dest: p.paths.root.join("shared/big.bin"),
        size: Some(b.len() as u64),
        sha1: Some(sha1(&b)),
        ..Default::default()
    };
    let _ = p.dl.run(&[i], None, RunOpts::default());
}

fn big() -> Vec<u8> {
    (0..16 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect()
}

#[test]
fn live_downloads_only_lists_running_download_tasks_and_pause_all_pauses_them() {
    let tmp = tempfile::tempdir().unwrap();
    let p = Proc::new(tmp.path(), "https://example.test", None, "ask");
    let download_tasks = p.tasks.clone();
    let live_task = p.tasks.start("asset", true, move |task| {
        task.set_public(json!({
            "download": true,
            "icon": "download",
            "percent": 37,
            "bytes_done": 37,
            "bytes_total": 100
        }));
        while !task.cancelled() {
            std::thread::sleep(Duration::from_millis(5));
        }
        task.check_cancelled()?;
        Ok(Value::Null)
    });
    let other = download_tasks.start("ordinary work", true, |task| {
        task.set_public(json!({"download": false}));
        while !task.cancelled() {
            std::thread::sleep(Duration::from_millis(5));
        }
        task.check_cancelled()?;
        Ok(Value::Null)
    });

    for _ in 0..100 {
        if p.center
            .live()
            .as_array()
            .is_some_and(|rows| rows.len() == 1)
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let live = p.center.live();
    assert_eq!(live.as_array().unwrap().len(), 1);
    assert_eq!(live[0]["id"], live_task.id);
    assert_eq!(live[0]["percent"], 37);
    assert_eq!(live[0]["bytes_done"], 37);
    assert_eq!(live[0]["bytes_total"], 100);

    assert_eq!(p.center.pause_all().unwrap(), 1);
    for _ in 0..100 {
        if live_task.finished() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(live_task.finished());
    assert_eq!(live_task.state(), "cancelled");
    assert_eq!(live_task.cancel_mode(), "pause");
    assert!(!other.finished(), "non-download tasks must not be paused");
    p.tasks.cancel(&other.id, "cancel").unwrap();
}

#[test]
fn resume_all_returns_null_when_nothing_is_resumable() {
    let tmp = tempfile::tempdir().unwrap();
    let p = Proc::new(tmp.path(), "https://example.test", None, "ask");
    assert!(p.center.resume_all().unwrap().is_null());
}
