//! Synthetic registry native archives. No native code is compiled or executed.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path, sync::Arc};
use vx_core::{events::EventBus, tasks::Task};
use vx_horizon::{bundle, registry::Registry, store::ModStore, Span};
use vx_net::downloader::Downloader;

const HORIZON: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MIXINS: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn archive(path: &Path, mixins: &str) {
    let manifest = format!("id = \"sample\"\nname = \"Sample\"\nversion = \"1.0.0\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\n[native]\ngame = \"26.3\"\nhorizon = \"{HORIZON}\"\nmixins = \"{mixins}\"\n");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in [
        ("horizon-mod.toml", manifest.as_str()),
        (
            "Cargo.toml",
            "[package]\nname = \"sample\"\nversion = \"1.0.0\"\n",
        ),
        ("src/lib.rs", "// fixture only\n"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn metadata(path: &Path, api: &str) -> (Value, Value) {
    let bytes = std::fs::read(path).unwrap();
    (
        json!({"id":"sample", "kind":"native-mod"}),
        json!({"version":"1.0.0", "game":"26.3", "api":api, "file":{"size":bytes.len(), "sha256":hex::encode(Sha256::digest(&bytes))}}),
    )
}

fn registry(dir: &Path) -> Registry {
    Registry::new(dir, Arc::new(Downloader::new(Arc::new(|| 1), None, None)))
}

#[test]
fn native_hmod_verifies_and_is_discovered_as_native() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.hmod");
    archive(&path, MIXINS);
    let api = format!("native-1/{HORIZON}/{MIXINS}");
    let (project, version) = metadata(&path, &api);
    let reg = registry(tmp.path());
    let mut project = project;
    project["versions"] = json!([version]);
    *reg.index_override.lock().unwrap() =
        Some(json!({"schema":1,"projects":[project],"revoked":[]}));
    let source = path.clone();
    *reg.fetch_hook.lock().unwrap() = Some(Box::new(move |_, _| Ok(source.clone())));
    let task = Task::detached("test install", EventBus::new());
    let store = ModStore::new(tmp.path().join("instance"));
    let info = reg
        .install(&store, "sample", &Span::whole(&task), "26.3")
        .unwrap();
    assert_eq!(info.kind, "native");
    assert_eq!(info.native.as_ref().unwrap().mixins, MIXINS);
    let rows = store.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["kind"], "native");
    assert!(rows[0]["error"].is_null());
}

#[test]
fn native_hmod_rejects_mismatched_registry_pins_and_bad_checksum() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.hmod");
    archive(&path, MIXINS);
    let (project, mut version) = metadata(&path, &format!("native-1/{HORIZON}/{HORIZON}"));
    let reg = registry(tmp.path());
    assert!(reg.verify(&path, &project, &version).is_err());
    version["api"] = json!(format!("native-1/{HORIZON}/{MIXINS}"));
    version["file"]["sha256"] = json!("0".repeat(64));
    assert!(reg.verify(&path, &project, &version).is_err());
}

#[test]
fn native_hmod_rejects_invalid_pins() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.hmod");
    archive(&path, "not-a-commit");
    assert!(bundle::read_file(&path).is_err());
}

fn write_archive(path: &Path, entries: &[(&str, &str)]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn legacy_native_and_content_remain_distinct() {
    let tmp = tempfile::tempdir().unwrap();
    let legacy = tmp.path().join("sample.hnmod");
    let native = json!({"schema":1,"id":"sample","version":"1.0.0","game":"26.3","horizon":HORIZON,"mixins":MIXINS}).to_string();
    let mixin = format!("[mod]\nid = \"sample\"\nversion = \"1.0.0\"\n[compatibility]\nhorizon_revision = \"{HORIZON}\"\n");
    write_archive(
        &legacy,
        &[
            ("horizon-native.json", &native),
            ("mixins/sample/horizon-mixin.toml", &mixin),
        ],
    );
    let (project, version) = metadata(&legacy, &format!("native-1/{HORIZON}/{MIXINS}"));
    let reg = registry(tmp.path());
    let info = reg.verify(&legacy, &project, &version).unwrap();
    assert_eq!(info.kind, "native");
    assert!(!info.native.unwrap().flat);

    let content = tmp.path().join("sample.hmod");
    write_archive(&content, &[("horizon-mod.toml", "id = \"sample\"\nversion = \"1.0.0\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\n")]);
    let (mut project, version) = metadata(&content, "0.2");
    project["kind"] = json!("mod");
    let info = reg.verify(&content, &project, &version).unwrap();
    assert_eq!(info.kind, "content");
    assert!(info.native.is_none());
    let mut wrong_kind = project;
    wrong_kind["kind"] = json!("native-mod");
    assert!(reg.verify(&content, &wrong_kind, &version).is_err());
}

#[test]
fn native_hmod_checks_identity_game_size_and_each_pin() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("sample.hmod");
    archive(&path, MIXINS);
    let (project, version) = metadata(&path, &format!("native-1/{HORIZON}/{MIXINS}"));
    let reg = registry(tmp.path());
    for (field, wrong) in [
        ("game", json!("26.2")),
        ("api", json!(format!("native-1/{MIXINS}/{MIXINS}"))),
        ("api", json!(format!("native-1/{HORIZON}/{HORIZON}"))),
        ("api", json!("0.2")),
    ] {
        let mut v = version.clone();
        v[field] = wrong;
        assert!(reg.verify(&path, &project, &v).is_err(), "{field}");
    }
    let mut wrong_project = project.clone();
    wrong_project["id"] = json!("another");
    assert!(reg.verify(&path, &wrong_project, &version).is_err());
    let mut wrong_version = version.clone();
    wrong_version["version"] = json!("2.0.0");
    assert!(reg.verify(&path, &project, &wrong_version).is_err());
    let mut wrong_size = version;
    wrong_size["file"]["size"] = json!(1);
    assert!(reg.verify(&path, &project, &wrong_size).is_err());
}

/// Optional read-only check of a cached registry archive. Set VORTEX_TEST_ARCHIVE
/// and VORTEX_TEST_INDEX, then run with --ignored. No files are installed or built.
#[test]
#[ignore = "requires an explicitly supplied cached archive and registry index"]
fn cached_dynamic_fps_verifies_without_installing() {
    let path =
        std::path::PathBuf::from(std::env::var_os("VORTEX_TEST_ARCHIVE").expect("archive path"));
    let index_path =
        std::path::PathBuf::from(std::env::var_os("VORTEX_TEST_INDEX").expect("index path"));
    let index: Value = serde_json::from_slice(&std::fs::read(index_path).unwrap()).unwrap();
    let project = index["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "dynamicfps")
        .unwrap();
    let version = project["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["version"] == "0.2.2")
        .unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let info = registry(tmp.path())
        .verify(&path, project, version)
        .unwrap();
    assert_eq!(info.kind, "native");
    assert_eq!(info.id, "dynamicfps");
    assert_eq!(info.version, "0.2.2");
    assert!(info.native.unwrap().flat);
}
