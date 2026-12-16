//! The system dialog slots: the commands built for each platform, what a dialog's output means, the file types offered per
//! pack kind, and that the slots are empty until a window installs them (so a headless run answers like Python's no-window
//! case) and filled afterwards.

use vx_shell::dialogs::{
    appearance_types, chosen, command, pack_types, parse_type, Kind, Platform,
};

#[test]
fn pywebview_file_types_are_read_as_label_and_globs() {
    assert_eq!(
        parse_type("Modpacks (*.mrpack;*.zip)"),
        (
            "Modpacks".to_string(),
            vec!["*.mrpack".to_string(), "*.zip".to_string()]
        )
    );
    assert_eq!(parse_type("All files (*.*)").1, ["*.*"]);
    assert_eq!(parse_type("plain").1, ["*"]);
}

#[test]
fn linux_uses_zenity_with_an_argument_list() {
    let (p, a) = command(Platform::Linux, Kind::Folder);
    assert_eq!(
        (p.as_str(), a),
        (
            "zenity",
            vec!["--file-selection".to_string(), "--directory".to_string()]
        )
    );
    let (_, a) = command(
        Platform::Linux,
        Kind::OpenFile(&["Instance zip (*.zip)", "All files (*.*)"]),
    );
    assert_eq!(
        a,
        [
            "--file-selection",
            "--file-filter=Instance zip | *.zip",
            "--file-filter=All files | *.*"
        ]
    );
    let (_, a) = command(
        Platform::Linux,
        Kind::Save("screenshots.zip", "Zip archive (*.zip)"),
    );
    assert!(
        a.contains(&"--save".to_string()) && a.contains(&"--filename=screenshots.zip".to_string())
    );
}

#[test]
fn a_name_with_shell_characters_stays_one_argument() {
    let (_, a) = command(
        Platform::Linux,
        Kind::Save("a b; rm -rf ~.zip", "Zip (*.zip)"),
    );
    assert_eq!(a.iter().filter(|x| x.starts_with("--filename=")).count(), 1);
    let (p, a) = command(
        Platform::Windows,
        Kind::Save("it's.zip", "Zip archive (*.zip)"),
    );
    assert!(
        p == "powershell" && a.last().unwrap().contains("it''s.zip"),
        "{a:?}"
    );
    let (_, a) = command(Platform::Mac, Kind::Save("a\"b.zip", "Zip (*.zip)"));
    assert!(!a[1].contains("a\"b"));
}

#[test]
fn windows_and_mac_dialogs_exist_for_every_kind() {
    for kind in [
        Kind::Folder,
        Kind::OpenFile(&["Modpacks (*.mrpack;*.zip)"]),
        Kind::Save("x.zip", "Zip (*.zip)"),
    ] {
        let (p, a) = command(Platform::Windows, kind);
        assert!(
            p == "powershell"
                && a[..3] == ["-NoProfile", "-STA", "-Command"]
                && a[3].contains("System.Windows.Forms")
        );
        let (p, a) = command(Platform::Mac, kind);
        assert!(p == "osascript" && a[0] == "-e" && a[1].starts_with("POSIX path of (choose "));
    }
    let (_, a) = command(
        Platform::Windows,
        Kind::OpenFile(&["Modpacks (*.mrpack;*.zip)", "All files (*.*)"]),
    );
    assert!(a[3].contains("Modpacks (*.mrpack;*.zip)|*.mrpack;*.zip|All files (*.*)|*.*"));
}

#[test]
fn a_closed_dialog_is_none_and_a_pick_is_a_path() {
    assert_eq!(chosen(""), None);
    assert_eq!(chosen("\n"), None);
    assert_eq!(chosen("/home/x/a.zip\n"), Some("/home/x/a.zip".into()));
    assert_eq!(
        chosen("C:\\Games\\a.zip\r\n"),
        Some("C:\\Games\\a.zip".into())
    );
}

#[test]
fn pack_kinds_get_their_own_file_types() {
    assert_eq!(
        pack_types("resourcepack"),
        ["Resource packs (*.zip)", "All files (*.*)"]
    );
    assert_eq!(
        pack_types("shader"),
        ["Shader packs (*.zip;*.hshader)", "All files (*.*)"]
    );
}

#[test]
fn slots_are_empty_until_a_window_installs_them() {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let call = |m: &str| vx_shell::dispatch::dispatch(&app.registry, m, vec![]);
    for m in [
        "pick_import_folder",
        "pick_instance_zip",
        "pick_modpack_file",
        "choose_data_folder",
    ] {
        assert_eq!(call(m)["ok"], false, "{m}");
    }
    let pick = || {
        vx_shell::dispatch::dispatch(
            &app.registry,
            "pick_appearance_file",
            vec![serde_json::json!("theme")],
        )
    };
    assert_eq!(pick()["ok"], false);
    assert!(app.imports.pick_folder.lock().unwrap().is_none());
    vx_shell::dialogs::install(&app);
    for filled in [
        app.imports.pick_folder.lock().unwrap().is_some(),
        app.imports.pick_zip.lock().unwrap().is_some(),
        app.home.pick_folder.lock().unwrap().is_some(),
        app.home.pick_file.lock().unwrap().is_some(),
        app.content.pick_modpack.lock().unwrap().is_some(),
        app.content.pick_pack.lock().unwrap().is_some(),
        app.content.save_dialog.lock().unwrap().is_some(),
        app.horizon.open_dialog.lock().unwrap().is_some(),
    ] {
        assert!(filled);
    }
    // the picked path comes back as text, a closed dialog as null
    *app.home.pick_file.lock().unwrap() = Some(std::sync::Arc::new(|types| {
        Ok(match types[0] {
            "Theme files (*.json)" => Some("/tmp/my theme.json".into()),
            "Minecraft skin (*.png)" => Some("/tmp/fixture skin.png".into()),
            _ => None,
        })
    }));
    assert_eq!(pick()["data"], "/tmp/my theme.json");
    let skin = vx_shell::dispatch::dispatch(
        &app.registry,
        "pick_appearance_file",
        vec![serde_json::json!("player-skin")],
    );
    assert_eq!(skin["data"], "/tmp/fixture skin.png");
    let other = vx_shell::dispatch::dispatch(
        &app.registry,
        "pick_appearance_file",
        vec![serde_json::json!("background")],
    );
    assert!(other["ok"] == true && other["data"].is_null(), "{other}");
}

#[test]
fn the_appearance_imports_have_their_own_file_types() {
    assert_eq!(
        parse_type(appearance_types("theme").unwrap()[0]).1,
        ["*.json"]
    );
    assert!(parse_type(appearance_types("background").unwrap()[0])
        .1
        .contains(&"*.webp".to_string()));
    let types = appearance_types("player-skin").unwrap();
    assert_eq!(types.len(), 1);
    assert_eq!(parse_type(types[0]).1, ["*.png"]);
    assert_eq!(appearance_types("skin"), None);
}

#[cfg(unix)]
#[test]
fn only_a_missing_dialog_program_falls_back() {
    use vx_shell::dialogs::run_program;
    let fallback = || Ok(Some(std::path::PathBuf::from("/from/portal")));
    assert_eq!(
        run_program("vortexmc-no-such-dialog", &[], fallback).unwrap(),
        Some("/from/portal".into())
    );
    // a closed dialog (exit 1) and a broken one are not "missing"
    let sh = |script: &str| run_program("sh", &["-c".into(), script.into()], fallback);
    assert_eq!(sh("exit 1").unwrap(), None);
    assert!(sh("exit 5").is_err());
    assert_eq!(sh("echo /a.json").unwrap(), Some("/a.json".into()));
}
