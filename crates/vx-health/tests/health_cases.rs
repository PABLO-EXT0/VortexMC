//! test_health.py, the compatibility rules and the cache/gate cases on real jars in a real instance folder, with the
//! Python test's own jars. (The all-rules comparison with Python on 19 fixtures is rules_oracle.rs; ignore, gate and
//! badge are also in engine.rs.)

use serde_json::{json, Map, Value};
use std::io::Write;
use std::sync::Arc;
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

/// test_mods.fabric
fn fabric(id: &str, extra: Value) -> Vec<u8> {
    let mut m = json!({"schemaVersion": 1, "id": id, "version": "1.0", "name": id[..1].to_uppercase() + &id[1..],
                       "depends": {}, "breaks": {}, "provides": [], "environment": "*"});
    for (k, v) in extra.as_object().unwrap() {
        m[k] = v.clone();
    }
    jar(&[("fabric.mod.json", m.to_string().into_bytes())])
}

/// test_health.fab_json
fn fab_json(id: &str, extra: Value) -> Vec<u8> {
    let mut m = json!({"schemaVersion": 1, "id": id, "version": "1"});
    for (k, v) in extra.as_object().unwrap() {
        m[k] = v.clone();
    }
    jar(&[("fabric.mod.json", m.to_string().into_bytes())])
}

const FORGE: &str = "modLoader=\"javafml\"\n[[mods]]\nmodId=\"forgey\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Forgey\"\n[[dependencies.forgey]]\nmodId=\"forge\"\nmandatory=true\n[[dependencies.forgey]]\nmodId=\"coolapi\"\nmandatory=true\n";

struct Rig {
    _d: tempfile::TempDir,
    h: Arc<Health>,
    mods: Arc<Mods>,
    instances: Arc<Instances>,
    dir: std::path::PathBuf,
    id: String,
}

fn rig_with(kind: &str) -> Rig {
    let d = tempfile::tempdir().unwrap();
    let paths = Arc::new(vx_core::paths::Paths::new(d.path().join("home")));
    paths.ensure().unwrap();
    let instances = Arc::new(Instances::new(paths.instances_dir()));
    let made = instances
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind,
            loader: if kind == "horizon" { "" } else { "fabric" },
            loader_version: if kind == "horizon" { "" } else { "0.16.9" },
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = made["id"].as_str().unwrap().to_string();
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
    let h = Health::new(
        instances.clone(),
        store,
        mods.clone(),
        EventBus::new(),
        |_| Some(json!({"javaVersion": {"majorVersion": 21}})),
    );
    let dir = instances.game_dir(&id).unwrap().join("mods");
    std::fs::create_dir_all(&dir).unwrap();
    Rig {
        _d: d,
        h,
        mods,
        instances,
        dir,
        id,
    }
}

fn rig() -> Rig {
    rig_with("vanilla")
}

