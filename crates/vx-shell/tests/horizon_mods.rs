//! tests/test_horizon_mods.py: horizon-mods.txt round trip, hostile registry data, installs, updates and rollback, sets
//! and cache keys. No bridge path reaches a build without the trust gate.

mod hz;

use hz::{err, ok, url, wait, MIX};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use vx_horizon::browser::{blocked, clean, image_url};
use vx_horizon::store::{read_enabled, set_enabled, set_many};

fn ids(v: &Value) -> Vec<Value> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|h| h["id"].clone())
        .collect()
}

fn names(set: &std::collections::BTreeSet<String>) -> Vec<String> {
    set.iter().cloned().collect()
}

// --- horizon-mods.txt ---
#[test]
fn mods_list_keeps_unknown_lines() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("horizon-mods.txt"),
        "# a comment\nsomething.else:42\nmod.a:true\nmod.b:false\n\nmod.c:true\nweird line\n",
    )
    .unwrap();
    set_enabled(p, "a", false).unwrap();
    set_enabled(p, "d", true).unwrap();
    set_many(
        p,
        &BTreeMap::from([("c".to_string(), false), ("e".to_string(), true)]),
    )
    .unwrap();
    let text = std::fs::read_to_string(p.join("horizon-mods.txt")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(&lines[..2], &["# a comment", "something.else:42"]);
    assert!(lines.contains(&"weird line") && lines.contains(&"mod.b:false") && lines.contains(&""));
    assert_eq!(names(&read_enabled(p)), vec!["d", "e"]);
}

#[test]
fn set_many_refuses_a_bad_id() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        set_many(d.path(), &BTreeMap::from([("../x".to_string(), true)]))
            .unwrap_err()
            .code,
        "validation"
    );
}

// --- hostile registry data ---
#[test]
fn text_and_urls_are_cleaned() {
    assert_eq!(clean(&json!("a\u{0}b\u{202e}c"), 10), "abc");
    assert_eq!(clean(&json!(5), 10), "");
    assert_eq!(clean(&json!("x".repeat(99)), 10).len(), 10);
    assert!(!image_url(&json!(
        "https://horizon-rust.github.io/horizon-mods/icons/a.png"
    ))
    .is_empty());
    for b in [
        json!("http://horizon-rust.github.io/a.png"),
        json!("https://evil.example/a.png"),
        json!("javascript:alert(1)"),
        json!("https://horizon-rust.github.io:8443/a"),
        json!("https://u@horizon-rust.github.io/a"),
        json!(5),
        json!(format!("https://{}", "a".repeat(600))),
    ] {
        assert_eq!(image_url(&b), "", "{b}");
    }
}

#[test]
fn search_and_detail_survive_a_hostile_index() {
    let h = hz!();
    let iid = h.make("H");
    let mut good = h.fx.registry_entry(
        &h.fx.hnmod(&h.tmp().join("z.hnmod"), json!({})),
        "zoom",
        &url("zoom", "1.0.0"),
        json!({}),
    );
    for (k, v) in [
        (
            "name",
            json!(format!("<img src=x onerror=alert(1)>{}", "x".repeat(500))),
        ),
        ("summary", json!("\u{202e}<script>")),
        ("description", json!("y".repeat(50000))),
        ("icon", json!("https://evil.example/i.png")),
        ("categories", json!(["a", 5])),
        ("tags", json!("nope")),
        ("screenshots", json!(vec!["javascript:alert(1)"; 20])),
        ("authors", json!(vec!["<b>"; 200])),
    ] {
        good[k] = v;
    }
    h.index(json!([good, "not a dict", {"id": "../../etc", "kind": "mod", "versions": []}, {"id": "noversions", "kind": "mod", "versions": "x"},
                   {"id": "other", "kind": "world", "versions": [{"file": {}}]}]), json!([]));
    let res = ok(
        &h.app,
        "horizon_registry_search",
        json!([iid, "", "", "", "downloads"]),
    );
    assert_eq!(ids(&res["hits"]), vec![json!("zoom")]);
    let hit = &res["hits"][0];
    assert_eq!(hit["icon"], "");
    assert!(
        hit["title"].as_str().unwrap().chars().count() <= 120
            && !hit["summary"].as_str().unwrap().contains('\u{202e}')
    );
    assert_eq!(hit["categories"], json!(["a"]));
    let detail = ok(&h.app, "horizon_registry_project", json!([iid, "zoom"]));
    assert_eq!(
        detail["description"].as_str().unwrap().chars().count(),
        20000
    );
    assert_eq!(
        (detail["screenshots"].clone(), detail["tags"].clone()),
        (json!([]), json!([]))
    );
    err(
        &h.app,
        "horizon_registry_project",
        json!([iid, "../../etc"]),
    );
}

