//! Port of tests/test_downloader.py.

mod fake;

use sha1::Digest;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_net::downloader::{is_valid, Downloader, Item, RunOpts};

fn body() -> Vec<u8> {
    (0..4000).flat_map(|_| 0u8..=255).collect() // about 1 MB
}

fn dl() -> Downloader {
    let mut d = Downloader::new(Arc::new(|| 4), None, None);
    d.backoff = Duration::from_millis(10);
    d
}

fn sha1(b: &[u8]) -> String {
    hex::encode(sha1::Sha1::digest(b))
}

fn item(s: &fake::FakeServer, dir: &std::path::Path, b: &[u8], path: &str) -> Item {
    s.file(path, b);
    Item {
        url: format!("{}{path}", s.base),
        dest: dir.join("out").join(path.trim_start_matches('/')),
        size: Some(b.len() as u64),
        sha1: Some(sha1(b)),
        ..Default::default()
    }
}

fn run(d: &Downloader, items: &[Item]) -> vx_core::VxResult<usize> {
    d.run(items, None, RunOpts::default())
}

#[test]
fn downloads_in_parallel_and_skips_valid() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let items: Vec<Item> = (0..20)
        .map(|i| item(&s, t.path(), &b[..1000 + i], &format!("/f{i}.bin")))
        .collect();
    let d = dl();
    assert_eq!(run(&d, &items).unwrap(), 20);
    assert!(items.iter().all(|i| is_valid(i, true)));
    assert_eq!(run(&d, &items).unwrap(), 0);
    assert!(!std::fs::read_dir(t.path().join("out"))
        .unwrap()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|x| x == "part")));
}

#[test]
fn sha256_is_checked() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let mut good = item(&s, t.path(), &b, "/f.bin");
    good.sha1 = None;
    good.sha256 = Some(hex::encode(sha2::Sha256::digest(&b)));
    let d = dl();
    assert_eq!(run(&d, &[good.clone()]).unwrap(), 1);
    let bad = Item {
        url: good.url.clone(),
        dest: t.path().join("bad.bin"),
        size: Some(b.len() as u64),
        sha256: Some("0".repeat(64)),
        ..Default::default()
    };
    let e = run(&d, &[bad]).unwrap_err();
    assert!(
        e.code == "network" && e.message.contains("checksum"),
        "{}",
        e.message
    );
}

#[test]
fn an_uppercase_published_hash_is_accepted() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let mut i = item(&s, t.path(), &b, "/f.bin");
    i.sha1 = Some(sha1(&b).to_uppercase());
    run(&dl(), &[i.clone()]).unwrap();
    assert_eq!(std::fs::read(&i.dest).unwrap(), b);
}

#[test]
fn retries_server_errors() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let i = item(&s, t.path(), &body(), "/f.bin");
    s.faults("/f.bin", serde_json::json!([500, 503]));
    assert_eq!(run(&dl(), std::slice::from_ref(&i)).unwrap(), 1);
    assert!(is_valid(&i, true));
    assert_eq!(s.hits("/f.bin"), 3);
}

#[test]
fn resumes_after_cut_connection() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let i = item(&s, t.path(), &body(), "/f.bin");
    s.faults("/f.bin", serde_json::json!(["cut"]));
    assert_eq!(run(&dl(), std::slice::from_ref(&i)).unwrap(), 1);
    assert!(is_valid(&i, true));
    let r = s.ranges();
    assert_eq!(r.len(), 1);
    assert_ne!(r[0], "bytes=0-");
}

fn with_part(s: &fake::FakeServer, t: &std::path::Path, b: &[u8], part: &[u8]) -> Item {
    let i = item(s, t, b, "/f.bin");
    std::fs::create_dir_all(i.dest.parent().unwrap()).unwrap();
    std::fs::write(i.dest.with_file_name("f.bin.part"), part).unwrap();
    i
}

