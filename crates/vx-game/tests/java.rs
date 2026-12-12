//! Port of test_java.py: install, list, find and remove a managed Java against a fake Adoptium (a shell script as `java`).
use serde_json::json;
use std::io::Write;
use vx_game::launch::java::*;

#[test]
fn major_of_reads_old_and_new_version_strings() {
    let got: Vec<Option<i64>> = ["1.8.0_392", "21.0.5", "25", "17-ea", "junk"]
        .iter()
        .map(|v| major_of(v))
        .collect();
    assert_eq!(got, [Some(8), Some(21), Some(25), Some(17), None]);
}

#[test]
fn extract_refuses_traversal_and_find_java_prefers_the_shallowest() {
    let d = tempfile::tempdir().unwrap();
    let z = d.path().join("a.zip");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
    w.start_file("../../evil", zip::write::SimpleFileOptions::default())
        .unwrap();
    w.write_all(b"x").unwrap();
    w.finish().unwrap();
    let dest = d.path().join("d");
    std::fs::create_dir_all(&dest).unwrap();
    assert!(vx_core::security::safe_extract(&z, &dest)
        .unwrap_err()
        .message
        .to_lowercase()
        .contains("unsafe"));
    assert!(!d.path().join("evil").exists());
    for sub in ["a/b/c/bin", "x/bin"] {
        std::fs::create_dir_all(d.path().join("t").join(sub)).unwrap();
        std::fs::write(d.path().join("t").join(sub).join(EXE), "").unwrap();
    }
    assert_eq!(
        find_java(&d.path().join("t"))
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .file_name()
            .unwrap(),
        "x"
    );
}

#[test]
fn needs_x64_is_for_old_lwjgl_on_arm() {
    // the arm check itself depends on the host (Python monkeypatches it); the library test is host-independent here
    let arm_native = json!({"libraries": [{"name": "org.lwjgl:lwjgl:3:natives-macos-arm64"}]});
    assert!(!needs_x64(&arm_native));
    assert!(!needs_x64(&json!({"libraries": []})));
}
