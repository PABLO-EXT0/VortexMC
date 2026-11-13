//! Port of tests/test_download_queue.py, plus a real kill-and-resume across processes.

mod fake;

use serde_json::{json, Value};
use sha1::Digest;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::paths::Paths;
use vx_core::tasks::{Task, TaskManager};
use vx_net::center::DownloadCenter;
use vx_net::downloader::{is_valid, Downloader, Item, RunOpts};
use vx_net::queue::DownloadQueue;

fn body() -> Vec<u8> {
    (0..4000).flat_map(|_| 0u8..=255).collect()
}

fn sha1(b: &[u8]) -> String {
    hex::encode(sha1::Sha1::digest(b))
}

/// One "run" of the launcher over the same data folder. Make a second one to simulate a restart.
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

    fn item(&self, s: &fake::FakeServer, rel: &str, b: &[u8], path: &str) -> Item {
        s.file(path, b);
        Item {
            url: format!("{}{path}", s.base),
            dest: self.paths.root.join(rel),
            size: Some(b.len() as u64),
            sha1: Some(sha1(b)),
            ..Default::default()
        }
    }

    fn staged(&self) -> usize {
        std::fs::read_dir(self.paths.staging_dir())
            .map(|r| {
                r.flatten()
                    .filter(|e| e.path().extension().is_some_and(|x| x == "part"))
                    .count()
            })
            .unwrap_or(0)
    }
}

fn wait_task(tasks: &TaskManager, id: &str) -> Arc<Task> {
    let t = tasks.get(id).unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while !t.finished() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(t.finished(), "task did not finish");
    t
}

/// What a crash leaves behind: a queue row marked active and a staged partial file.
fn leave_partial(p: &Proc, item: &Item, upto: usize, etag: &str) {
    p.queue.track(
        &[vx_net::queue::Tracked {
            url: item.url.clone(),
            dest: item.dest.clone(),
            size: item.size,
            algo: Some("sha1"),
            digest: item.sha1.clone(),
        }],
        "Launching test",
        None,
    );
    p.queue
        .progress(&item.dest, upto as u64, Some(etag), "active");
    let part = p.dl.part_path(item);
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    std::fs::write(part, &body()[..upto]).unwrap();
}

#[test]
fn downloads_are_staged_and_leave_nothing_behind() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let i = p.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    assert_eq!(
        p.dl.run(std::slice::from_ref(&i), None, RunOpts::default())
            .unwrap(),
        1
    );
    assert!(is_valid(&i, true));
    assert_eq!(p.staged(), 0);
    assert!(p.queue.rows().is_empty());
}

#[test]
fn restart_resumes_from_the_partial_file_with_if_range() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let i = first.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    s.etag("/a.bin", "\"v1\"");
    leave_partial(&first, &i, 5000, "\"v1\"");
    let second = Proc::new(t.path(), &s.base, None, "ask");
    let info = second.center.startup(Duration::from_secs(999));
    assert_eq!(
        (info["interrupted"].clone(), info["resumable"].clone()),
        (json!(1), json!(1))
    );
    assert_eq!(
        second.events.lock().unwrap().last().unwrap()["resumable"],
        1
    );
    let task = wait_task(
        &second.tasks,
        second.center.resume(None).unwrap()["id"].as_str().unwrap(),
    );
    assert_eq!(task.state(), "done");
    assert!(is_valid(&i, true));
    let st = s.state();
    assert_eq!(st["ranges"], json!(["bytes=5000-"]));
    assert_eq!(
        st["seen"].as_array().unwrap().last().unwrap()[1]["if-range"],
        "\"v1\""
    );
    assert!(second.queue.rows().is_empty());
    assert_eq!(second.staged(), 0);
}

