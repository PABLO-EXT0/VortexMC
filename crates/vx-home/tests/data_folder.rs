//! Port of test_data_folder.py: pointer file, safe target rules, and the relaunch command. These tests change process
//! environment variables, so they run one at a time and share this binary only with each other.

use serde_json::json;
use std::path::Path;
use std::sync::Mutex;
use vx_core::paths;
use vx_home::data_folder::DataFolder;

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    let g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    std::env::remove_var("VORTEXMC_HOME");
    g
}

fn dirs(d: &Path, names: &[&str]) {
    for n in names {
        std::fs::create_dir_all(d.join(n)).unwrap();
    }
}

fn resolved(p: &Path) -> std::path::PathBuf {
    vx_core::security::resolve(p)
}

#[test]
fn an_empty_folder_is_used_as_it_is() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur", "games"]);
    let got = paths::choose_target(
        &d.path().join("games").to_string_lossy(),
        &d.path().join("cur"),
    )
    .unwrap();
    assert_eq!(got, resolved(&d.path().join("games")));
}

#[test]
fn a_busy_folder_gets_a_subfolder_and_a_new_one_is_created() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur", "Documents"]);
    std::fs::write(d.path().join("Documents/taxes.pdf"), "x").unwrap();
    let cur = d.path().join("cur");
    assert_eq!(
        paths::choose_target(&d.path().join("Documents").to_string_lossy(), &cur).unwrap(),
        resolved(&d.path().join("Documents")).join("VortexMC")
    );
    assert!(
        paths::choose_target(&d.path().join("fresh/deep").to_string_lossy(), &cur)
            .unwrap()
            .is_dir()
    );
}

#[test]
fn an_existing_vortex_folder_is_reused() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur", "old"]);
    std::fs::write(d.path().join("old/config.json"), "{}").unwrap();
    std::fs::write(d.path().join("old/other.txt"), "x").unwrap();
    assert_eq!(
        paths::choose_target(
            &d.path().join("old").to_string_lossy(),
            &d.path().join("cur")
        )
        .unwrap(),
        resolved(&d.path().join("old"))
    );
}

#[test]
fn unusable_targets_are_refused_with_a_reason() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur"]);
    std::fs::write(d.path().join("file.txt"), "x").unwrap();
    let cur = d.path().join("cur");
    for bad in [
        d.path().join("file.txt"),
        cur.clone(),
        cur.join("inside"),
        "/".into(),
    ] {
        assert_eq!(
            paths::choose_target(&bad.to_string_lossy(), &cur)
                .unwrap_err()
                .code,
            "validation",
            "{bad:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn an_unwritable_folder_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["ro"]);
    std::fs::set_permissions(d.path().join("ro"), std::fs::Permissions::from_mode(0o555)).unwrap();
    // root ignores permission bits; the case only means something for an ordinary user
    if std::fs::write(d.path().join("ro/probe"), b"x").is_ok() {
        return;
    }
    let e = paths::choose_target(
        &d.path().join("ro/sub").to_string_lossy(),
        &d.path().join("cur"),
    )
    .unwrap_err();
    assert!(e.message.contains("cannot write"));
}

#[test]
fn only_the_settings_are_carried_over() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur", "new"]);
    let (cur, new) = (d.path().join("cur"), d.path().join("new"));
    std::fs::write(cur.join("config.json"), r#"{"a": 1}"#).unwrap();
    std::fs::write(cur.join("accounts.json"), "secret").unwrap();
    paths::carry_config(&cur, &new).unwrap();
    assert_eq!(
        std::fs::read_to_string(new.join("config.json")).unwrap(),
        r#"{"a": 1}"#
    );
    assert!(!new.join("accounts.json").exists());
    std::fs::write(cur.join("config.json"), r#"{"a": 2}"#).unwrap();
    paths::carry_config(&cur, &new).unwrap(); // never overwrites what is already there
    assert_eq!(
        std::fs::read_to_string(new.join("config.json")).unwrap(),
        r#"{"a": 1}"#
    );
}

#[test]
fn a_bad_pointer_is_ignored() {
    let _g = lock();
    for raw in [
        json!("relative/path"),
        json!(""),
        json!(5),
        json!(null),
        json!(["x"]),
        json!("a\0b"),
        json!(format!("/{}", "x".repeat(2000))),
    ] {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("location.json"),
            json!({"path": raw}).to_string(),
        )
        .unwrap();
        assert!(paths::read_pointer(d.path()).is_none(), "{raw}");
    }
}

#[test]
fn a_corrupt_pointer_is_ignored_and_a_good_one_is_read() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("location.json"), "{nope").unwrap();
    assert!(paths::read_pointer(d.path()).is_none());
    let target = d.path().join("elsewhere");
    paths::write_pointer(d.path(), &target).unwrap();
    assert_eq!(paths::read_pointer(d.path()), Some(target));
    paths::clear_pointer(d.path()).unwrap();
    paths::clear_pointer(d.path()).unwrap(); // clearing twice is fine
    assert!(paths::read_pointer(d.path()).is_none());
}

