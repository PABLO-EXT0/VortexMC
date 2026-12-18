//! Port of test_modpacks.py: parsing, safety, resolving, install, update planning and update/undo, export, all
//! against the Python fake sites.
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use vx_content::modpack::formats::read_pack;
use vx_content::modpack::resolve::{attribution, resolve, Lookups};
use vx_content::modpack::state::{plan_update, summarize};
use vx_core::VxResult;

fn newjar() -> Vec<u8> {
    b"PK\x03\x04 pretend new jar ".repeat(400)
}
fn s512(b: &[u8]) -> String {
    hex::encode(Sha512::digest(b))
}

fn mr_entry(path: &str, body: &[u8], url: &str, env: Option<Value>) -> Value {
    let mut e = json!({"path": path, "hashes": {"sha1": sha1(body), "sha512": s512(body)}, "downloads": [url], "fileSize": body.len()});
    if let Some(env) = env {
        e["env"] = env
    }
    e
}

fn build(path: &Path, index: Option<Value>, extra: &[(&str, &str)], name: &str) -> PathBuf {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    if let Some(i) = index {
        z.start_file(name, o).unwrap();
        z.write_all(i.to_string().as_bytes()).unwrap();
    }
    for (n, d) in extra {
        z.start_file(*n, o).unwrap();
        z.write_all(d.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    path.to_path_buf()
}

fn index(files: Vec<Value>) -> Value {
    json!({"formatVersion": 1, "game": "minecraft", "versionId": "1.0", "name": "Quiet Pack", "files": files,
        "dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.9"}})
}

// --- parsing and safety ---
#[test]
fn reads_mrpack_and_overrides() {
    let t = tempfile::tempdir().unwrap();
    let p = build(
        &t.path().join("a.mrpack"),
        Some(index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/data/AAA/versions/v1/a.jar",
            Some(json!({"client": "optional", "server": "required"})),
        )])),
        &[
            ("overrides/config/a.toml", "x=1"),
            ("client-overrides/options.txt", "y"),
            ("server-overrides/s.txt", "z"),
            ("overrides/run.bat", "echo"),
        ],
        "modrinth.index.json",
    );
    let pack = read_pack(&p).unwrap();
    assert_eq!(
        (
            pack["format"].as_str(),
            pack["mc_version"].as_str(),
            pack["loader"].as_str(),
            pack["loader_version"].as_str()
        ),
        (
            Some("mrpack"),
            Some("1.21.1"),
            Some("fabric"),
            Some("0.16.9")
        )
    );
    assert_eq!(pack["files"][0]["client"], "optional");
    let mut paths: Vec<&str> = pack["overrides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["path"].as_str().unwrap())
        .collect();
    paths.sort();
    assert_eq!(paths, ["config/a.toml", "options.txt", "run.bat"]);
}

#[test]
fn reads_curseforge() {
    let t = tempfile::tempdir().unwrap();
    let manifest = json!({"manifestType": "minecraftModpack", "name": "CF", "version": "2", "author": "me", "minecraft": {"version": "1.20.1", "modLoaders": [{"id": "forge-47.2.0", "primary": true}]},
        "files": [{"projectID": 10, "fileID": 20, "required": true}, {"projectID": 11, "fileID": 21, "required": false}], "overrides": "overrides"});
    let pack = read_pack(&build(
        &t.path().join("c.zip"),
        Some(manifest),
        &[("overrides/a.txt", "1")],
        "manifest.json",
    ))
    .unwrap();
    assert_eq!(
        (
            pack["format"].as_str(),
            pack["loader"].as_str(),
            pack["loader_version"].as_str()
        ),
        (Some("curseforge"), Some("forge"), Some("47.2.0"))
    );
    assert_eq!(
        pack["cf_files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["required"].as_bool().unwrap())
            .collect::<Vec<_>>(),
        [true, false]
    );
}

type Mutate = fn(&mut Value);
const BAD_INDEXES: [(&str, Mutate); 6] = [
    ("unsafe", |i| i["files"][0]["path"] = json!("../evil.jar")),
    ("reserved", |i| {
        i["files"][0]["path"] = json!(".vortex/modpack.json")
    }),
    ("checksum", |i| {
        i["files"][0]["hashes"] = json!({"sha1": "zz"})
    }),
    ("link", |i| i["files"][0]["downloads"] = json!([])),
    ("format", |i| i["formatVersion"] = json!(2)),
    ("mc", |i| i["dependencies"]["minecraft"] = json!("../1")),
];

#[test]
fn bad_index_is_refused() {
    let t = tempfile::tempdir().unwrap();
    for (why, mutate) in BAD_INDEXES {
        let mut idx = index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://cdn.modrinth.com/x",
            None,
        )]);
        mutate(&mut idx);
        let e = read_pack(&build(
            &t.path().join(format!("{why}.mrpack")),
            Some(idx),
            &[],
            "modrinth.index.json",
        ))
        .unwrap_err();
        assert_eq!(e.code, "validation", "{why}");
    }
}

