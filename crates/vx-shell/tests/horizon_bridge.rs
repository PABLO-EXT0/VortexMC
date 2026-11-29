//! The Horizon bridge methods the ported Python files reach only below the bridge (or not at all, because they open a
//! folder or a file picker): checked end to end here. Its own test binary, because it puts a fake folder opener first on
//! PATH for the whole process.

#![cfg(target_os = "linux")]

mod hz;

use hz::{err, ok, wait, BASE};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;

const SERVER: &str = r#"#!/usr/bin/env python3
import json, sys
from pathlib import Path
args = sys.argv[3:]
folder = Path(sys.argv[2])
with (folder / "calls").open("a") as f:
    f.write(json.dumps(args) + "\n")
if args[0] == "init":
    (folder / "server.toml").write_text("")
elif args[:2] == ["status", "--json"]:
    print(json.dumps({"phase": "running", "game": {"tps": 20.0}}))
elif args[0] == "logs":
    print("line one")
elif args[0] == "cmd":
    print("ran " + " ".join(args[1:]))
elif args[0] == "stop":
    print("no server is running", file=sys.stderr); sys.exit(1)
"#;

#[test]
fn the_rest_of_the_horizon_bridge() {
    let h = hz!();
    // a fake opener first on PATH; python3 and the rest stay reachable for the fake programs
    let bin = h.tmp().join("bin");
    let opened = h.tmp().join("opened.txt");
    for name in ["xdg-open", "gio"] {
        hz::script(
            &bin.join(name),
            &format!("#!/bin/sh\necho \"$1\" >> {}\nexit 0\n", opened.display()),
        );
    }
    std::env::set_var(
        "PATH",
        format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        ),
    );
    let was_opened = || std::fs::read_to_string(&opened).unwrap_or_default();

    // horizon_mods and open_horizon_mods
    let nightly = h.make_on("N", "nightly");
    let mods = h.game(&nightly).join("horizon-mods");
    std::fs::create_dir_all(mods.join("pack")).unwrap();
    std::fs::write(mods.join("pack/horizon-mod.toml"), "").unwrap();
    std::fs::write(mods.join("a.hmod"), "").unwrap();
    std::fs::write(mods.join("b.jar"), "").unwrap();
    assert_eq!(
        ok(&h.app, "horizon_mods", json!([nightly])),
        json!(["a.hmod", "pack"])
    );
    let folder = ok(&h.app, "open_horizon_mods", json!([nightly]));
    assert_eq!(folder, mods.to_string_lossy().as_ref());
    assert!(was_opened().contains(folder.as_str().unwrap()));
    err(&h.app, "horizon_mods", json!(["no-such-instance"]));

    // horizon_reveal_mod opens the mod's folder, and only a listed mod's
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    assert_eq!(
        ok(
            &h.app,
            "horizon_reveal_mod",
            json!([iid, "horizon-native-mods/zoom.hnmod"])
        ),
        true
    );
    assert!(was_opened().contains(
        &h.game(&iid)
            .join("horizon-native-mods")
            .to_string_lossy()
            .to_string()
    ));
    err(
        &h.app,
        "horizon_reveal_mod",
        json!([iid, "../instance.json"]),
    );

    // the file and folder pickers: a chosen file is checked and placed, a cancel answers null
    let picked =
        h.fx.hnmod(&h.tmp().join("hud.hnmod"), json!({"mod_id": "hud"}));
    let choice = Arc::new(std::sync::Mutex::new(Some(picked.clone())));
    let c2 = choice.clone();
    *h.app.horizon.open_dialog.lock().unwrap() =
        Some(Arc::new(move |_, _| Ok(c2.lock().unwrap().clone())));
    assert_eq!(
        ok(&h.app, "horizon_native_add_file", json!([iid]))["id"],
        "hud"
    );
    *choice.lock().unwrap() = None;
    assert_eq!(
        ok(&h.app, "horizon_native_add_file", json!([iid])),
        Value::Null
    );
    let src = h.tmp().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("horizon-mixin.toml"),
        format!(
            "[mod]\nid = \"dev\"\nversion = \"1\"\n[compatibility]\nhorizon_revision = \"{}\"\n",
            hz::A
        ),
    )
    .unwrap();
    std::fs::write(src.join("hook.rs"), "fn hook() {}").unwrap();
    *choice.lock().unwrap() = Some(src);
    assert_eq!(
        ok(&h.app, "horizon_native_add_folder", json!([iid]))["id"],
        "dev"
    );
    *h.app.horizon.open_dialog.lock().unwrap() = None;
    assert!(
        err(&h.app, "horizon_native_add_file", json!([iid]))["message"]
            .as_str()
            .unwrap()
            .contains("not available")
    );

    // horizon_pack_discard: a discarded review cannot be installed
    let pack = h.tmp().join("cozy.hpack");
    {
        let mut w = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
        w.start_file(
            "horizon-modpack.toml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        w.write_all(b"format = 1\nid = \"cozy\"\nversion = \"1\"\n")
            .unwrap();
        w.finish().unwrap();
    }
    let review = ok(
        &h.app,
        "horizon_native_add_dropped",
        json!([iid, "cozy.hpack", hz::b64(&std::fs::read(&pack).unwrap())]),
    )["review"]
        .clone();
    assert_eq!(
        ok(&h.app, "horizon_pack_discard", json!([review["handle"]])),
        true
    );
    assert_eq!(
        err(
            &h.app,
            "horizon_pack_install",
            json!([iid, review["handle"], true])
        )["code"],
        "not_found"
    );

    // horizon_check_update: the newest release and whether it is installed
    *h.app.horizon.horizon.latest_hook.lock().unwrap() = Some(Box::new(|| {
        Ok(vx_horizon::release::Release {
            id: "nightly-2026-11-05-def5678".into(),
            title: "Nightly 2026-11-05 · def5678".into(),
            asset: "a".into(),
            url: "u".into(),
            size: 1,
            sha256: "s".into(),
        })
    }));
    assert_eq!(
        ok(&h.app, "horizon_check_update", json!([])),
        json!({"id": "nightly-2026-11-05-def5678", "title": "Nightly 2026-11-05 · def5678", "installed": false})
    );
    *h.app.horizon.horizon.latest_hook.lock().unwrap() = Some(Box::new(|| {
        Ok(vx_horizon::release::Release {
            id: BASE.into(),
            title: "t".into(),
            asset: "a".into(),
            url: "u".into(),
            size: 1,
            sha256: "s".into(),
        })
    }));
    assert_eq!(
        ok(&h.app, "horizon_check_update", json!([]))["installed"],
        true
    );
    assert_eq!(ok(&h.app, "horizon_status", json!([]))["owner"], true); // sign-in is off in tests: the gate is open

    // the server through the bridge
    hz::script(
        &h.app
            .horizon
            .horizon
            .program(BASE, "horizon-server")
            .unwrap(),
        SERVER,
    );
    assert_eq!(
        ok(&h.app, "horizon_server_status", json!([])),
        json!({"available": true, "configured": false, "phase": "stopped", "tps": null})
    );
    err(
        &h.app,
        "horizon_server_setup",
        json!([{"eula": false, "world": "W"}]),
    );
    err(
        &h.app,
        "horizon_server_setup",
        json!([{"eula": true, "world": "W", "port": 70000}]),
    );
    assert_eq!(
        ok(
            &h.app,
            "horizon_server_setup",
            json!([{"eula": true, "world": "W", "offline": true}])
        )["phase"],
        "running"
    );
    let calls = std::fs::read_to_string(h.app.horizon.server.folder.join("calls")).unwrap();
    assert!(calls.lines().next().unwrap().contains("\"25565\"")); // the default port
    assert_eq!(
        ok(&h.app, "horizon_server_logs", json!([])),
        json!(["line one"])
    );
    assert_eq!(
        ok(&h.app, "horizon_server_command", json!(["/say hi"]))
            .as_str()
            .unwrap()
            .trim(),
        "ran say hi"
    );
    assert_eq!(
        wait(&h.app, &ok(&h.app, "horizon_server_start", json!([]))).state(),
        "done"
    );
    let stopped = wait(&h.app, &ok(&h.app, "horizon_server_stop", json!([])));
    assert!(
        stopped.state() == "error"
            && stopped.to_value()["error"]
                .as_str()
                .unwrap()
                .contains("no server is running")
    );

    // horizon_remove_build: a bad id is refused, a real one goes with its prepared resources
    err(&h.app, "horizon_remove_build", json!(["../x"]));
    let prepared = h.app.horizon.horizon.prepared_dir(BASE).unwrap();
    assert_eq!(ok(&h.app, "horizon_remove_build", json!([BASE])), true);
    assert!(!prepared.exists() && h.app.horizon.horizon.builds().is_empty());
    assert_eq!(ok(&h.app, "horizon_status", json!([]))["step"], "install");
}