#[test]
fn resumes_part_left_by_earlier_run() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let i = with_part(&s, t.path(), &b, &b[..5000]);
    run(&dl(), std::slice::from_ref(&i)).unwrap();
    assert_eq!(s.ranges(), ["bytes=5000-"]);
    assert!(is_valid(&i, true));
}

#[test]
fn server_ignoring_range_restarts_cleanly() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let i = with_part(&s, t.path(), &b, &b[..5000]);
    s.faults("/f.bin", serde_json::json!(["norange"]));
    run(&dl(), std::slice::from_ref(&i)).unwrap();
    assert!(is_valid(&i, true));
}

#[test]
fn corrupt_part_is_discarded() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let i = with_part(&s, t.path(), &body(), &[b'x'; 5000]);
    run(&dl(), std::slice::from_ref(&i)).unwrap();
    assert!(is_valid(&i, true));
}

#[test]
fn part_larger_than_file_is_discarded() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let i = with_part(&s, t.path(), b"abc", &[b'x'; 5000]);
    run(&dl(), std::slice::from_ref(&i)).unwrap();
    assert_eq!(std::fs::read(&i.dest).unwrap(), b"abc");
}

#[test]
fn not_found_fails_fast_with_readable_error() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let i = Item {
        url: format!("{}/missing.bin", s.base),
        dest: t.path().join("missing.bin"),
        size: Some(10),
        sha1: Some("0".repeat(40)),
        ..Default::default()
    };
    let e = run(&dl(), &[i]).unwrap_err();
    assert!(
        e.message.contains("missing.bin: server replied 404"),
        "{}",
        e.message
    );
    assert_eq!(s.hits("/missing.bin"), 1);
}

#[test]
fn unreachable_host_is_a_network_error() {
    let _s = server!(); // turns on the loopback exception like Python's conftest
    let t = tempfile::tempdir().unwrap();
    let i = Item {
        url: "http://127.0.0.1:9/x.bin".into(),
        dest: t.path().join("x.bin"),
        size: Some(10),
        ..Default::default()
    };
    let e = run(&dl(), &[i]).unwrap_err();
    assert!(
        e.code == "network" && e.message.contains("Could not download x.bin"),
        "{}",
        e.message
    );
}

#[test]
fn target_folder_is_a_file_gives_fs_error() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("out"), "in the way").unwrap();
    let e = run(&dl(), &[item(&s, t.path(), &body(), "/f.bin")]).unwrap_err();
    assert_eq!(e.code, "fs");
}

#[test]
fn cancel_stops_the_run() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let task = Task::detached("t", EventBus::new());
    let i = item(&s, t.path(), &body(), "/f.bin");
    s.faults("/f.bin", serde_json::json!([500, 500, 500]));
    let mut d = dl();
    d.backoff = Duration::from_secs(5);
    let tc = task.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        tc.request_cancel("");
    });
    let t0 = Instant::now();
    let e = d.run(&[i], Some(&task), RunOpts::default()).unwrap_err();
    assert_eq!(e.code, "cancelled");
    assert!(t0.elapsed() < Duration::from_secs(3));
}

#[test]
fn progress_reaches_task_with_speed() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let task = Task::detached("t", EventBus::new());
    dl().run(
        &[item(&s, t.path(), &body(), "/f.bin")],
        Some(&task),
        RunOpts {
            label: "Game files",
            span: (0.2, 0.4),
            ..Default::default()
        },
    )
    .unwrap();
    let p = task.progress().unwrap_or(0.0);
    assert!((0.2..=0.4).contains(&p), "{p}");
    assert!(task.message().starts_with("Game files"));
}

#[test]
fn second_run_waits_for_first() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let a = item(&s, t.path(), &b, "/f.bin");
    let d = Arc::new(dl());
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let (d, a) = (d.clone(), a.clone());
            std::thread::spawn(move || d.run(&[a], None, RunOpts::default()).unwrap())
        })
        .collect();
    let mut out: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    out.sort();
    assert_eq!(out, [0, 1]);
    assert!(is_valid(&a, true));
}

