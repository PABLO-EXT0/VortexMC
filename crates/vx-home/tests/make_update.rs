//! The maintainer tool (packaging/make_update.py): keygen, pubkey, manifest, and that the launcher's own check accepts it.
use std::process::Command;
use vx_home::manifest::parse_manifest;

fn tool(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_vx-make-update"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn keygen_pubkey_and_manifest_round_trip_through_the_launchers_check() {
    let d = tempfile::tempdir().unwrap();
    let (key, dist) = (d.path().join("secret/update.key"), d.path().join("dist"));
    std::fs::create_dir_all(&dist).unwrap();
    let k = key.to_str().unwrap();
    let out = tool(&["keygen", "--out", k]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&key).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    // never overwrites a signing key
    assert!(!tool(&["keygen", "--out", k]).status.success());
    let public = String::from_utf8(tool(&["pubkey", "--key", k]).stdout)
        .unwrap()
        .trim()
        .to_string();
    assert!(String::from_utf8_lossy(
        &tool(&["keygen", "--out", d.path().join("b.key").to_str().unwrap()]).stdout
    )
    .contains("UPDATE_PUBLIC_KEY"));
    // no release files: refuses
    assert!(!tool(&[
        "manifest",
        "--key",
        k,
        "--version",
        "9.9.9",
        "--dist",
        dist.to_str().unwrap()
    ])
    .status
    .success());
    std::fs::write(dist.join("VortexMC-9.9.9-x86_64.AppImage"), b"payload").unwrap();
    std::fs::write(d.path().join("notes.txt"), "Fixed things").unwrap();
    let out = tool(&[
        "manifest",
        "--key",
        k,
        "--version",
        "9.9.9",
        "--dist",
        dist.to_str().unwrap(),
        "--notes",
        d.path().join("notes.txt").to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let (data, sig) = (
        std::fs::read(dist.join("update.json")).unwrap(),
        std::fs::read(dist.join("update.json.sig")).unwrap(),
    );
    let m = parse_manifest(&data, &public, &sig).unwrap();
    assert_eq!(
        (m["version"].as_str(), m["notes"].as_str()),
        (Some("9.9.9"), Some("Fixed things"))
    );
    assert_eq!(m["assets"]["linux-x64"]["size"], 7);
    // any change to the manifest breaks the signature
    let mut forged = data.clone();
    forged.push(b'\n');
    assert!(parse_manifest(&forged, &public, &sig).is_err());
}

/// test_packaging.py::test_build_files_exist_and_use_no_shell
#[test]
fn the_build_files_exist_and_the_installer_needs_no_admin() {
    let root = vx_core::testing::repo_root();
    for rel in [
        "packaging/make_update.py",
        "packaging/windows/vortexmc.iss",
        "packaging/linux/build_appimage.sh",
        "packaging/linux/vortexmc.desktop",
        "packaging/README.md",
        "packaging/icons/vortexmc.ico",
        "packaging/icons/vortexmc.png",
    ] {
        assert!(root.join(rel).is_file(), "{rel}");
    }
    for f in std::fs::read_dir(root.join("packaging")).unwrap().flatten() {
        if f.path().extension().is_some_and(|e| e == "py") {
            let text = std::fs::read_to_string(f.path()).unwrap();
            assert!(
                !text.contains("shell=True") && !text.contains("os.system"),
                "{:?}",
                f.path()
            );
        }
    }
    let iss = std::fs::read_to_string(root.join("packaging/windows/vortexmc.iss")).unwrap();
    assert!(iss.contains("PrivilegesRequired=lowest") && iss.contains("AppId="));
}
