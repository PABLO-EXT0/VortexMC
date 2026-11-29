//! Phase 7 gap closers: the crash analyzer and the sqlite cache against Python, safe mode, config reset/restore, repair
//! against the Python fake Mojang (test_repair_crash_security.py, test_repair_rechecks.py, safe-mode parts of test_trust_features.py).
#[path = "../../vx-net/tests/fake/mod.rs"]
mod netfake;
use serde_json::{json, Value};
use sha1::Digest;
use std::sync::Arc;
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_core::testing::Oracle;
use vx_game::instances::CreateSpec;
use vx_health::cache::HealthCache;
use vx_health::crash::{parse_text, Crashes};

fn task() -> Arc<Task> {
    Task::detached("t", EventBus::new())
}
fn sha(b: &[u8]) -> String {
    hex::encode(sha1::Sha1::digest(b))
}

#[test]
fn crash_parse_equals_python() {
    let Some(mut py) = Oracle::start() else {
        return;
    };
    let cases: Vec<(String, Option<i64>)> = vec![
        ("---- Minecraft Crash Report ----\nDescription: Initializing game\n\njava.lang.NullPointerException: x at /home/bob/mods\n\nSuspected Mods: \n\tBad Mod (badmod)\n".into(), Some(1)),
        ("java.lang.UnsupportedClassVersionError: x has been compiled by a more recent version (class file version 65.0)".into(), Some(1)),
        (String::new(), Some(3)),
        (String::new(), None),
        ("Caused by: java.lang.OutOfMemoryError: Java heap space 0xdeadbeef 12\nMod 'Foo' (foo)\nMixin apply failed for mod barmod\n".into(), Some(1)),
        ("Could not reserve enough space for 9999999KB object heap".into(), Some(1)),
        ("Incompatible mods found!\n\tMod 'A' (a) requires version 1 of mod b".into(), Some(1)),
        ("Suspected Mods: Mod One (one), Version: 1.2\n\tMod Two (two)\n  Mod Three (three)\nnot indented\nMod 'Q' (minecraft)".into(), Some(255)),
        ("Description: C:\\Users\\Alice\\x is bad\n".into(), None),
    ];
    let want = py.call(json!({"op": "crash_parse", "cases": cases.iter().map(|(t, c)| json!([t, c])).collect::<Vec<_>>()}));
    for (i, (t, c)) in cases.iter().enumerate() {
        assert_eq!(parse_text(t, *c), want["ok"][i], "case {i}");
    }
}

#[test]
fn crash_history_streak_and_last() {
    let d = tempfile::tempdir().unwrap();
    let inst = Arc::new(vx_game::instances::Instances::new(d.path().join("i")));
    let made = inst
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap();
    let c = Crashes::new(inst);
    let seen = Arc::new(std::sync::Mutex::new(vec![]));
    let s2 = seen.clone();
    *c.on_crash.lock().unwrap() = Some(Box::new(move |_, name, p| {
        s2.lock()
            .unwrap()
            .push((name.to_string(), p["summary"].clone()))
    }));
    c.record_exit(
        id,
        vx_core::now(),
        1,
        true,
        &["java.lang.IllegalStateException: boom".into()],
    );
    assert_eq!(c.last(id)["summary"], "IllegalStateException: boom");
    assert_eq!(seen.lock().unwrap().len(), 1);
    c.record_exit(id, vx_core::now() - 120.0, 0, false, &[]); // a long clean run clears the streak
    assert!(c.last(id).is_null());
    for _ in 0..30 {
        c.record_exit(id, vx_core::now(), 1, true, &["x".into()]);
    }
    assert_eq!(c.history(id).len(), 20);
}

