//! tests/test_open_folder.py: every Open folder button in the Linux release (an AppImage whose own library path must not
//! reach xdg-open), and an opener that fails or is missing is an error that names the folder. One test: the cases change
//! PATH and the AppImage variables of this process.

#![cfg(target_os = "linux")]

mod hz;

use hz::{err, ok};
use serde_json::{json, Value};
use std::path::Path;
use vx_game::instances::CreateSpec;

#[test]
fn every_open_folder_button_hands_the_folder_to_the_players_file_manager() {
    let h = hz!();
    let t = tempfile::tempdir().unwrap();
    let bundle = t.path().join("AppDir/usr/lib");
    std::fs::create_dir_all(&bundle).unwrap();
    let opened = t.path().join("opened.txt");
    let good = t.path().join("fakebin");
    // fails the way a system file manager does when it loads the bundle's libraries
    hz::script(
        &good.join("xdg-open"),
        &format!(
            "#!/bin/sh\ncase \":$LD_LIBRARY_PATH:\" in *\":{}:\"*) exit 127 ;; esac\nprintf '%s\\n' \"$1\" >> '{}'\n",
            bundle.display(),
            opened.display()
        ),
    );
    let bad = t.path().join("failbin");
    for name in ["xdg-open", "gio"] {
        hz::script(&bad.join(name), "#!/bin/sh\nexit 4\n");
    }
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{path}", good.display()));
    std::env::set_var("APPIMAGE", "/x/VortexMC.AppImage");
    std::env::set_var("LD_LIBRARY_PATH", &bundle);
    std::env::set_var("LD_LIBRARY_PATH_ORIG", "/opt/player/lib");

    let expect = |method: &str, args: Value, want: Option<&Path>| {
        let _ = std::fs::remove_file(&opened);
        let data = ok(&h.app, method, args);
        let said = std::fs::read_to_string(&opened).unwrap_or_default();
        let want = want
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| data.as_str().unwrap_or("").to_string());
        assert_eq!(said.trim_end(), want, "{method}");
    };
    let make = |kind: &str, loader: &str| {
        h.app
            .launch
            .instances
            .create(CreateSpec {
                name: &json!("I"),
                mc_version: if kind == "horizon" { "26.3" } else { "1.21.1" },
                memory_mb: &json!(4096),
                kind,
                loader,
                loader_version: if loader.is_empty() { "" } else { "0.16.9" },
                channel: "nightly",
                fast: false,
            })
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let hid = h.make("H");
    expect("open_instance_folder", json!([hid]), None);
    expect("open_horizon_mods", json!([hid]), None);
    h.add_mod(&hid, "zoom", json!({}));
    let file = ok(&h.app, "horizon_native_view", json!([hid]))["mods"][0]["file"]
        .as_str()
        .unwrap()
        .to_string();
    let folder = h.game(&hid).join(file.split('/').next().unwrap());
    expect("horizon_reveal_mod", json!([hid, file]), Some(&folder));
    for loader in ["", "fabric"] {
        expect(
            "open_instance_folder",
            json!([make("vanilla", loader)]),
            None,
        );
    }
    for kind in ["vanilla", "horizon"] {
        let id = make(kind, "");
        expect("open_screenshots_folder", json!([id]), None);
        expect("open_backups_folder", json!([id]), None);
    }
    let w = make("vanilla", "");
    let world = h.game(&w).join("saves/My World");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("level.dat"), b"").unwrap();
    expect("open_world_folder", json!([w, "My World"]), Some(&world));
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
        expect("open_folder", json!([which]), None);
    }
    // nothing fails silently: the message names the folder so the player can go there by hand
    let game = h.game(&w).display().to_string();
    for bin in [bad, t.path().join("empty")] {
        std::env::set_var("PATH", &bin);
        let e = err(&h.app, "open_instance_folder", json!([w]));
        let said = e["message"].as_str().unwrap();
        assert!(said.contains(game.trim_end_matches("/minecraft")), "{said}");
    }
    // a build run from source keeps the player's library path
    std::env::remove_var("APPIMAGE");
    assert_eq!(
        vx_core::osutil::desktop_env()["LD_LIBRARY_PATH"],
        bundle.display().to_string()
    );
    std::env::set_var("PATH", path);
}
