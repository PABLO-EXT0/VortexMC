//! Port of test_packs_shaders.py (+ the drop-install test of test_packs.py): the active shader, presets, and everything
//! through the Discover pipeline (updates, rollback, provenance), on the Python fake Modrinth.
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use vx_content::mods::manager::Mods;
use vx_content::mods::provenance::Provenance;
use vx_content::mods::updates::ModUpdates;
use vx_content::packs::formats::PackFormats;
use vx_content::packs::install::PackInstall;
use vx_content::packs::manager::Packs;
use vx_content::packs::scan::PackScan;
use vx_content::packs::updates::PackUpdates;
use vx_content::textconfig::{get_option, parse_list};
use vx_content::trash::Trash;
use vx_core::tasks::Task;

fn zipped(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in entries {
        z.start_file(
            *n,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(b.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn pack_zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut all = vec![(
        "pack.mcmeta",
        r#"{"pack": {"pack_format": 34, "description": "A pack"}}"#,
    )];
    all.extend_from_slice(files);
    zipped(&all)
}
fn no_meta(files: &[(&str, &str)]) -> Vec<u8> {
    zipped(files)
}
fn shader_zip(name: &str) -> Vec<u8> {
    no_meta(&[(name, "void main() {}")])
}
fn task() -> Arc<Task> {
    Task::detached("t", vx_core::events::EventBus::new())
}

struct P {
    w: World,
    packs: Arc<Packs>,
    updates: PackUpdates,
    install: PackInstall,
    mods: Arc<Mods>,
    game: PathBuf,
    iid: String,
    tmp: tempfile::TempDir,
}

fn pk() -> Option<P> {
    let w = build(fake::FakeServer::start()?, true);
    let a = w.active.clone();
    let act: Arc<dyn Fn(&str) -> bool + Send + Sync> =
        Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i));
    let audit = Arc::new(vx_core::audit::AuditLog::new(w.ctx.paths.audit_file()));
    let a2 = act.clone();
    let trash = Arc::new(Trash::new(
        Arc::new(w.ctx.paths.clone()),
        audit.clone(),
        || json!({"keep_days": 7, "max_mb": 64}),
        None,
        move |i| a2(i),
    ));
    let mods = Mods::new(
        w.instances.clone(),
        w.content.store.clone(),
        w.content.snapshots.clone(),
        act.clone(),
        trash.clone(),
    );
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().to_path_buf();
    let formats = Arc::new(PackFormats::new(move |mc| {
        Ok(d.join(format!("no-jar-{mc}.jar")))
    }));
    let prov = Arc::new(Provenance::new(
        w.instances.clone(),
        w.content.store.clone(),
    ));
    let scan = Arc::new(PackScan::new(
        w.instances.clone(),
        w.content.store.clone(),
        formats,
        Some(prov),
    ));
    let packs = Packs::new(
        scan,
        w.content.store.clone(),
        w.content.snapshots.clone(),
        trash,
        audit.clone(),
        act.clone(),
        w.instances.clone(),
        mods.clone(),
    );
    let updates = PackUpdates {
        content: w.content.clone(),
        updates: ModUpdates {
            content: w.content.clone(),
            mods: mods.clone(),
        },
        packs: packs.clone(),
        horizon: Default::default(),
    };
    let install = PackInstall {
        instances: w.instances.clone(),
        audit,
        is_active: act,
        horizon_add: Default::default(),
    };
    let iid = w.instance["id"].as_str().unwrap().to_string();
    let game = w.instances.game_dir(&iid).unwrap();
    Some(P {
        w,
        packs,
        updates,
        install,
        mods,
        game,
        iid,
        tmp,
    })
}

impl P {
    fn put(&self, folder: &str, name: &str, body: &[u8]) -> String {
        let p = self.game.join(folder).join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
        format!("{folder}/{name}")
    }
    fn options(&self) -> String {
        std::fs::read_to_string(self.game.join("options.txt")).unwrap()
    }
    fn view(&self) -> Value {
        self.packs.view(&self.iid).unwrap()
    }
    fn row(&self, id: &str) -> Value {
        self.view()["resource"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .clone()
    }
    fn list(&self) -> Vec<String> {
        parse_list(get_option(&self.options(), "resourcePacks").as_deref()).unwrap()
    }
    fn iris(&self, on: bool) {
        self.put(
            "mods",
            &format!("iris-fabric-1.8.jar{}", if on { "" } else { ".disabled" }),
            &no_meta(&[(
                "fabric.mod.json",
                r#"{"schemaVersion": 1, "id": "iris", "version": "1"}"#,
            )]),
        );
    }
    fn drop(&self, body: &[u8], name: &str) -> PathBuf {
        let p = self.tmp.path().join(name);
        std::fs::write(&p, body).unwrap();
        p
    }
}

fn publish_pack(w: &World, pid: &str, kind: &str, old: &[u8], new: &[u8]) {
    let h = w.server.base.clone();
    let names = [format!("{pid}-1.zip"), format!("{pid}-2.zip")];
    let loaders = if kind == "resourcepack" {
        vec!["minecraft"]
    } else {
        vec!["iris"]
    };
    let mut v1 = mver("p1", pid, "1.0", &h);
    (v1.date, v1.loaders, v1.filename, v1.body) = (
        "2026-01-01T00:00:00Z",
        loaders.clone(),
        Some(names[0].as_str()),
        old.to_vec(),
    );
    let mut v2 = mver("p2", pid, "2.0", &h);
    (v2.date, v2.loaders, v2.filename, v2.body) = (
        "2026-03-01T00:00:00Z",
        loaders,
        Some(names[1].as_str()),
        new.to_vec(),
    );
    w.server.file(
        &format!("/v2/project/{pid}/version"),
        &j(json!([v1.json(), v2.json()])),
    );
    w.server.file("/v2/version/p1", &j(v1.json()));
    w.server.file("/v2/version/p2", &j(v2.json()));
    w.server.file(&format!("/cdn/{}", names[0]), old);
    w.server.file(&format!("/cdn/{}", names[1]), new);
    w.server.file(
        "/v2/projects",
        &j(json!([{"id": pid, "title": "Nice pack"}])),
    );
}

fn install(p: &P, pid: &str, kind: &str, vid: &str) {
    p.w.content
        .install(&p.iid, "modrinth", pid, kind, vid, "", true, &task(), "")
        .unwrap();
}

#[test]
fn engine_by_loader() {
    let Some(p) = pk() else { return };
    let get = |loader: &str, mc: &str| Packs::offer(&json!({"mc_version": mc, "loader": loader}));
    assert!(
        get("fabric", "1.21.1") == "iris"
            && get("quilt", "1.21.1") == "iris"
            && get("neoforge", "1.21.1") == "iris"
    );
    assert_eq!(
        (
            get("forge", "1.21.1"),
            get("", "1.21.1"),
            get("fabric", "1.12.2")
        ),
        ("optifine", "loader", "optifine")
    );
    assert_eq!(
        p.view()["engine"],
        json!({"engine": "", "state": "missing", "offer": "iris"})
    );
    p.iris(false);
    assert_eq!(p.view()["engine"]["state"], "off");
}

#[test]
fn switching_with_iris_keeps_the_rest_of_its_file() {
    let Some(p) = pk() else { return };
    p.iris(true);
    let a = p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh"));
    p.put("shaderpacks", "B.zip", &shader_zip("shaders/x.fsh"));
    let config = p.game.join("config/iris.properties");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(
        &config,
        "#keep me\nmaxShadowRenderDistance=32\nshaderPack=B.zip\nenableShaders=false\n",
    )
    .unwrap();
    assert_eq!(p.view()["active"], "");
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    let view = p.view();
    assert_eq!(view["active"], "A.zip");
    assert_eq!(
        view["shader"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["active"] == true)
            .map(|s| s["file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["A.zip"]
    );
    assert_eq!(
        std::fs::read_to_string(&config).unwrap(),
        "#keep me\nmaxShadowRenderDistance=32\nshaderPack=A.zip\nenableShaders=true\n"
    );
    p.packs.set_active_shader(&p.iid, "").unwrap();
    assert_eq!(p.view()["active"], "");
}

#[test]
fn optifine_file_and_no_engine_refuses() {
    let Some(p) = pk() else { return };
    assert_eq!(
        p.packs.set_active_shader(&p.iid, "").unwrap_err().code,
        "validation"
    );
    p.put("mods", "OptiFine_1.21.1_HD_U.jar", &no_meta(&[("a", "b")]));
    let a = p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh"));
    assert_eq!(p.view()["engine"]["engine"], "optifine");
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    assert!(std::fs::read_to_string(p.game.join("optionsshaders.txt"))
        .unwrap()
        .contains("shaderPack=A.zip"));
    p.packs.set_active_shader(&p.iid, "").unwrap();
    assert_eq!(p.view()["active"], "");
    assert!(std::fs::read_to_string(p.game.join("optionsshaders.txt"))
        .unwrap()
        .contains("shaderPack=OFF"));
}

#[test]
fn preset_apply_and_restore() {
    let Some(p) = pk() else { return };
    p.iris(true);
    let (a, b) = (
        p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh")),
        p.put("shaderpacks", "B.zip", &shader_zip("shaders/x.fsh")),
    );
    let settings = p.game.join("shaderpacks/A.zip.txt");
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    std::fs::write(&settings, b"#Mon\nSHADOWS=true\nCAF\xe9=1\n").unwrap();
    let saved = p.packs.save_preset(&p.iid, "  Pretty <b> ").unwrap();
    assert_eq!(saved["pack"], "A.zip");
    std::fs::write(&settings, b"SHADOWS=false\n").unwrap();
    p.packs.set_active_shader(&p.iid, &b).unwrap();
    p.packs
        .apply_preset(&p.iid, saved["id"].as_str().unwrap())
        .unwrap();
    let view = p.view();
    assert_eq!(view["active"], "A.zip");
    assert_eq!(
        std::fs::read(&settings).unwrap(),
        b"#Mon\nSHADOWS=true\nCAF\xe9=1\n"
    );
    assert_eq!(
        (&view["previous"], &view["presets"][0]["name"]),
        (&json!("B.zip"), &json!("Pretty <b>"))
    );
    p.packs.restore_preset(&p.iid).unwrap();
    let view = p.view();
    assert_eq!(
        (&view["active"], &view["previous"]),
        (&json!("B.zip"), &json!(""))
    );
    assert_eq!(
        p.packs.restore_preset(&p.iid).unwrap_err().code,
        "not_found"
    );
}

#[test]
fn preset_without_settings_clears_them_and_the_same_name_replaces() {
    let Some(p) = pk() else { return };
    p.iris(true);
    let a = p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh"));
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    let first = p.packs.save_preset(&p.iid, "Plain").unwrap();
    assert_eq!(
        p.packs.save_preset(&p.iid, "plain").unwrap()["id"],
        first["id"]
    );
    let settings = p.game.join("shaderpacks/A.zip.txt");
    std::fs::write(&settings, "X=1").unwrap();
    p.packs
        .apply_preset(&p.iid, first["id"].as_str().unwrap())
        .unwrap();
    assert!(!settings.exists());
}

#[test]
fn preset_needs_its_pack_and_a_tampered_one_is_ignored() {
    let Some(p) = pk() else { return };
    p.iris(true);
    let a = p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh"));
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    let saved = p.packs.save_preset(&p.iid, "One").unwrap();
    let id = saved["id"].as_str().unwrap();
    std::fs::write(
        p.game.join(format!(".vortex/shader-presets/{id}.json")),
        json!({"name": "evil", "pack": "../../x", "settings": ""}).to_string(),
    )
    .unwrap();
    assert_eq!(p.view()["presets"], json!([]));
    assert_eq!(
        p.packs.apply_preset(&p.iid, id).unwrap_err().code,
        "not_found"
    );
    assert_eq!(
        p.packs.apply_preset(&p.iid, "../../etc").unwrap_err().code,
        "validation"
    );
    let saved = p.packs.save_preset(&p.iid, "Two").unwrap();
    std::fs::remove_file(p.game.join("shaderpacks/A.zip")).unwrap();
    assert_eq!(
        p.packs
            .apply_preset(&p.iid, saved["id"].as_str().unwrap())
            .unwrap_err()
            .code,
        "not_found"
    );
}

#[test]
fn removing_the_active_shader_turns_shaders_off_and_undo_turns_it_back_on() {
    let Some(p) = pk() else { return };
    p.iris(true);
    let a = p.put("shaderpacks", "A.zip", &shader_zip("shaders/final.fsh"));
    p.packs.set_active_shader(&p.iid, &a).unwrap();
    let change = p.packs.remove(&p.iid, &json!(a)).unwrap();
    assert_eq!(p.view()["active"], "");
    p.packs.undo(&p.iid, &change).unwrap();
    assert_eq!(p.view()["active"], "A.zip");
}

#[test]
fn install_update_rollback_keeps_order_and_marks() {
    let Some(p) = pk() else { return };
    let (old, new) = (pack_zip(&[]), pack_zip(&[("a", "new")]));
    publish_pack(&p.w, "RRR", "resourcepack", &old, &new);
    install(&p, "RRR", "resourcepack", "p1");
    let other = p.put("resourcepacks", "Other.zip", &pack_zip(&[("z", "z")]));
    let first = "resourcepacks/RRR-1.zip";
    p.packs.set_enabled(&p.iid, &json!(first), true).unwrap();
    p.packs.set_enabled(&p.iid, &json!(other), true).unwrap();
    assert_eq!(
        (
            p.row(first)["prov"]["state"].clone(),
            p.row(first)["version"].clone()
        ),
        (json!("verified"), json!("1.0"))
    );
    let found = p.updates.check(&p.iid).unwrap();
    assert_eq!(
        found["updates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| u["version"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["2.0"]
    );
    let done = p.updates.update(&p.iid, &[], &task()).unwrap();
    assert_eq!(done["updated"], 1);
    assert_eq!(p.list(), ["vanilla", "file/RRR-2.zip", "file/Other.zip"]);
    assert!(!p.game.join(first).exists());
    assert_eq!(p.updates.check(&p.iid).unwrap()["updates"], json!([]));
    assert_eq!(p.view()["history"][0]["id"], done["change_id"]);
    assert!(!p.mods.list(&p.iid).unwrap()["history"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == done["change_id"]));
    p.packs
        .undo(&p.iid, done["change_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(p.list(), ["vanilla", "file/RRR-1.zip", "file/Other.zip"]);
    assert!(p.game.join(first).is_file());
    assert_eq!(p.row(first)["prov"]["state"], "verified");
}

#[test]
fn hash_drift_shows_on_the_row() {
    let Some(p) = pk() else { return };
    publish_pack(
        &p.w,
        "RRR",
        "resourcepack",
        &pack_zip(&[]),
        &pack_zip(&[("a", "b")]),
    );
    install(&p, "RRR", "resourcepack", "p1");
    std::fs::write(
        p.game.join("resourcepacks/RRR-1.zip"),
        pack_zip(&[("edited", "yes")]),
    )
    .unwrap();
    assert_eq!(
        p.row("resourcepacks/RRR-1.zip")["prov"]["state"],
        "modified"
    );
}

#[test]
fn shader_update_carries_the_active_pack_settings_and_presets() {
    let Some(p) = pk() else { return };
    p.iris(true);
    publish_pack(
        &p.w,
        "SSS",
        "shader",
        &shader_zip("shaders/final.fsh"),
        &shader_zip("shaders/y.fsh"),
    );
    install(&p, "SSS", "shader", "p1");
    p.packs
        .set_active_shader(&p.iid, "shaderpacks/SSS-1.zip")
        .unwrap();
    std::fs::write(p.game.join("shaderpacks/SSS-1.zip.txt"), "X=1\n").unwrap();
    let preset = p.packs.save_preset(&p.iid, "Mine").unwrap();
    let done = p.updates.update(&p.iid, &[], &task()).unwrap();
    let view = p.view();
    assert_eq!(
        (&view["active"], &view["presets"][0]["pack"]),
        (&json!("SSS-2.zip"), &json!("SSS-2.zip"))
    );
    assert_eq!(
        std::fs::read_to_string(p.game.join("shaderpacks/SSS-2.zip.txt")).unwrap(),
        "X=1\n"
    );
    p.packs
        .apply_preset(&p.iid, preset["id"].as_str().unwrap())
        .unwrap();
    p.packs
        .undo(&p.iid, done["change_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(p.view()["active"], "SSS-1.zip");
}

#[test]
fn version_switch_is_undoable() {
    let Some(p) = pk() else { return };
    publish_pack(
        &p.w,
        "RRR",
        "resourcepack",
        &pack_zip(&[]),
        &pack_zip(&[("a", "b")]),
    );
    install(&p, "RRR", "resourcepack", "p2");
    p.packs
        .set_enabled(&p.iid, &json!("resourcepacks/RRR-2.zip"), true)
        .unwrap();
    let done = p
        .updates
        .switch(&p.iid, "resourcepacks/RRR-2.zip", "p1", false, &task())
        .unwrap();
    assert_eq!(p.list(), ["vanilla", "file/RRR-1.zip"]);
    p.packs
        .undo(&p.iid, done["change_id"].as_str().unwrap())
        .unwrap();
    assert_eq!(p.list(), ["vanilla", "file/RRR-2.zip"]);
    assert_eq!(
        p.updates
            .switch(&p.iid, "resourcepacks/Other.zip", "p1", false, &task())
            .unwrap_err()
            .code,
        "validation"
    );
}

#[test]
fn iris_comes_with_its_dependency_through_the_planner() {
    let Some(p) = pk() else { return };
    let h = p.w.server.base.clone();
    let mut iris = mver("i1", "YL57xq9U", "1.8", &h);
    (iris.deps, iris.filename) = (vec![("AANobbMI", None, "required")], Some("iris-1.8.jar"));
    p.w.server
        .file("/v2/project/iris/version", &j(json!([iris.json()])));
    let mut sodium = mver("s1", "AANobbMI", "0.6", &h);
    sodium.filename = Some("sodium-0.6.jar");
    p.w.server
        .file("/v2/project/AANobbMI/version", &j(json!([sodium.json()])));
    p.w.server.file("/cdn/iris-1.8.jar", &jar());
    p.w.server.file("/cdn/sodium-0.6.jar", &jar());
    assert_eq!(p.updates.lookup(&p.w.instance).unwrap()["version"], "1.8");
    p.updates.install_engine(&p.iid, &task()).unwrap();
    assert!(
        p.game.join("mods/iris-1.8.jar").is_file() && p.game.join("mods/sodium-0.6.jar").is_file()
    );
}

#[test]
fn drop_install_names_and_duplicates() {
    let Some(p) = pk() else { return };
    let done = p
        .install
        .add(
            &p.iid,
            "resourcepack",
            &p.drop(&pack_zip(&[]), "dropped.bin"),
            "..\\..\\My <pack>.zip",
        )
        .unwrap();
    assert_eq!(done["id"], "resourcepacks/My _pack_.zip");
    let id = done["id"].as_str().unwrap();
    assert!(p.game.join(id).is_file());
    assert!(!std::fs::read_dir(p.game.join("resourcepacks"))
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with('.')));
    assert_eq!(
        (
            p.row(id)["prov"]["state"].clone(),
            p.row(id)["source"].clone()
        ),
        (json!("manual"), json!("manual"))
    );
    let unnamed = p
        .install
        .add(
            &p.iid,
            "resourcepack",
            &p.drop(&pack_zip(&[("n", "n")]), "d5.bin"),
            "",
        )
        .unwrap();
    assert_eq!(unnamed["id"], "resourcepacks/pack.zip");
    assert_eq!(
        p.install
            .add(
                &p.iid,
                "resourcepack",
                &p.drop(&pack_zip(&[]), "d2.bin"),
                "again.zip"
            )
            .unwrap_err()
            .code,
        "validation"
    );
    let other = p
        .install
        .add(
            &p.iid,
            "resourcepack",
            &p.drop(&pack_zip(&[("a", "b")]), "d3.bin"),
            "My _pack_.zip",
        )
        .unwrap();
    assert_eq!(other["id"], "resourcepacks/My _pack_ (2).zip");
    assert_eq!(
        p.install
            .add(
                &p.iid,
                "resourcepack",
                &p.drop(&pack_zip(&[]), "d4.bin"),
                "x.jar"
            )
            .unwrap_err()
            .code,
        "validation"
    );
}