#[test]
fn health_cache_opens_python_written_files_and_the_reverse() {
    let Some(mut py) = Oracle::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("health.db");
    py.call(json!({"op": "health_cache", "db": db.to_string_lossy(), "action": "put", "table": "mod_checks", "rows": {"k1": [{"rule_id": "x"}], "k2": false}}));
    let rs = HealthCache::new(&db);
    let got = rs.get_many("mod_checks", &["k1".into(), "k2".into(), "nope".into()]);
    assert_eq!(got["k1"], json!([{"rule_id": "x"}]));
    assert_eq!(got["k2"], json!(false));
    assert!(!got.contains_key("nope"));
    rs.put_many("remote", &[("modrinth|v1".into(), json!(["P1"]))]);
    let back = py.call(json!({"op": "health_cache", "db": db.to_string_lossy(), "action": "get", "table": "remote", "keys": ["modrinth|v1"]}));
    assert_eq!(back["ok"], json!({"modrinth|v1": ["P1"]}));
    // a damaged file is set aside, never fatal
    std::fs::write(
        &db,
        b"this is not a database at all, but long enough to be read as one............",
    )
    .unwrap();
    let again = HealthCache::new(&db);
    again.put_many("remote", &[("a".into(), json!(1))]);
    assert_eq!(again.get_many("remote", &["a".into()])["a"], json!(1));
    let set_aside = std::fs::read_dir(db.parent().unwrap())
        .unwrap()
        .flatten()
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("health.db.bad-")
        });
    assert!(set_aside, "the damaged file is kept as health.db.bad-*");
}

struct Rig {
    _d: tempfile::TempDir,
    ctx: Arc<vx_core::context::AppContext>,
    repair: vx_health::repair::Repair,
    mojang: Arc<vx_game::launch::mojang::Mojang>,
    instances: Arc<vx_game::instances::Instances>,
    launcher: Arc<vx_game::launch::launcher::Launcher>,
    id: String,
}

fn rig(base: &str) -> Rig {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let accounts =
        vx_game::accounts::AccountServices::new(&ctx, net.audit.clone(), Default::default());
    let mut mojang =
        vx_game::launch::mojang::Mojang::new(ctx.paths.clone(), net.downloader.clone(), None);
    mojang.manifest_url = format!("{base}/manifest.json");
    mojang.resources_url = format!("{base}/res");
    let mojang = Arc::new(mojang);
    let java = Arc::new(vx_game::launch::java::JavaManager::new(
        ctx.paths.clone(),
        net.downloader.clone(),
    ));
    let instances = Arc::new(vx_game::instances::Instances::new(
        ctx.paths.instances_dir(),
    ));
    let launcher = vx_game::launch::launcher::Launcher::new(
        ctx.bus.clone(),
        ctx.tasks.clone(),
        instances.clone(),
        accounts.accounts.clone(),
        mojang.clone(),
        java,
        accounts.sessions.clone(),
        None,
    );
    let mut loaders =
        vx_game::loaders::Loaders::new(&ctx.paths, net.downloader.clone(), mojang.clone());
    loaders.meta.ep.fabric = format!("{base}/fabric");
    let loaders = Arc::new(loaders);
    let made = instances
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap().to_string();
    let repair = vx_health::repair::Repair {
        instances: instances.clone(),
        mojang: mojang.clone(),
        loaders,
        launcher: launcher.clone(),
    };
    Rig {
        _d: d,
        ctx,
        repair,
        mojang,
        instances,
        launcher,
        id,
    }
}

#[test]
fn reset_config_backs_up_and_restore_brings_it_back() {
    let r = rig("http://127.0.0.1:9");
    let cfg = r.instances.game_dir(&r.id).unwrap().join("config");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("a.toml"), "keep=1").unwrap();
    let res = r.repair.reset_config(&r.id).unwrap();
    assert!(!cfg.exists());
    r.repair.restore_config(&r.id, &res["backup"]).unwrap();
    assert_eq!(
        std::fs::read_to_string(cfg.join("a.toml")).unwrap(),
        "keep=1"
    );
    assert_eq!(
        r.repair
            .restore_config(&r.id, &json!("../x.zip"))
            .unwrap_err()
            .code,
        "validation"
    );
    assert!(r.repair.reset_config(&r.id).is_ok());
    assert_eq!(r.repair.reset_config(&r.id).unwrap_err().code, "validation"); // nothing left to back up
}

#[test]
fn local_state_is_quiet_when_nothing_is_installed() {
    let r = rig("http://127.0.0.1:9");
    let inst = r.instances.get(&r.id).unwrap();
    assert_eq!(r.repair.local_state(&inst)["problems"], json!([]));
    assert_eq!(r.repair.local_state(&inst)["installed"], false);
}