impl Rig {
    fn put(&self, name: &str, data: Vec<u8>) {
        std::fs::write(self.dir.join(name), data).unwrap();
    }
    fn check(&self) -> Value {
        self.h.check(&self.id, false).unwrap()
    }
    fn rules(&self) -> std::collections::HashMap<String, Value> {
        self.check()["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["rule_id"].as_str().unwrap().to_string(), f.clone()))
            .collect()
    }
    fn update(&self, patch: Value) {
        let p: Map<String, Value> = patch.as_object().unwrap().clone();
        self.instances.update(&self.id, &p).unwrap();
    }
}

#[test]
fn empty_instance_has_no_findings() {
    let r = rig().check();
    assert_eq!(r["findings"], json!([]));
    assert_eq!(r["summary"]["worst"], "");
}

#[test]
fn wrong_minecraft_version_is_red_and_declared() {
    let r = rig();
    r.put(
        "old.jar",
        fabric("old", json!({"depends": {"minecraft": "~1.19"}})),
    );
    let f = r.rules()["wrong_mc"].clone();
    assert!(
        f["severity"] == "red"
            && f["evidence"] == "declared"
            && f["mods_involved"][0]["path"] == "mods/old.jar"
    );
    let kinds: Vec<&str> = f["fixes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["type"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"disable"));
}

#[test]
fn matching_version_and_snapshots_are_silent() {
    let r = rig();
    r.put(
        "ok.jar",
        fabric("ok", json!({"depends": {"minecraft": ">=1.21 <1.22"}})),
    );
    r.put(
        "snap.jar",
        fabric("snap", json!({"depends": {"minecraft": "24w14a"}})),
    );
    assert_eq!(r.check()["findings"], json!([]));
}

#[test]
fn wrong_loader_and_mixed_loaders() {
    let r = rig();
    r.put(
        "f.jar",
        jar(&[("META-INF/mods.toml", FORGE.as_bytes().to_vec())]),
    );
    r.put("a.jar", fabric("alpha", json!({})));
    let found = r.rules();
    assert_eq!(found["wrong_loader"]["severity"], "red");
    assert!(found.contains_key("mixed_loaders"));
}

#[test]
fn missing_dependency_is_red_and_version_mismatch() {
    let r = rig();
    r.put(
        "needs.jar",
        fabric("needs", json!({"depends": {"lib": ">=2"}})),
    );
    assert_eq!(r.rules()["missing_dependency"]["severity"], "red");
    r.put("lib.jar", fabric("lib", json!({"version": "1.0"})));
    assert!(r.rules().contains_key("dependency_version"));
}

#[test]
fn a_dependency_that_is_turned_off_offers_to_turn_it_on() {
    let r = rig();
    r.put(
        "needs.jar",
        fabric("needs", json!({"depends": {"lib": "*"}})),
    );
    r.put("lib.jar.disabled", fabric("lib", json!({})));
    assert_eq!(
        r.rules()["missing_dependency"]["fixes"][0]["type"],
        "enable"
    );
}

#[test]
fn duplicates_and_declared_conflicts() {
    let r = rig();
    r.put("a1.jar", fabric("alpha", json!({"version": "1"})));
    r.put("a2.jar", fabric("alpha", json!({"version": "2"})));
    r.put("x.jar", fabric("xx", json!({"breaks": {"beta": "*"}})));
    r.put("b.jar", fabric("beta", json!({})));
    let found = r.rules();
    assert_eq!(found["duplicate"]["severity"], "red");
    assert_eq!(
        found["duplicate"]["mods_involved"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(found["declared_conflict"]["evidence"], "declared");
}

#[test]
fn a_turned_off_copy_is_not_a_duplicate() {
    let r = rig();
    r.put("a1.jar", fabric("alpha", json!({})));
    r.put("a2.jar.disabled", fabric("alpha", json!({})));
    assert!(!r.rules().contains_key("duplicate"));
}

#[test]
fn a_server_only_mod_is_amber() {
    let r = rig();
    r.put("srv.jar", fabric("srv", json!({"environment": "server"})));
    assert_eq!(r.rules()["sides_server_only"]["severity"], "amber");
}

#[test]
fn a_damaged_jar_never_raises() {
    let r = rig();
    r.put("junk.jar", b"not a zip".to_vec());
    assert_eq!(r.rules()["bad_jar"]["severity"], "amber");
}

#[test]
fn jvm_args_rules() {
    let r = rig();
    r.update(json!({"jvm_args": "-javaagent:evil.jar -XX:+UseG1GC -XX:+UseZGC"}));
    let found = r.rules();
    assert_eq!(found["jvm_risky"]["severity"], "red");
    assert_eq!(found["jvm_gc"]["fixes"][0]["type"], "remove_jvm_args");
}

#[test]
fn ram_is_heuristic_and_never_red() {
    let r = rig();
    r.update(json!({"memory_mb": 512}));
    for n in 0..8 {
        r.put(&format!("m{n}.jar"), fabric(&format!("m{n}"), json!({})));
    }
    let f = r.rules()["ram_low"].clone();
    assert!(
        f["severity"] == "amber"
            && f["evidence"] == "heuristic"
            && f["fixes"][0]["type"] == "set_memory"
    );
}

#[test]
fn java_requirement_mapping() {
    use vx_health::rules::required_java;
    assert_eq!(
        (required_java("1.16.5", None), required_java("1.17.1", None)),
        (Some(8), Some(16))
    );
    assert_eq!(
        (required_java("1.20.4", None), required_java("1.21.1", None)),
        (Some(17), Some(21))
    );
    assert_eq!(
        required_java(
            "1.21.1",
            Some(&json!({"javaVersion": {"majorVersion": 25}}))
        ),
        Some(25)
    );
}

#[test]
fn a_horizon_instance_skips_mod_rules() {
    let r = rig_with("horizon");
    assert_eq!(r.h.check(&r.id, false).unwrap()["findings"], json!([]));
}

#[test]
fn a_changed_jar_is_checked_again() {
    let r = rig();
    r.put(
        "m.jar",
        fab_json("m", json!({"depends": {"minecraft": "~1.21"}})),
    );
    assert_eq!(r.check()["findings"], json!([]));
    r.put(
        "m.jar",
        fab_json("m", json!({"depends": {"minecraft": "~1.19"}})),
    ); // different bytes, same name
    assert!(r.rules().contains_key("wrong_mc"));
}

#[test]
fn changing_minecraft_version_or_loader_never_leaves_a_stale_answer() {
    let r = rig();
    r.put(
        "m.jar",
        fab_json("m", json!({"depends": {"minecraft": "~1.21"}})),
    );
    assert_eq!(r.check()["findings"], json!([]));
    r.update(json!({"name": "renamed"}));
    r.instances.set_loader(&r.id, "quilt", "0.26.0").unwrap();
    r.check(); // runs without raising; the Python test only asserts that too
}

#[test]
fn a_big_instance_checks_in_under_a_second() {
    let r = rig();
    for n in 0..200 {
        r.put(
            &format!("m{n}.jar"),
            fabric(
                &format!("mod{n}"),
                json!({"depends": {"minecraft": "~1.21"}}),
            ),
        );
    }
    r.check();
    let t = std::time::Instant::now();
    r.check();
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
    r.put(
        "m7.jar",
        fabric("mod7", json!({"depends": {"minecraft": "~1.19"}})),
    );
    let t = std::time::Instant::now();
    assert!(r.rules().contains_key("wrong_mc"));
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
}

#[test]
fn amber_does_not_block_a_launch_and_an_ignored_red_does_not_either() {
    let r = rig();
    r.put("srv.jar", fabric("srv", json!({"environment": "server"}))); // amber
    assert_eq!(r.h.gate(&r.id, false).unwrap()["worst"], "amber");
    r.put(
        "old.jar",
        fab_json("old", json!({"depends": {"minecraft": "~1.19"}})),
    ); // red
    assert_eq!(r.h.gate(&r.id, false).unwrap_err().code, "launch_blocked");
    let f = r.rules()["wrong_mc"].clone();
    r.h.ignore(&r.id, f["id"].as_str().unwrap(), &json!("testing"))
        .unwrap();
    assert_eq!(r.h.gate(&r.id, false).unwrap()["worst"], "amber");
}

#[test]
fn findings_are_json_and_stable() {
    let r = rig();
    r.put(
        "old.jar",
        fab_json("old", json!({"depends": {"minecraft": "~1.19"}})),
    );
    let (a, b) = (r.check()["findings"].clone(), r.check()["findings"].clone());
    assert!(!a.to_string().is_empty());
    let ids = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&a), ids(&b));
}

#[test]
fn mod_list_rows_carry_the_worst_level() {
    let r = rig();
    let h = r.h.clone();
    *r.mods.problems.lock().unwrap() = Some(Box::new(move |id| h.problems_by_mod(id)));
    r.put(
        "old.jar",
        fab_json("old", json!({"depends": {"minecraft": "~1.19"}})),
    );
    r.put("fine.jar", fabric("fine", json!({})));
    let list = r.mods.list(&r.id).unwrap();
    let level = |p: &str| {
        list["mods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["path"] == p)
            .unwrap()["level"]
            .clone()
    };
    assert_eq!(level("mods/old.jar"), "red");
    assert_eq!(level("mods/fine.jar"), "");
}

// ---- test_repair_crash_security.py: the security helpers, ranges and hostile jars, matched case by case ----

fn deflated(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in files {
        z.start_file(
            *n,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn risky_jvm_args() {
    let out = vx_core::security::risky_jvm_args([
        "-Xmx2G",
        "-javaagent:a.jar",
        "-Dlog4j.configurationFile=http://x/y.xml",
        "-XX:+UseG1GC",
    ]);
    let mut args: Vec<&str> = out.iter().map(|o| o["arg"].as_str().unwrap()).collect();
    args.sort();
    assert_eq!(
        args,
        [
            "-Dlog4j.configurationFile=http://x/y.xml",
            "-javaagent:a.jar"
        ]
    );
    assert!(out
        .iter()
        .all(|o| ["red", "amber"].contains(&o["level"].as_str().unwrap())
            && !o["reason"].as_str().unwrap().is_empty()));
}

#[test]
fn safe_join_refuses_escapes() {
    let d = tempfile::tempdir().unwrap();
    for bad in ["../x", "/etc/passwd", "a/../../b", "C:/x", "..\\x"] {
        assert_eq!(
            vx_core::security::safe_join(d.path(), bad)
                .unwrap_err()
                .code,
            "validation",
            "{bad}"
        );
    }
    assert_eq!(
        vx_core::security::safe_join(d.path(), "a/b.txt").unwrap(),
        vx_core::security::resolve(d.path()).join("a").join("b.txt")
    );
}

#[test]
fn open_jar_refuses_huge_and_corrupt_archives() {
    let d = tempfile::tempdir().unwrap();
    let mut bad = b"PK\x05\x06".to_vec();
    bad.extend([0xff; 18]);
    std::fs::write(d.path().join("bad.jar"), bad).unwrap();
    assert!(vx_core::security::open_jar(&d.path().join("bad.jar")).is_err());
    // an end record that claims 60000 entries of 1000 bytes each
    let mut eocd = b"PK\x05\x06".to_vec();
    for v in [0u16, 0, 60000, 60000] {
        eocd.extend(v.to_le_bytes());
    }
    eocd.extend(1000u32.to_le_bytes());
    eocd.extend(0u32.to_le_bytes());
    eocd.extend(0u16.to_le_bytes());
    std::fs::write(d.path().join("many.jar"), eocd).unwrap();
    assert!(vx_core::security::open_jar(&d.path().join("many.jar")).is_err());
    std::fs::write(d.path().join("x.jar"), b"").unwrap();
    assert!(vx_core::security::open_jar(&d.path().join("x.jar")).is_err());
}

#[test]
fn malicious_jar_is_read_safely() {
    // a bomb member, traversal names and a nested jar full of junk: metadata is still read, nothing is extracted
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("evil.jar");
    let manifest = json!({"schemaVersion": 1, "id": "evil", "version": "1"})
        .to_string()
        .into_bytes();
    std::fs::write(
        &p,
        deflated(&[
            ("fabric.mod.json", manifest),
            ("../../escape.txt", b"x".to_vec()),
            ("/abs/evil.class", b"x".to_vec()),
            ("bomb.bin", vec![0u8; 64 * 1024 * 1024]),
            ("META-INF/jars/nested.jar", b"not a jar at all".to_vec()),
        ]),
    )
    .unwrap();
    let t = std::time::Instant::now();
    let meta = vx_content::mods::meta::read_mod(&p);
    assert!(
        t.elapsed().as_secs() < 3 && meta["variants"]["fabric"]["id"] == "evil",
        "{meta}"
    );
    assert!(
        !d.path().parent().unwrap().join("escape.txt").exists()
            && !d.path().join("escape.txt").exists()
    );
}

#[test]
fn a_malicious_jar_in_an_instance_does_not_break_the_check() {
    let r = rig();
    r.put(
        "evil.jar",
        deflated(&[
            ("fabric.mod.json", vec![b'{'; 100000]),
            ("../x", b"x".to_vec()),
        ]),
    );
    r.put("ok.jar", fabric("ok", json!({})));
    assert_eq!(r.check()["mods"], 2);
}

#[test]
fn semver() {
    use vx_health::ranges::semver_match;
    let cases: Vec<(Value, &str, Option<bool>)> = vec![
        (json!(">=1.21"), "1.21.1", Some(true)),
        (json!("~1.20"), "1.21", Some(false)),
        (json!("1.21.x"), "1.21.4", Some(true)),
        (json!("^1.2"), "2.0", Some(false)),
        (json!([">=2", "1.x"]), "1.5", Some(true)),
        (json!(">=1.0"), "24w14a", None),
        (json!("${v}"), "1.21", None),
        (json!(">=1 <2"), "1.5", Some(true)),
    ];
    for (spec, v, want) in cases {
        assert_eq!(semver_match(&spec, &json!(v)), want, "{spec} {v}");
    }
}

#[test]
fn maven() {
    use vx_health::ranges::{matches, maven_match};
    let cases: Vec<(&str, &str, Option<bool>)> = vec![
        ("[47,)", "47.2.0", Some(true)),
        ("[1.20.1,1.21)", "1.21", Some(false)),
        ("[1.2.3]", "1.2.3", Some(true)),
        ("(,2.0]", "2.0", Some(true)),
        ("[1,2),[5,)", "3", Some(false)),
        ("[a,)", "1", None),
    ];
    for (spec, v, want) in cases {
        assert_eq!(maven_match(&json!(spec), &json!(v)), want, "{spec} {v}");
        assert_eq!(
            matches("forge", &json!(spec), &json!(v)),
            want,
            "{spec} {v}"
        );
    }
}