#[test]
fn the_pointer_decides_the_default_folder_and_the_env_wins() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("XDG_DATA_HOME", d.path().join("xdg"));
    std::env::set_var("APPDATA", d.path().join("appdata"));
    std::env::set_var("HOME", d.path());
    std::env::set_var("USERPROFILE", d.path());
    let base = paths::os_default_dir();
    std::fs::create_dir_all(&base).unwrap();
    assert_eq!(paths::default_data_dir(), base);
    let chosen = d.path().join("chosen");
    paths::write_pointer(&base, &chosen).unwrap();
    assert_eq!(paths::default_data_dir(), chosen);
    std::env::set_var("VORTEXMC_HOME", d.path().join("forced"));
    assert_eq!(
        paths::default_data_dir(),
        resolved(&d.path().join("forced"))
    );
    std::env::remove_var("VORTEXMC_HOME");
}

fn folder(d: &Path) -> DataFolder {
    dirs(d, &["root", "base"]);
    std::fs::write(d.join("root/config.json"), "{}").unwrap();
    DataFolder::new(&d.join("root"), Some(&d.join("base")))
}

#[test]
fn choosing_sets_a_pending_folder_and_resetting_clears_it() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    let df = folder(d.path());
    let view = df.apply(&d.path().join("games")).unwrap();
    assert_eq!(
        view["pending"],
        resolved(&d.path().join("games"))
            .to_string_lossy()
            .to_string()
    );
    assert!(d.path().join("games/config.json").is_file());
    assert_eq!(df.reset().unwrap()["pending"], json!(null));
}

#[test]
fn the_folder_cannot_change_when_the_home_is_forced() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    let df = folder(d.path());
    std::env::set_var("VORTEXMC_HOME", &df.root);
    let v = df.view();
    assert!(v["locked"] == true && v["pending"].is_null());
    assert_eq!(
        df.apply(&d.path().join("x")).unwrap_err().code,
        "validation"
    );
    assert_eq!(df.reset().unwrap_err().code, "validation");
    std::env::remove_var("VORTEXMC_HOME");
}

#[test]
fn relaunch_uses_an_argument_list_for_source_and_frozen_builds() {
    let _g = lock();
    // the Rust build is always "frozen": the command is the executable and the arguments it was started with
    let argv: Vec<String> = ["/opt/vortex", "--home", "/h"].map(String::from).into();
    assert_eq!(
        vx_core::proc::relaunch_command(&argv, "/opt/vortex"),
        ["/opt/vortex", "--home", "/h"]
    );
}

#[test]
fn a_folder_lent_by_the_flatpak_file_picker_is_refused() {
    let _g = lock();
    let d = tempfile::tempdir().unwrap();
    dirs(d.path(), &["cur", "base"]);
    let df = DataFolder::new(&d.path().join("cur"), Some(&d.path().join("base")));
    let e = df
        .apply(Path::new("/run/user/1000/doc/abc123/games"))
        .unwrap_err();
    assert!(e.message.contains("flatpak override"), "{}", e.message);
    assert!(!d.path().join("base/location.json").exists());
}
