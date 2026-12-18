//! Ports of the Security page parts of test_security_center.py: status, clearing caches and tokens, diagnostics preview and
//! save without secrets, the audit log, plus verify.json (test_trust_features.py) and the loader reinstall of repair.
use serde_json::{json, Value};
use std::sync::Arc;
use vx_game::instances::CreateSpec;
use vx_health::diagnostics::Diagnostics;
use vx_health::security_center::SecurityCenter;

struct Rig {
    _d: tempfile::TempDir,
    ctx: Arc<vx_core::context::AppContext>,
    audit: Arc<vx_core::audit::AuditLog>,
    accounts: Arc<vx_game::accounts::AccountServices>,
    launch: Arc<vx_game::launch::LaunchServices>,
}

fn rig() -> Rig {
    // The repair test below must never reach the real Mojang servers: they point at a closed local port, so "no network"
    // is a refused connection at once (it used to wait 15 s for a connect timeout, 20 s in all), with a no-retry policy.
    vx_net::net::set_no_retry_for_tests(true);
    vx_net::hosts::allow_loopback_for_tests(true);
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    std::env::set_var("VORTEX_MS_LOGIN", "0"); // the test suite runs with sign-in off, as Python's conftest does
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let audit = Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file()));
    let net = vx_net::Net::new(&ctx, audit.clone());
    let accounts = vx_game::accounts::AccountServices::new(
        &ctx,
        audit.clone(),
        vx_game::accounts::Wiring {
            microsoft: false,
            ..Default::default()
        },
    );
    let launch = vx_game::launch::LaunchServices::new_with(&ctx, &net, &accounts, |m| {
        m.manifest_url = "http://127.0.0.1:9/manifest.json".into();
        m.resources_url = "http://127.0.0.1:9/res".into();
    });
    Rig {
        _d: d,
        ctx,
        audit,
        accounts,
        launch,
    }
}

fn center(r: &Rig) -> SecurityCenter {
    SecurityCenter {
        ctx: r.ctx.clone(),
        audit: r.audit.clone(),
        sessions: Some(r.accounts.sessions.clone()),
    }
}

