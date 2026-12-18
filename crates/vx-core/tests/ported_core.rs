//! Ports of the Python core tests: test_events_tasks, test_paths_config, test_longpath, test_hardening (archives,
//! paths, atomic writes, config recovery), test_auth_redaction, test_secrets, test_data_folder (pointer + target).

use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_core::config::{ConfigStore, CONFIG_VERSION, DEFAULTS};
use vx_core::events::EventBus;
use vx_core::tasks::TaskManager;
use vx_core::{fsutil, paths, security, VxError};

fn wait_for(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

// --- test_events_tasks.py -------------------------------------------------------------------------------------------
#[test]
fn bus_filters_unsubscribes_and_isolates_failures() {
    let bus = EventBus::new();
    let seen = Arc::new(Mutex::new(vec![]));
    let all = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    let off = bus.subscribe(move |_, d| s.lock().unwrap().push(d.clone()), Some("a"));
    let a = all.clone();
    bus.subscribe(move |n, _| a.lock().unwrap().push(n.to_string()), None);
    bus.subscribe(|_, _| panic!("broken listener"), None);
    bus.emit("a", json!(1));
    bus.emit("b", json!(2));
    off.unsubscribe();
    bus.emit("a", json!(3));
    assert_eq!(*seen.lock().unwrap(), vec![json!(1)]);
    assert_eq!(*all.lock().unwrap(), vec!["a", "b", "a"]);
}

#[test]
fn task_success_emits_running_then_done() {
    let bus = EventBus::new();
    let events = Arc::new(Mutex::new(vec![]));
    let e = events.clone();
    bus.subscribe(
        move |_, d| {
            e.lock()
                .unwrap()
                .push(d["state"].as_str().unwrap().to_string())
        },
        Some("task"),
    );
    let tm = TaskManager::new(bus);
    let t = tm.start("ok", true, |task| {
        task.update(Some(0.5), Some("half"), None);
        Ok(Value::Null)
    });
    assert!(wait_for(|| t.finished()));
    let ev = events.lock().unwrap();
    assert_eq!(ev[0], "running");
    assert_eq!(ev.last().unwrap(), "done");
    assert_eq!(t.to_value()["progress"], json!(1.0));
}

#[test]
fn task_errors_are_captured() {
    let tm = TaskManager::new(EventBus::new());
    let t1 = tm.start("a", true, |_| Err(VxError::error("nice message")));
    let t2 = tm.start("b", true, |_| -> vx_core::VxResult<Value> {
        panic!("division by zero")
    });
    assert!(wait_for(|| t1.finished() && t2.finished()));
    assert_eq!(
        (t1.state(), t1.to_value()["error"].clone()),
        ("error", json!("nice message"))
    );
    assert_eq!(t2.state(), "error");
    assert!(t2.to_value()["error"]
        .as_str()
        .unwrap()
        .contains("Unexpected"));
}

#[test]
fn cancel() {
    let tm = TaskManager::new(EventBus::new());
    let t = tm.start("loop", true, |task| loop {
        task.check_cancelled()?;
        std::thread::sleep(Duration::from_millis(10));
    });
    std::thread::sleep(Duration::from_millis(30));
    assert!(tm.cancel(&t.id, "").unwrap());
    assert!(wait_for(|| t.finished()) && t.state() == "cancelled");
    assert!(!tm.cancel(&t.id, "").unwrap());
    assert_eq!(tm.cancel("missing", "").unwrap_err().code, "not_found");
}

#[test]
fn progress_events_are_throttled() {
    let bus = EventBus::new();
    let count = Arc::new(Mutex::new(0));
    let c = count.clone();
    bus.subscribe(move |_, _| *c.lock().unwrap() += 1, Some("task"));
    let tm = TaskManager::new(bus);
    let t = tm.start("spam", true, |task| {
        for i in 0..2000 {
            task.update(Some(f64::from(i) / 2000.0), None, None);
        }
        Ok(Value::Null)
    });
    assert!(wait_for(|| t.finished()));
    assert!(*count.lock().unwrap() < 50);
}

#[test]
fn shutdown_pauses_cancellable_tasks() {
    let tm = TaskManager::new(EventBus::new());
    let t = tm.start("dl", true, |task| loop {
        task.check_cancelled()?;
        std::thread::sleep(Duration::from_millis(5));
    });
    assert_eq!(tm.shutdown(Duration::from_secs(2)), 0);
    assert_eq!(t.cancel_mode(), "pause");
}

// --- test_paths_config.py -------------------------------------------------------------------------------------------
#[test]
fn env_override_and_platform_dir() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEXMC_HOME", d.path().join("x"));
    assert_eq!(
        paths::default_data_dir(),
        security::resolve(&d.path().join("x"))
    );
    std::env::remove_var("VORTEXMC_HOME");
    let needle = if cfg!(windows) {
        "VortexMC"
    } else if cfg!(target_os = "macos") {
        "Application Support"
    } else {
        "vortexmc"
    };
    assert!(paths::os_default_dir().to_string_lossy().contains(needle));
}

