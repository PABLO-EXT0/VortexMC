//! tests/test_horizon_mods_safety.py: Horizon Safe mode, .hpack review and export, health rules with their fixes, the
//! trust gate, config files.

mod hz;

use hz::{err, ok, wait, A, MIX};
use serde_json::{json, Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_game::launch::launcher::SafeRun;
use vx_horizon::compat::check;
use vx_horizon::store::{read_enabled, set_enabled};

fn names(set: &std::collections::BTreeSet<String>) -> Vec<String> {
    set.iter().cloned().collect()
}

fn instance(h: &hz::Hz, iid: &str) -> Value {
    h.app.launch.instances.get(iid).unwrap()
}

// --- Safe mode ---
#[test]
fn safe_mode_restores_after_the_run_and_after_a_crash() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let store = h.store(&iid);
    let text = store.game_dir.join("horizon-mods.txt");
    std::fs::write(
        &text,
        format!("keep:me\n{}", std::fs::read_to_string(&text).unwrap()),
    )
    .unwrap();
    let safe = &h.app.safe_mode;
    assert_eq!(safe.begin(&iid).unwrap(), json!({"disabled": 1}));
    assert!(safe.active(&iid));
    assert!(
        read_enabled(&store.game_dir).is_empty()
            && std::fs::read_to_string(&text).unwrap().contains("keep:me")
    );
    assert!(h
        .native()
        .client_for(&instance(&h, &iid))
        .unwrap()
        .is_none()); // plays the plain base build
    assert_eq!(
        h.app.horizon.mods.rows(&instance(&h, &iid), &store)[0]["id"],
        "aaa"
    ); // files untouched
    safe.begin(&iid).unwrap(); // twice: nothing is lost
    safe.recover_all(); // as after a launcher crash
    assert!(!safe.active(&iid));
    assert_eq!(names(&read_enabled(&store.game_dir)), vec!["aaa"]);
    assert!(std::fs::read_to_string(&text).unwrap().contains("keep:me"));
}

#[test]
fn safe_mode_record_is_not_trusted() {
    let h = hz!();
    let iid = h.make("H");
    let safe = &h.app.safe_mode;
    std::fs::write(
        safe.record(&iid).unwrap(),
        json!({"horizon": true, "mods": ["ok_mod", "../evil", 5]}).to_string(),
    )
    .unwrap();
    assert_eq!(safe.restore(&iid), 1);
    assert_eq!(
        names(&read_enabled(&h.store(&iid).game_dir)),
        vec!["ok_mod"]
    );
}

