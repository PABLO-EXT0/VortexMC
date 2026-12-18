//! The checker around the rules: ignore/unignore, the badge summary, the launch gate and the "health" event, on real
//! jars in a real instance folder (port of the relevant parts of test_health.py).

use serde_json::{json, Value};
use std::io::Write;
use std::sync::{Arc, Mutex};
use vx_content::content::{snapshots::Snapshots, store::ContentStore};
use vx_content::mods::manager::Mods;
use vx_content::trash::Trash;
use vx_core::events::EventBus;
use vx_game::instances::{CreateSpec, Instances};
use vx_health::engine::Health;

fn jar(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn fabric(id: &str, version: &str, depends: Value) -> Vec<u8> {
    jar(&[("fabric.mod.json", json!({"schemaVersion": 1, "id": id, "version": version, "name": id, "depends": depends, "environment": "*"}).to_string().into_bytes())])
}

struct T {
    _d: tempfile::TempDir,
    h: Arc<Health>,
    mods_dir: std::path::PathBuf,
    id: String,
    events: Arc<Mutex<Vec<Value>>>,
}

fn setup() -> T {
    let d = tempfile::tempdir().unwrap();
    let paths = Arc::new(vx_core::paths::Paths::new(d.path().join("home")));
    paths.ensure().unwrap();
    let instances = Arc::new(Instances::new(paths.instances_dir()));
    let inst = instances
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = inst["id"].as_str().unwrap().to_string();
    let store = Arc::new(ContentStore::new(instances.clone()));
    let snaps = Snapshots::new(instances.clone(), store.clone());
    let audit = Arc::new(vx_core::audit::AuditLog::new(paths.audit_file()));
    let trash = Arc::new(Trash::new(
        paths.clone(),
        audit,
        || json!({"keep_days": 7, "max_mb": 64}),
        None,
        |_| false,
    ));
    let mods = Mods::new(
        instances.clone(),
        store.clone(),
        snaps,
        Arc::new(|_| false),
        trash,
    );
    let bus = EventBus::new();
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let e2 = events.clone();
    bus.subscribe(
        move |_, v| e2.lock().unwrap().push(v.clone()),
        Some("health"),
    );
    let h = Health::new(instances.clone(), store, mods, bus, |_| {
        Some(json!({"javaVersion": {"majorVersion": 21}}))
    });
    let mods_dir = instances.game_dir(&id).unwrap().join("mods");
    std::fs::create_dir_all(&mods_dir).unwrap();
    T {
        _d: d,
        h,
        mods_dir,
        id,
        events,
    }
}

#[test]
fn a_clean_instance_has_no_badge_and_launches() {
    let t = setup();
    std::fs::write(t.mods_dir.join("a.jar"), fabric("a", "1.0", json!({}))).unwrap();
    let r = t.h.check(&t.id, true).unwrap();
    assert_eq!(r["findings"], json!([]));
    assert_eq!(r["summary"]["worst"], "");
    assert_eq!(r["mods"], 1);
    assert_eq!(t.h.gate(&t.id, false).unwrap()["worst"], "");
}

#[test]
fn a_red_finding_blocks_the_launch_until_confirmed_and_the_event_fires_on_change() {
    let t = setup();
    std::fs::write(
        t.mods_dir.join("a.jar"),
        fabric("a", "1.0", json!({"missinglib": "*"})),
    )
    .unwrap();
    let e = t.h.gate(&t.id, false).unwrap_err();
    assert_eq!(e.code, "launch_blocked");
    assert!(e
        .message
        .contains("1 problem will probably stop the game from starting"));
    assert_eq!(e.to_value()["details"]["total"], 1);
    assert_eq!(
        e.to_value()["details"]["findings"][0]["title"],
        "Missing dependency: missinglib"
    );
    let first = &e.to_value()["details"]["findings"][0];
    assert_eq!(first["severity"], "red");
    assert!(first["fixes"].is_array());
    assert!(first["mods_involved"].is_array());
    assert_eq!(t.h.gate(&t.id, true).unwrap()["worst"], "red");
    let ev = t.events.lock().unwrap().clone();
    assert_eq!(ev.len(), 1, "announced once, when the answer changed");
    assert_eq!(ev[0]["summary"]["counts"]["red"], 1);
    let by_mod = t.h.problems_by_mod(&t.id).unwrap();
    assert_eq!(by_mod["mods/a.jar"][0]["severity"], "red");
}

#[test]
fn ignoring_needs_a_reason_hides_the_finding_and_unignore_brings_it_back() {
    let t = setup();
    std::fs::write(
        t.mods_dir.join("a.jar"),
        fabric("a", "1.0", json!({"missinglib": "*"})),
    )
    .unwrap();
    let fid = t.h.check(&t.id, false).unwrap()["findings"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        t.h.ignore(&t.id, &fid, &json!("  ")).unwrap_err().code,
        "validation"
    );
    assert_eq!(
        t.h.ignore(&t.id, "nope", &json!("because"))
            .unwrap_err()
            .code,
        "not_found"
    );
    let r = t.h.ignore(&t.id, &fid, &json!("I know")).unwrap();
    assert!(
        r["findings"] == json!([])
            && r["ignored"][0]["reason"] == "I know"
            && r["summary"]["worst"] == ""
    );
    assert_eq!(
        t.h.gate(&t.id, false).unwrap()["worst"],
        "",
        "an ignored finding never gates a launch"
    );
    let r = t.h.unignore(&t.id, &fid).unwrap();
    assert_eq!(r["findings"].as_array().unwrap().len(), 1);
    // the ignore survives a re-check because the id is stable
    assert_eq!(
        t.h.check(&t.id, false).unwrap()["findings"][0]["id"],
        fid.as_str()
    );
}

#[test]
fn find_names_a_finding_and_a_fix_number_and_summaries_use_the_last_answer() {
    let t = setup();
    std::fs::write(t.mods_dir.join("a1.jar"), fabric("a", "1.0", json!({}))).unwrap();
    std::fs::write(t.mods_dir.join("a2.jar"), fabric("a", "2.0", json!({}))).unwrap();
    let r = t.h.check(&t.id, false).unwrap();
    let f = &r["findings"][0];
    assert_eq!(f["rule_id"], "duplicate");
    let (found, fix) =
        t.h.find(&t.id, f["id"].as_str().unwrap(), &json!(0))
            .unwrap();
    assert_eq!(found["id"], f["id"]);
    assert_eq!(fix["type"], "disable");
    assert_eq!(
        t.h.find(&t.id, f["id"].as_str().unwrap(), &json!(9))
            .unwrap_err()
            .code,
        "validation"
    );
    assert_eq!(
        t.h.find(&t.id, "gone", &json!(0)).unwrap_err().code,
        "not_found"
    );
    let s = t.h.summaries(&[t.id.clone(), "../x".into()]);
    assert_eq!(s[&t.id]["worst"], "red");
}