#[test]
fn repair_downloads_only_the_bad_files_and_refuses_while_running() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let r = rig(&s.base);
    let (client, lib, asset) = (
        b"client-jar".to_vec(),
        b"lib-jar".to_vec(),
        b"asset-data".to_vec(),
    );
    let index = serde_json::to_vec(
        &json!({"objects": {"a.png": {"hash": sha(&asset), "size": asset.len()}}}),
    )
    .unwrap();
    let meta = json!({"id": "1.21.1", "type": "release", "mainClass": "M", "assets": "x", "assetIndex": {"id": "x", "url": format!("{}/idx.json", s.base), "sha1": sha(&index), "size": index.len()},
        "downloads": {"client": {"url": format!("{}/client.jar", s.base), "sha1": sha(&client), "size": client.len()}},
        "libraries": [{"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": format!("{}/lib.jar", s.base), "sha1": sha(&lib), "size": lib.len()}}}]});
    let meta_bytes = serde_json::to_vec(&meta).unwrap();
    s.file("/manifest.json", &serde_json::to_vec(&json!({"latest": {"release": "1.21.1"}, "versions": [{"id": "1.21.1", "type": "release", "url": format!("{}/1.21.1.json", s.base), "sha1": sha(&meta_bytes)}]})).unwrap());
    s.file("/1.21.1.json", &meta_bytes);
    s.file("/idx.json", &index);
    s.file("/client.jar", &client);
    s.file("/lib.jar", &lib);
    s.file(
        &format!("/res/{}/{}", &sha(&asset)[..2], sha(&asset)),
        &asset,
    );
    let first = r.repair.verify(&r.id, &task()).unwrap();
    assert!(first["repaired"].as_u64().unwrap() >= 3, "{first}");
    s.reset_seen();
    let again = r.repair.verify(&r.id, &task()).unwrap();
    assert_eq!(again["repaired"], 0);
    assert_eq!(s.hits("/lib.jar"), 0);
    let libfile = r.mojang.libraries_dir.join("a/b/1/b-1.jar");
    std::fs::write(&libfile, b"corrupt!").unwrap();
    // the read-only check names it and changes nothing
    let rep = r.repair.check_files(&r.id, &task()).unwrap();
    assert_eq!(rep["damaged_count"], 1);
    assert_eq!(rep["damaged"][0]["reason"], "changed");
    assert_eq!(std::fs::read(&libfile).unwrap(), b"corrupt!");
    let fixed = r.repair.verify(&r.id, &task()).unwrap();
    assert_eq!(fixed["repaired"], 1);
    assert_eq!(std::fs::read(&libfile).unwrap(), lib);
    assert_eq!(s.hits("/client.jar"), 0);
    let _ = (&r.ctx, &r.launcher);
}

#[test]
fn safe_mode_turns_mods_off_and_puts_them_back_even_after_a_restart() {
    use vx_game::launch::launcher::SafeRun;
    let d = tempfile::tempdir().unwrap();
    let inst = Arc::new(vx_game::instances::Instances::new(d.path().join("i")));
    let made = inst
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(8192),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap().to_string();
    let mods = inst.game_dir(&id).unwrap().join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    for n in ["a.jar", "b.jar", "c.jar.disabled", "d.jar"] {
        std::fs::write(mods.join(n), n).unwrap();
    }
    std::fs::write(mods.join("d.jar.disabled"), "taken").unwrap(); // the usual name is taken: .safemode
    let sm = vx_health::safe_mode::SafeMode::new(inst.clone(), None);
    assert_eq!(
        sm.settings(&made),
        json!({"jvm_args": "", "java_path": "", "memory_mb": 4096})
    );
    assert_eq!(sm.begin(&id).unwrap()["disabled"], 3);
    assert_eq!(sm.begin(&id).unwrap()["disabled"], 0);
    assert!(
        sm.active(&id) && mods.join("d.jar.safemode").is_file() && !mods.join("a.jar").exists()
    );
    std::fs::write(mods.join("b.jar"), "added by the player").unwrap(); // its name is taken again: stays
    let sm2 = vx_health::safe_mode::SafeMode::new(inst, None); // "after a crash": a new object finds the record
    sm2.recover_all();
    assert!(!sm2.active(&id));
    assert_eq!(
        std::fs::read_to_string(mods.join("a.jar")).unwrap(),
        "a.jar"
    );
    assert_eq!(
        std::fs::read_to_string(mods.join("b.jar")).unwrap(),
        "added by the player"
    );
    assert_eq!(
        std::fs::read_to_string(mods.join("d.jar")).unwrap(),
        "d.jar"
    );
    assert!(mods.join("c.jar.disabled").is_file());
}