#[test]
fn ensure_and_folder_allowlist() {
    let d = tempfile::tempdir().unwrap();
    let p = paths::Paths::new(d.path().join("h"));
    p.ensure().unwrap();
    assert!(p.all_dirs().iter().all(|x| x.is_dir()));
    assert_eq!(p.folder("logs"), Some(p.logs_dir()));
    assert_eq!(p.folder("../etc"), None);
}

#[test]
fn defaults_when_missing() {
    let d = tempfile::tempdir().unwrap();
    let c = ConfigStore::new(d.path().join("config.json"));
    c.load();
    assert_eq!(c.get()["ui"], DEFAULTS["ui"]);
    assert!(!d.path().join("config.json").exists());
}

#[test]
fn update_persists_and_reloads() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.json");
    let c = ConfigStore::new(&path);
    c.load();
    let out = c
        .update(&json!({"ui": {"instances_view": "list", "community_url": "https://ok.test/a"}}))
        .unwrap();
    assert_eq!(out["ui"]["instances_view"], "list");
    assert_eq!(out["ui"]["community_url"], "https://ok.test/a");
    assert_eq!(fsutil::read_json(&path).unwrap()["version"], CONFIG_VERSION);
    let c2 = ConfigStore::new(&path);
    c2.load();
    assert_eq!(c2.get()["ui"]["instances_view"], "list");
    assert!(!std::fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|x| x == "tmp")));
}

#[test]
fn invalid_patch_rejected_and_state_unchanged() {
    for patch in [
        json!({"nope": 1}),
        json!({"ui": {"nope": 1}}),
        json!({"ui": {"theme": "dark"}}), // a removed appearance setting
        json!({"ui": {"instances_view": "pink"}}),
        json!({"ui": {"community_url": "http://x.test"}}),
        json!({"ui": {"reduced_motion": "yes"}}),
        json!({"downloads": {"max_parallel": true}}),
        json!({"downloads": {"max_parallel": 0}}),
        json!({"ui": "dark"}),
        json!("x"),
    ] {
        let d = tempfile::tempdir().unwrap();
        let c = ConfigStore::new(d.path().join("config.json"));
        c.load();
        let before = c.get();
        assert_eq!(c.update(&patch).unwrap_err().code, "validation", "{patch}");
        assert_eq!(c.get(), before);
    }
}

#[test]
fn corrupt_file_is_quarantined() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("config.json"), "{not json").unwrap();
    let c = ConfigStore::new(d.path().join("config.json"));
    c.load();
    assert_eq!(c.get()["ui"], DEFAULTS["ui"]);
    assert!(!c.warnings().is_empty());
    assert!(std::fs::read_dir(d.path()).unwrap().flatten().any(|e| e
        .file_name()
        .to_string_lossy()
        .starts_with("config.json.bad-")));
}

#[test]
fn invalid_values_fall_back_individually() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("config.json"),
        r#"{"ui": {"instances_view": "list", "instances_sort": "bad"}, "extra": 1}"#,
    )
    .unwrap();
    let c = ConfigStore::new(d.path().join("config.json"));
    c.load();
    let got = c.get();
    assert_eq!(got["ui"]["instances_view"], "list");
    assert_eq!(
        got["ui"]["instances_sort"],
        DEFAULTS["ui"]["instances_sort"]
    );
    assert!(got.get("extra").is_none());
    assert_eq!(c.warnings().len(), 1);
}

// --- test_longpath.py -----------------------------------------------------------------------------------------------
#[test]
fn a_300_character_member_unpacks() {
    let d = tempfile::tempdir().unwrap();
    let deep = "rust-std-1.99.1-x86_64-pc-windows-gnu/rust-std-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/lib/librustc_std_workspace_std-c5059d0334a8e7c4.rmeta";
    let archive = d.path().join("a.tar.gz");
    write_tar(&archive, &[TarItem::File(deep, b"abc")]);
    let out = d.path().join("d".repeat(120)).join("e".repeat(100));
    std::fs::create_dir_all(&out).unwrap();
    security::safe_extract(&archive, &out).unwrap();
    assert_eq!(std::fs::read(out.join(deep)).unwrap(), b"abc");
    assert!(out.join(deep).to_string_lossy().len() > 300);
}

// --- test_hardening.py: archives ------------------------------------------------------------------------------------
enum TarItem<'a> {
    File(&'a str, &'a [u8]),
    Link(&'a str, &'a str, tar::EntryType),
}

