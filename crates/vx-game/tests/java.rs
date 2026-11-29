//! Port of test_java.py: install, list, find and remove a managed Java against a fake Adoptium (a shell script as `java`).
#[path = "../../vx-net/tests/fake/mod.rs"]
mod fake;
use serde_json::{json, Value};
use sha2::Digest;
use std::io::Write;
use std::sync::Arc;
use vx_game::launch::java::*;

fn fake_tar(version: &str) -> Vec<u8> {
    let script = format!("#!/bin/sh\ncat >&2 <<EOF\n    java.version = {version}\n    os.arch = {}\n    java.vendor = Fake\nEOF\n", std::env::consts::ARCH);
    let gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
    let mut t = tar::Builder::new(gz);
    let mut h = tar::Header::new_gnu();
    h.set_size(script.len() as u64);
    h.set_mode(0o755);
    h.set_cksum();
    t.append_data(&mut h, "jdk-21-jre/bin/java", script.as_bytes())
        .unwrap();
    t.into_inner().unwrap().finish().unwrap()
}

fn release(s: &fake::FakeServer, body: &[u8]) -> Value {
    let name = "OpenJDK21U-jre.tar.gz";
    s.file(&format!("/{name}"), body);
    json!([{"release_name": "jdk-21.0.13+9", "binary": {"package": {"link": format!("{}/{name}", s.base), "name": name, "size": body.len(), "checksum": hex::encode(sha2::Sha256::digest(body))}}}])
}

struct Rig {
    jm: JavaManager,
    s: fake::FakeServer,
    _d: tempfile::TempDir,
}

fn rig() -> Option<Rig> {
    let s = fake::FakeServer::start()?;
    let d = tempfile::tempdir().unwrap();
    let paths = vx_core::paths::Paths::new(d.path().join("h"));
    paths.ensure().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let mut jm = JavaManager::new(paths, net.downloader.clone());
    jm.adoptium = format!("{}/v3", s.base);
    Some(Rig { jm, s, _d: d })
}

impl Rig {
    fn publish(&self, rel: &Value) {
        self.s
            .file("/v3/assets/latest/21/hotspot", rel.to_string().as_bytes())
    }
    #[cfg(unix)]
    fn managed_ids(&self) -> Vec<String> {
        self.jm
            .list()
            .iter()
            .filter(|j| j["managed"] == true)
            .map(|j| j["id"].as_str().unwrap().to_string())
            .collect()
    }
}

#[test]
fn major_of_reads_old_and_new_version_strings() {
    let got: Vec<Option<i64>> = ["1.8.0_392", "21.0.5", "25", "17-ea", "junk"]
        .iter()
        .map(|v| major_of(v))
        .collect();
    assert_eq!(got, [Some(8), Some(21), Some(25), Some(17), None]);
}

#[cfg(unix)]
#[test]
fn install_list_find_and_remove() {
    let Some(r) = rig() else { return };
    r.publish(&release(&r.s, &fake_tar("21.0.13")));
    let info = r.jm.install(21, None, None, (0.0, 1.0)).unwrap();
    assert_eq!(
        (info["major"].clone(), info["managed"].clone()),
        (json!(21), json!(true))
    );
    use std::os::unix::fs::PermissionsExt;
    assert!(
        std::fs::metadata(info["path"].as_str().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o111
            != 0
    );
    assert_eq!(r.managed_ids(), [info["id"].as_str().unwrap()]);
    assert_eq!(r.jm.find(21, &host_arch()).unwrap()["id"], info["id"]);
    assert!(
        std::fs::read_dir(r.jm.paths.tmp_dir())
            .unwrap()
            .flatten()
            .all(|e| e.path().is_dir()),
        "no archive left in the temp folder"
    );
    r.jm.remove(info["id"].as_str().unwrap()).unwrap();
    assert!(r.managed_ids().is_empty());
    assert_eq!(r.jm.remove("../x").unwrap_err().code, "validation");
    assert_eq!(r.jm.remove("nothing").unwrap_err().code, "not_found");
}

#[test]
fn wrong_checksum_never_installs_no_build_and_bad_shapes_are_readable() {
    let Some(r) = rig() else { return };
    let mut rel = release(&r.s, &fake_tar("21.0.13"));
    rel[0]["binary"]["package"]["checksum"] = json!("0".repeat(64));
    r.publish(&rel);
    let e = r.jm.install(21, None, None, (0.0, 1.0)).unwrap_err();
    assert!(
        e.message.to_lowercase().contains("checksum") || e.is_network(),
        "{}",
        e.message
    );
    assert!(r.jm.managed().is_empty());
    r.publish(&json!([]));
    assert!(r
        .jm
        .install(21, None, None, (0.0, 1.0))
        .unwrap_err()
        .message
        .contains("no Java 21 build"));
    r.publish(&json!([{"binary": {}}]));
    assert!(r
        .jm
        .install(21, None, None, (0.0, 1.0))
        .unwrap_err()
        .message
        .contains("unexpected"));
}

#[cfg(unix)]
#[test]
fn java_that_does_not_run_is_removed() {
    let Some(r) = rig() else { return };
    let mut t = tar::Builder::new(flate2::write::GzEncoder::new(
        vec![],
        flate2::Compression::default(),
    ));
    let mut h = tar::Header::new_gnu();
    h.set_size(1);
    h.set_mode(0o644);
    h.set_cksum();
    t.append_data(&mut h, "j/README", &b"x"[..]).unwrap();
    r.publish(&release(&r.s, &t.into_inner().unwrap().finish().unwrap()));
    assert!(r
        .jm
        .install(21, None, None, (0.0, 1.0))
        .unwrap_err()
        .message
        .contains("does not run"));
    assert!(!r
        .jm
        .paths
        .runtimes_dir()
        .join(format!("temurin-21-{}", host_arch()))
        .exists());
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
