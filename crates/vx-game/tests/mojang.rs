//! Port of tests/test_mojang.py, case by case with the Python fixtures: rules, maven paths, library resolution, native
//! extraction, and the manifest / version meta cache against the Python fake server.

#[path = "../../vx-net/tests/fake/mod.rs"]
mod netfake;

use serde_json::{json, Map, Value};
use sha1::Digest;
use std::sync::Arc;
use vx_core::paths::Paths;
use vx_game::launch::mojang::{maven_path, Mojang};
use vx_game::launch::rules::{allowed, expand_args, OsInfo};
use vx_net::downloader::Downloader;

fn os(name: &str, arch: &str, version: &str) -> OsInfo {
    OsInfo {
        name: name.into(),
        arch: arch.into(),
        version: version.into(),
    }
}
fn linux() -> OsInfo {
    os("linux", "x86_64", "6.1.0")
}
fn win_new() -> OsInfo {
    os("windows", "x86_64", "10.0.22631")
}
fn win_old() -> OsInfo {
    os("windows", "x86_64", "10.0.16299")
}
fn mac() -> OsInfo {
    os("osx", "arm64", "14.5")
}
fn no_features() -> Map<String, Value> {
    Map::new()
}

#[test]
fn version_range_picks_one_gc() {
    // Shapes copied from Mojang's 26.4-snapshot-7.json
    let zgc = json!({"rules": [{"action": "allow", "os": {"name": "osx"}}, {"action": "allow", "os": {"name": "linux"}},
                   {"action": "allow", "os": {"name": "windows", "versionRange": {"min": "10.0.17134"}}}],
         "value": "-XX:+UseZGC"});
    let g1 = json!({"rules": [{"action": "allow", "os": {"name": "windows", "versionRange": {"max": "10.0.17134"}}}],
         "value": "-XX:+UseG1GC"});
    let args = json!([zgc, g1]);
    for (o, expected) in [
        (linux(), "-XX:+UseZGC"),
        (mac(), "-XX:+UseZGC"),
        (win_new(), "-XX:+UseZGC"),
        (win_old(), "-XX:+UseG1GC"),
        (os("windows", "x86_64", "10.0.17134"), "-XX:+UseZGC"),
    ] {
        assert_eq!(expand_args(&args, &o, &no_features()), [expected], "{o:?}");
    }
}

#[test]
fn rule_basics() {
    let f = no_features();
    assert!(allowed(&Value::Null, &linux(), &f) && allowed(&json!([]), &linux(), &f));
    assert!(!allowed(
        &json!([{"action": "allow", "os": {"name": "osx"}}]),
        &linux(),
        &f
    ));
    let not_mac = json!([{"action": "allow"}, {"action": "disallow", "os": {"name": "osx"}}]);
    assert!(allowed(&not_mac, &linux(), &f));
    assert!(!allowed(&not_mac, &mac(), &f));
    assert!(!allowed(
        &json!([{"action": "allow", "os": {"arch": "x86"}}]),
        &linux(),
        &f
    ));
    assert!(allowed(
        &json!([{"action": "allow", "os": {"version": "^10\\."}}]),
        &win_new(),
        &f
    ));
    assert!(!allowed(
        &json!([{"action": "allow", "os": {"version": "("}}]),
        &win_new(),
        &f
    ));
}

#[test]
fn features_and_multi_value() {
    let args = json!(["--a", {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}],
                    "value": ["--width", "1"]}]);
    assert_eq!(expand_args(&args, &linux(), &no_features()), ["--a"]);
    let on = json!({"has_custom_resolution": true});
    assert_eq!(
        expand_args(&args, &linux(), on.as_object().unwrap()),
        ["--a", "--width", "1"]
    );
}

#[test]
fn maven_paths() {
    assert_eq!(
        maven_path("org.ow2.asm:asm:9.6").unwrap(),
        "org/ow2/asm/asm/9.6/asm-9.6.jar"
    );
    assert_eq!(
        maven_path("a.b:c:1:natives-linux").unwrap(),
        "a/b/c/1/c-1-natives-linux.jar"
    );
}

#[test]
fn inside_refuses_escapes() {
    let d = tempfile::tempdir().unwrap();
    for bad in ["../x", "/etc/passwd", "a/../../b", "C:/x", "..\\x"] {
        let e = vx_core::fsutil::inside(d.path(), bad).unwrap_err();
        assert_eq!(e.code, "validation", "{bad}");
    }
}

fn make(d: &std::path::Path, base: Option<&str>) -> Mojang {
    let paths = Paths::new(d.join("home"));
    paths.ensure().unwrap();
    let mut m = Mojang::new(
        paths,
        Arc::new(Downloader::new(Arc::new(|| 4), None, None)),
        Some(linux()),
    );
    if let Some(b) = base {
        m.manifest_url = format!("{b}/manifest.json");
    }
    m
}

fn lib(name: &str, path: &str) -> Value {
    json!({"name": name, "downloads": {"artifact": {"path": path, "url": "http://x/l.jar", "sha1": "a".repeat(40), "size": 1}}})
}

#[test]
fn modern_libraries_follow_rules() {
    let d = tempfile::tempdir().unwrap();
    let mut native_linux = lib("org.lwjgl:lwjgl:3:natives-linux", "n/l.jar");
    native_linux["rules"] = json!([{"action": "allow", "os": {"name": "linux"}}]);
    let mut native_mac = lib("org.lwjgl:lwjgl:3:natives-macos", "n/m.jar");
    native_mac["rules"] = json!([{"action": "allow", "os": {"name": "osx"}}]);
    let meta = json!({"libraries": [lib("a:b:1", "a/b.jar"), native_linux, native_mac]});
    let libs = make(d.path(), None).libraries(&meta).unwrap();
    let names: Vec<String> = libs
        .classpath
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["b.jar", "l.jar"]);
    assert!(libs.natives.is_empty());
}