/// Raw headers, so hostile names ("../evil") can be written (the tar crate's own setters refuse them).
fn write_tar(path: &Path, items: &[TarItem]) {
    let f = std::fs::File::create(path).unwrap();
    let mut gz = flate2::write::GzEncoder::new(f, flate2::Compression::default());
    for it in items {
        let mut h = tar::Header::new_old();
        let (name, kind, data, link): (&str, tar::EntryType, &[u8], &str) = match it {
            TarItem::File(n, d) => (n, tar::EntryType::Regular, d, ""),
            TarItem::Link(n, t, k) => (n, *k, b"", t),
        };
        if name.len() >= 100 {
            // GNU long name record
            let mut lh = tar::Header::new_gnu();
            lh.as_gnu_mut().unwrap().name[..13].copy_from_slice(b"././@LongLink");
            lh.set_entry_type(tar::EntryType::GNULongName);
            lh.set_size(name.len() as u64 + 1);
            lh.set_mode(0o644);
            lh.set_cksum();
            gz.write_all(lh.as_bytes()).unwrap();
            let mut body = name.as_bytes().to_vec();
            body.push(0);
            body.resize(body.len().div_ceil(512) * 512, 0);
            gz.write_all(&body).unwrap();
        }
        let n = name.as_bytes();
        let k = n.len().min(99);
        h.as_old_mut().name[..k].copy_from_slice(&n[..k]);
        h.as_old_mut().linkname[..link.len()].copy_from_slice(link.as_bytes());
        h.set_entry_type(kind);
        h.set_size(data.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        gz.write_all(h.as_bytes()).unwrap();
        let mut body = data.to_vec();
        body.resize(body.len().div_ceil(512) * 512, 0);
        gz.write_all(&body).unwrap();
    }
    gz.write_all(&[0u8; 1024]).unwrap();
    gz.finish().unwrap();
}

#[test]
fn tar_with_normal_files_and_inner_links_unpacks() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.tar.gz");
    write_tar(
        &a,
        &[
            TarItem::File("jdk/bin/java", b"run"),
            TarItem::Link("jdk/bin/java2", "java", tar::EntryType::Symlink),
        ],
    );
    let out = d.path().join("out");
    std::fs::create_dir(&out).unwrap();
    security::safe_extract(&a, &out).unwrap();
    assert_eq!(std::fs::read(out.join("jdk/bin/java")).unwrap(), b"run");
}

#[test]
fn tar_tricks_are_refused_before_anything_is_written() {
    let cases: Vec<Vec<TarItem>> = vec![
        vec![TarItem::File("../evil", b"x")],
        vec![TarItem::Link(
            "link",
            "/etc/passwd",
            tar::EntryType::Symlink,
        )],
        vec![TarItem::Link(
            "a/link",
            "../../evil",
            tar::EntryType::Symlink,
        )],
        vec![TarItem::Link("hard", "../evil", tar::EntryType::Link)],
        vec![TarItem::Link("dev", "", tar::EntryType::Char)],
    ];
    for items in cases {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.tar.gz");
        write_tar(&a, &items);
        let out = d.path().join("out");
        std::fs::create_dir(&out).unwrap();
        let r = security::safe_extract(&a, &out);
        assert_eq!(
            r.as_ref().map_err(|e| e.code),
            Err("validation"),
            "case {:?}",
            std::fs::read_dir(&out)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .collect::<Vec<_>>()
        );
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    }
}

#[test]
fn a_tar_that_is_too_big_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let a = d.path().join("a.tar.gz");
    write_tar(&a, &[TarItem::File("big", b"12345")]);
    let e = security::safe_extract_limited(&a, d.path(), 50_000, 4, 1 << 30).unwrap_err();
    assert!(e.message.contains("too much"));
}

fn zip_with(dir: &Path, entries: &[(&str, &[u8])]) -> std::path::PathBuf {
    let path = dir.join("a.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, data) in entries {
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        z.start_file(*name, opts).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
    path
}

#[test]
fn zip_slip_is_refused() {
    for name in [
        "../evil",
        "/abs",
        "C:/x",
        "a/../../evil",
        "con.txt",
        "a\\..\\..\\evil",
    ] {
        let d = tempfile::tempdir().unwrap();
        let p = zip_with(d.path(), &[(name, b"x")]);
        let out = d.path().join("out");
        assert_eq!(
            security::safe_extract(&p, &out).unwrap_err().code,
            "validation",
            "{name}"
        );
    }
}

#[test]
fn zip_bomb_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = zip_with(d.path(), &[("bomb", &vec![0u8; 8 * 1024 * 1024])]);
    let mut z = security::open_zip(&p).unwrap();
    let lim = security::ZipLimits {
        max_ratio: 100,
        ..Default::default()
    };
    assert!(security::check_zip(&mut z, &lim)
        .unwrap_err()
        .message
        .contains("suspiciously"));
}

#[test]
fn zip_with_a_link_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("l.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    z.add_symlink(
        "link",
        "/etc/passwd",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    z.finish().unwrap();
    let e = security::safe_extract(&p, &d.path().join("out")).unwrap_err();
    assert!(e.message.contains("link"), "{}", e.message);
}

// --- test_hardening.py: paths -----------------------------------------------------------------------------------------
#[test]
fn inside_refuses_traversal() {
    let d = tempfile::tempdir().unwrap();
    for rel in ["../x", "a/../../x", "/etc/passwd", "C:\\x", "..\\x", ""] {
        assert!(fsutil::inside(d.path(), rel).is_err(), "{rel}");
    }
}

#[cfg(unix)]
#[test]
fn inside_and_safe_join_refuse_a_link_out_of_the_folder() {
    let d = tempfile::tempdir().unwrap();
    let (root, away) = (d.path().join("root"), d.path().join("away"));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(&away).unwrap();
    std::os::unix::fs::symlink(&away, root.join("mods")).unwrap();
    assert!(fsutil::inside(&root, "mods/a.jar").is_err());
    assert!(security::safe_join(&root, "mods/a.jar").is_err());
}

