//! Folder detection and scanning against Python: the sources a launcher folder holds and the files an import would take
//! from each (the comparison with Python was dropped when the Python tree was archived). One fixture per launcher.

use std::path::{Path, PathBuf};

#[test]
fn candidates_are_the_documented_places() {
    use vx_import::sources::candidates;
    let home = Path::new("/home/u");
    let none = |_: &str| None;
    let linux = candidates("linux", home, &none);
    assert!(linux.contains(&("official".into(), home.join(".minecraft"))));
    assert!(linux.contains(&("prism".into(), home.join(".local/share/PrismLauncher"))));
    assert!(linux.contains(&("multimc".into(), home.join(".local/share/multimc"))));
    assert!(linux.contains(&("lunar".into(), home.join(".lunarclient"))));
    let env = |k: &str| (k == "XDG_DATA_HOME").then(|| "/data".to_string());
    assert!(candidates("linux", home, &env)
        .contains(&("prism".into(), PathBuf::from("/data/PrismLauncher"))));
    let win = candidates("win32", home, &|k| {
        (k == "APPDATA").then(|| "C:/AppData".to_string())
    });
    assert!(win.contains(&("official".into(), PathBuf::from("C:/AppData/.minecraft"))));
    assert!(win
        .iter()
        .any(|(k, p)| k == "crit" && p.ends_with("launcher_data")));
    let mac = candidates("darwin", home, &none);
    assert!(mac.contains(&(
        "official".into(),
        home.join("Library/Application Support/minecraft")
    )));
}

#[test]
fn inside_flatpak_other_launchers_are_looked_for_on_the_host_side() {
    use vx_import::sources::{candidates, host_env};
    let home = Path::new("/home/p");
    let sandbox = |k: &str| (k == "XDG_DATA_HOME").then(|| "/home/p/.var/app/x/data".to_string());
    let places = candidates("linux", home, &|k| host_env(true, &sandbox, k));
    assert!(places.contains(&("prism".into(), home.join(".local/share/PrismLauncher"))));
    assert!(!places
        .iter()
        .any(|(_, p)| p.starts_with("/home/p/.var/app/x")));
    // a host that moved its data folder says so in HOST_XDG_DATA_HOME
    let moved = |k: &str| (k == "HOST_XDG_DATA_HOME").then(|| "/big/share".to_string());
    assert!(candidates("linux", home, &|k| host_env(true, &moved, k))
        .contains(&("prism".into(), PathBuf::from("/big/share/PrismLauncher"))));
    assert_eq!(
        host_env(false, &sandbox, "XDG_DATA_HOME").as_deref(),
        Some("/home/p/.var/app/x/data")
    );
}