// --- .hpack ---
fn pack_file(path: &Path, mods: &[(&str, &str, &str)], extra: &[(&str, &[u8])]) -> PathBuf {
    let mut lines = vec![
        "format = 1".to_string(),
        "id = \"cozy\"".into(),
        "name = \"Cozy\"".into(),
        "version = \"1.0.0\"".into(),
        "game = \"26.3\"".into(),
        String::new(),
    ];
    for (id, v, sha) in mods {
        lines.extend([
            "[[mods]]".to_string(),
            format!("id = \"{id}\""),
            format!("version = \"{v}\""),
            format!("sha256 = \"{sha}\""),
            String::new(),
        ]);
    }
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    w.start_file(
        "horizon-modpack.toml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    w.write_all(lines.join("\n").as_bytes()).unwrap();
    for (name, body) in extra {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap();
    path.to_path_buf()
}

#[test]
fn pack_review_then_install() {
    let h = hz!();
    let iid = h.make("H");
    let m =
        h.fx.hnmod(&h.tmp().join("a.hnmod"), json!({"mod_id": "aaa"}));
    let (entry, files) = h.project("aaa", &[("1.0.0", &m)]);
    h.index(json!([entry]), json!([]));
    h.fake_fetch(files);
    let sha = entry["versions"][0]["file"]["sha256"]
        .as_str()
        .unwrap()
        .to_string();
    let zeros = "0".repeat(64);
    let raw = std::fs::read(pack_file(
        &h.tmp().join("cozy.hpack"),
        &[("aaa", "1.0.0", &sha), ("gone", "1", &zeros)],
        &[("overrides/options.txt", b"fov:90\n")],
    ))
    .unwrap();
    let review = ok(
        &h.app,
        "horizon_native_add_dropped",
        json!([iid, "cozy.hpack", hz::b64(&raw)]),
    )["review"]
        .clone();
    assert!(h.store(&iid).rows().is_empty()); // nothing happened yet
    assert_eq!(
        (
            review["files"].clone(),
            review["skipped"][0]["title"].clone(),
            review["program_count"].clone()
        ),
        (json!(1), json!("gone"), json!(0))
    );
    assert!(review["problems"][0]["message"]
        .as_str()
        .unwrap()
        .contains("native"));
    assert_eq!(review["hosts"], json!(["github.com"]));
    err(
        &h.app,
        "horizon_pack_install",
        json!([iid, review["handle"], false]),
    );
    err(
        &h.app,
        "horizon_pack_install",
        json!([h.make("Other"), review["handle"], true]),
    ); // a handle is for one instance
       // the missing mod stops all of it
    assert_eq!(
        wait(
            &h.app,
            &ok(
                &h.app,
                "horizon_pack_install",
                json!([iid, review["handle"], true])
            )
        )
        .state(),
        "error"
    );
    assert!(h.store(&iid).rows().is_empty());
}

#[test]
fn pack_with_a_forbidden_override_is_refused() {
    let h = hz!();
    let iid = h.make("H");
    let raw = std::fs::read(pack_file(
        &h.tmp().join("bad.hpack"),
        &[],
        &[("overrides/game.exe", b"MZ")],
    ))
    .unwrap();
    err(
        &h.app,
        "horizon_native_add_dropped",
        json!([iid, "bad.hpack", hz::b64(&raw)]),
    );
}

#[test]
fn export_lists_only_registry_files_and_reads_back() {
    let h = hz!();
    let iid = h.make("H");
    h.published(&iid, "zoom");
    h.add_mod(&iid, "handmade", json!({"mixins": MIX}));
    let plan = ok(&h.app, "horizon_pack_export_plan", json!([iid]));
    let idsof = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(idsof(&plan["mods"]), vec![json!("zoom")]);
    assert_eq!(idsof(&plan["left_out"]), vec![json!("handmade")]);
    std::fs::write(h.store(&iid).game_dir.join("options.txt"), "fov:90\n").unwrap();
    let done = ok(&h.app, "horizon_pack_export", json!([iid, "1.0.0", true]));
    let path = h
        .app
        .ctx
        .paths
        .exports_dir()
        .join(done["file"].as_str().unwrap());
    let z = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
    assert!(z.file_names().any(|n| n == "overrides/options.txt"));
    assert_eq!(done["left_out"], json!(["handmade"]));
    err(&h.app, "horizon_pack_export", json!([iid, "../x", false]));
}

// --- health ---
fn findings(h: &hz::Hz, iid: &str) -> Map<String, Value> {
    ok(&h.app, "check_health", json!([iid]))["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["rule_id"].as_str().unwrap().to_string(), f.clone()))
        .collect()
}

#[test]
fn stale_build_is_red_and_its_fix_cannot_build() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let stale = findings(&h, &iid)["horizon_stale_build"].clone();
    assert_eq!(
        (stale["severity"].clone(), stale["fixes"][0]["type"].clone()),
        (json!("red"), json!("horizon_prepare"))
    );
    let res = ok(&h.app, "fix_health_issue", json!([iid, stale["id"], 0]));
    assert!(res["route"].as_str().unwrap().ends_with("tab=mods"));
    assert!(h.versions().is_empty());
}

#[test]
fn launch_is_gated_for_horizon() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    ok(&h.app, "add_offline_account", json!(["Pablo"]));
    let e = err(&h.app, "launch_instance", json!([iid]));
    assert_eq!(e["code"], "launch_blocked", "{e}");
    assert_eq!(e["details"]["type"], "horizon");
}

#[test]
fn unsigned_native_and_its_fix_with_undo() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let f = findings(&h, &iid)["horizon_unsigned_native"].clone();
    assert_eq!(f["severity"], "amber");
    let res = ok(&h.app, "fix_health_issue", json!([iid, f["id"], 0]));
    assert!(read_enabled(&h.store(&iid).game_dir).is_empty());
    assert_eq!(res["undo"]["kind"], "horizon_on");
}