// --- test_hardening.py: atomic writes and recovery ------------------------------------------------------------------
#[test]
fn a_failed_write_keeps_the_old_file_and_leaves_no_temp() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.json");
    fsutil::write_json(&path, &json!({"v": 1}), false).unwrap();
    // A write that cannot reach the disk: the target's folder is replaced by a file mid-way is not portable, so make
    // the temp name collide with a directory, which fails the exclusive create.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        let e = fsutil::write_json(&path, &json!({"v": 2}), false);
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        if e.is_ok() {
            return; // running as root: permissions do not apply
        }
        assert_eq!(e.unwrap_err().code, "fs");
    }
    assert_eq!(fsutil::read_json(&path), Some(json!({"v": 1})));
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("a.json")]);
}

#[test]
fn concurrent_writers_never_leave_a_mixed_file() {
    let d = tempfile::tempdir().unwrap();
    let path = Arc::new(d.path().join("a.json"));
    let threads: Vec<_> = (0..6)
        .map(|n| {
            let p = path.clone();
            std::thread::spawn(move || {
                for _ in 0..40 {
                    fsutil::write_json(&p, &json!({"n": n, "pad": "x".repeat(4000)}), false)
                        .unwrap();
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
    assert_eq!(
        fsutil::read_json(&path).unwrap()["pad"],
        json!("x".repeat(4000))
    );
    assert!(!std::fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".tmp")));
}

#[cfg(unix)]
#[test]
fn private_files_are_private_from_the_first_byte() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    fsutil::write_private(&d.path().join("s"), b"x").unwrap();
    assert_eq!(
        std::fs::metadata(d.path().join("s"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
}

#[test]
fn config_comes_back_from_its_last_good_copy() {
    let d = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(d.path().join("config.json"));
    store.load();
    store
        .update(&json!({"ui": {"instances_view": "list"}}))
        .unwrap();
    store.update(&json!({"ui": {"splash": false}})).unwrap();
    std::fs::write(d.path().join("config.json"), "{ broken").unwrap();
    let again = ConfigStore::new(d.path().join("config.json"));
    again.load();
    assert_eq!(again.get()["ui"]["instances_view"], "list");
    assert!(again.warnings().iter().any(|w| w.contains("restored")));
}

#[test]
fn config_without_a_copy_falls_back_to_defaults() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("config.json"), b"\xff\xfe not json").unwrap();
    let store = ConfigStore::new(d.path().join("config.json"));
    store.load();
    assert_eq!(store.get()["ui"], DEFAULTS["ui"]);
}

#[test]
fn a_damaged_save_does_not_replace_the_good_backup() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("a.json");
    fsutil::write_json(&path, &json!({"good": 1}), true).unwrap();
    fsutil::write_json(&path, &json!({"good": 2}), true).unwrap();
    std::fs::write(&path, "broken").unwrap();
    fsutil::write_json(&path, &json!({"good": 3}), true).unwrap();
    assert_eq!(
        fsutil::read_json(&d.path().join("a.json.bak")),
        Some(json!({"good": 1}))
    );
}

// --- test_auth_redaction.py -----------------------------------------------------------------------------------------
/// Python slices clamp: `s[:900]` of a 720-character string is the whole string.
fn cut(s: &str, n: usize) -> &str {
    &s[..n.min(s.len())]
}

fn tokens() -> Vec<String> {
    let b64 = "AbCdEf0123456789+/".repeat(40);
    let url = "AbCdEf0123456789-_".repeat(40);
    let (b64, url) = (b64.as_str(), url.as_str());
    let jwe = format!(
        "eyJlbmMiOiJBMTI4Q0JDLUhTMjU2IiwiYWxnIjoiUlNBLU9BRVAifQ.{}.{}.{}.{}",
        cut(url, 340),
        cut(url, 22),
        cut(url, 600),
        cut(url, 43)
    );
    vec![
        format!("EwBIBMl6BAAU{}==", cut(b64, 900)),
        format!("M.C544_BL2.0.U.-Ck{}!IkLYqVm*gZ9pQs$$", cut(url, 300)),
        format!("M.R3_BAY.-CVx{}*7zT!Yw$", cut(url, 200)),
        format!(
            "eyJraWQiOiJhYzg0YSIsImFsZyI6IlJTMjU2In0.eyJ4dWlkIjoiMjUzNSIsImFnZyI6IkFkdWx0In0.{}",
            cut(url, 340)
        ),
        jwe.clone(),
        format!("XBL3.0 x=8120000000000000000;{jwe}"),
        format!("CAQABIQEAAABVrSpeuWamRam2jAF1XRQEoxpu{}", cut(url, 300)),
    ]
}

const SHAPES: &[&str] = &[
    "{}",
    "token {} done",
    "{\"access_token\":\"{}\"}",
    "{\"refresh_token\": \"{}\"}",
    "refresh_token={}&client_id=x",
    "\"RpsTicket\":\"d={}\"",
    "Authorization: Bearer {}",
    "{\"identityToken\":\"{}\"}",
    "device_code={}",
    "--accessToken {} --uuid x",
    "?code={}&state=1",
];

#[test]
fn real_shaped_tokens_are_masked_without_being_registered() {
    security::forget_secrets();
    for token in tokens() {
        for shape in SHAPES {
            let out = security::redact_text(&shape.replace("{}", &token), &[]);
            let t: Vec<char> = token.chars().collect();
            let head: String = t[..40].iter().collect();
            let tail: String = t[t.len() - 40..].iter().collect();
            assert!(
                !out.contains(&token) && !out.contains(&head) && !out.contains(&tail),
                "{shape}: {}",
                &out[..out.len().min(200)]
            );
        }
    }
}

#[test]
fn a_hash_and_ordinary_text_are_left_alone() {
    let line = format!(
        "sha256 {} of mods/sodium-0.6.jar Everything is fine, Ew! M.Night",
        "a".repeat(64)
    );
    assert_eq!(security::redact_text(&line, &[]), line);
}

#[test]
fn registered_values_are_masked_whatever_they_look_like() {
    security::register_secret("plainopaquevalue");
    assert!(!security::redact_text("x plainopaquevalue y", &[]).contains("plainopaquevalue"));
}

#[test]
fn an_unexpected_error_cannot_carry_a_token_to_the_page() {
    let refresh = &tokens()[1];
    let v = vx_core::error::internal_envelope("boom", &format!("refresh_token={refresh}"));
    assert!(!v.to_string().contains(refresh.as_str()));
}

#[test]
fn forge_style_argument_lists_are_masked() {
    let refresh = &tokens()[1];
    assert!(!security::redact_text(
        &format!("running args [--username, Bob, --accessToken, {refresh}, --version, 1.20]"),
        &[]
    )
    .contains(refresh.as_str()));
    assert!(
        !security::redact_text("[--accessToken, plain-word, --version, 1]", &[])
            .contains("plain-word")
    );
}

/// Property: no token-shaped string (JWT, Microsoft access/refresh, long opaque id) survives, whatever surrounds it.
#[test]
fn no_token_shaped_string_survives_redaction() {
    let mut r = vx_core::testing::Rng(0xfeed_beef_1234);
    let alpha: Vec<char> = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
        .chars()
        .collect();
    let rand_str = |r: &mut vx_core::testing::Rng, n: usize| -> String {
        (0..n).map(|_| *r.pick(&alpha)).collect()
    };
    for _ in 0..500 {
        let token = match r.below(4) {
            0 => format!(
                "eyJ{}.{}.{}",
                rand_str(&mut r, 20),
                rand_str(&mut r, 30),
                rand_str(&mut r, 40)
            ),
            1 => format!("M.C{}_BAY.{}", r.below(999), rand_str(&mut r, 40)),
            2 => format!("EwA{}", rand_str(&mut r, 80)),
            _ => format!("Z{}", rand_str(&mut r, 70)), // starts non-hex so it is never mistaken for a hash
        };
        let around = ["{}", "x {} y", "\"{}\"", "a={}&b=1", "[{}]", "({})", "'{}'"];
        let text = r.pick(&around).replace("{}", &token);
        let out = security::redact_text(&text, &[]);
        assert!(!out.contains(&token), "{text} -> {out}");
    }
}

// --- test_secrets.py ----------------------------------------------------------------------------------------------
fn secrets_in(dir: &Path, env: &[(&str, &str)]) -> vx_core::secrets::Secrets {
    vx_core::secrets::Secrets::with_env(
        vec![dir.to_path_buf()],
        env.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

#[test]
fn precedence_env_then_dotenv_then_json() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(".env"), "CURSEFORGE_PROXY_URL=from-dotenv\n").unwrap();
    std::fs::write(
        d.path().join("config.local.json"),
        r#"{"curseforge_proxy_url": "from-json", "discord_client_id": " j "}"#,
    )
    .unwrap();
    assert_eq!(
        secrets_in(d.path(), &[("CURSEFORGE_PROXY_URL", "from-env")])
            .get("curseforge_proxy_url")
            .unwrap(),
        "from-env"
    );
    assert_eq!(
        secrets_in(d.path(), &[])
            .get("curseforge_proxy_url")
            .unwrap(),
        "from-dotenv"
    );
    assert_eq!(
        secrets_in(d.path(), &[]).get("discord_client_id").unwrap(),
        "j"
    );
}

#[test]
fn blank_values_are_unset_and_status_has_no_values() {
    let d = tempfile::tempdir().unwrap();
    let s = secrets_in(d.path(), &[("CURSEFORGE_PROXY_URL", "  ")]);
    let st = s.status();
    assert!(st.as_object().unwrap().values().all(Value::is_boolean));
}

#[test]
fn corrupt_json_ignored_and_problem_names_the_file() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("config.local.json"), "{bad").unwrap();
    let s = secrets_in(d.path(), &[]);
    assert!(s.microsoft_problem().unwrap().contains("is not valid JSON"));
}