#[test]
fn a_changed_file_on_the_server_restarts_instead_of_corrupting() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let i = first.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    s.etag("/a.bin", "\"v2\"");
    leave_partial(&first, &i, 5000, "\"v1\"");
    let second = Proc::new(t.path(), &s.base, None, "ask");
    second.center.startup(Duration::from_secs(999));
    wait_task(
        &second.tasks,
        second.center.resume(None).unwrap()["id"].as_str().unwrap(),
    );
    assert!(is_valid(&i, true));
    assert_eq!(s.state()["ranges"], json!([]));
}

#[test]
fn auto_policy_resumes_by_itself_and_off_never_does() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let i = first.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    leave_partial(&first, &i, 5000, "\"v1\"");
    let off = Proc::new(t.path(), &s.base, None, "off");
    off.center.startup(Duration::ZERO);
    std::thread::sleep(Duration::from_millis(200));
    assert!(off.tasks.list().is_empty() && !i.dest.exists());
    let auto = Proc::new(t.path(), &s.base, None, "auto");
    auto.center.startup(Duration::ZERO);
    let end = Instant::now() + Duration::from_secs(10);
    while !(auto
        .tasks
        .list()
        .first()
        .is_some_and(|t| !t["finished"].is_null()))
        && Instant::now() < end
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(is_valid(&i, true));
}

#[test]
fn a_part_with_wrong_bytes_is_caught_by_the_hash() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let i = first.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    leave_partial(&first, &i, 5000, "\"v1\"");
    std::fs::write(first.dl.part_path(&i), [1u8; 5000]).unwrap();
    let second = Proc::new(t.path(), &s.base, None, "ask");
    second.center.startup(Duration::from_secs(999));
    wait_task(
        &second.tasks,
        second.center.resume(None).unwrap()["id"].as_str().unwrap(),
    );
    assert!(is_valid(&i, true));
}

#[test]
fn hash_mismatch_deletes_and_never_installs() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let i = p.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    let bad = Item {
        sha1: Some("0".repeat(40)),
        ..i.clone()
    };
    assert!(p
        .dl
        .run(&[bad], None, RunOpts::default())
        .unwrap_err()
        .message
        .contains("checksum"));
    assert!(!i.dest.exists());
    assert_eq!(p.staged(), 0);
}

#[test]
fn pause_keeps_progress_and_cancel_forgets_it() {
    let s = server!();
    s.latency(0.4);
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let b = body();
    let a = p.item(&s, "shared/a.bin", &b, "/a.bin");
    let bb = p.item(&s, "shared/b.bin", &b[..1000], "/b.bin");
    let run_with = |mode: &'static str| {
        let task = Task::detached("Installing X", p.bus.clone());
        let tc = task.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            tc.request_cancel(mode);
        });
        assert_eq!(
            p.dl.run(&[a.clone(), bb.clone()], Some(&task), RunOpts::default())
                .unwrap_err()
                .code,
            "cancelled"
        );
    };
    run_with("pause");
    let mut states: Vec<(String, String)> = p
        .queue
        .rows()
        .into_iter()
        .map(|r| (r.dest, r.state))
        .collect();
    states.sort();
    assert_eq!(
        states,
        [
            ("shared/a.bin".into(), "paused".into()),
            ("shared/b.bin".into(), "paused".into())
        ]
    );
    p.queue.forget(None);
    run_with("");
    assert!(p.queue.rows().is_empty());
    assert_eq!(p.staged(), 0);
}

#[test]
fn failures_are_listed_per_file_and_retry_works() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let i = p.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    s.faults("/a.bin", json!([404]));
    assert_eq!(
        p.dl.run(std::slice::from_ref(&i), None, RunOpts::default())
            .unwrap_err()
            .code,
        "network"
    );
    let g = p.queue.groups()[0].clone();
    assert_eq!(g["state"], "error");
    assert_eq!(g["errors"][0]["name"], "a.bin");
    assert!(g["errors"][0]["error"].as_str().unwrap().contains("404"));
    let r = p.center.resume(g["group"].as_str()).unwrap();
    wait_task(&p.tasks, r["id"].as_str().unwrap());
    assert!(is_valid(&i, true) && p.queue.rows().is_empty());
}

