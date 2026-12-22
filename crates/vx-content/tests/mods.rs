//! Ports of test_mods.py and test_mod_icons.py (metadata, toggling, delete/undo, updates, icons, provenance).
mod common;
mod contentfx;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_content::content::snapshots::Snapshots;
use vx_content::content::store::ContentStore;
use vx_content::mods::icons::{jar_icon, ModIcons};
use vx_content::mods::manager::Mods;
use vx_content::mods::meta::read_mod;
use vx_content::trash::Trash;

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
                jv(json!({"id": "b", "icon": {"16": "s.png", "128": "m.png", "1024": "big.png"}})),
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
                jv(json!({"id": "a", "icon": "/missing-abs.png"})),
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

#[test]
fn served_file_reads_a_packages_root_icon_once_and_remembers_none() {
    let d = tempfile::tempdir().unwrap();
    let with = jar_at(
        &d.path().join("pack.hmod"),
        &[
            (
                "horizon-mod.toml",
                b"id = \"pack\"\nversion = \"1\"\n".to_vec(),
            ),
            ("icon.png", PNG.to_vec()),
        ],
    );
    let without = jar_at(
        &d.path().join("bare.hmod"),
        &[(
            "horizon-mod.toml",
            b"id = \"bare\"\nversion = \"1\"\n".to_vec(),
        )],
    );
    let icons = ModIcons::new(d.path().join("cache"), |_| Ok(PathBuf::new()));
    let (path, mime) = icons.served_file(&with).unwrap();
    assert_eq!(mime, "image/png");
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
    // the second call finds the cached picture: same path, no new file in the cache folder
    assert_eq!(icons.served_file(&with).unwrap().0, path);
    assert_eq!(
        std::fs::read_dir(d.path().join("cache")).unwrap().count(),
        1
    );
    assert!(icons.served_file(&without).is_none());
    assert!(icons.served_file(&without).is_none());
    assert!(icons.served_file(&d.path().join("missing.hmod")).is_none());
}

struct M {
    _env: Env,
    mods: Arc<Mods>,
    trash: Arc<Trash>,
    game: PathBuf,
    iid: String,
}

fn mods_fixture() -> M {
    let env = Env::new();
    let store = Arc::new(ContentStore::new(env.instances.clone()));
    let snaps = Snapshots::new(env.instances.clone(), store.clone());
    let a = env.active.clone();
    let act: Arc<dyn Fn(&str) -> bool + Send + Sync> =
        Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i));
    let a2 = act.clone();
    let trash = Arc::new(Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 64}),
        None,
        move |i| a2(i),
    ));
    let mods = Mods::new(env.instances.clone(), store, snaps, act, trash.clone());
    let iid = Env::id(&env.a);
    let game = env.instances.game_dir(&iid).unwrap();
    M {
        _env: env,
        mods,
        trash,
        game,
        iid,
    }
}

#[test]
fn a_disabled_mod_restored_under_a_new_name_stays_visible_and_can_be_turned_on() {
    let m = mods_fixture();
    std::fs::create_dir_all(m.game.join("mods")).unwrap();
    std::fs::write(m.game.join("mods/x.jar.disabled"), b"old").unwrap();
    let item = m
        .trash
        .put(
            "mod",
            &m.game.join("mods/x.jar.disabled"),
            "x.jar.disabled",
            &m.iid,
            None,
        )
        .unwrap();
    std::fs::write(m.game.join("mods/x.jar.disabled"), b"new").unwrap();
    let done = m.trash.restore(&item["id"], "copy").unwrap();
    assert_eq!(done["name"], "x (restored).jar.disabled");
    let found = m.mods.scan(&m.iid, "fabric").unwrap();
    let row = found
        .iter()
        .find(|r| r["file"] == "x (restored).jar.disabled")
        .expect("the restored mod is listed");
    assert_eq!(row["enabled"], false);
    assert!(m
        .mods
        .toggle(&m.iid, &json!("mods/x (restored).jar"), true)
        .unwrap());
    assert!(m.game.join("mods/x (restored).jar").is_file());
}

#[test]
fn undoing_a_mod_delete_is_all_or_nothing_when_one_copy_clashes() {
    let m = mods_fixture();
    std::fs::create_dir_all(m.game.join("mods")).unwrap();
    std::fs::write(m.game.join("mods/a.jar"), b"on").unwrap();
    std::fs::write(m.game.join("mods/a.jar.disabled"), b"off").unwrap();
    let change = m.mods.delete(&m.iid, &json!("mods/a.jar")).unwrap();
    assert_eq!(m.trash.list().len(), 2);
    // something took the place of the off copy meanwhile
    std::fs::write(m.game.join("mods/a.jar.disabled"), b"other").unwrap();
    assert_eq!(
        m.mods.undo(&m.iid, &change).unwrap_err().code,
        "trash_conflict"
    );
    assert!(!m.game.join("mods/a.jar").exists());
    assert_eq!(
        m.trash.list().len(),
        2,
        "both copies are still in the trash"
    );
    std::fs::remove_file(m.game.join("mods/a.jar.disabled")).unwrap();
    m.mods.undo(&m.iid, &change).unwrap();
    assert!(m.game.join("mods/a.jar").is_file() && m.game.join("mods/a.jar.disabled").is_file());
    assert!(m.trash.list().is_empty());
}

#[test]
fn an_upper_case_jar_can_be_turned_off_on_and_deleted() {
    let m = mods_fixture();
    std::fs::create_dir_all(m.game.join("mods")).unwrap();
    std::fs::write(m.game.join("mods/Foo.JAR"), b"x").unwrap();
    assert!(!m
        .mods
        .toggle(&m.iid, &json!("mods/Foo.JAR"), false)
        .unwrap());
    assert!(m.game.join("mods/Foo.JAR.disabled").is_file());
    assert!(m.mods.toggle(&m.iid, &json!("mods/Foo.JAR"), true).unwrap());
    assert!(m.game.join("mods/Foo.JAR").is_file());
    // a turned-off copy whose suffix is upper case is found and turned on
    std::fs::write(m.game.join("mods/Bar.JAR.DISABLED"), b"y").unwrap();
    assert!(m.mods.toggle(&m.iid, &json!("mods/Bar.JAR"), true).unwrap());
    assert!(m.game.join("mods/Bar.JAR").is_file());
    assert!(!m.game.join("mods/Bar.JAR.DISABLED").exists());
    m.mods.delete(&m.iid, &json!("mods/Bar.JAR")).unwrap();
    m.mods.delete(&m.iid, &json!("mods/Foo.JAR")).unwrap();
    assert!(m.mods.scan(&m.iid, "fabric").unwrap().is_empty());
}

#[test]
fn the_native_first_paint_can_defer_findings_without_changing_normal_lists() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let m = mods_fixture();
    std::fs::create_dir_all(m.game.join("mods")).unwrap();
    std::fs::write(m.game.join("mods/example.jar"), b"fixture").unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = calls.clone();
    *m.mods.problems.lock().unwrap() = Some(Arc::new(move |_| {
        observed.fetch_add(1, Ordering::SeqCst);
        Ok(std::collections::HashMap::from([(
            "mods/example.jar".into(),
            vec![json!({"id":"fixture","severity":"red","title":"Incompatible"})],
        )]))
    }));
    let early = m.mods.list_with_problems(&m.iid, false).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(early["mods"][0]["file"], "example.jar");
    assert_eq!(early["mods"][0]["problems"], json!([]));
    let normal = m.mods.list(&m.iid).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(normal["mods"][0]["level"], "red");
    assert_eq!(normal["mods"][0]["path"], early["mods"][0]["path"]);
}