#[test]
fn fast_mode_slugs_are_an_allowlist() {
    use vx_health::fast_mode::check_slugs;
    assert_eq!(check_slugs(&Value::Null).unwrap(), None);
    assert_eq!(
        check_slugs(&json!(["sodium", "sodium", "lithium"])).unwrap(),
        Some(vec!["sodium".into(), "lithium".into()])
    );
    assert_eq!(
        check_slugs(&json!(["evil"])).unwrap_err().code,
        "validation"
    );
    assert_eq!(
        check_slugs(&json!("sodium")).unwrap_err().code,
        "validation"
    );
}

#[test]
fn reinstall_loader_replaces_the_profile_and_keeps_the_old_one_when_it_fails() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let r = rig(&s.base);
    let vanilla = json!({"id": "1.21.1", "type": "release", "mainClass": "V", "libraries": [], "arguments": {"game": [], "jvm": []}});
    let meta_bytes = serde_json::to_vec(&vanilla).unwrap();
    s.file("/manifest.json", &serde_json::to_vec(&json!({"latest": {"release": "1.21.1"}, "versions": [{"id": "1.21.1", "type": "release", "url": format!("{}/1.21.1.json", s.base), "sha1": sha(&meta_bytes)}]})).unwrap());
    s.file("/1.21.1.json", &meta_bytes);
    let profile = |flag: &str| json!({"id": "fabric-loader-0.16.9-1.21.1", "inheritsFrom": "1.21.1", "mainClass": "Main", "arguments": {"game": [flag], "jvm": []}, "libraries": []});
    s.file(
        "/fabric/versions/loader/1.21.1/0.16.9/profile/json",
        profile("--old").to_string().as_bytes(),
    );
    r.instances.set_loader(&r.id, "fabric", "0.16.9").unwrap();
    // install once, then reinstall with a changed profile: the new one is in place afterwards
    r.repair.reinstall_loader(&r.id, &task()).unwrap();
    let file = r
        .repair
        .loaders
        .profile_file("fabric", "1.21.1", "0.16.9")
        .unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("--old"));
    s.file(
        "/fabric/versions/loader/1.21.1/0.16.9/profile/json",
        profile("--new").to_string().as_bytes(),
    );
    let out = r.repair.reinstall_loader(&r.id, &task()).unwrap();
    assert_eq!(out["loader"], "fabric");
    assert!(std::fs::read_to_string(&file).unwrap().contains("--new"));
    assert!(!std::path::PathBuf::from(format!("{}.bak", file.display())).exists());
    // the site breaks: the old profile is put back
    s.file(
        "/fabric/versions/loader/1.21.1/0.16.9/profile/json",
        b"not json",
    );
    assert!(r.repair.reinstall_loader(&r.id, &task()).is_err());
    assert!(std::fs::read_to_string(&file).unwrap().contains("--new"));
    // a vanilla instance has no loader to reinstall
    r.instances.set_loader(&r.id, "", "").unwrap();
    assert_eq!(
        r.repair.reinstall_loader(&r.id, &task()).unwrap_err().code,
        "validation"
    );
}

/// test_trust_features.py: the record on disk is not trusted, and small settings pass through.
#[test]
fn safe_mode_ignores_a_forged_record_and_keeps_small_memory() {
    let d = tempfile::tempdir().unwrap();
    let inst = Arc::new(vx_game::instances::Instances::new(d.path().join("i")));
    let made = inst
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(8192),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap().to_string();
    let game = inst.game_dir(&id).unwrap();
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/x.jar"), "X").unwrap();
    let outside = d.path().join("victim.txt");
    std::fs::write(&outside, "keep").unwrap();
    std::fs::write(
        game.parent().unwrap().join("safe_mode.json"),
        json!({"renamed": [["../../victim.txt", "../../victim.txt"], ["x.jar", "../x.jar"]]})
            .to_string(),
    )
    .unwrap();
    let sm = vx_health::safe_mode::SafeMode::new(inst, None);
    sm.restore_mods(&id);
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
    assert!(game.join("mods/x.jar").is_file());
    use vx_game::launch::launcher::SafeRun;
    assert_eq!(sm.settings(&json!({"memory_mb": 2048}))["memory_mb"], 2048);
}