#[test]
fn microsoft_bad_values_refused_and_mbi_ssl_is_live() {
    let d = tempfile::tempdir().unwrap();
    let s = secrets_in(
        d.path(),
        &[("VORTEX_MS_REDIRECT_URI", "javascript:alert(1)")],
    );
    assert!(s.microsoft().unwrap_err().message.contains("redirect URI"));
    let s = secrets_in(d.path(), &[]);
    assert!(s.microsoft().unwrap().live());
    let s = secrets_in(
        d.path(),
        &[
            ("VORTEX_MS_SCOPE", "XboxLive.signin offline_access"),
            ("VORTEX_MS_REDIRECT_URI", "http://localhost:1/x"),
        ],
    );
    assert!(!s.microsoft().unwrap().live());
}

// --- test_data_folder.py ------------------------------------------------------------------------------------------
#[test]
fn data_folder_targets() {
    let d = tempfile::tempdir().unwrap();
    let cur = d.path().join("cur");
    std::fs::create_dir(&cur).unwrap();
    let empty = d.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    assert_eq!(
        paths::choose_target(&empty.to_string_lossy(), &cur).unwrap(),
        security::resolve(&empty)
    );
    let busy = d.path().join("busy");
    std::fs::create_dir(&busy).unwrap();
    std::fs::write(busy.join("other.txt"), "x").unwrap();
    let t = paths::choose_target(&busy.to_string_lossy(), &cur).unwrap();
    assert_eq!(t, security::resolve(&busy).join("VortexMC"));
    assert!(t.is_dir());
    let reuse = d.path().join("reuse");
    std::fs::create_dir(&reuse).unwrap();
    std::fs::write(reuse.join("config.json"), "{}").unwrap();
    assert_eq!(
        paths::choose_target(&reuse.to_string_lossy(), &cur).unwrap(),
        security::resolve(&reuse)
    );
    assert!(paths::choose_target(&cur.to_string_lossy(), &cur)
        .unwrap_err()
        .message
        .contains("already"));
    assert!(paths::choose_target(&cur.join("sub").to_string_lossy(), &cur).is_err());
    std::fs::write(d.path().join("file"), "x").unwrap();
    assert!(
        paths::choose_target(&d.path().join("file").to_string_lossy(), &cur)
            .unwrap_err()
            .message
            .contains("file")
    );
    assert!(paths::choose_target("/", &cur)
        .unwrap_err()
        .message
        .contains("whole drive"));
}

