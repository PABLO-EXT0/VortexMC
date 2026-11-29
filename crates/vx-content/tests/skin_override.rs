//! Port of test_skin_override.py: a skin-loading mod in an instance wins over the launcher's skin.
use std::io::Write;
use std::path::Path;
use vx_content::mods::skin_override::skin_mod_in;

fn jar(path: &Path, id: &str, name: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(
        serde_json::json!({"schemaVersion": 1, "id": id, "version": "1.0", "name": name})
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    z.finish().unwrap();
}

#[test]
fn enabled_skin_mod_is_found_by_id_not_by_file_name() {
    let d = tempfile::tempdir().unwrap();
    jar(
        &d.path().join("mods/totally-unrelated-name.jar"),
        "customskinloader",
        "CustomSkinLoader",
    );
    assert_eq!(skin_mod_in(d.path()).as_deref(), Some("CustomSkinLoader"));
}

#[test]
fn disabled_skin_mod_does_not_count() {
    let d = tempfile::tempdir().unwrap();
    jar(
        &d.path().join("mods/csl.jar.disabled"),
        "customskinloader",
        "x",
    );
    assert_eq!(skin_mod_in(d.path()), None);
}

#[test]
fn no_skin_mod_means_launcher_skin() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(skin_mod_in(d.path()), None); // no mods folder
    jar(
        &d.path().join("mods/customskinloader.jar"),
        "sodium",
        "Sodium",
    ); // named like the mod, but is not
    std::fs::write(d.path().join("mods/broken.jar"), b"not a jar").unwrap();
    assert_eq!(skin_mod_in(d.path()), None);
}