#[test]
fn legacy_natives_are_not_on_the_classpath() {
    let d = tempfile::tempdir().unwrap();
    let meta = json!({"libraries": [{"name": "org.lwjgl.lwjgl:lwjgl-platform:2.9", "natives": {"linux": "natives-linux"},
        "extract": {"exclude": ["META-INF/"]},
        "downloads": {"classifiers": {"natives-linux": {"path": "n/lin.jar", "url": "http://x/n", "sha1": "b".repeat(40), "size": 1}}}}]});
    let libs = make(d.path(), None).libraries(&meta).unwrap();
    assert!(libs.classpath.is_empty());
    assert_eq!(libs.items.len(), 1);
    assert_eq!(libs.natives[0].0.file_name().unwrap(), "lin.jar");
    assert_eq!(libs.natives[0].1, ["META-INF/"]);
}

#[test]
fn a_bad_library_path_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let e = make(d.path(), None)
        .libraries(&json!({"libraries": [lib("x:y:1", "../../evil.jar")]}))
        .unwrap_err();
    assert_eq!(e.code, "validation");
}

#[test]
fn a_malformed_library_is_readable() {
    let d = tempfile::tempdir().unwrap();
    let e = make(d.path(), None)
        .libraries(&json!({"id": "1", "libraries": [{"name": "x", "downloads": {"artifact": {"path": 1}}}]}))
        .unwrap_err();
    assert!(e.message.contains("damaged"), "{}", e.message);
}

fn zip_of(path: &std::path::Path, entries: &[(&str, &str)]) {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (n, c) in entries {
        z.start_file(*n, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(c.as_bytes()).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn natives_extraction_skips_excluded_and_unsafe() {
    let d = tempfile::tempdir().unwrap();
    let m = make(d.path(), None);
    let jar = d.path().join("n.jar");
    zip_of(
        &jar,
        &[("liblwjgl.so", "so"), ("META-INF/MANIFEST.MF", "x")],
    );
    let root = m
        .extract_natives("1.8", &[(jar.clone(), vec!["META-INF/".into()])])
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("liblwjgl.so")).unwrap(),
        "so"
    );
    assert!(root.join("java/liblwjgl.so").exists());
    assert!(!root.join("META-INF").exists());
    zip_of(&jar, &[("../evil.so", "x")]);
    let e = m.extract_natives("1.9", &[(jar, vec![])]).unwrap_err();
    assert_eq!(e.code, "validation");
}

fn publish_manifest(s: &netfake::FakeServer, versions: Value) {
    let body = json!({"latest": {"release": "1"}, "versions": versions});
    s.file("/manifest.json", body.to_string().as_bytes());
}

#[test]
fn the_manifest_is_cached_and_an_outage_falls_back_to_it() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    publish_manifest(
        &s,
        json!([{"id": "1", "type": "release", "url": "http://x", "releaseTime": "t"}]),
    );
    let m = make(d.path(), Some(&s.base));
    assert_eq!(m.list_versions(false).unwrap()["versions"][0]["id"], "1");
    m.list_versions(false).unwrap();
    assert_eq!(s.hits("/manifest.json"), 1);
    s.file("/manifest.json", b""); // the fake has no delete: an empty body is not a manifest, like a dead server
    s.faults(
        "/manifest.json",
        json!([500, 500, 500, 500, 500, 500, 500, 500]),
    );
    let out = m.list_versions(true).unwrap();
    assert_eq!(out["stale"], true);
    assert!(!out["versions"].as_array().unwrap().is_empty());
}

#[test]
fn no_manifest_at_all_is_readable() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let mut m = make(d.path(), Some(&s.base));
    m.manifest_url = format!("{}/nope", s.base);
    let e = m.list_versions(false).unwrap_err();
    assert!(e.message.contains("Could not reach"), "{}", e.message);
}

#[test]
fn a_bad_manifest_is_readable() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    s.file("/manifest.json", b"<html>");
    let e = make(d.path(), Some(&s.base))
        .list_versions(false)
        .unwrap_err();
    assert!(e.message.contains("invalid data"), "{}", e.message);
}

#[test]
fn the_version_meta_hash_is_checked_and_a_tampered_copy_is_downloaded_again() {
    let Some(s) = netfake::FakeServer::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let body = json!({"id": "1", "mainClass": "M"})
        .to_string()
        .into_bytes();
    s.file("/1.json", &body);
    publish_manifest(
        &s,
        json!([{"id": "1", "url": format!("{}/1.json", s.base), "sha1": hex::encode(sha1::Sha1::digest(&body))}]),
    );
    let m = make(d.path(), Some(&s.base));
    assert_eq!(m.meta("1").unwrap()["mainClass"], "M");
    m.meta("1").unwrap();
    assert_eq!(s.hits("/1.json"), 1);
    std::fs::write(
        m.version_dir("1").unwrap().join("1.json"),
        r#"{"id":"tampered"}"#,
    )
    .unwrap();
    assert_eq!(m.meta("1").unwrap()["mainClass"], "M");
    assert_eq!(s.hits("/1.json"), 2);
    assert_eq!(m.meta("2").unwrap_err().code, "not_found");
}