#[test]
fn only_the_settings_are_carried_over_and_bad_pointers_are_ignored() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    std::fs::write(a.join("config.json"), "{\"x\": 1}").unwrap();
    std::fs::write(a.join("other"), "x").unwrap();
    paths::carry_config(&a, &b).unwrap();
    assert!(b.join("config.json").is_file() && !b.join("other").exists());
    for raw in [
        "[]",
        "{\"path\": 5}",
        "{\"path\": \"relative/x\"}",
        "{\"path\": \"\"}",
        "nope",
    ] {
        std::fs::write(a.join(paths::POINTER), raw).unwrap();
        assert_eq!(paths::read_pointer(&a), None, "{raw}");
    }
    paths::write_pointer(&a, &b).unwrap();
    assert_eq!(paths::read_pointer(&a), Some(b.clone()));
    paths::clear_pointer(&a).unwrap();
    assert_eq!(paths::read_pointer(&a), None);
    paths::clear_pointer(&a).unwrap();
}

#[test]
fn relaunch_uses_an_argument_list() {
    let argv = vec!["vortexmc".to_string(), "--home".into(), "/x y".into()];
    assert_eq!(
        vx_core::proc::relaunch_command(&argv, "/opt/vortexmc"),
        vec!["/opt/vortexmc", "--home", "/x y"]
    );
}