#[test]
fn not_a_pack_or_not_a_zip() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(
        read_pack(&build(
            &t.path().join("e.mrpack"),
            None,
            &[("x.txt", "1")],
            ""
        ))
        .unwrap_err()
        .code,
        "validation"
    );
    std::fs::write(t.path().join("n.mrpack"), b"not a zip").unwrap();
    assert_eq!(
        read_pack(&t.path().join("n.mrpack")).unwrap_err().code,
        "validation"
    );
}

#[test]
fn zip_slip_override_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let p = build(
        &t.path().join("s.mrpack"),
        Some(index(vec![])),
        &[("overrides/../../escape.txt", "x")],
        "modrinth.index.json",
    );
    assert_eq!(read_pack(&p).unwrap_err().code, "validation");
}

// --- resolving ---
#[test]
fn attribution_reads_the_cdn_link() {
    assert_eq!(
        attribution("https://cdn.modrinth.com/data/AAA/versions/v1/a.jar"),
        ("modrinth".into(), "AAA".into(), "v1".into())
    );
    assert_eq!(
        attribution("https://example.com/data/AAA/versions/v1/a.jar"),
        ("modpack".into(), String::new(), String::new())
    );
}

struct Nothing;
impl Lookups for Nothing {
    fn titles(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, String>> {
        Ok(Default::default())
    }
    fn files_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
    fn projects_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
    fn files_by_hashes(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
}

#[test]
fn untrusted_download_host_is_skipped_not_fetched() {
    let t = tempfile::tempdir().unwrap();
    let pack = read_pack(&build(
        &t.path().join("h.mrpack"),
        Some(index(vec![mr_entry(
            "mods/a.jar",
            &jar(),
            "https://evil.example/a.jar",
            None,
        )])),
        &[],
        "modrinth.index.json",
    ))
    .unwrap();
    let res = resolve(
        &pack,
        &Nothing,
        &vx_content::modpack::resolve::default_host_ok,
    )
    .unwrap();
    assert_eq!(res["items"], json!([]));
    assert_eq!(res["skipped"][0]["code"], "bad_host");
}

struct CfFake;
impl Lookups for CfFake {
    fn titles(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, String>> {
        Ok(Default::default())
    }
    fn files_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok([("10", json!({"project_id": "1", "name": "a.jar", "url": "https://edge.forgecdn.net/files/a.jar", "size": 5, "sha1": "a".repeat(40), "available": true})),
            ("11", json!({"project_id": "2", "name": "b.jar", "url": null, "size": 5, "sha1": "b".repeat(40), "available": true}))].into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn projects_by_ids(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok([
            ("1", json!({"name": "One", "class_id": 6, "page": ""})),
            ("2", json!({"name": "Two", "class_id": 6, "page": ""})),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect())
    }
    fn files_by_hashes(&self, _: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        Ok(Default::default())
    }
}

#[test]
fn curseforge_manual_download_and_missing_are_skipped() {
    let pack = json!({"format": "curseforge", "cf_files": [{"project_id": "1", "file_id": "10", "required": true}, {"project_id": "2", "file_id": "11", "required": true},
        {"project_id": "3", "file_id": "12", "required": true}]});
    let res = resolve(
        &pack,
        &CfFake,
        &vx_content::modpack::resolve::default_host_ok,
    )
    .unwrap();
    assert_eq!(
        res["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["One"]
    );
    let mut codes: Vec<&str> = res["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    codes.sort();
    assert_eq!(codes, ["manual_download", "missing"]);
}

/// CurseForge as in `CfFake`, plus Modrinth holding the same jar as the blocked file 11 (sha1 b…b).
#[derive(Default)]
struct CfMirror {
    calls: std::sync::atomic::AtomicUsize,
}
impl Lookups for CfMirror {
    fn titles(&self, ids: &[String]) -> VxResult<std::collections::HashMap<String, String>> {
        CfFake.titles(ids)
    }
    fn files_by_ids(&self, ids: &[String]) -> VxResult<std::collections::HashMap<String, Value>> {
        CfFake.files_by_ids(ids)
    }
    fn projects_by_ids(
        &self,
        ids: &[String],
    ) -> VxResult<std::collections::HashMap<String, Value>> {
        CfFake.projects_by_ids(ids)
    }
    fn files_by_hashes(
        &self,
        sha1s: &[String],
    ) -> VxResult<std::collections::HashMap<String, Value>> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(sha1s, ["b".repeat(40)]); // one batched call, asking only for the blocked file
        Ok(std::collections::HashMap::from([(
            "b".repeat(40),
            json!({"project_id": "MRP", "version_id": "MRV", "name": "b-mirror.jar", "url": "https://cdn.modrinth.com/data/MRP/versions/MRV/b-mirror.jar", "size": 7, "sha512": null}),
        )]))
    }
}

#[test]
fn curseforge_blocked_file_is_taken_from_modrinth_by_hash() {
    let pack = json!({"format": "curseforge", "cf_files": [{"project_id": "1", "file_id": "10", "required": true}, {"project_id": "2", "file_id": "11", "required": true},
        {"project_id": "3", "file_id": "12", "required": true}]});
    let look = CfMirror::default();
    let res = resolve(&pack, &look, &vx_content::modpack::resolve::default_host_ok).unwrap();
    let items = res["items"].as_array().unwrap();
    assert_eq!(
        items
            .iter()
            .map(|i| i["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["One", "Two"]
    );
    let two = &items[1];
    assert_eq!(
        (
            two["source"].as_str(),
            two["project_id"].as_str(),
            two["version_id"].as_str(),
            two["path"].as_str()
        ),
        (
            Some("modrinth"),
            Some("MRP"),
            Some("MRV"),
            Some("mods/b-mirror.jar")
        )
    );
    assert_eq!(
        two["file"]["url"],
        "https://cdn.modrinth.com/data/MRP/versions/MRV/b-mirror.jar"
    );
    assert_eq!(two["file"]["sha1"], "b".repeat(40));
    assert_eq!(
        res["skipped"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["code"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["missing"]
    );
    assert_eq!(look.calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

// --- install ---

// --- update planner ---
fn item(path: &str, body: &[u8], pid: &str, optional: bool) -> Value {
    json!({"path": path, "source": "modrinth", "project_id": pid, "optional": optional, "title": path, "kind": "mod", "version_id": "v",
        "file": {"name": path.rsplit('/').next().unwrap(), "url": "https://cdn.modrinth.com/x", "size": body.len(), "sha1": sha1(body), "sha512": null}})
}

#[test]
fn plan_keeps_player_edits_and_removals() {
    let t = tempfile::tempdir().unwrap();
    let game = t.path().join("g");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("mods/keep.jar"), b"mine").unwrap(); // player replaced it
    std::fs::write(game.join("mods/old.jar"), jar()).unwrap(); // untouched, pack drops it
    std::fs::write(game.join("mods/same.jar"), jar()).unwrap();
    std::fs::write(game.join("config/c.toml"), "player").unwrap();
    let e = |pid: &str| json!({"sha1": sha1(&jar()), "source": "modrinth", "project_id": pid});
    let old = json!({"files": {"mods/keep.jar": e("K"), "mods/old.jar": e("O"), "mods/same.jar": e("S"), "mods/gone.jar": e("G")}, "overrides": {"config/c.toml": sha1(b"pack1")}});
    let items = [
        item("mods/keep.jar", &newjar(), "K", false),
        item("mods/same.jar", &jar(), "S", false),
        item("mods/gone.jar", &newjar(), "G", false),
        item("mods/new.jar", &newjar(), "N", false),
    ];
    let plan = plan_update(
        &old,
        &items,
        &[json!({"path": "config/c.toml", "sha1": sha1(b"pack2")})],
        &game,
    )
    .unwrap();
    let inst: Vec<(&str, &str)> = plan["install"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["path"].as_str().unwrap(), i["action"].as_str().unwrap()))
        .collect();
    assert_eq!(
        inst,
        [("mods/keep.jar", "replace"), ("mods/new.jar", "install")]
    );
    assert_eq!(plan["remove"], json!(["mods/old.jar"]));
    assert_eq!(
        (
            plan["removed_by_player"].as_u64(),
            plan["kept_overrides"].as_u64(),
            plan["write"].clone()
        ),
        (Some(1), Some(1), json!([]))
    );
}

#[test]
fn plan_follows_renamed_files_of_the_same_project() {
    let t = tempfile::tempdir().unwrap();
    let game = t.path().join("g");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/lib-1.jar"), jar()).unwrap();
    let old = json!({"files": {"mods/lib-1.jar": {"sha1": sha1(&jar()), "source": "modrinth", "project_id": "L"}}, "overrides": {}});
    let plan = plan_update(
        &old,
        &[item("mods/lib-2.jar", &newjar(), "L", false)],
        &[],
        &game,
    )
    .unwrap();
    assert_eq!(plan["install"][0]["replaces"], "mods/lib-1.jar");
    assert_eq!(plan["remove"], json!([]));
}

#[test]
fn plan_marks_player_edits_the_update_will_overwrite_and_previews_them() {
    let t = tempfile::tempdir().unwrap();
    let game = t.path().join("g");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/keep.jar"), b"mine").unwrap(); // the player replaced the pack's file
    std::fs::write(game.join("mods/old.jar"), jar()).unwrap(); // untouched, the new pack drops it
    let e = |pid: &str| json!({"sha1": sha1(&jar()), "source": "modrinth", "project_id": pid});
    let old = json!({"files": {"mods/keep.jar": e("K"), "mods/old.jar": e("O")}, "overrides": {}});
    let plan = plan_update(
        &old,
        &[item("mods/keep.jar", &newjar(), "K", false)],
        &[],
        &game,
    )
    .unwrap();
    assert_eq!(plan["install"][0]["action"], "replace");
    assert_eq!(plan["install"][0]["player_edited"], true);
    let s = summarize(&plan);
    assert_eq!(s["overwritten_edits"].as_u64(), Some(1));
    assert_eq!(s["kept_edits"].as_u64(), Some(0));
    assert_eq!(
        s["line"],
        "1 mod updated, 0 added, 1 removed, 1 of your edits will be replaced"
    );
    assert_eq!(s["details"]["removed"], json!(["old.jar"]));
    // the preview changes nothing on disk
    assert_eq!(std::fs::read(game.join("mods/keep.jar")).unwrap(), b"mine");
    assert!(game.join("mods/old.jar").is_file());
}

// --- update + undo through the fake sites ---

/// An instance on disk with a game folder, and the history service that undo uses.
fn instance_with_history(
    root: &Path,
) -> (
    std::sync::Arc<vx_game::instances::Instances>,
    std::sync::Arc<vx_content::content::snapshots::Snapshots>,
    String,
) {
    let instances = std::sync::Arc::new(vx_game::instances::Instances::new(root.join("instances")));
    let store = std::sync::Arc::new(vx_content::content::store::ContentStore::new(
        instances.clone(),
    ));
    let snaps = vx_content::content::snapshots::Snapshots::new(instances.clone(), store);
    let inst = make_instance(&instances, "Pack", "fabric", "vanilla", "1.21.1");
    (instances, snaps, inst["id"].as_str().unwrap().to_string())
}

#[test]
fn update_drops_the_override_the_new_pack_no_longer_ships_and_undo_restores_it() {
    use vx_content::modpack::prune::remove_files;
    let t = tempfile::tempdir().unwrap();
    let (instances, snaps, id) = instance_with_history(t.path());
    let game = instances.game_dir(&id).unwrap();
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::create_dir_all(game.join("config")).unwrap();
    std::fs::write(game.join("mods/a.jar"), jar()).unwrap(); // installed from overrides/mods/a.jar, untouched
    std::fs::write(game.join("config/c.toml"), "player edit").unwrap(); // the pack's config, edited by the player
                                                                        // version 1 shipped both files; version 2 ships neither of them any more
    let old = json!({"files": {}, "overrides": {
        "mods/a.jar": sha1(&jar()),
        "config/c.toml": sha1(b"pack 1 config"),
    }});
    let plan = plan_update(&old, &[], &[], &game).unwrap();
    assert_eq!(plan["remove_overrides"], json!(["mods/a.jar"]));
    assert_eq!(
        plan["keep_overrides"],
        json!([{"path": "config/c.toml", "sha1": sha1(b"pack 1 config")}])
    );
    assert_eq!(plan["kept_overrides"].as_u64(), Some(1));

    // apply the removal the way the update does, inside a history change
    let mut change = snaps.begin(&id, "Updated Quiet Pack to 2").unwrap();
    let removed: Vec<String> = plan["remove_overrides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect();
    remove_files(&mut change, &game, &removed).unwrap();
    change.commit(&[]).unwrap();
    assert!(
        !game.join("mods/a.jar").exists(),
        "the dropped override must be gone"
    );
    assert_eq!(
        std::fs::read_to_string(game.join("config/c.toml")).unwrap(),
        "player edit",
        "the player's edited config must be kept"
    );

    // undo puts the removed jar back
    snaps.undo(&id, &change.id).unwrap();
    assert_eq!(std::fs::read(game.join("mods/a.jar")).unwrap(), jar());
}

#[test]
fn override_the_player_already_deleted_is_not_removed_or_kept() {
    let t = tempfile::tempdir().unwrap();
    let (instances, _, id) = instance_with_history(t.path());
    let game = instances.game_dir(&id).unwrap();
    std::fs::create_dir_all(game.join("mods")).unwrap();
    let old = json!({"files": {}, "overrides": {"mods/gone.jar": sha1(&jar())}});
    let plan = plan_update(&old, &[], &[], &game).unwrap();
    assert_eq!(plan["remove_overrides"], json!([]));
    assert_eq!(plan["keep_overrides"], json!([]));
    assert_eq!(plan["kept_overrides"].as_u64(), Some(0));
}

// --- export ---

#[allow(dead_code)]
fn unused(_: Mutex<()>) {}

#[test]
fn downloaded_items_are_checked_for_programs_and_loose_jars_too() {
    let pack = json!({"overrides": [{"path": "config/a.jar"}, {"path": "mods/fine.jar"}]});
    let res = json!({"items": [
        {"path": "mods/helper.exe", "kind": "mod"},
        {"path": "resourcepacks/run.bat", "kind": "resourcepack"},
        {"path": "Shaderpacks/x.JAR", "kind": "other"},
        {"path": "mods/ok.jar", "kind": "mod"},
        {"path": "resourcepacks/pack.zip", "kind": "resourcepack"},
    ]});
    assert_eq!(
        vx_content::modpack::Modpacks::programs(&pack, &res),
        vec![
            "mods/helper.exe".to_string(),
            "resourcepacks/run.bat".to_string(),
            "config/a.jar".to_string(),
            "Shaderpacks/x.JAR".to_string(),
        ]
    );
}