#[test]
fn traversal_in_a_file_name_is_refused() {
    let h = hz!();
    let iid = h.make("H");
    let mut entry = h.fx.registry_entry(
        &h.fx.hnmod(&h.tmp().join("z.hnmod"), json!({})),
        "zoom",
        &url("zoom", "1.0.0"),
        json!({}),
    );
    entry["versions"][0]["file"]["name"] = json!("../../evil.hnmod");
    h.index(json!([entry]), json!([]));
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_registry_install", json!([iid, ["zoom"]]))
        )
        .state(),
        "error"
    );
    assert!(h.store(&iid).rows().is_empty());
}

#[test]
fn a_project_with_code_is_shown_but_not_offered() {
    assert!(!blocked(
        &json!({"kind": "mod"}),
        &json!({"capabilities": ["game-read", "chat"]})
    )
    .is_empty());
    assert!(blocked(
        &json!({"kind": "mod"}),
        &json!({"capabilities": ["registries"]})
    )
    .is_empty());
    assert!(!blocked(&json!({"kind": "datapack"}), &json!({})).is_empty());
}

#[test]
fn filters_and_sort() {
    let h = hz!();
    let iid = h.make("H");
    let mut a = h.fx.registry_entry(
        &h.fx
            .hnmod(&h.tmp().join("a.hnmod"), json!({"mod_id": "aaa"})),
        "aaa",
        &url("aaa", "1.0.0"),
        json!({}),
    );
    let mut b = h.fx.registry_entry(
        &h.fx
            .hnmod(&h.tmp().join("b.hnmod"), json!({"mod_id": "bbb"})),
        "bbb",
        &url("bbb", "1.0.0"),
        json!({}),
    );
    a["name"] = json!("Alpha");
    a["categories"] = json!(["utility"]);
    a["downloads"] = json!(1);
    b["name"] = json!("Beta");
    b["categories"] = json!(["food"]);
    b["downloads"] = json!(9);
    h.index(json!([a, b]), json!([]));
    assert_eq!(
        ids(&ok(
            &h.app,
            "horizon_registry_search",
            json!([iid, "", "", "", "downloads"])
        )["hits"]),
        vec![json!("bbb"), json!("aaa")]
    );
    assert_eq!(
        ids(&ok(
            &h.app,
            "horizon_registry_search",
            json!([iid, "", "", "", "name"])
        )["hits"]),
        vec![json!("aaa"), json!("bbb")]
    );
    let got = ok(
        &h.app,
        "horizon_registry_search",
        json!([iid, "", "", "food", "name"]),
    );
    assert_eq!(ids(&got["hits"]), vec![json!("bbb")]);
    assert_eq!(got["categories"], json!(["food", "utility"]));
    err(
        &h.app,
        "horizon_registry_search",
        json!([iid, "", "bad", "", "name"]),
    );
    err(
        &h.app,
        "horizon_registry_search",
        json!([iid, "", "", "", "bad"]),
    );
}

// --- installs and the one prepare run ---
#[cfg(unix)]
#[test]
fn batch_install_builds_nothing_and_asks_for_one_prepare() {
    let h = hz!();
    let iid = h.make("H");
    let a =
        h.fx.hnmod(&h.tmp().join("a.hnmod"), json!({"mod_id": "aaa"}));
    let b =
        h.fx.hnmod(&h.tmp().join("b.hnmod"), json!({"mod_id": "bbb"}));
    let (pa, mut fa) = h.project("aaa", &[("1.0.0", &a)]);
    let (pb, fb) = h.project("bbb", &[("1.0.0", &b)]);
    h.index(json!([pa, pb]), json!([]));
    fa.extend(fb);
    h.fake_fetch(fa);
    let done = wait(
        &h.app,
        &ok(
            &h.app,
            "horizon_registry_install",
            json!([iid, ["aaa", "bbb"]]),
        ),
    );
    assert_eq!(done.state(), "done", "{:?}", done.to_value());
    let r = done.result().unwrap();
    assert_eq!(
        (r["natives"].clone(), r["ready"].clone()),
        (json!(2), json!(false))
    );
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "not_built"
    );
    assert!(h.versions().is_empty());
    let review = ok(&h.app, "horizon_native_review", json!([iid]));
    let mut got: Vec<Value> = ids(&review["mods"]);
    got.sort_by_key(|v| v.to_string());
    assert_eq!(got, vec![json!("aaa"), json!("bbb")]); // one review, one run, both mods
    assert_eq!(h.build(&iid).state(), "done");
}