#[test]
fn commit_mismatch_offers_turning_the_smaller_group_off() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({"horizon": A}));
    h.add_mod(&iid, "bbb", json!({"horizon": A}));
    h.add_mod(&iid, "ccc", json!({"horizon": "c".repeat(40)}));
    let f = findings(&h, &iid)["horizon_native_commits"].clone();
    ok(&h.app, "fix_health_issue", json!([iid, f["id"], 0]));
    assert_eq!(
        names(&read_enabled(&h.store(&iid).game_dir)),
        vec!["aaa", "bbb"]
    );
}

#[test]
fn duplicate_ids_are_found_and_the_spare_goes_to_the_trash() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let game = h.store(&iid).game_dir;
    std::fs::copy(
        game.join("horizon-native-mods/aaa.hnmod"),
        game.join("horizon-native-mods/copy.hnmod"),
    )
    .unwrap();
    let f = findings(&h, &iid)["horizon_duplicate_id"].clone();
    ok(&h.app, "fix_health_issue", json!([iid, f["id"], 0]));
    assert!(
        !game.join("horizon-native-mods/copy.hnmod").exists()
            && game.join("horizon-native-mods/aaa.hnmod").exists()
    );
}

#[test]
fn missing_pack_member_is_found() {
    let h = hz!();
    let iid = h.make("H");
    let folder = h.store(&iid).game_dir.join("horizon-packs");
    std::fs::create_dir_all(&folder).unwrap();
    pack_file(
        &folder.join("cozy.hpack"),
        &[("gone", "1", &"0".repeat(64))],
        &[],
    );
    let f = findings(&h, &iid)["horizon_missing_dep"].clone();
    assert_eq!(
        (f["fixes"][0]["projects"].clone(), f["severity"].clone()),
        (json!(["gone"]), json!("amber"))
    );
}

#[test]
fn wrong_game_and_mod_api() {
    assert_eq!(
        check(
            &json!({"kind": "native", "game": "1.21"}),
            "26.3",
            "",
            false
        )["state"],
        "bad"
    );
    assert_eq!(
        check(&json!({"kind": "content", "api": "9.9"}), "26.3", "", false)["state"],
        "warn"
    );
    assert_eq!(
        check(
            &json!({"kind": "content", "capabilities": ["chat"]}),
            "26.3",
            "",
            false
        )["state"],
        "bad"
    );
    assert_eq!(
        check(
            &json!({"kind": "native", "horizon": "a".repeat(40)}),
            "26.3",
            "abc1234",
            true
        )["state"],
        "bad"
    );
    assert_eq!(
        check(
            &json!({"kind": "native", "horizon": "a".repeat(40), "hooks": 3}),
            "26.3",
            "",
            false
        )["state"],
        "ok"
    );
}

#[test]
fn taken_down_mod_is_red() {
    let h = hz!();
    let iid = h.make("H");
    let entry = h.published(&iid, "zoom");
    let sha = h.store(&iid).rows()[0]["sha256"].clone();
    h.index(
        json!([entry]),
        json!([{"id": "zoom", "sha256": sha, "reason": "Bad."}]),
    );
    assert_eq!(findings(&h, &iid)["horizon_mod_revoked"]["severity"], "red");
}

