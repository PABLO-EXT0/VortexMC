//! test_webview_smoke.py: the real app in a real WebKitGTK window. Mock-mode browser tests cannot see the bridge, so this is
//! the one test that fails when the page and the bridge stop talking. The page's own start-up report (`report_startup`)
//! writes startup.json, which proves a call went from the page to Rust. Skipped without xvfb-run and dbus-run-session
//! (the window must not appear on a developer's screen) and when the binary was not built with the gui feature.

#![cfg(target_os = "linux")]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn have(tool: &str) -> bool {
    Command::new("which")
        .arg(tool)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn the_page_reaches_the_backend_in_a_real_webview() {
    let bin =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/vortexmc");
    if !(have("xvfb-run") && have("dbus-run-session") && bin.is_file()) {
        eprintln!("needs xvfb-run, dbus-run-session and a built target/debug/vortexmc: skipped");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let mut child = Command::new("dbus-run-session")
        .args(["--", "xvfb-run", "-a"])
        .arg(&bin)
        .args(["--home"])
        .arg(&home)
        .arg("--no-splash")
        .env("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "1")
        .env("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
        .env("VORTEX_UPDATE_REPO", "")
        .env("VORTEX_UPDATE_KEY", "")
        .env("VORTEXMC_TOKEN_STORE", "memory")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(40);
    while Instant::now() < deadline
        && !home.join("startup.json").exists()
        && child.try_wait().unwrap().is_none()
    {
        std::thread::sleep(Duration::from_millis(200));
    }
    let wrote = home.join("startup.json").exists();
    let _ = child.kill();
    let _ = child.wait();
    assert!(wrote, "the page never called report_startup");
}