#[test]
fn a_pack_cannot_skip_its_review() {
    let h = hz!();
    let iid = h.make("H");
    h.index(json!([{"id": "cozy", "kind": "modpack", "versions": [{"version": "1", "file": {"name": "x.hpack"}}]}]), json!([]));
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_registry_install", json!([iid, ["cozy"]]))
        )
        .state(),
        "error"
    );
}

// --- updates and rollback ---
#[test]
fn update_keeps_a_rollback_and_the_old_state() {
    let h = hz!();
    let iid = h.make("H");
    h.published(&iid, "zoom");
    let store = h.store(&iid);
    set_enabled(&store.game_dir, "zoom", false).unwrap();
    let old_sha = store.rows()[0]["sha256"].clone();
    let updates = ok(&h.app, "horizon_check_updates", json!([iid]))["updates"].clone();
    assert_eq!(
        updates
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["version"].clone())
            .collect::<Vec<_>>(),
        vec![json!("2.0.0")]
    );
    assert_eq!(updates[0]["from"], "1.0.0");
    let done = wait(
        &h.app,
        &ok(&h.app, "horizon_update_mods", json!([iid, null])),
    );
    assert_eq!(done.state(), "done", "{:?}", done.to_value());
    let row = store.rows()[0].clone();
    assert_eq!(
        (row["version"].clone(), row["enabled"].clone()),
        (json!("2.0.0"), json!(false))
    );
    let change = done.result().unwrap()["change_id"].clone();
    ok(&h.app, "horizon_rollback_mods", json!([iid, change]));
    let row = store.rows()[0].clone();
    assert_eq!(
        (
            row["version"].clone(),
            row["sha256"].clone(),
            row["enabled"].clone()
        ),
        (json!("1.0.0"), old_sha, json!(false))
    );
    err(&h.app, "horizon_rollback_mods", json!([iid, change]));
}

#[test]
fn a_bad_download_leaves_everything_as_it_was() {
    let h = hz!();
    let iid = h.make("H");
    let mut entry = h.published(&iid, "zoom");
    entry["versions"][0]["file"]["size"] = json!(1); // the check after download fails
    h.index(json!([entry]), json!([]));
    let before = h.store(&iid).rows()[0].clone();
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_update_mods", json!([iid, null]))
        )
        .state(),
        "error"
    );
    assert_eq!(h.store(&iid).rows()[0]["sha256"], before["sha256"]);
    assert!(h.app.horizon.mods.history.list(&iid).is_empty());
}

#[test]
fn never_a_downgrade() {
    let h = hz!();
    let iid = h.make("H");
    let old =
        h.fx.hnmod(&h.tmp().join("o.hnmod"), json!({"version": "1.0.0"}));
    let new =
        h.fx.hnmod(&h.tmp().join("n.hnmod"), json!({"version": "2.0.0"}));
    let (entry, files) = h.project("zoom", &[("2.0.0", &new), ("1.0.0", &old)]);
    h.index(json!([entry]), json!([]));
    h.fake_fetch(files);
    h.store(&iid)
        .add(&new, &json!({"source": "registry"}), "")
        .unwrap();
    assert_eq!(
        ok(&h.app, "horizon_check_updates", json!([iid]))["updates"],
        json!([])
    );
}

#[test]
fn a_changed_key_blocks_the_update() {
    let h = hz!();
    let iid = h.make("H");
    let mut entry = h.published(&iid, "zoom");
    h.store(&iid)
        .note_source(
            "horizon-native-mods/zoom.hnmod",
            json!({"source": "registry", "key": "RWOLDKEY"}),
        )
        .unwrap();
    entry["key"] = json!("RWNEWKEY");
    h.index(json!([entry]), json!([]));
    assert!(
        ok(&h.app, "horizon_check_updates", json!([iid]))["updates"][0]["blocked"]
            .as_str()
            .unwrap()
            .contains("key")
    );
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_update_mods", json!([iid, null]))
        )
        .state(),
        "error"
    );
}

#[test]
fn a_local_file_with_a_listed_id_is_not_replaced() {
    let h = hz!();
    let iid = h.make("H");
    h.published(&iid, "zoom");
    let other = h.fx.hnmod(
        &h.tmp().join("local.hnmod"),
        json!({"version": "0.5.0", "mixins": MIX}),
    );
    std::fs::write(
        h.store(&iid)
            .game_dir
            .join("horizon-native-mods/zoom.hnmod"),
        std::fs::read(other).unwrap(),
    )
    .unwrap();
    assert_eq!(
        ok(&h.app, "horizon_check_updates", json!([iid]))["updates"],
        json!([])
    );
}