// --- trust gate ---
#[test]
fn no_bridge_path_builds_without_the_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    err(&h.app, "horizon_native_build", json!([iid, "made-up"]));
    let data = ok(&h.app, "horizon_native_review", json!([iid]));
    err(
        &h.app,
        "horizon_native_confirm",
        json!([data["review_id"], data["fingerprint"], "true"]),
    );
    h.add_mod(&iid, "bbb", json!({})); // a set change after the yes needs a new yes
    let data = ok(&h.app, "horizon_native_review", json!([iid]));
    let token = ok(
        &h.app,
        "horizon_native_confirm",
        json!([data["review_id"], data["fingerprint"], true]),
    );
    h.add_mod(&iid, "ccc", json!({}));
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([iid, token]))["code"],
        "trust_required"
    );
    assert!(h.versions().is_empty());
}

#[test]
fn set_switch_voids_a_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    h.add_mod(&iid, "bbb", json!({}));
    let saved = ok(&h.app, "horizon_set_save", json!([iid, "Two"]));
    let data = ok(&h.app, "horizon_native_review", json!([iid]));
    let token = ok(
        &h.app,
        "horizon_native_confirm",
        json!([data["review_id"], data["fingerprint"], true]),
    );
    set_enabled(&h.store(&iid).game_dir, "bbb", false).unwrap();
    ok(&h.app, "horizon_set_switch", json!([iid, saved["id"]]));
    set_enabled(&h.store(&iid).game_dir, "aaa", false).unwrap();
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([iid, token]))["code"],
        "trust_required"
    );
}

/// The registry, mods, sets, packs and config handlers never reach the builder or the gate: only
/// `horizon_native_build` starts a compile (the Python test reads api_horizon_mods.py; here the bridge's source).
#[test]
fn the_new_bridge_module_never_touches_the_builder() {
    let text = std::fs::read_to_string(
        vx_core::testing::repo_root().join("crates/vx-horizon/src/bridge.rs"),
    )
    .unwrap();
    let start = text.find("// --- api_horizon_mods.py ---").unwrap();
    let end = text.find("// --- api_horizon_native.py ---").unwrap();
    let code = &text[start..end];
    assert!(!code.contains("builder") && !code.contains("gate") && !code.contains("native.start("));
}

// --- config files ---
fn conf(h: &hz::Hz) -> (String, PathBuf) {
    let iid = h.make("H");
    let folder = h
        .app
        .launch
        .instances
        .game_dir(&iid)
        .unwrap()
        .join("config");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.json"), "{\"x\": 1}\n").unwrap();
    (iid, folder)
}

#[test]
fn config_edit_backup_undo() {
    let h = hz!();
    let (iid, folder) = conf(&h);
    let listed = ok(&h.app, "horizon_configs", json!([iid]));
    assert_eq!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["file"].clone())
            .collect::<Vec<_>>(),
        vec![json!("a.json")]
    );
    let doc = ok(&h.app, "horizon_config_read", json!([iid, "a.json"]));
    let done = ok(
        &h.app,
        "horizon_config_write",
        json!([iid, "a.json", "{\"x\": 2}\n", doc["sha"]]),
    );
    assert!(std::fs::read_to_string(folder.join("a.json"))
        .unwrap()
        .contains('2'));
    err(
        &h.app,
        "horizon_config_write",
        json!([iid, "a.json", "stale", doc["sha"]]),
    ); // changed since it was opened
    ok(
        &h.app,
        "horizon_config_undo",
        json!([iid, "a.json", done["backup"]]),
    );
    assert!(std::fs::read_to_string(folder.join("a.json"))
        .unwrap()
        .contains('1'));
}