// --- test_hardening_runtime.py (core parts) ----------------------------------------------------------------------
#[cfg(unix)]
#[test]
fn a_process_that_ignores_stop_is_forced() {
    use std::io::BufRead;
    use std::os::unix::process::ExitStatusExt;
    let mut cmd = std::process::Command::new("sh");
    cmd.args(["-c", "trap '' TERM; echo up; while :; do sleep 1; done"])
        .stdout(std::process::Stdio::piped());
    vx_core::proc::spawn_flags(&mut cmd);
    let mut p = cmd.spawn().unwrap();
    let mut line = String::new();
    std::io::BufReader::new(p.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    vx_core::proc::stop_tree(&mut p, std::time::Duration::from_millis(300));
    assert_eq!(p.try_wait().unwrap().unwrap().signal(), Some(9));
}

#[test]
fn a_failing_housekeeping_step_never_skips_the_next_one() {
    let ran = std::sync::atomic::AtomicBool::new(false);
    assert!(!vx_core::tasks::housekeeping_step("busy", || panic!(
        "busy"
    )));
    assert!(vx_core::tasks::housekeeping_step("next", || ran
        .store(true, std::sync::atomic::Ordering::SeqCst)));
    assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn children_never_inherit_our_keys() {
    let env = vx_core::proc::child_env_from(vec![
        ("VORTEX_CF_API_KEY".into(), "k".into()),
        ("vortexmc_home".into(), "h".into()),
        ("PATH".into(), "/bin".into()),
    ]);
    assert_eq!(env.len(), 1);
    assert!(env.contains_key("PATH"));
}

#[cfg(unix)]
#[test]
fn stopping_a_process_takes_its_children_with_it() {
    let d = tempfile::tempdir().unwrap();
    let marker = d.path().join("child.pid");
    let mut cmd = std::process::Command::new("sh");
    cmd.args([
        "-c",
        &format!("sleep 30 & echo $! > {}; wait", marker.display()),
    ]);
    vx_core::proc::spawn_flags(&mut cmd);
    let mut child = cmd.spawn().unwrap();
    assert!(wait_for(
        || marker.exists() && !std::fs::read_to_string(&marker).unwrap().trim().is_empty()
    ));
    let pid: i32 = std::fs::read_to_string(&marker)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    vx_core::proc::stop_tree(&mut child, Duration::from_secs(2));
    assert!(
        wait_for(|| unsafe { libc::kill(pid, 0) } != 0),
        "grandchild survived"
    );
}

#[test]
fn audit_log_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let log = vx_core::audit::AuditLog::new(d.path().join("audit.log"));
    log.record(
        "delete",
        &[
            ("kind", json!("instance")),
            ("label", json!("a\nb")),
            ("size", json!(5)),
        ],
    );
    log.record("restore", &[("label", json!("x".repeat(500)))]);
    std::fs::OpenOptions::new()
        .append(true)
        .open(d.path().join("audit.log"))
        .unwrap()
        .write_all(b"not json\n")
        .unwrap();
    let tail = log.tail(10);
    assert_eq!(tail.len(), 2);
    assert_eq!(tail[0]["action"], "restore");
    assert_eq!(tail[0]["label"].as_str().unwrap().len(), 160);
    assert_eq!(tail[1]["label"], "a b");
    let line = std::fs::read_to_string(d.path().join("audit.log")).unwrap();
    assert!(
        line.starts_with("{\"t\":")
            && line.contains(",\"action\":\"delete\",\"kind\":\"instance\"")
    );
    assert_eq!(log.clear(), 2); // Python counts what it wrote (and what was there at start), not later edits
}

// --- core/nbt.py and core/imagecheck.py (their Python tests live in phase 5's test_worlds / test_horizon_shots) ------
#[test]
fn nbt_round_trip_keeps_types_and_order() {
    use vx_core::nbt::{dumps, loads, Compound, Tag};
    let mut root = Compound::default();
    root.insert("b", Tag::Byte(1));
    root.insert("s", Tag::Short(-2));
    root.insert("i", Tag::Int(3));
    root.insert("l", Tag::Long(1 << 40));
    root.insert("f", Tag::Float(1.5));
    root.insert("d", Tag::Double(2.25));
    root.insert("ba", Tag::ByteArray(vec![1, 2, 3]));
    root.insert("str", Tag::String("héllo".into()));
    root.insert("empty", Tag::List(10, vec![]));
    root.insert(
        "list",
        Tag::List(8, vec![Tag::String("a".into()), Tag::String("b".into())]),
    );
    root.insert("ia", Tag::IntArray(vec![1, -1]));
    root.insert("la", Tag::LongArray(vec![i64::MAX]));
    let bytes = dumps("", &root).unwrap();
    let (name, back) = loads(&bytes).unwrap();
    assert_eq!(name, "");
    assert_eq!(back, root);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&bytes).unwrap();
    assert_eq!(loads(&gz.finish().unwrap()).unwrap().1, root);
    for bad in [
        &b"\x0a\x00\x00\x01\x00"[..],
        b"\x09",
        b"\x0a\x00\x00\x07\x00\x01x\xff\xff\xff\xff\x00",
        b"",
    ] {
        assert_eq!(loads(bad).unwrap_err().code, "validation");
    }
    // nesting deeper than MAX_DEPTH
    let mut deep = vec![10u8, 0, 0];
    for _ in 0..30 {
        deep.extend_from_slice(&[10, 0, 1, b'x']);
    }
    deep.extend(std::iter::repeat_n(0u8, 31));
    assert!(loads(&deep).unwrap_err().message.contains("deeply"));
}

#[test]
fn imagecheck_reads_headers_only() {
    use vx_core::imagecheck::{image_facts, parse_head, strip_metadata, PNG_END, PNG_MAGIC};
    let mut png = PNG_MAGIC.to_vec();
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&64u32.to_be_bytes());
    png.extend_from_slice(&32u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    png.extend_from_slice(&5u32.to_be_bytes());
    png.extend_from_slice(b"tEXtsecre0000");
    png.extend_from_slice(PNG_END);
    assert_eq!(parse_head(&png), Some(("png", 64, 32)));
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("a.png"), &png).unwrap();
    let f = image_facts(&d.path().join("a.png"), None).unwrap();
    assert!(f.complete && f.width == 64);
    let stripped = strip_metadata(&png).unwrap();
    assert!(!stripped.windows(4).any(|w| w == b"tEXt"));
    std::fs::write(d.path().join("b.png"), &png[..png.len() - 4]).unwrap();
    assert!(!image_facts(&d.path().join("b.png"), None).unwrap().complete);
    let mut huge = png.clone();
    huge[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    assert_eq!(parse_head(&huge), None);
    let jpeg = [
        0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 20, 0, 30, 3, 0, 0, 0, 0, 0,
        0xFF, 0xD9,
    ];
    assert_eq!(parse_head(&jpeg), Some(("jpeg", 30, 20)));
}

