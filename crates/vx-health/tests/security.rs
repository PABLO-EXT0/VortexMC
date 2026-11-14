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
    let launch = vx_game::launch::LaunchServices::new(&ctx, &net, &accounts);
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
    let listed: Vec<String> = z.file_names().map(String::from).collect();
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