// --- test_hardening.py: downloads -----------------------------------------------------------------------------------
#[test]
fn a_download_redirected_off_the_list_stops_and_leaves_nothing() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    s.redirect("/r", "https://evil.example/x.jar");
    let i = Item {
        url: format!("{}/r", s.base),
        dest: t.path().join("x.jar"),
        size: Some(3),
        sha1: Some("0".repeat(40)),
        ..Default::default()
    };
    let e = run(&dl(), std::slice::from_ref(&i)).unwrap_err();
    assert!(
        e.message.contains("not on the list of trusted sites"),
        "{}",
        e.message
    );
    assert!(!i.dest.exists());
}

#[test]
fn a_redirect_inside_the_list_is_followed_and_hash_checked() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let b = body();
    s.file("/real.bin", &b);
    s.redirect("/r", &format!("{}/real.bin", s.base));
    let i = Item {
        url: format!("{}/r", s.base),
        dest: t.path().join("x.bin"),
        size: Some(b.len() as u64),
        sha1: Some(sha1(&b)),
        ..Default::default()
    };
    assert_eq!(run(&dl(), std::slice::from_ref(&i)).unwrap(), 1);
    assert_eq!(std::fs::read(&i.dest).unwrap(), b);
}

#[test]
fn a_wrong_hash_never_reaches_the_destination_or_stays_in_staging() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    s.file("/f.bin", b"hello");
    let staging = t.path().join("staging");
    let mut d = Downloader::new(Arc::new(|| 2), None, Some(staging.clone()));
    d.backoff = Duration::from_millis(10);
    let i = Item {
        url: format!("{}/f.bin", s.base),
        dest: t.path().join("f.bin"),
        size: Some(5),
        sha1: Some("0".repeat(40)),
        ..Default::default()
    };
    assert!(run(&d, std::slice::from_ref(&i)).is_err());
    assert!(!i.dest.exists());
    assert_eq!(
        std::fs::read_dir(&staging).map(|r| r.count()).unwrap_or(0),
        0
    );
}

