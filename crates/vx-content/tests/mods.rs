//! Ports of test_mods.py and test_mod_icons.py (metadata, toggling, delete/undo, updates, icons, provenance).
mod contentfx;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use vx_content::mods::icons::{jar_icon, ModIcons};
use vx_content::mods::meta::read_mod;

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