#[test]
fn dismiss_forgets_rows_and_deletes_partials() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let i = first.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    leave_partial(&first, &i, 5000, "\"v1\"");
    let second = Proc::new(t.path(), &s.base, None, "ask");
    second.center.startup(Duration::from_secs(999));
    let g = second.queue.groups()[0]["group"]
        .as_str()
        .unwrap()
        .to_string();
    second.center.dismiss(&g);
    assert!(second.queue.rows().is_empty());
    assert_eq!(second.staged(), 0);
}

#[test]
fn rows_that_cannot_finish_alone_stay_listed_but_do_not_resume() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let m = first.item(&s, "instances/abc/minecraft/mods/x.jar", &body(), "/x.jar");
    s.file("/n.bin", b"0123456789");
    let tracked = |i: &Item, algo: Option<&'static str>| vx_net::queue::Tracked {
        url: i.url.clone(),
        dest: i.dest.clone(),
        size: i.size,
        algo,
        digest: i.sha1.clone(),
    };
    let nohash = Item {
        url: format!("{}/n.bin", s.base),
        dest: first.paths.root.join("shared/n.bin"),
        size: Some(10),
        ..Default::default()
    };
    first.queue.track(
        &[tracked(&m, Some("sha1")), tracked(&nohash, None)],
        "Install",
        None,
    );
    let second = Proc::new(t.path(), &s.base, None, "ask");
    second.center.startup(Duration::from_secs(999));
    let view = second.center.view();
    assert_eq!(view["resumable"], 0);
    assert_eq!(view["groups"][0]["files"], 2);
    assert_eq!(view["groups"][0]["resumable"], false);
    assert_eq!(second.center.resume(None).unwrap(), Value::Null);
    let e = second
        .center
        .resume(view["groups"][0]["group"].as_str())
        .unwrap_err();
    assert!(e.message.contains("Start the install again"));
}

#[test]
fn tampered_entries_are_dropped_and_audited() {
    let s = server!();
    let cases: Vec<(&str, rusqlite::types::Value)> = vec![
        ("url", "https://evil.example.com/a.bin".to_string().into()),
        ("url", "http://cdn.modrinth.com/a.bin".to_string().into()),
        ("url", "file:///etc/passwd".to_string().into()),
        ("dest", "../../outside.bin".to_string().into()),
        ("dest", "/etc/cron.d/x".to_string().into()),
        ("dest", "shared/../../x".to_string().into()),
        ("dest", "C:/Windows/x.dll".to_string().into()),
        ("digest", "zz".repeat(20).into()),
        ("digest", "ab".repeat(5).into()),
        ("size", (-5i64).into()),
        ("size", 10i64.pow(15).into()),
        ("state", "exploding".to_string().into()),
    ];
    for (column, value) in cases {
        let t = tempfile::tempdir().unwrap();
        let allow: vx_net::queue::HostOk =
            Arc::new(|u: &str| u.starts_with("https://cdn.modrinth.com/"));
        let p = Proc::new(t.path(), &s.base, Some(allow), "ask");
        let tracked = vx_net::queue::Tracked {
            url: "https://cdn.modrinth.com/a.bin".into(),
            dest: p.paths.root.join("shared/a.bin"),
            size: Some(100),
            algo: Some("sha1"),
            digest: Some("a".repeat(40)),
        };
        p.queue.track(&[tracked], "Install", None);
        let con = rusqlite::Connection::open(p.paths.downloads_db()).unwrap();
        con.execute(&format!("UPDATE downloads SET {column}=?"), [value])
            .unwrap();
        drop(con);
        assert!(p.queue.rows().is_empty(), "{column}");
        assert!(p
            .queue
            .resumable(None, &["interrupted", "paused", "error", "queued"])
            .is_empty());
        assert!(
            p.audit
                .tail(100)
                .iter()
                .any(|e| e["action"] == "queue_reject"),
            "{column}"
        );
        assert!(!p.paths.root.parent().unwrap().join("outside.bin").exists());
    }
}