#[test]
fn small_fetches_check_redirects_and_are_size_capped() {
    let s = server!();
    s.redirect("/r", "https://evil.example/x");
    let e = vx_net::net::fetch_bytes(&format!("{}/r", s.base), 2, 1024).unwrap_err();
    assert!(e.message.contains("not on the list"), "{}", e.message);
    s.file("/big", &vec![1u8; 5000]);
    let e = vx_net::net::fetch_bytes(&format!("{}/big", s.base), 2, 1000).unwrap_err();
    assert!(
        e.message.contains("sent more data than expected"),
        "{}",
        e.message
    );
    s.file("/j", br#"{"a": 1}"#);
    let (v, _) =
        vx_net::net::fetch_json(&format!("{}/j", s.base), Some(&sha1(br#"{"a": 1}"#))).unwrap();
    assert_eq!(v["a"], 1);
    assert!(
        vx_net::net::fetch_json(&format!("{}/j", s.base), Some(&"0".repeat(40)))
            .unwrap_err()
            .message
            .contains("wrong checksum")
    );
}

#[test]
fn trusted_sites_and_refusals() {
    use vx_net::hosts::*;
    for u in [
        "https://piston-meta.mojang.com/x",
        "https://cdn.modrinth.com/data/x.jar",
        "https://edge.forgecdn.net/f",
        "https://github.com/adoptium/x",
        "https://objects.githubusercontent.com/x",
        "https://maven.fabricmc.net/x",
    ] {
        assert!(trusted_url(u).is_ok(), "{u}");
    }
    for u in [
        "https://evil.example/x",
        "https://mojang.com.evil.example/x",
        "ftp://mojang.com/x",
        "file:///etc/passwd",
        "",
        "https://xmojang.com/",
    ] {
        assert!(trusted_url(u).is_err(), "{u}");
    }
    assert_eq!(
        trusted_url("http://libraries.minecraft.net/a.jar").unwrap(),
        "https://libraries.minecraft.net/a.jar"
    );
    assert!(auth_url("https://login.live.com/oauth20_token.srf").is_ok());
    for u in [
        "https://login.live.com:8443/x",
        "https://user@login.live.com/x",
        "http://login.live.com/x",
        "https://live.com/x",
    ] {
        assert!(auth_url(u).is_err(), "{u}");
    }
    assert!(ely_auth_url("https://authserver.ely.by/auth/authenticate").is_ok());
    assert!(ely_auth_url("https://ely.by/x").is_err());
    assert!(
        sign_in_page("https://www.microsoft.com/link")
            && !sign_in_page("https://evil.example/")
            && !sign_in_page("https://u@live.com/")
    );
}

/// `cargo test -p vx-net --release --test downloader throughput -- --ignored --nocapture`; compare with
/// tools/rust_ledger/bench_downloader.py (same fake server, same files).
#[test]
#[ignore]
fn throughput() {
    let s = server!();
    let t = tempfile::tempdir().unwrap();
    let blob: Vec<u8> = (0..4 * 1024 * 1024u32).map(|i| (i % 253) as u8).collect();
    let items: Vec<Item> = (0..24)
        .map(|i| item(&s, t.path(), &blob, &format!("/b{i}.bin")))
        .collect();
    let mut d = Downloader::new(Arc::new(|| 8), None, None);
    d.backoff = Duration::from_millis(10);
    let t0 = Instant::now();
    assert_eq!(d.run(&items, None, RunOpts::default()).unwrap(), 24);
    let secs = t0.elapsed().as_secs_f64();
    println!("rust: 96 MiB in {secs:.2}s = {:.1} MiB/s", 96.0 / secs);
}

#[test]
fn host_lists_and_url_checks_match_python() {
    let mut o = match vx_core::testing::Oracle::start() {
        Some(o) => o,
        None => return,
    };
    use vx_net::hosts::*;
    let py = o.call(serde_json::json!({"op": "hosts"}));
    assert_eq!(py["ALLOWED_HOSTS"], serde_json::json!(ALLOWED_HOSTS));
    assert_eq!(py["AUTH_HOSTS"], serde_json::json!(AUTH_HOSTS));
    assert_eq!(py["ELY_AUTH_HOSTS"], serde_json::json!(ELY_AUTH_HOSTS));
    assert_eq!(
        py["SIGN_IN_PAGE_HOSTS"],
        serde_json::json!(SIGN_IN_PAGE_HOSTS)
    );
    assert_eq!(py["MAX_REDIRECTS"], MAX_REDIRECTS);
    let urls = [
        "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
        "http://libraries.minecraft.net/a.jar",
        "https://evil.example/x",
        "https://mojang.com.evil.example/",
        "ftp://mojang.com/x",
        "",
        "not a url",
        "https://login.live.com/oauth20_token.srf",
        "https://login.live.com:443/x",
        "https://login.live.com:8443/x",
        "https://u:p@login.live.com/x",
        "https://authserver.ely.by/auth/authenticate",
        "https://www.microsoft.com/link",
        "https://account.live.com/x",
        "https://MOJANG.com/x",
        "https://cdn.modrinth.com/data/x.jar",
    ];
    let py = o.call(serde_json::json!({"op": "url_checks", "urls": urls}));
    for (u, want) in urls.iter().zip(py.as_array().unwrap()) {
        let res = |r: vx_core::VxResult<String>| match r {
            Ok(v) => serde_json::json!({"ok": v}),
            Err(e) => serde_json::json!({"err": e.message}),
        };
        let got = serde_json::json!({"allowed": url_allowed(u), "sign_in_page": sign_in_page(u),
            "trusted_url": res(trusted_url(u)), "auth_url": res(auth_url(u)), "ely_auth_url": res(ely_auth_url(u))});
        assert_eq!(got, *want, "{u}");
    }
}
