//! Port of test_open_folder.py (the parts that do not need instances): fake openers on PATH. Its own test binary,
//! because it changes PATH for the whole process.

#![cfg(target_os = "linux")]

use serde_json::json;
use std::os::unix::fs::PermissionsExt;

fn fake_bin(dir: &std::path::Path, script: &str) {
    std::fs::create_dir_all(dir).unwrap();
    for name in ["xdg-open", "gio"] {
        std::fs::write(dir.join(name), script).unwrap();
        std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn opening_folders_through_the_bridge() {
    let d = tempfile::tempdir().unwrap();
    let ctx = test_ctx(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let call = |m: &str, a| vx_shell::dispatch::dispatch(&app.registry, m, a);
    let old_path = std::env::var("PATH").unwrap_or_default();

    // a working opener: every data folder button opens, and the reply is the path
    let ok_bin = d.path().join("okbin");
    let log = d.path().join("opened.txt");
    fake_bin(
        &ok_bin,
        &format!("#!/bin/sh\necho \"$1\" >> {}\nexit 0\n", log.display()),
    );
    std::env::set_var("PATH", &ok_bin);
    for which in [
        "data",
        "logs",
        "instances",
        "backups",
        "cache",
        "themes",
        "exports",
        "updates",
        "trash",
    ] {
        let r = call("open_folder", vec![json!(which)]);
        assert_eq!(r["ok"], true, "{which}: {r}");
    }
    assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), 9);
    assert_eq!(
        call("open_folder", vec![json!("../etc")])["error"]["message"],
        "Unknown folder: ../etc"
    );

    // an opener that fails: an error naming the folder, never silence
    let fail_bin = d.path().join("failbin");
    fake_bin(&fail_bin, "#!/bin/sh\nexit 4\n");
    std::env::set_var("PATH", &fail_bin);
    let r = call("open_folder", vec![json!("logs")]);
    assert_eq!(r["ok"], false);
    assert!(r["error"]["message"]
        .as_str()
        .unwrap()
        .contains(&d.path().join("home/logs").to_string_lossy().to_string()));

    // no opener at all
    std::env::set_var("PATH", d.path().join("empty"));
    let e = vx_core::osutil::open_path(d.path()).unwrap_err();
    assert!(
        e.message.contains(&d.path().to_string_lossy().to_string())
            && e.message.contains("no file manager opener")
    );
    std::env::set_var("PATH", old_path);
}

/// Like Python's conftest: Microsoft sign-in off unless a test turns it on, and never the real keychain.
fn test_ctx(
    home: Option<std::path::PathBuf>,
) -> vx_core::VxResult<std::sync::Arc<vx_core::context::AppContext>> {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    vx_core::context::AppContext::create(home)
}