#[test]
fn total_memory_and_desktop_env() {
    if cfg!(target_os = "linux") {
        assert!(vx_core::osutil::total_memory_mb().unwrap() > 0);
    }
    std::env::set_var("VORTEX_SECRET_FOR_TEST", "x");
    std::env::set_var("APPIMAGE", "/x.AppImage");
    std::env::set_var("LD_LIBRARY_PATH", "/bundle");
    std::env::set_var("LD_LIBRARY_PATH_ORIG", "/usr/lib/player");
    let env = vx_core::osutil::desktop_env();
    assert!(!env.contains_key("VORTEX_SECRET_FOR_TEST"));
    assert_eq!(
        env.get("LD_LIBRARY_PATH").map(String::as_str),
        Some("/usr/lib/player")
    );
    for v in [
        "VORTEX_SECRET_FOR_TEST",
        "APPIMAGE",
        "LD_LIBRARY_PATH",
        "LD_LIBRARY_PATH_ORIG",
    ] {
        std::env::remove_var(v);
    }
}

// --- test_alive.py: the settings half -----------------------------------------------------------------------------
fn loaded(dir: &std::path::Path, data: serde_json::Value) -> serde_json::Value {
    let path = dir.join("config.json");
    let _ = std::fs::remove_file(dir.join("config.json.bak"));
    std::fs::write(&path, data.to_string()).unwrap();
    let c = ConfigStore::new(path);
    c.load();
    c.get()
}

#[test]
fn retired_settings_are_dropped_and_the_rest_are_validated() {
    use serde_json::json;
    let ui = &DEFAULTS["ui"];
    for gone in [
        "ambient_particles",
        "auto_degrade",
        "theme",
        "accent",
        "motion_mode",
        "pointer_effects",
        "sound",
        "themes",
        "presets",
        "skin_file",
    ] {
        assert!(ui.get(gone).is_none(), "{gone}");
    }
    let d = tempfile::tempdir().unwrap();
    let out = loaded(
        d.path(),
        json!({"version": 2, "ui": {"hero_particles": false, "lite": true}}),
    );
    assert_eq!(out["version"], CONFIG_VERSION);
    assert!(
        out["ui"].get("ambient_particles").is_none() && out["ui"].get("hero_particles").is_none()
    );
    assert_eq!(out["ui"]["lite"], true);
    for (key, bad) in [("lite", json!(2)), ("reduced_motion", json!("no"))] {
        let out = loaded(d.path(), json!({"version": 7, "ui": {key: bad}}));
        assert_eq!(out["ui"][key], DEFAULTS["ui"][key], "{key}");
    }
}

#[test]
fn an_old_file_full_of_appearance_settings_loads_and_sheds_them() {
    use serde_json::json;
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.json");
    let look = json!({"theme": "light", "accent": "#123456", "colors": {"bg": "#000000"}, "bg_image": "0123456789abcdef.png",
        "themes": [{"id": "my-theme", "name": "My theme", "values": {"theme": "light"}}], "skin_file": "x.png",
        "ui_scale": 120, "layout": "prismlayout", "motion_mode": "motionless"});
    let only_removed: Vec<String> = look.as_object().unwrap().keys().cloned().collect();
    // a version-1 file: the old migration steps still run, now as plain version bumps
    let mut ui = look.clone();
    ui["splash"] = json!(false);
    std::fs::write(&path, json!({"ui": ui}).to_string()).unwrap();
    let c = ConfigStore::new(&path);
    c.load();
    assert!(c.warnings().is_empty(), "{:?}", c.warnings());
    assert_eq!(c.get()["ui"]["splash"], false);
    let on_disk = fsutil::read_json(&path).unwrap();
    assert_eq!(on_disk["version"], CONFIG_VERSION);
    for k in &only_removed {
        assert!(
            c.get()["ui"].get(k).is_none() && on_disk["ui"].get(k).is_none(),
            "{k}"
        );
    }
    // a current file: the stale keys are ignored on load and gone after the next save
    let mut ui = look;
    ui["instances_view"] = json!("list");
    std::fs::write(
        &path,
        json!({"version": CONFIG_VERSION, "ui": ui}).to_string(),
    )
    .unwrap();
    let c = ConfigStore::new(&path);
    c.load();
    assert_eq!(c.get()["ui"]["instances_view"], "list");
    assert!(fsutil::read_json(&path).unwrap()["ui"]
        .get("theme")
        .is_some()); // untouched until something is saved
    c.update(&json!({"ui": {"splash": true}})).unwrap();
    let on_disk = fsutil::read_json(&path).unwrap();
    assert_eq!(on_disk["ui"]["instances_view"], "list");
    for k in &only_removed {
        assert!(on_disk["ui"].get(k).is_none(), "{k}");
    }
}
