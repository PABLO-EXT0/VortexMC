//! Picture rules for mod jars (Fabric, Quilt, Forge, NeoForge, mcmod.info) and for resource and shader packs,
//! zip or folder: built from in-memory zip fixtures, no network.
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use vx_content::mods::icons::{jar_icon, ModIcons};

const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
    1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0d, 0x49, 0x44, 0x41, 0x54,
    0x78, 0x9c, 0x63, 0x60, 0, 0, 2, 0, 0, 1, 0xe2, 0x21, 0xbc, 0x33, 0, 0, 0, 0, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// A second, different PNG (same header, other trailing bytes) so a replaced picture is detectable.
fn png_b() -> Vec<u8> {
    let mut v = PNG.to_vec();
    v.extend_from_slice(b"tail");
    v
}

fn zip_bytes(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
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

fn write_zip(p: &Path, files: &[(&str, Vec<u8>)]) -> PathBuf {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, zip_bytes(files)).unwrap();
    p.to_path_buf()
}

/// The picture a jar yields, as bytes (None when no picture).
fn icon_of(files: &[(&str, Vec<u8>)]) -> Option<Vec<u8>> {
    let d = tempfile::tempdir().unwrap();
    let jar = write_zip(&d.path().join("m.jar"), files);
    jar_icon(&jar).map(|(bytes, _, _)| bytes)
}

