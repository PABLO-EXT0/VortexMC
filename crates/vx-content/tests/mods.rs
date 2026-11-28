//! Ports of test_mods.py and test_mod_icons.py (metadata, toggling, delete/undo, updates, icons, provenance).
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_content::content::store::DISABLED;
use vx_content::mods::icons::{jar_icon, ModIcons};
use vx_content::mods::manager::Mods;
use vx_content::mods::meta::read_mod;
use vx_content::mods::updates::ModUpdates;
use vx_content::trash::Trash;
use vx_core::tasks::Task;

macro_rules! world {
    () => {{
        let s = match fake::FakeServer::start() {
            Some(s) => s,
            None => return,
        };
        build(s, true)
    }};
}

fn jar(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in files {
        z.start_file(*n, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn jv(v: Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

fn fabric(mid: &str, version: &str) -> Vec<u8> {
    jar(&[(
        "fabric.mod.json",
        jv(
            json!({"schemaVersion": 1, "id": mid, "version": version, "name": mid[..1].to_uppercase() + &mid[1..], "depends": {}, "breaks": {}, "provides": [], "environment": "*"}),
        ),
    )])
}

const FORGE: &str = "modLoader=\"javafml\"\n[[mods]]\nmodId=\"forgey\"\nversion=\"${file.jarVersion}\"\ndisplayName=\"Forgey\"\n[[dependencies.forgey]]\nmodId=\"forge\"\nmandatory=true\n[[dependencies.forgey]]\nmodId=\"coolapi\"\nmandatory=true\n[[dependencies.forgey]]\nmodId=\"optional_one\"\nmandatory=false\n";

struct MM {
    w: World,
    mods: Arc<Mods>,
    trash: Arc<Trash>,
    updates: ModUpdates,
    dir: PathBuf,
    id: String,
}

fn mm(w: World) -> MM {
    let a = w.active.clone();
    let trash = Arc::new(Trash::new(
        Arc::new(w.ctx.paths.clone()),
        Arc::new(vx_core::audit::AuditLog::new(w.ctx.paths.audit_file())),
        || json!({"keep_days": 7, "max_mb": 512}),
        None,
        {
            let a = a.clone();
            move |i| a.lock().unwrap().iter().any(|x| x == i)
        },
    ));
    let mods = Mods::new(
        w.instances.clone(),
        w.content.store.clone(),
        w.content.snapshots.clone(),
        Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
        trash.clone(),
    );
    let id = w.instance["id"].as_str().unwrap().to_string();
    let dir = w.instances.game_dir(&id).unwrap().join("mods");
    MM {
        updates: ModUpdates {
            content: w.content.clone(),
            mods: mods.clone(),
        },
        w,
        mods,
        trash,
        dir,
        id,
    }
}

fn put(m: &MM, name: &str, data: &[u8]) {
    std::fs::create_dir_all(&m.dir).unwrap();
    std::fs::write(m.dir.join(name), data).unwrap();
}

fn names(m: &MM) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(&m.dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v
}

fn task() -> Arc<Task> {
    Task::detached("t", vx_core::events::EventBus::new())
}

/// Like contentfx::publish_alpha, and every version is also served by id (the planner fetches pinned ones).
fn publish(w: &World, deps: Vec<(&str, Option<&str>, &str)>) {
    publish_alpha(w, deps.clone());
    w.server.file("/cdn/AAA-1.0.jar", &jar_body());
    let h = w.server.base.clone();
    let mut a2 = mver("a2", "AAA", "2.0", &h);
    a2.date = "2026-03-01T00:00:00Z";
    a2.deps = deps;
    for v in [mver("a1", "AAA", "1.0", &h).json(), a2.json()] {
        w.server
            .file(&format!("/v2/version/{}", v["id"].as_str().unwrap()), &j(v));
    }
}
fn jar_body() -> Vec<u8> {
    contentfx::jar()
}

#[test]
fn reads_each_loader_and_nested_ids() {
    let d = tempfile::tempdir().unwrap();
    let nested = fabric("fabric-api-base", "1.0");
    let f = d.path().join("a.jar");
    std::fs::write(&f, jar(&[("fabric.mod.json", jv(json!({"id": "fabric-api", "version": "1", "provides": ["fabric"], "depends": {"minecraft": "*", "other": "1"}}))), ("META-INF/jars/base.jar", nested)])).unwrap();
    let m = &read_mod(&f)["variants"]["fabric"];
    assert_eq!(m["ids"], json!(["fabric-api", "fabric", "fabric-api-base"]));
    assert_eq!(m["depends"], json!(["minecraft", "other"]));
    let q = d.path().join("q.jar");
    std::fs::write(&q, jar(&[("quilt.mod.json", jv(json!({"quilt_loader": {"id": "qmod", "version": "2", "depends": ["x", {"id": "y", "optional": true}], "metadata": {"name": "Q Mod"}}})))])).unwrap();
    assert_eq!(read_mod(&q)["variants"]["quilt"]["depends"], json!(["x"]));
    let g = d.path().join("g.jar");
    std::fs::write(
        &g,
        jar(&[("META-INF/mods.toml", FORGE.as_bytes().to_vec())]),
    )
    .unwrap();
    let meta = &read_mod(&g)["variants"]["forge"];
    assert!(
        meta["id"] == "forgey"
            && meta["version"] == ""
            && meta["depends"] == json!(["forge", "coolapi"])
    );
    assert_eq!(meta["needs"][0], json!({"id": "forge", "range": "*"}));
    let n = d.path().join("n.jar");
    let toml = FORGE
        .replace("forgey", "neoey")
        .replace("mandatory=true", "type=\"required\"")
        .replace("mandatory=false", "type=\"optional\"");
    std::fs::write(
        &n,
        jar(&[("META-INF/neoforge.mods.toml", toml.into_bytes())]),
    )
    .unwrap();
    let meta = &read_mod(&n)["variants"]["neoforge"];
    assert_eq!(meta["id"], "neoey");
    assert_eq!(meta["depends"], json!(["forge", "coolapi"]));
}

#[test]
fn bad_or_hostile_jars_never_fail() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("bad.jar"), b"not a zip").unwrap();
    assert!(read_mod(&d.path().join("bad.jar"))["error"].is_string());
    let big = d.path().join("big.jar");
    std::fs::write(
        &big,
        jar(&[(
            "fabric.mod.json",
            format!("{{\"id\":\"x\",\"pad\":\"{}\"}}", "a".repeat(2 << 20)).into_bytes(),
        )]),
    )
    .unwrap();
    assert_eq!(read_mod(&big), json!({"variants": {}, "error": null}));
    let ugly = d.path().join("ugly.jar");
    std::fs::write(
        &ugly,
        jar(&[(
            "fabric.mod.json",
            jv(json!({"id": "../../etc", "depends": {"a b": "*"}})),
        )]),
    )
    .unwrap();
    assert_eq!(read_mod(&ugly)["variants"], json!({}));
}

#[test]
fn list_toggle_and_paths_are_checked() {
    let m = mm(world!());
    put(&m, "a.jar", &fabric("alpha", "1.2"));
    put(&m, "b.jar.disabled", &fabric("beta", "1.0"));
    let listing = m.mods.list(&m.id).unwrap();
    let row = |p: &str| {
        listing["mods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["path"] == p)
            .unwrap()
            .clone()
    };
    assert!(
        row("mods/a.jar")["enabled"] == true
            && row("mods/a.jar")["version"] == "1.2"
            && row("mods/a.jar")["title"] == "Alpha"
            && row("mods/b.jar")["enabled"] == false
    );
    m.mods.toggle(&m.id, &json!("mods/a.jar"), false).unwrap();
    assert!(m.dir.join("a.jar.disabled").is_file() && !m.dir.join("a.jar").exists());
    m.mods.toggle(&m.id, &json!("mods/a.jar"), true).unwrap();
    assert!(m.dir.join("a.jar").is_file());
    for bad in [
        "../x.jar",
        "mods/../x.jar",
        "mods/sub/x.jar",
        "mods/x.txt",
        "/etc/passwd",
        "mods/c:evil.jar",
    ] {
        assert_eq!(
            m.mods.toggle(&m.id, &json!(bad), false).unwrap_err().code,
            "validation",
            "{bad}"
        );
    }
    assert_eq!(
        m.mods
            .toggle(&m.id, &json!("mods/missing.jar"), false)
            .unwrap_err()
            .code,
        "not_found"
    );
    // a taken name and a running game
    put(&m, "a.jar.disabled", &fabric("alpha", "1.0"));
    assert!(m
        .mods
        .toggle(&m.id, &json!("mods/a.jar"), false)
        .unwrap_err()
        .message
        .contains("already exists"));
    m.w.active.lock().unwrap().push(m.id.clone());
    assert!(m
        .mods
        .delete(&m.id, &json!("mods/a.jar"))
        .unwrap_err()
        .message
        .contains("Stop the game"));
    m.w.active.lock().unwrap().clear();
    let h = make_instance(&m.w.instances, "H", "", "horizon", "26.3");
    assert!(m
        .mods
        .list(h["id"].as_str().unwrap())
        .unwrap_err()
        .message
        .contains("Horizon"));
}

#[test]
fn delete_then_undo_restores_file_and_record_and_disabled_stays_disabled() {
    let m = mm(world!());
    publish(&m.w, vec![("BBB", None, "required")]);
    run_install(&m.w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    let path = "mods/AAA-1.0.jar";
    let entry = m.w.content.store.read(&m.id).unwrap()[path].clone();
    let change = m.mods.delete(&m.id, &json!(path)).unwrap();
    assert!(
        !m.dir.join("AAA-1.0.jar").exists()
            && !m.w.content.store.read(&m.id).unwrap().contains_key(path)
    );
    assert!(change.starts_with("trash-") && m.trash.list()[0]["label"] == "AAA-1.0.jar");
    m.mods.undo(&m.id, &change).unwrap();
    assert_eq!(
        std::fs::read(m.dir.join("AAA-1.0.jar")).unwrap(),
        contentfx::jar()
    );
    assert_eq!(m.w.content.store.read(&m.id).unwrap()[path], entry);
    assert_eq!(m.mods.undo(&m.id, &change).unwrap_err().code, "not_found");
    put(&m, "z.jar.disabled", &fabric("zed", "1"));
    let c = m.mods.delete(&m.id, &json!("mods/z.jar")).unwrap();
    m.mods.undo(&m.id, &c).unwrap();
    assert!(m.dir.join(format!("z.jar{DISABLED}")).is_file() && !m.dir.join("z.jar").exists());
    for n in 0..14 {
        put(&m, &format!("m{n}.jar"), &fabric(&format!("m{n}"), "1"));
        m.mods
            .delete(&m.id, &json!(format!("mods/m{n}.jar")))
            .unwrap();
    }
    assert!(m.trash.list().len() >= 14 && m.mods.list(&m.id).unwrap()["history"] == json!([]));
}

#[test]
fn update_all_replaces_adds_dependency_and_undo_rolls_back() {
    let m = mm(world!());
    publish(&m.w, vec![("BBB", None, "required")]);
    run_install(&m.w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    let found = m.updates.check(&m.id, &["mod"]).unwrap();
    assert!(
        found["updates"][0]["version_id"] == "a2"
            && found["updates"][0]["current"] == "1.0"
            && found["updates"].as_array().unwrap().len() == 1
    );
    let out = m.updates.update(&m.id, &[], &task()).unwrap();
    assert_eq!(out, json!({"updated": 1, "skipped": []}));
    assert_eq!(names(&m), ["AAA-2.0.jar", "BBB-1.0.jar"]);
    assert_eq!(
        m.updates.check(&m.id, &["mod"]).unwrap()["updates"],
        json!([])
    );
    let change = m.mods.list(&m.id).unwrap()["history"][0].clone();
    assert!(change["label"].as_str().unwrap().starts_with("Updated"));
    m.mods.undo(&m.id, change["id"].as_str().unwrap()).unwrap();
    assert_eq!(names(&m), ["AAA-1.0.jar"]);
    assert_eq!(
        m.w.content
            .store
            .read(&m.id)
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        ["mods/AAA-1.0.jar"]
    );
}

#[test]
fn update_keeps_a_turned_off_mod_off_selected_only_and_version_switch() {
    let m = mm(world!());
    publish(&m.w, vec![]);
    run_install(&m.w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    assert_eq!(
        m.updates
            .update(&m.id, &["mods/other.jar".into()], &task())
            .unwrap()["updated"],
        0
    );
    assert!(m.dir.join("AAA-1.0.jar").exists());
    m.mods
        .toggle(&m.id, &json!("mods/AAA-1.0.jar"), false)
        .unwrap();
    assert!(
        !m.updates.check(&m.id, &["mod"]).unwrap()["updates"]
            .as_array()
            .unwrap()
            .is_empty(),
        "still found while turned off"
    );
    m.updates
        .update(&m.id, &["mods/AAA-1.0.jar".into()], &task())
        .unwrap();
    assert_eq!(names(&m), ["AAA-2.0.jar.disabled"]);
    assert!(m
        .w
        .content
        .store
        .read(&m.id)
        .unwrap()
        .contains_key("mods/AAA-2.0.jar"));
    // the switcher goes back through the same path and is undoable
    m.mods
        .toggle(&m.id, &json!("mods/AAA-2.0.jar"), true)
        .unwrap();
    run_install(&m.w, "modrinth", "AAA", "mod", "a1", "", true, None).unwrap();
    assert_eq!(names(&m), ["AAA-1.0.jar"]);
    assert_eq!(
        m.w.content.store.read(&m.id).unwrap()["mods/AAA-1.0.jar"]["version_id"],
        "a1"
    );
}

#[test]
fn list_uses_the_checkers_marks_and_survives_a_broken_checker() {
    let m = mm(world!());
    put(&m, "a1.jar", &fabric("alpha", "1"));
    assert!(m.mods.list(&m.id).unwrap().get("issues").is_none());
    *m.mods.problems.lock().unwrap() = Some(Box::new(|_| {
        Ok([(
            "mods/a1.jar".to_string(),
            vec![json!({"id": "x", "severity": "amber", "title": "t"})],
        )]
        .into_iter()
        .collect())
    }));
    let row = m.mods.list(&m.id).unwrap()["mods"][0].clone();
    assert!(row["level"] == "amber" && row["problems"][0]["title"] == "t");
    *m.mods.problems.lock().unwrap() = Some(Box::new(|_| Err(vx_core::VxError::error("boom"))));
    assert_eq!(m.mods.list(&m.id).unwrap()["mods"][0]["level"], "");
}

#[test]
fn duplicates_and_provenance() {
    use vx_content::mods::{checks::analyze, provenance::Provenance};
    let m = mm(world!());
    put(&m, "a1.jar", &fabric("alpha", "1.0"));
    put(&m, "a2.jar", &fabric("alpha", "2.0"));
    put(&m, "b.jar", &fabric("beta", "1.0"));
    let scan = m.mods.scan(&m.id, "fabric").unwrap();
    let found = analyze(&scan, "fabric");
    assert_eq!(found.len(), 1);
    assert!(
        found[0]["code"] == "duplicate"
            && found[0]["paths"].as_array().unwrap().len() == 2
            && found[0]["message"]
                .as_str()
                .unwrap()
                .contains("the same mod (alpha)")
    );
    publish(&m.w, vec![]);
    run_install(&m.w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    let pv = Provenance::new(m.w.instances.clone(), m.w.content.store.clone());
    let paths = vec!["mods/AAA-1.0.jar".to_string(), "mods/b.jar".to_string()];
    let st = pv.states(&m.id, &paths).unwrap();
    assert_eq!(st["mods/AAA-1.0.jar"]["state"], "verified");
    assert_eq!(st["mods/b.jar"]["state"], "manual");
    std::fs::write(m.dir.join("AAA-1.0.jar"), b"edited").unwrap();
    let st = pv.states(&m.id, &paths).unwrap();
    assert_eq!(st["mods/AAA-1.0.jar"]["state"], "modified");
    let drift = pv.drift(&m.id, None).unwrap();
    assert!(drift["modified_count"] == 1 && drift["checked"] == 1);
}

// --- icons ---
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54,
    0x78, 0x9c, 0x63, 0x60, 0, 0, 2, 0, 0, 1, 0xe2, 0x21, 0xbc, 0x33, 0, 0, 0, 0, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

fn jar_at(p: &Path, members: &[(&str, Vec<u8>)]) -> PathBuf {
    std::fs::write(p, jar(members)).unwrap();
    p.to_path_buf()
}

#[test]
fn mod_icons_by_name_size_loader_and_nothing_unsafe() {
    let d = tempfile::tempdir().unwrap();
    let one = jar_at(
        &d.path().join("a.jar"),
        &[
            (
                "fabric.mod.json",
                jv(json!({"id": "a", "icon": "assets/a/icon.png"})),
            ),
            ("assets/a/icon.png", PNG.to_vec()),
        ],
    );
    assert_eq!(jar_icon(&one).unwrap().1, "image/png");
    let sized = jar_at(
        &d.path().join("b.jar"),
        &[
            (
                "fabric.mod.json",
                jv(json!({"id": "b", "icon": {"16": "s.png", "128": "m.png", "512": "big.png"}})),
            ),
            ("m.png", PNG.to_vec()),
            ("s.png", b"x".to_vec()),
            ("big.png", b"y".to_vec()),
        ],
    );
    assert_eq!(jar_icon(&sized).unwrap().0, PNG);
    let others = [
        jar_at(
            &d.path().join("f.jar"),
            &[
                (
                    "META-INF/mods.toml",
                    b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"f\"\nlogoFile=\"logo.png\"\n"
                        .to_vec(),
                ),
                ("logo.png", PNG.to_vec()),
            ],
        ),
        jar_at(
            &d.path().join("q.jar"),
            &[
                (
                    "quilt.mod.json",
                    jv(json!({"quilt_loader": {"id": "q", "metadata": {"icon": "q.png"}}})),
                ),
                ("q.png", PNG.to_vec()),
            ],
        ),
        jar_at(
            &d.path().join("o.jar"),
            &[
                (
                    "mcmod.info",
                    jv(json!([{"modid": "o", "logoFile": "o.png"}])),
                ),
                ("o.png", PNG.to_vec()),
            ],
        ),
        jar_at(&d.path().join("p.jar"), &[("pack.png", PNG.to_vec())]),
    ];
    for j in &others {
        assert_eq!(jar_icon(j).unwrap().0, PNG, "{j:?}");
    }
    let mut over = PNG.to_vec();
    over.extend(vec![b'0'; 1 << 20]);
    for members in [
        vec![(
            "fabric.mod.json",
            jv(json!({"id": "a", "icon": "../../etc/passwd.png"})),
        )],
        vec![
            (
                "fabric.mod.json",
                jv(json!({"id": "a", "icon": "/abs.png"})),
            ),
            ("abs.png", PNG.to_vec()),
        ],
        vec![
            ("fabric.mod.json", jv(json!({"id": "a", "icon": "i.png"}))),
            ("i.png", b"<svg onload=alert(1)>".to_vec()),
        ],
        vec![
            ("fabric.mod.json", jv(json!({"id": "a", "icon": "i.png"}))),
            ("i.png", over),
        ],
        vec![("fabric.mod.json", jv(json!({"id": "a"})))],
    ] {
        assert!(jar_icon(&jar_at(&d.path().join("x.jar"), &members)).is_none());
    }
    std::fs::write(d.path().join("bad.jar"), b"not a zip").unwrap();
    assert!(jar_icon(&d.path().join("bad.jar")).is_none());
}

#[test]
fn served_checks_the_file_name_keeps_the_picture_and_remembers_none() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("game");
    std::fs::create_dir_all(game.join("mods")).unwrap();
    jar_at(
        &game.join("mods/a.jar"),
        &[
            ("fabric.mod.json", jv(json!({"id": "a", "icon": "i.png"}))),
            ("i.png", PNG.to_vec()),
        ],
    );
    jar_at(
        &game.join("mods/empty.jar.disabled"),
        &[("fabric.mod.json", jv(json!({"id": "e"})))],
    );
    let g = game.clone();
    let icons = ModIcons::new(d.path().join("cache"), move |_| Ok(g.clone()));
    let (path, mime) = icons.served("x", "a.jar").unwrap();
    assert!(
        mime == "image/png"
            && std::fs::read(&path).unwrap() == PNG
            && icons.served("x", "a.jar").unwrap().0 == path
    );
    assert!(
        icons.served("x", "empty.jar.disabled").is_none()
            && icons.served("x", "empty.jar.disabled").is_none()
    );
    for name in ["../a.jar", "a.txt", "sub/a.jar", "", "missing.jar"] {
        assert!(icons.served("x", name).is_none(), "{name}");
    }
}