#[test]
fn nothing_secret_is_stored_and_python_reads_the_same_file() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let i = p.item(&s, "shared/libraries/a.bin", &body(), "/a.bin");
    p.queue.track(
        &[vx_net::queue::Tracked {
            url: i.url.clone(),
            dest: i.dest.clone(),
            size: i.size,
            algo: Some("sha1"),
            digest: i.sha1.clone(),
        }],
        "Install",
        None,
    );
    let con = rusqlite::Connection::open(p.paths.downloads_db()).unwrap();
    let cols: Vec<String> = con
        .prepare("PRAGMA table_info(downloads)")
        .unwrap()
        .query_map([], |r| r.get::<_, String>(1))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(
        cols,
        [
            "dest",
            "url",
            "size",
            "algo",
            "digest",
            "state",
            "bytes_done",
            "etag",
            "owner",
            "grp",
            "error",
            "created",
            "updated"
        ]
    );
    let all: Vec<String> = con
        .prepare("SELECT * FROM downloads")
        .unwrap()
        .query_map([], |r| {
            Ok((0..13)
                .map(|k| format!("{:?}", r.get::<_, rusqlite::types::Value>(k).unwrap()))
                .collect::<Vec<_>>()
                .join(" "))
        })
        .unwrap()
        .flatten()
        .collect();
    assert!(!all
        .join(" ")
        .contains(&p.paths.root.to_string_lossy().to_string()));
}

#[test]
fn old_staged_partials_are_swept() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let p = Proc::new(t.path(), &s.base, None, "ask");
    let (old, fresh) = (
        p.paths.staging_dir().join("old.part"),
        p.paths.staging_dir().join("fresh.part"),
    );
    std::fs::write(&old, b"x").unwrap();
    std::fs::write(&fresh, b"x").unwrap();
    let past = std::time::SystemTime::now() - Duration::from_secs(8 * 86400);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(past)
        .unwrap();
    assert_eq!(p.dl.sweep_staging(), 1);
    assert!(!old.exists() && fresh.exists());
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
fn kill_the_process_mid_download_and_resume() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = big();
    s.file("/big.bin", &b);
    let first = Proc::new(t.path(), &s.base, None, "ask");
    let item = Item {
        url: format!("{}/big.bin", s.base),
        dest: first.paths.root.join("shared/big.bin"),
        size: Some(b.len() as u64),
        sha1: Some(sha1(&b)),
        ..Default::default()
    };
    let part = first.dl.part_path(&item);
    drop(first);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "child_download_for_kill_test",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("VX_CHILD_HOME", t.path())
        .env("VX_CHILD_BASE", &s.base)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0) < 1024 * 1024
        && Instant::now() < end
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    child.kill().unwrap(); // SIGKILL: no cleanup runs, exactly like a crash or power cut
    child.wait().unwrap();
    let had = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    assert!(
        had > 0 && had < b.len() as u64,
        "partial file after the kill: {had}"
    );
    s.reset_seen();
    let second = Proc::new(t.path(), &s.base, None, "ask");
    let info = second.center.startup(Duration::from_secs(999));
    assert_eq!(info["interrupted"], 1);
    let task = wait_task(
        &second.tasks,
        second.center.resume(None).unwrap()["id"].as_str().unwrap(),
    );
    assert_eq!(task.state(), "done", "{}", task.to_value());
    assert!(is_valid(&item, true));
    let ranges = s.ranges();
    assert_eq!(ranges.len(), 1);
    let start: u64 = ranges[0]
        .trim_start_matches("bytes=")
        .trim_end_matches('-')
        .parse()
        .unwrap();
    assert!(start > 0, "resumed from {start}");
    let _: PathBuf = part;
}