#[test]
fn rollback_refuses_a_path_outside_the_mod_folders() {
    let h = hz!();
    let iid = h.make("H");
    let folder = h
        .app
        .horizon
        .mods
        .history
        .root(&iid)
        .unwrap()
        .join("1-abcd");
    std::fs::create_dir_all(folder.join("files")).unwrap();
    std::fs::write(folder.join("files/0"), b"x").unwrap();
    std::fs::write(
        folder.join("manifest.json"),
        json!({"id": "1-abcd", "saved": [{"file": "../instance.json", "n": 0}], "added": []})
            .to_string(),
    )
    .unwrap();
    err(&h.app, "horizon_rollback_mods", json!([iid, "1-abcd"]));
    err(&h.app, "horizon_rollback_mods", json!([iid, "../.."]));
}

// --- sets ---
#[cfg(unix)]
#[test]
fn sets_switch_and_reuse_a_build() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    h.add_mod(&iid, "bbb", json!({}));
    assert_eq!(h.build(&iid).state(), "done");
    let first = h.versions();
    let saved = ok(&h.app, "horizon_set_save", json!([iid, "Both"]));
    assert_eq!(saved["mods"], json!(["aaa", "bbb"]));
    let gone = ok(&h.app, "horizon_set_switch", json!([iid, "vanilla"]));
    assert_eq!(gone["built"], true);
    assert!(read_enabled(&h.store(&iid).game_dir).is_empty());
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "plain"
    );
    let back = ok(&h.app, "horizon_set_switch", json!([iid, saved["id"]]));
    assert_eq!(back["built"], true);
    assert_eq!(h.versions(), first);
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "up_to_date"
    ); // no compile, same cache key
    let listed = ok(&h.app, "horizon_sets", json!([iid]));
    assert_eq!(listed["sets"][0]["builtin"], true);
    assert_eq!(
        listed["sets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == saved["id"])
            .unwrap()["active"],
        true
    );
}

#[test]
fn a_set_that_was_never_built_waits_for_the_gate() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    h.add_mod(&iid, "bbb", json!({}));
    let saved = ok(&h.app, "horizon_set_save", json!([iid, "Both"]));
    set_enabled(&h.store(&iid).game_dir, "bbb", false).unwrap();
    let done = ok(&h.app, "horizon_set_switch", json!([iid, saved["id"]]));
    assert_eq!(done["built"], false);
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "not_built"
    );
}

#[test]
fn sets_undo_and_refusals() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    err(&h.app, "horizon_set_save", json!([iid, "  "]));
    err(&h.app, "horizon_set_save", json!([iid, "vanilla horizon"]));
    err(&h.app, "horizon_set_switch", json!([iid, "nope"]));
    ok(&h.app, "horizon_set_switch", json!([iid, "vanilla"]));
    ok(&h.app, "horizon_set_undo", json!([iid]));
    assert_eq!(names(&read_enabled(&h.store(&iid).game_dir)), vec!["aaa"]);
    err(&h.app, "horizon_set_undo", json!([iid]));
}

#[test]
fn a_damaged_sets_file_is_ignored() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    let path = h.store(&iid).game_dir.join(".vortex/horizon-sets.json");
    std::fs::write(&path, json!({"sets": [{"id": "../x", "name": "a", "mods": []}, {"id": "abcd1234", "name": "ok", "mods": ["aaa", "../evil"]}, 5]}).to_string()).unwrap();
    let sets = ok(&h.app, "horizon_sets", json!([iid]))["sets"].clone();
    assert_eq!(
        sets.as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].clone())
            .collect::<Vec<_>>(),
        vec![json!("Vanilla Horizon"), json!("ok")]
    );
    assert_eq!(sets[1]["mods"], json!(["aaa"]));
}

#[cfg(unix)]
#[test]
fn pruning_keeps_builds_of_saved_sets() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "aaa", json!({}));
    assert_eq!(h.build(&iid).state(), "done");
    ok(&h.app, "horizon_set_save", json!([iid, "One"]));
    let version = h.versions()[0]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    set_enabled(&h.store(&iid).game_dir, "aaa", false).unwrap();
    let mut state = serde_json::Map::new();
    state.insert("version".into(), Value::Null);
    vx_horizon::native::write_state(&h.store(&iid), state).unwrap();
    assert!(h.native().played().contains(&version));
}