#[test]
fn config_paths_are_refused() {
    let h = hz!();
    let (iid, _) = conf(&h);
    for b in [
        json!("../instance.json"),
        json!("/etc/passwd"),
        json!("a\\b.json"),
        json!("x.exe"),
        json!(".hidden.json"),
        json!("a/b/c/d/e.json"),
        json!(5),
        Value::Null,
    ] {
        err(&h.app, "horizon_config_read", json!([iid, b]));
        err(&h.app, "horizon_config_write", json!([iid, b, "x", "y"]));
    }
}

#[test]
fn config_caps() {
    let h = hz!();
    let (iid, folder) = conf(&h);
    std::fs::write(folder.join("big.json"), vec![b'x'; 300000]).unwrap();
    std::fs::write(folder.join("bin.json"), b"\xff\xfe\x00").unwrap();
    let rows: Map<String, Value> = ok(&h.app, "horizon_configs", json!([iid]))
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["file"].as_str().unwrap().to_string(), c.clone()))
        .collect();
    assert_eq!(rows["big.json"]["editable"], false);
    err(&h.app, "horizon_config_read", json!([iid, "big.json"]));
    err(&h.app, "horizon_config_read", json!([iid, "bin.json"]));
    let doc = ok(&h.app, "horizon_config_read", json!([iid, "a.json"]));
    err(
        &h.app,
        "horizon_config_write",
        json!([iid, "a.json", "x".repeat(300000), doc["sha"]]),
    );
    err(
        &h.app,
        "horizon_config_write",
        json!([iid, "a.json", "a\u{0}b", doc["sha"]]),
    );
}

#[test]
fn config_refused_while_running() {
    let h = hz!();
    let (iid, folder) = conf(&h);
    let doc = ok(&h.app, "horizon_config_read", json!([iid, "a.json"]));
    // the game running: the config service asks the launcher, so the check is the service's own
    let cfg = vx_horizon::config::HorizonConfig {
        instances: h.app.launch.instances.clone(),
        is_active: Arc::new(|_| true),
    };
    let e = cfg
        .write(&iid, &json!("a.json"), &json!("{}"), &doc["sha"])
        .unwrap_err();
    assert!(e.code == "validation" && e.message.contains("Stop the game"));
    assert!(std::fs::read_to_string(folder.join("a.json"))
        .unwrap()
        .contains('1'));
}

// --- odds and ends ---
#[test]
fn a_dropped_jar_explains_itself() {
    let h = hz!();
    let iid = h.make("H");
    let e = err(
        &h.app,
        "horizon_native_add_dropped",
        json!([iid, "sodium.jar", "AAAA"]),
    );
    assert!(e["message"]
        .as_str()
        .unwrap()
        .contains("Java mods do not run"));
}

#[test]
fn rows_carry_what_the_tab_shows() {
    let h = hz!();
    let iid = h.make("H");
    h.published(&iid, "zoom");
    let view = ok(&h.app, "horizon_native_view", json!([iid]));
    let row = &view["mods"][0];
    assert_eq!(
        (
            row["update"]["version"].clone(),
            row["compat"]["state"].clone(),
            row["listed"].clone()
        ),
        (json!("2.0.0"), json!("ok"), json!(true))
    );
    assert!(row["size"].as_u64().unwrap() > 0);
    assert_eq!(view["history"], json!([]));
}

#[test]
fn removal_is_audited_and_undoable() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let item = ok(
        &h.app,
        "horizon_native_remove",
        json!([iid, "horizon-native-mods/aaa.hnmod"]),
    );
    ok(&h.app, "restore_trash", json!([item["id"]]));
    assert!(h
        .store(&iid)
        .game_dir
        .join("horizon-native-mods/aaa.hnmod")
        .is_file());
    assert!(h
        .app
        .audit
        .tail(20)
        .iter()
        .any(|r| r["action"] == "horizon_mod_removed"));
}

#[test]
fn safe_mode_starts_even_with_a_stale_build() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    // no refusal, though the mod was never built
    h.app
        .horizon
        .horizon
        .require_prepared(&instance(&h, &iid), true)
        .unwrap();
}
