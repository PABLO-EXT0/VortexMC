//! Phase 7 gap closers: the crash analyzer and the sqlite cache against Python, safe mode, config reset/restore, repair
//! against the Python fake Mojang (test_repair_crash_security.py, test_repair_rechecks.py, safe-mode parts of test_trust_features.py).
use serde_json::{json, Value};
use std::sync::Arc;
use vx_game::instances::CreateSpec;
use vx_health::crash::Crashes;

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

#[allow(dead_code)]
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
    // the taken name is not overwritten, and the switched-off file is not orphaned: its pair stays in the record
    assert!(sm2.active(&id));
    assert!(mods.join("b.jar.disabled").is_file());
    assert_eq!(
        std::fs::read_to_string(mods.join("a.jar")).unwrap(),
        "a.jar"
    );
    assert_eq!(
        std::fs::read_to_string(mods.join("b.jar")).unwrap(),
        "added by the player"
    );
    // once the name is free, the next run puts it back and clears the record
    std::fs::remove_file(mods.join("b.jar")).unwrap();
    sm2.recover_all();
    assert!(!sm2.active(&id));
    assert_eq!(
        std::fs::read_to_string(mods.join("b.jar")).unwrap(),
        "b.jar"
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
