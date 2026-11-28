//! tests/test_packs_horizon.py: packs on a Horizon instance, through the real bridge: only what Horizon reads, in the
//! places its docs name.

mod hz;

use hz::{err, ok, wait};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const TOML: &str = "schema = 1\nid = \"gold\"\nname = \"Golden\"\nversion = \"{v}\"\napi = \"0.1\"\n[[post]]\nfile = \"post.wgsl\"\n";

fn hshader(path: &Path, version: &str) -> PathBuf {
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    w.start_file(
        "horizon-shaders.toml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    w.write_all(TOML.replace("{v}", version).as_bytes())
        .unwrap();
    w.start_file("post.wgsl", zip::write::SimpleFileOptions::default())
        .unwrap();
    w.write_all(b"fn post() {}").unwrap();
    w.finish().unwrap();
    path.to_path_buf()
}

fn pack_zip(h: &hz::Hz, args: Value) -> Vec<u8> {
    hz::unb64(&h.fx.call("packsfx", "pack_zip", args, json!({})))
}

fn shader_b64(h: &hz::Hz) -> String {
    hz::b64(&std::fs::read(hshader(&h.tmp().join("g.hshader"), "1.0.0")).unwrap())
}

fn options(game: &Path) -> String {
    std::fs::read_to_string(game.join("options.txt")).unwrap_or_default()
}

#[test]
fn resource_pack_and_hshader_go_where_the_docs_say() {
    let h = hz!();
    let iid = h.make("H");
    let game = h.game(&iid);
    let raw = pack_zip(
        &h,
        json!([{"pack": {"min_format": 97, "max_format": 97, "description": "x"}}]),
    );
    let added = ok(
        &h.app,
        "add_pack_dropped",
        json!([iid, "resourcepack", "Faithful.zip", hz::b64(&raw)]),
    );
    assert_eq!(added["id"], "resourcepacks/Faithful.zip");
    assert!(game.join(added["id"].as_str().unwrap()).is_file());
    let offer = ok(&h.app, "shader_engine_offer", json!([iid]));
    assert_eq!(offer["optifine_url"], "https://optifine.net/downloads");
    let shader = ok(
        &h.app,
        "add_pack_dropped",
        json!([iid, "shader", "gold.hshader", shader_b64(&h)]),
    );
    assert!(game.join("shaderpacks/gold.hshader").is_file());
    assert_eq!(shader["title"], "Golden");
    let view = ok(&h.app, "packs_view", json!([iid]));
    assert_eq!(
        (
            view["format"].clone(),
            view["engine"]["engine"].clone(),
            view["resource"][0]["compat"].clone()
        ),
        (json!(97), json!("horizon"), json!("ok"))
    );
    assert_eq!(
        view["shader"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["file"].clone())
            .collect::<Vec<_>>(),
        vec![json!("gold.hshader")]
    );
    ok(&h.app, "set_pack_enabled", json!([iid, added["id"], true]));
    assert!(
        options(&game).contains("resourcePacks:[\"vanilla\",\"file/Faithful.zip\"]"),
        "{}",
        options(&game)
    );
}

#[test]
fn the_pick_is_written_to_horizon_graphics_and_nothing_else_changes() {
    let h = hz!();
    let iid = h.make("H");
    let game = h.game(&iid);
    std::fs::write(
        game.join("horizon-graphics.txt"),
        "lodDistance:32\nshaderPack:Ignored.zip\npickedShaderPack:\nbatteryMode:false\n",
    )
    .unwrap();
    ok(
        &h.app,
        "add_pack_dropped",
        json!([iid, "shader", "gold.hshader", shader_b64(&h)]),
    );
    ok(
        &h.app,
        "set_active_shader",
        json!([iid, "shaderpacks/gold.hshader"]),
    );
    assert_eq!(std::fs::read_to_string(game.join("horizon-graphics.txt")).unwrap(), "lodDistance:32\nshaderPack:Ignored.zip\npickedShaderPack:gold.hshader\nbatteryMode:false\n");
    let view = ok(&h.app, "packs_view", json!([iid]));
    assert_eq!(view["active"], "gold.hshader");
    assert_eq!(view["shader"][0]["active"], true);
    ok(&h.app, "set_active_shader", json!([iid, ""]));
    assert!(std::fs::read_to_string(game.join("horizon-graphics.txt"))
        .unwrap()
        .contains("pickedShaderPack:\n"));
}

#[test]
fn a_nightly_instance_has_packs_too() {
    let h = hz!();
    let iid = h.make_on("N", "nightly");
    ok(
        &h.app,
        "add_pack_dropped",
        json!([
            iid,
            "resourcepack",
            "A.zip",
            hz::b64(&pack_zip(&h, json!([])))
        ]),
    );
    assert_eq!(
        ok(&h.app, "packs_view", json!([iid]))["resource"][0]["file"],
        "A.zip"
    );
}

#[test]
fn shader_zip_and_java_mods_are_refused() {
    let h = hz!();
    let iid = h.make("H");
    let shader = hz::unb64(&h.fx.call("packsfx", "shader_zip", json!([]), json!({})));
    err(
        &h.app,
        "add_pack_dropped",
        json!([iid, "shader", "s.zip", hz::b64(&shader)]),
    );
    err(
        &h.app,
        "add_pack_dropped",
        json!([
            iid,
            "resourcepack",
            "x.jar",
            hz::b64(&pack_zip(&h, json!([])))
        ]),
    );
}

#[test]
fn removing_the_active_hshader_clears_the_pick_and_undo_restores_it() {
    let h = hz!();
    let iid = h.make("H");
    let game = h.game(&iid);
    ok(
        &h.app,
        "add_pack_dropped",
        json!([iid, "shader", "gold.hshader", shader_b64(&h)]),
    );
    ok(
        &h.app,
        "set_active_shader",
        json!([iid, "shaderpacks/gold.hshader"]),
    );
    let change = ok(
        &h.app,
        "remove_pack",
        json!([iid, "shaderpacks/gold.hshader"]),
    );
    assert!(!game.join("shaderpacks/gold.hshader").exists());
    assert_eq!(ok(&h.app, "packs_view", json!([iid]))["active"], "");
    ok(&h.app, "undo_pack_change", json!([iid, change]));
    assert_eq!(
        ok(&h.app, "packs_view", json!([iid]))["active"],
        "gold.hshader"
    );
}

/// `rp_project`: a registry resource pack project, versions newest first [(version, bytes)]
fn rp_project(h: &hz::Hz, versions: &[(&str, &[u8])]) -> (Value, Vec<(String, PathBuf)>) {
    let mut entry: Option<Value> = None;
    let mut files = vec![];
    for (version, body) in versions {
        let path = h.tmp().join(format!("pack-{version}.zip"));
        std::fs::write(&path, body).unwrap();
        let url = format!(
            "https://github.com/someone/pack/releases/download/{version}/pack-{version}.zip"
        );
        let one = h.fx.registry_entry(
            &path,
            "softstone",
            &url,
            json!({"kind": "resourcepack", "version": version}),
        );
        files.push((
            one["versions"][0]["file"]["sha256"]
                .as_str()
                .unwrap()
                .to_string(),
            path,
        ));
        let mut all = entry
            .as_ref()
            .map(|e| e["versions"].as_array().unwrap().clone())
            .unwrap_or_default();
        all.push(one["versions"][0].clone());
        let mut e = one.clone();
        e["versions"] = Value::Array(all);
        entry = Some(e);
    }
    (entry.unwrap(), files)
}

#[test]
fn registry_resource_pack_install_update_and_rollback() {
    let h = hz!();
    let iid = h.make("H");
    let game = h.game(&iid);
    let (old, new) = (
        pack_zip(&h, json!([])),
        pack_zip(&h, json!([null, {"a": "b"}])),
    );
    let (entry, mut files) = rp_project(&h, &[("1.0", &old)]);
    h.index(json!([entry]), json!([]));
    let (entry2, files2) = rp_project(&h, &[("2.0", &new), ("1.0", &old)]);
    files.extend(files2);
    h.fake_fetch(files);
    wait(
        &h.app,
        &ok(
            &h.app,
            "horizon_registry_install",
            json!([iid, ["softstone"]]),
        ),
    );
    let pid = "resourcepacks/pack-1.0.zip";
    let row = ok(&h.app, "packs_view", json!([iid]))["resource"][0].clone();
    assert_eq!(
        (
            row["id"].clone(),
            row["prov"]["state"].clone(),
            row["source"].clone()
        ),
        (json!(pid), json!("verified"), json!("registry"))
    );
    ok(&h.app, "set_pack_enabled", json!([iid, pid, true]));
    h.index(json!([entry2]), json!([]));
    let updates = ok(&h.app, "check_pack_updates", json!([iid]))["updates"].clone();
    assert_eq!(
        updates
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["version"].clone())
            .collect::<Vec<_>>(),
        vec![json!("2.0")]
    );
    let end = wait(&h.app, &ok(&h.app, "update_packs", json!([iid, []])));
    assert_eq!(end.state(), "done", "{:?}", end.to_value());
    let change = end.result().unwrap()["change_id"].clone();
    assert!(options(&game).contains("file/pack-2.0.zip") && !game.join(pid).exists());
    ok(&h.app, "undo_pack_change", json!([iid, change]));
    assert!(options(&game).contains("file/pack-1.0.zip"));
    assert_eq!(std::fs::read(game.join(pid)).unwrap(), old);
    assert_eq!(
        ok(&h.app, "packs_view", json!([iid]))["resource"][0]["prov"]["state"],
        "verified"
    );
}

#[test]
fn a_tampered_registry_pack_is_refused_before_it_moves() {
    let h = hz!();
    let iid = h.make("H");
    let game = h.game(&iid);
    let (entry, files) = rp_project(&h, &[("1.0", &pack_zip(&h, json!([])))]);
    h.index(json!([entry]), json!([]));
    std::fs::write(&files[0].1, pack_zip(&h, json!([null, {"evil": "x"}]))).unwrap();
    h.fake_fetch(files);
    assert_eq!(
        wait(
            &h.app,
            &ok(
                &h.app,
                "horizon_registry_install",
                json!([iid, ["softstone"]])
            )
        )
        .state(),
        "error"
    );
    let zips = std::fs::read_dir(game.join("resourcepacks"))
        .map(|r| {
            r.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(zips, 0);
}

#[test]
fn the_store_lists_only_its_own_kinds() {
    let h = hz!();
    let iid = h.make("H");
    ok(
        &h.app,
        "add_pack_dropped",
        json!([
            iid,
            "resourcepack",
            "A.zip",
            hz::b64(&pack_zip(&h, json!([])))
        ]),
    );
    assert!(h
        .store(&iid)
        .rows()
        .iter()
        .all(|r| r["kind"] != "resourcepack"));
}