#[test]
fn fabric_icon_as_a_string_or_a_size_map_picks_the_largest_up_to_512() {
    assert_eq!(
        icon_of(&[
            (
                "fabric.mod.json",
                jv(json!({"id": "a", "icon": "assets/a/icon.png"}))
            ),
            ("assets/a/icon.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    // 1024 is above the cap, so 512 is the largest that fits.
    assert_eq!(
        icon_of(&[
            (
                "fabric.mod.json",
                jv(
                    json!({"id": "b", "icon": {"16": "s.png", "128": "m.png", "512": "big.png", "1024": "huge.png"}})
                ),
            ),
            ("s.png", b"x".to_vec()),
            ("m.png", b"y".to_vec()),
            ("big.png", png_b()),
            ("huge.png", b"z".to_vec()),
        ]),
        Some(png_b())
    );
}

#[test]
fn quilt_icon_string_or_map() {
    assert_eq!(
        icon_of(&[
            (
                "quilt.mod.json",
                jv(json!({"quilt_loader": {"id": "q", "metadata": {"icon": "q.png"}}})),
            ),
            ("q.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    assert_eq!(
        icon_of(&[
            (
                "quilt.mod.json",
                jv(
                    json!({"quilt_loader": {"id": "q", "metadata": {"icon": {"16": "a.png", "64": "b.png"}}}})
                ),
            ),
            ("a.png", b"a".to_vec()),
            ("b.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
}

#[test]
fn neoforge_and_forge_tomls_top_level_and_per_mod_logo() {
    let neo = b"modLoader=\"javafml\"\nlogoFile=\"top.png\"\n[[mods]]\nmodId=\"n\"\nlogoFile=\"per.png\"\n".to_vec();
    // Only the top-level logo exists: it is used.
    assert_eq!(
        icon_of(&[
            ("META-INF/neoforge.mods.toml", neo.clone()),
            ("top.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    // The per-mod logo is used when the top-level one is not in the jar.
    assert_eq!(
        icon_of(&[
            ("META-INF/neoforge.mods.toml", neo),
            ("per.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    let forge = b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"f\"\nlogoFile=\"logo.png\"\n".to_vec();
    assert_eq!(
        icon_of(&[("META-INF/mods.toml", forge), ("logo.png", PNG.to_vec())]),
        Some(PNG.to_vec())
    );
}

#[test]
fn mcmod_info_logo_and_the_modid_asset_fallbacks() {
    assert_eq!(
        icon_of(&[
            (
                "mcmod.info",
                jv(json!([{"modid": "o", "logoFile": "o.png"}]))
            ),
            ("o.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    // No declared logo: assets/<modid>/icon.png, then icon.png, then pack.png.
    assert_eq!(
        icon_of(&[
            ("fabric.mod.json", jv(json!({"id": "k"}))),
            ("assets/k/icon.png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    assert_eq!(
        icon_of(&[
            ("fabric.mod.json", jv(json!({"id": "k"}))),
            ("icon.png", PNG.to_vec())
        ]),
        Some(PNG.to_vec())
    );
    assert_eq!(
        icon_of(&[
            ("fabric.mod.json", jv(json!({"id": "k"}))),
            ("pack.png", PNG.to_vec())
        ]),
        Some(PNG.to_vec())
    );
}

#[test]
fn leading_slash_dot_slash_backslash_and_uppercase_names_are_normalised() {
    for icon in [
        "/assets/a/icon.png",
        "./assets/a/icon.png",
        "assets\\a\\icon.png",
    ] {
        assert_eq!(
            icon_of(&[
                ("fabric.mod.json", jv(json!({"id": "a", "icon": icon}))),
                ("assets/a/icon.png", PNG.to_vec()),
            ]),
            Some(PNG.to_vec()),
            "{icon}"
        );
    }
    assert_eq!(
        icon_of(&[
            (
                "fabric.mod.json",
                jv(json!({"id": "u", "icon": "Logo.PNG"}))
            ),
            ("Logo.PNG", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
    // A name with characters the old filter refused is still read by its exact name.
    assert_eq!(
        icon_of(&[
            (
                "fabric.mod.json",
                jv(json!({"id": "v", "icon": "art/icon@2x (1).png"}))
            ),
            ("art/icon@2x (1).png", PNG.to_vec()),
        ]),
        Some(PNG.to_vec())
    );
}

#[test]
fn parent_paths_and_non_pictures_are_refused() {
    assert!(icon_of(&[
        (
            "fabric.mod.json",
            jv(json!({"id": "x", "icon": "../evil.png"}))
        ),
        ("evil.png", PNG.to_vec()),
    ])
    .is_none());
    // A declared file that is not really a picture is not used.
    assert!(icon_of(&[
        (
            "fabric.mod.json",
            jv(json!({"id": "x", "icon": "fake.png"}))
        ),
        ("fake.png", b"not a picture".to_vec()),
    ])
    .is_none());
}

#[test]
fn resource_pack_zip_uses_pack_png_and_refuses_a_non_picture() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("game");
    write_zip(
        &game.join("resourcepacks/with.zip"),
        &[
            (
                "pack.mcmeta",
                jv(json!({"pack": {"pack_format": 15, "description": "x"}})),
            ),
            ("pack.png", PNG.to_vec()),
        ],
    );
    write_zip(
        &game.join("resourcepacks/fake.zip"),
        &[
            ("pack.mcmeta", jv(json!({"pack": {"pack_format": 15}}))),
            ("pack.png", b"nope".to_vec()),
        ],
    );
    let g = game.clone();
    let icons = ModIcons::new(d.path().join("cache"), move |_| Ok(g.clone()));
    let (path, mime) = icons.served_pack("x", "resourcepacks/with.zip").unwrap();
    assert_eq!(mime, "image/png");
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
    assert!(icons.served_pack("x", "resourcepacks/fake.zip").is_none());
}

#[test]
fn shader_pack_zip_with_and_without_a_logo() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("game");
    write_zip(
        &game.join("shaderpacks/bare.zip"),
        &[("shaders/composite.fsh", b"void main(){}".to_vec())],
    );
    write_zip(
        &game.join("shaderpacks/logo.zip"),
        &[
            ("shaders/logo.png", PNG.to_vec()),
            ("shaders/composite.fsh", b"x".to_vec()),
        ],
    );
    write_zip(
        &game.join("shaderpacks/root.zip"),
        &[
            ("pack.png", PNG.to_vec()),
            ("shaders/composite.fsh", b"x".to_vec()),
        ],
    );
    let g = game.clone();
    let icons = ModIcons::new(d.path().join("cache"), move |_| Ok(g.clone()));
    assert!(icons.served_pack("x", "shaderpacks/bare.zip").is_none());
    assert!(icons.served_pack("x", "shaderpacks/logo.zip").is_some());
    assert!(icons.served_pack("x", "shaderpacks/root.zip").is_some());
}

#[test]
fn folder_packs_read_their_picture_and_pick_up_a_new_one() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("game");
    let pack = game.join("resourcepacks/Folder Pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::write(
        pack.join("pack.mcmeta"),
        jv(json!({"pack": {"pack_format": 15}})),
    )
    .unwrap();
    let shader = game.join("shaderpacks/Folder Shader");
    std::fs::create_dir_all(shader.join("shaders")).unwrap();
    let g = game.clone();
    let icons = ModIcons::new(d.path().join("cache"), move |_| Ok(g.clone()));
    // No picture yet: nothing, and the "none" answer is remembered for the same folder state.
    assert!(icons
        .served_pack("x", "resourcepacks/Folder Pack")
        .is_none());
    std::fs::write(pack.join("pack.png"), PNG).unwrap();
    let (path, _) = icons.served_pack("x", "resourcepacks/Folder Pack").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
    // A shader folder with only a logo.
    std::fs::write(shader.join("logo.png"), png_b()).unwrap();
    let (path, _) = icons.served_pack("x", "shaderpacks/Folder Shader").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), png_b());
    // A higher-priority picture added later wins.
    std::fs::write(shader.join("pack.png"), PNG).unwrap();
    let (path, _) = icons.served_pack("x", "shaderpacks/Folder Shader").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
}

#[test]
fn a_changed_pack_file_is_read_again_and_bad_ids_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let game = d.path().join("game");
    let zip = game.join("resourcepacks/a.zip");
    write_zip(&zip, &[("pack.png", PNG.to_vec())]);
    let g = game.clone();
    let icons = ModIcons::new(d.path().join("cache"), move |_| Ok(g.clone()));
    let first = icons.served_pack("x", "resourcepacks/a.zip").unwrap().0;
    assert_eq!(std::fs::read(&first).unwrap(), PNG);
    // A different size makes a new cache name, so the new picture is read.
    write_zip(&zip, &[("pack.png", png_b())]);
    let second = icons.served_pack("x", "resourcepacks/a.zip").unwrap().0;
    assert_eq!(std::fs::read(&second).unwrap(), png_b());
    for rel in [
        "../a.zip",
        "resourcepacks/../a.zip",
        "mods/a.zip",
        "resourcepacks/",
        "resourcepacks/.hidden.zip",
        "resourcepacks/sub/a.zip",
        "a.zip",
        "resourcepacks/missing.zip",
    ] {
        assert!(icons.served_pack("x", rel).is_none(), "{rel}");
    }
}
