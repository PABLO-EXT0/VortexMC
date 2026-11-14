//! osutil.open_url: the page is handed to the system opener (a fake `xdg-open` here); a failing or missing opener gives
//! Python's readable error that carries the address.
#![cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;

#[test]
fn open_url_hands_the_address_to_the_opener_and_reports_failures_readably() {
    let d = tempfile::tempdir().unwrap();
    let log = d.path().join("opened.txt");
    let script = d.path().join("xdg-open");
    std::fs::write(
        &script,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > {}\n", log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", d.path());
    vx_core::osutil::open_url("https://modrinth.com/mod/x").unwrap();
    assert_eq!(
        std::fs::read_to_string(&log).unwrap(),
        "https://modrinth.com/mod/x"
    );
    std::fs::write(&script, "#!/bin/sh\nexit 3\n").unwrap();
    let e = vx_core::osutil::open_url("https://example.com/a").unwrap_err();
    assert_eq!(
        e.message,
        "Could not open the browser. Go to https://example.com/a"
    );
    std::fs::remove_file(&script).unwrap();
    let e = vx_core::osutil::open_url("https://example.com/b").unwrap_err();
    assert_eq!(
        e.message,
        "Could not open the browser. Go to https://example.com/b"
    );
}