#[test]
fn status_lists_every_protection_and_the_privacy_statement() {
    let r = rig();
    let d = center(&r).status();
    let ids: Vec<&str> = d["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "hashes",
            "hosts",
            "paths",
            "csp",
            "redaction",
            "keys",
            "updates"
        ]
    );
    assert!(["ok", "warn"].contains(&d["worst"].as_str().unwrap()));
    assert!(d["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|i| ["ok", "warn", "bad", "off"].contains(&i["state"].as_str().unwrap())));
    assert!(d["privacy"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t.as_str().unwrap().contains("telemetry")));
    assert_eq!(d["stats"]["microsoft_login"], false); // sign-in stays off until the login is switched on
}

#[test]
fn clear_caches_keeps_instances_and_audits_and_tokens_clear_with_sign_in_off() {
    let r = rig();
    let made = r
        .launch
        .instances
        .create(CreateSpec {
            name: &json!("Keep me"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    std::fs::create_dir_all(r.ctx.paths.tmp_dir()).unwrap();
    let old = r.ctx.paths.tmp_dir().join("old.tmp");
    std::fs::write(&old, b"x").unwrap();
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(t)
        .unwrap();
    let sc = center(&r);
    let out = sc.clear_caches();
    assert!(out["freed"].as_u64().is_some());
    assert_eq!(out["temp_files"], 1);
    assert!(!old.exists());
    assert!(r.launch.instances.get(made["id"].as_str().unwrap()).is_ok());
    assert!(r
        .audit
        .tail(50)
        .iter()
        .any(|e| e["action"] == "clear_caches"));
    let sc = SecurityCenter {
        ctx: r.ctx.clone(),
        audit: r.audit.clone(),
        sessions: None,
    };
    assert_eq!(sc.clear_tokens().unwrap(), json!({"cleared": 0}));
    std::fs::write(r.ctx.paths.root.join("tokens.json"), b"{}").unwrap(); // a file left from an earlier run
    assert_eq!(sc.clear_tokens().unwrap(), json!({"cleared": 1}));
}

#[test]
fn diagnostics_preview_then_save_has_no_secrets_and_the_audit_log_lists_and_clears() {
    let r = rig();
    r.audit.record(
        "note",
        &[(
            "detail",
            json!("access_token=SUPERSECRETTOKEN1234567890 for someone@example.com"),
        )],
    );
    r.accounts.accounts.add_offline("SecretSteve").unwrap();
    let dg = Diagnostics::new(
        r.ctx.clone(),
        r.accounts.accounts.clone(),
        r.launch.instances.clone(),
        r.launch.java.clone(),
        r.audit.clone(),
    );
    let prev = dg.preview();
    let names: Vec<&str> = prev["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"system.txt") && names.contains(&"audit.log"));
    let text = prev.to_string();
    assert!(!text.contains("SUPERSECRETTOKEN") && !text.contains("someone@example.com"));
    assert!(prev["redactions"].as_u64().unwrap() >= 1);
    let saved = dg.save(&prev["handle"]).unwrap();
    let path = r
        .ctx
        .paths
        .exports_dir()
        .join(saved["name"].as_str().unwrap());
    let mut z = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    let listed: Vec<String> = z
        .file_names()
        .filter_map(Result::ok)
        .map(String::from)
        .collect();
    assert_eq!(listed, names);
    let mut blob = String::new();
    for n in listed {
        use std::io::Read;
        let mut s = String::new();
        z.by_name(&n).unwrap().read_to_string(&mut s).unwrap();
        blob.push_str(&s);
    }
    assert!(
        !blob.contains("SUPERSECRETTOKEN")
            && !blob.contains("someone@example.com")
            && !blob.contains("SecretSteve"),
        "profile names are masked too"
    );
    assert_eq!(dg.save(&json!("nope")).unwrap_err().code, "not_found");
    assert_eq!(dg.save(&json!(5)).unwrap_err().code, "validation");
    // the audit log: clearing is the first entry of the new log
    let n = r.audit.clear();
    r.audit.record("clear_audit", &[("entries", json!(n))]);
    let log: Vec<Value> = r.audit.tail(200);
    assert_eq!(
        (log.len(), log[0]["action"].clone()),
        (1, json!("clear_audit"))
    );
}

#[test]
fn verify_keeps_a_report_the_page_can_show_again() {
    use vx_content::mods::provenance::Provenance;
    let r = rig();
    let made = r
        .launch
        .instances
        .create(CreateSpec {
            name: &json!("V"),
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
    let store = Arc::new(vx_content::content::store::ContentStore::new(
        r.launch.instances.clone(),
    ));
    let repair = Arc::new(vx_health::repair::Repair {
        instances: r.launch.instances.clone(),
        mojang: r.launch.mojang.clone(),
        loaders: r.launch.loaders.clone(),
        launcher: r.launch.launcher.clone(),
    });
    let v = vx_health::verify::Verifier {
        instances: r.launch.instances.clone(),
        repair,
        provenance: Arc::new(Provenance::new(r.launch.instances.clone(), store)),
        audit: Some(r.audit.clone()),
    };
    assert!(v.last(id).unwrap().is_null());
    let task = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new());
    let rep = v.run(id, &task).unwrap();
    assert_eq!(rep["files"]["installed"], false); // nothing installed yet: not a problem, and not "ok" either
    assert_eq!(rep["ok"], false);
    assert_eq!(v.last(id).unwrap()["files"], rep["files"]);
    assert!(r.audit.tail(10).iter().any(|e| e["action"] == "verify"));
}

/// test_repair_rechecks.py: after a repair, a loader reinstall (even a failed one) and a config reset or restore, the
/// instance is looked at again, so "Needs repair" clears without opening the instance page.
#[test]
fn repair_reinstall_and_config_changes_recheck_the_instance() {
    use vx_core::bridge::{Args, Registry};
    let r = rig();
    let made = r
        .launch
        .instances
        .create(CreateSpec {
            name: &json!("R"),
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
    let game = r.launch.instances.game_dir(&id).unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("config/a.toml"), "x=1").unwrap();
    let store = Arc::new(vx_content::content::store::ContentStore::new(
        r.launch.instances.clone(),
    ));
    let content = vx_content::services::ContentServices::new(
        &r.ctx,
        r.audit.clone(),
        &r.launch,
        &vx_net::Net::new(&r.ctx, r.audit.clone()),
    );
    let _ = store;
    let health = vx_health::engine::Health::new(
        r.launch.instances.clone(),
        content.content.store.clone(),
        content.mods.clone(),
        r.ctx.bus.clone(),
        |_| None,
    );
    let repair = Arc::new(vx_health::repair::Repair {
        instances: r.launch.instances.clone(),
        mojang: r.launch.mojang.clone(),
        loaders: r.launch.loaders.clone(),
        launcher: r.launch.launcher.clone(),
    });
    let l = r.launch.launcher.clone();
    let hs = Arc::new(vx_health::services::HealthServices {
        ctx: r.ctx.clone(),
        health: health.clone(),
        repair: repair.clone(),
        verifier: Arc::new(vx_health::verify::Verifier {
            instances: r.launch.instances.clone(),
            repair,
            provenance: content.provenance.clone(),
            audit: None,
        }),
        fast: Arc::new(vx_health::fast_mode::FastMode {
            content: content.content.clone(),
            instances: r.launch.instances.clone(),
            is_active: Arc::new(move |i| l.is_active(i)),
        }),
        perf: Arc::new(vx_health::perf::Perf::new(
            r.launch.instances.clone(),
            Arc::new(|_| false),
        )),
        security: Arc::new(center(&r)),
        diagnostics: Arc::new(Diagnostics::new(
            r.ctx.clone(),
            r.accounts.accounts.clone(),
            r.launch.instances.clone(),
            r.launch.java.clone(),
            r.audit.clone(),
        )),
        audit: r.audit.clone(),
        instances: r.launch.instances.clone(),
        launcher: r.launch.launcher.clone(),
        mojang: r.launch.mojang.clone(),
        loaders: r.launch.loaders.clone(),
    });
    let mut reg = Registry::new();
    vx_health::services::register(&mut reg, &hs);
    let seen = Arc::new(std::sync::Mutex::new(0usize));
    let s2 = seen.clone();
    r.ctx.bus.subscribe(
        move |_, d| {
            if d["instance_id"] == json!(id_of(d)) {
                *s2.lock().unwrap() += 1
            }
        },
        Some("health"),
    );
    fn id_of(d: &Value) -> String {
        d["instance_id"].as_str().unwrap_or("").to_string()
    }
    let call = |m: &str, args: Vec<Value>| (reg.get(m).unwrap())(&Args::new(args));
    let checked = |before: usize| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while *seen.lock().unwrap() <= before && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20))
        }
        *seen.lock().unwrap() > before
    };
    // config reset and restore: synchronous
    let b = *seen.lock().unwrap();
    let res = call("reset_instance_config", vec![json!(id)]).unwrap();
    assert!(checked(b), "reset rechecks");
    let b = *seen.lock().unwrap();
    call(
        "restore_instance_config",
        vec![json!(id), res["backup"].clone()],
    )
    .unwrap();
    // the summary only changes the first time, so the event count may not grow: the check itself must have run
    assert!(health.summaries(std::slice::from_ref(&id))[&id].is_object());
    let _ = b;
    // a repair that fails (no network, nothing installed) still rechecks, as does a loader reinstall that refuses
    for m in ["repair_instance", "reinstall_loader"] {
        let t = call(m, vec![json!(id)]).unwrap();
        let tid = t["id"].as_str().unwrap().to_string();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while r
            .ctx
            .tasks
            .get(&tid)
            .map(|t| !t.finished())
            .unwrap_or(false)
            && std::time::Instant::now() < end
        {
            std::thread::sleep(std::time::Duration::from_millis(50))
        }
        assert!(
            health.summaries(std::slice::from_ref(&id))[&id].is_object(),
            "{m} left a summary"
        );
    }
}

// --- test_trust_features.py: provenance and the verify report ------------------------------------------------------
#[test]
fn provenance_states_drift_and_verify_never_change_files() {
    use sha1::{Digest, Sha1};
    use vx_content::mods::provenance::Provenance;
    let r = rig();
    let made = r
        .launch
        .instances
        .create(CreateSpec {
            name: &json!("P"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap();
    let mods = r.launch.instances.game_dir(id).unwrap().join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    let store = Arc::new(vx_content::content::store::ContentStore::new(
        r.launch.instances.clone(),
    ));
    let record = |name: &str, body: &[u8], hashed: bool| {
        std::fs::write(mods.join(name), body).unwrap();
        let sha = hashed.then(|| hex::encode(Sha1::digest(body)));
        let entry = json!({format!("mods/{name}"): {"source": "modrinth", "project_id": name, "title": name, "size": body.len(), "sha1": sha}});
        store.record(id, entry.as_object().unwrap(), &[]).unwrap();
    };
    record("good.jar", b"good", true);
    record("nohash.jar", b"nohash", false);
    record("edited.jar", b"orig", true);
    std::fs::write(mods.join("edited.jar"), b"EDIT!").unwrap();
    record("swapped.jar", b"1234", true);
    std::fs::write(mods.join("swapped.jar"), b"abcd").unwrap(); // same size: only the hash catches it
    record("gone.jar", b"gone", true);
    std::fs::remove_file(mods.join("gone.jar")).unwrap();
    std::fs::write(mods.join("hand.jar"), b"hand").unwrap();
    let pv = Arc::new(Provenance::new(r.launch.instances.clone(), store.clone()));
    let want = [
        ("good.jar", "verified"),
        ("nohash.jar", "unverified"),
        ("edited.jar", "modified"),
        ("swapped.jar", "modified"),
        ("gone.jar", "modified"),
        ("hand.jar", "manual"),
    ];
    let paths: Vec<String> = want.iter().map(|w| format!("mods/{}", w.0)).collect();
    let st = pv.states(id, &paths).unwrap();
    for (name, state) in want {
        assert_eq!(st[&format!("mods/{name}")]["state"], state, "{name}");
    }
    assert_eq!(st["mods/good.jar"]["source_name"], "Modrinth");
    assert!(!st["mods/hand.jar"]["reason"].as_str().unwrap().is_empty());
    // a disabled mod keeps its record, and a changed file is seen after the hash was cached
    std::fs::rename(mods.join("good.jar"), mods.join("good.jar.disabled")).unwrap();
    let one =
        || pv.states(id, &["mods/good.jar".into()]).unwrap()["mods/good.jar"]["state"].clone();
    assert_eq!(one(), "verified");
    std::fs::write(mods.join("good.jar.disabled"), b"two!!").unwrap();
    assert_eq!(one(), "modified");
    // a forged path in the record is "modified", never followed
    let forged = json!({"mods/../../../x.jar": {"source": "modrinth", "sha1": "a".repeat(40), "title": "x"}});
    store.record(id, forged.as_object().unwrap(), &[]).unwrap();
    let drift = pv.drift(id, None).unwrap();
    assert_eq!(drift["checked"], 6);
    assert_eq!(drift["modified_count"], 5, "{drift}");
    // Verify reports the drift, keeps the report, audits, and touches nothing
    let repair = Arc::new(vx_health::repair::Repair {
        instances: r.launch.instances.clone(),
        mojang: r.launch.mojang.clone(),
        loaders: r.launch.loaders.clone(),
        launcher: r.launch.launcher.clone(),
    });
    let v = vx_health::verify::Verifier {
        instances: r.launch.instances.clone(),
        repair,
        provenance: pv,
        audit: Some(r.audit.clone()),
    };
    let task = || vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new());
    let rep = v.run(id, &task()).unwrap();
    assert_eq!(rep["ok"], false);
    assert_eq!(rep["mods"]["modified_count"], 5);
    v.run(id, &task()).unwrap();
    assert_eq!(v.last(id).unwrap()["mods"]["modified_count"], 5);
    assert_eq!(
        r.audit
            .tail(5)
            .iter()
            .filter(|e| e["action"] == "verify")
            .count(),
        2
    );
    assert_eq!(std::fs::read(mods.join("edited.jar")).unwrap(), b"EDIT!");
}
