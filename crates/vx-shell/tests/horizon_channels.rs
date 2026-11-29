//! tests/test_horizon_channels.py: one channel per instance for life, enforced in the backend, with migration, updates
//! and convert.

mod hz;

use hz::{err, ok, wait, BASE};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use vx_horizon::channels::{horizon_has_mods_only, newer};
use vx_horizon::release::Release;
use vx_horizon::Span;

fn new_release() -> Release {
    Release {
        id: "nightly-2026-11-05-def5678".into(),
        title: "Nightly 2026-11-05 · def5678".into(),
        asset: "a".into(),
        url: "u".into(),
        size: 1,
        sha256: "s".into(),
    }
}

fn nightly(h: &hz::Hz) -> String {
    h.make_on("N", "nightly")
}

/// An instance as it was before channels.
fn legacy(h: &hz::Hz, files: &[&str]) -> (String, std::path::PathBuf) {
    let iid = nightly(h);
    let path = h
        .app
        .launch
        .instances
        .dir(&iid)
        .unwrap()
        .join("instance.json");
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let o = data.as_object_mut().unwrap();
    o.remove("horizon_channel");
    o.remove("horizon_auto_update");
    std::fs::write(&path, data.to_string()).unwrap();
    for name in files {
        let target = h.app.launch.instances.game_dir(&iid).unwrap().join(name);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, "x").unwrap();
    }
    (iid, path)
}

fn instance(h: &hz::Hz, iid: &str) -> Value {
    h.app.launch.instances.get(iid).unwrap()
}

fn require(h: &hz::Hz, iid: &str) -> vx_core::VxResult<()> {
    h.app
        .horizon
        .horizon
        .require_prepared(&instance(h, iid), false)
}

// --- creation and migration ---
#[test]
fn channel_is_fixed_at_creation() {
    let h = hz!();
    let reply = ok(
        &h.app,
        "create_instance",
        json!([{"type": "horizon", "name": "A", "channel": "native"}]),
    );
    assert_eq!(reply["horizon_channel"], "native");
    assert_eq!(
        ok(
            &h.app,
            "create_instance",
            json!([{"type": "horizon", "name": "B"}])
        )["horizon_channel"],
        "nightly"
    );
    err(
        &h.app,
        "create_instance",
        json!([{"type": "horizon", "name": "C", "channel": "both"}]),
    );
    err(
        &h.app,
        "update_instance",
        json!([reply["id"], {"horizon_channel": "nightly"}]),
    );
}

#[test]
fn migration() {
    let h = hz!();
    let cases: &[(&[&str], &str)] = &[
        (&[], "nightly"),
        (&["horizon-native-mods/a.hnmod"], "native"),
        (&["horizon-mods/a.hmod"], "native"),
        (&["horizon-mods/f/horizon-mod.toml"], "native"),
        (&[".vortex/horizon-native.json"], "native"),
        (&["shaderpacks/a.hshader"], "nightly"),
    ];
    for (files, want) in cases {
        let (iid, path) = legacy(&h, files);
        assert_eq!(instance(&h, &iid)["horizon_channel"], *want, "{files:?}");
        // written once, then it is the instance's own
        let stored: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(stored["horizon_channel"], *want);
    }
}

#[test]
fn an_unknown_stored_channel_is_settled_again() {
    let h = hz!();
    let (iid, path) = legacy(&h, &[]);
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    data["horizon_channel"] = json!("both");
    std::fs::write(&path, data.to_string()).unwrap();
    assert_eq!(instance(&h, &iid)["horizon_channel"], "nightly");
}

#[test]
fn other_instance_types_get_no_channel() {
    let h = hz!();
    let made = h
        .app
        .launch
        .instances
        .create(vx_game::instances::CreateSpec {
            name: &json!("V"),
            mc_version: "1.21",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    assert!(instance(&h, made["id"].as_str().unwrap())
        .get("horizon_channel")
        .is_none());
}

// --- enforcement ---
#[test]
fn nightly_refuses_mods_everywhere() {
    let h = hz!();
    let iid = nightly(&h);
    let raw = std::fs::read(h.fx.hnmod(&h.tmp().join("z.hnmod"), json!({}))).unwrap();
    let code = |m: &str, args: Value| err(&h.app, m, args)["code"].clone();
    assert_eq!(
        code(
            "horizon_native_add_dropped",
            json!([iid, "z.hnmod", hz::b64(&raw)])
        ),
        "channel_mismatch"
    );
    assert_eq!(
        code("horizon_native_review", json!([iid])),
        "channel_mismatch"
    );
    assert_eq!(
        code("horizon_native_build", json!([iid, "x"])),
        "channel_mismatch"
    );
    assert_eq!(
        code("horizon_registry_install", json!([iid, ["zoom"]])),
        "channel_mismatch"
    );
    assert_eq!(
        code("horizon_native_add_file", json!([iid])),
        "channel_mismatch"
    );
    assert_eq!(
        code("horizon_native_add_folder", json!([iid])),
        "channel_mismatch"
    );
}

#[test]
fn nightly_with_mods_will_not_launch() {
    let h = hz!();
    let iid = nightly(&h);
    let g = h.game(&iid).join("horizon-mods");
    std::fs::create_dir_all(&g).unwrap();
    std::fs::write(g.join("a.hmod"), "x").unwrap();
    let e = require(&h, &iid).unwrap_err();
    assert_eq!(e.code, "channel_mismatch");
    assert!(e.message.contains("Nightly"));
}

#[test]
fn nightly_plays_official_builds_only() {
    let h = hz!();
    let iid = nightly(&h);
    require(&h, &iid).unwrap();
    let plan = h
        .app
        .horizon
        .horizon
        .plan(
            &instance(&h, &iid),
            &json!({"name": "A"}),
            &h.game(&iid),
            None,
            &json!({}),
        )
        .unwrap();
    assert_eq!(
        plan.command[0],
        h.app
            .horizon
            .horizon
            .program(BASE, "horizon-client")
            .unwrap()
            .to_string_lossy()
    );
    // written behind the bridge's back
    let mut patch = serde_json::Map::new();
    patch.insert("horizon_build".into(), json!("native-aaaaaaa-000000000000"));
    h.app.launch.instances.update(&iid, &patch).unwrap();
    assert_eq!(require(&h, &iid).unwrap_err().code, "channel_mismatch");
}

#[test]
fn native_refuses_an_official_build_and_an_empty_instance() {
    let h = hz!();
    let iid = h.make("H");
    let e = require(&h, &iid).unwrap_err();
    assert!(e.code == "channel_mismatch" && e.message.contains("no mods"));
    h.add_mod(&iid, "zoom", json!({}));
    let mut patch = serde_json::Map::new();
    patch.insert("horizon_build".into(), json!(BASE));
    h.app.launch.instances.update(&iid, &patch).unwrap();
    let e = require(&h, &iid).unwrap_err();
    assert!(e.code == "channel_mismatch" && e.message.contains("Nightly build"));
}

#[test]
fn the_bridge_only_stores_builds_of_the_channel() {
    let h = hz!();
    let (one, two) = (nightly(&h), h.make("H"));
    ok(
        &h.app,
        "update_instance",
        json!([one, {"horizon_build": BASE}]),
    );
    ok(
        &h.app,
        "update_instance",
        json!([one, {"horizon_build": ""}]),
    );
    assert_eq!(
        err(
            &h.app,
            "update_instance",
            json!([one, {"horizon_build": "native-aaaaaaa-000000000000"}])
        )["code"],
        "channel_mismatch"
    );
    assert_eq!(
        err(
            &h.app,
            "update_instance",
            json!([two, {"horizon_build": BASE}])
        )["code"],
        "channel_mismatch"
    );
}

#[test]
fn builds_list_only_the_channel() {
    let h = hz!();
    let view = ok(&h.app, "horizon_instance_builds", json!([nightly(&h)]));
    assert_eq!(view["channel"], "nightly");
    assert_eq!(
        view["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["value"].clone())
            .collect::<Vec<_>>(),
        vec![json!(BASE)]
    );
    assert!(vx_core::bridge::truthy(&view["newest"]));
    assert_eq!(
        ok(&h.app, "horizon_instance_builds", json!([h.make("H")]))["options"],
        json!([])
    );
}

#[cfg(unix)]
#[test]
fn native_builds_listed_are_exactly_this_instances() {
    let h = hz!();
    let iid = h.make("A");
    h.add_mod(&iid, "zoom", json!({}));
    let done = h.build(&iid);
    assert_eq!(done.state(), "done", "{:?}", done.to_value());
    let version = done.result().unwrap()["version"].clone();
    let view = ok(&h.app, "horizon_instance_builds", json!([iid]));
    assert_eq!(
        view["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["value"].clone())
            .collect::<Vec<_>>(),
        vec![version.clone()]
    );
    assert!(ok(&h.app, "get_instance", json!([iid]))["horizon_subtitle"]
        .as_str()
        .unwrap()
        .starts_with("Built on"));
    let other = h.make("B");
    h.add_mod(&other, "hud", json!({}));
    assert_eq!(
        ok(&h.app, "horizon_instance_builds", json!([other]))["options"],
        json!([])
    );
    assert_eq!(
        err(
            &h.app,
            "update_instance",
            json!([other, {"horizon_build": version}])
        )["code"],
        "channel_mismatch"
    );
}

// --- updates ---
#[test]
fn update_status() {
    let h = hz!();
    let iid = nightly(&h);
    let hor = &h.app.horizon.horizon;
    *hor.latest_hook.lock().unwrap() = Some(Box::new(|| Ok(new_release())));
    let status = ok(&h.app, "horizon_channel_status", json!([iid, true]));
    assert_eq!(status["update_available"], true);
    assert_eq!(status["latest"]["title"], new_release().title.as_str());
    assert_eq!(
        ok(&h.app, "horizon_channel_status", json!([h.make("H")]))["update_available"],
        false
    );
    *hor.latest_hook.lock().unwrap() = Some(Box::new(|| Err(vx_core::VxError::network("offline"))));
    // a line of text, not a failed page
    assert!(vx_core::bridge::truthy(
        &ok(&h.app, "horizon_channel_status", json!([iid, true]))["error"]
    ));
}

#[test]
fn newer_never_goes_backwards() {
    assert!(
        newer("nightly-2026-11-05-a", "nightly-2026-11-04-b")
            && newer("nightly-2026-11-05-a", "nightly-2026-11-05-b")
    );
    assert!(
        !newer("nightly-2026-11-03-a", "nightly-2026-11-04-b")
            && !newer("nightly-2026-11-04-b", "nightly-2026-11-04-b")
    );
}

/// `fake_setup`: setup answers the new release without doing anything; returns how often it ran.
fn fake_setup(h: &hz::Hz) -> Arc<Mutex<usize>> {
    let calls: Arc<Mutex<usize>> = Arc::default();
    let c = calls.clone();
    let hor = &h.app.horizon.horizon;
    *hor.setup_hook.lock().unwrap() = Some(Box::new(move |_| {
        *c.lock().unwrap() += 1;
        let r = new_release();
        Ok(json!({"id": r.id, "title": r.title}))
    }));
    *hor.latest_hook.lock().unwrap() = Some(Box::new(|| Ok(new_release())));
    calls
}

#[test]
fn update_keeps_the_instance_folder() {
    let h = hz!();
    let iid = nightly(&h);
    let world = h.game(&iid).join("saves/w/level.dat");
    std::fs::create_dir_all(world.parent().unwrap()).unwrap();
    std::fs::write(&world, "mine").unwrap();
    let mut patch = serde_json::Map::new();
    patch.insert("horizon_build".into(), json!(BASE));
    h.app.launch.instances.update(&iid, &patch).unwrap();
    fake_setup(&h);
    let done = wait(&h.app, &ok(&h.app, "horizon_update_instance", json!([iid])));
    assert_eq!(done.state(), "done");
    assert_eq!(std::fs::read_to_string(&world).unwrap(), "mine");
    assert_eq!(instance(&h, &iid)["horizon_build"], "");
}

#[test]
fn native_never_updates_in_place() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let calls = fake_setup(&h);
    assert_eq!(
        wait(&h.app, &ok(&h.app, "horizon_update_instance", json!([iid]))).state(),
        "error"
    );
    assert_eq!(*calls.lock().unwrap(), 0);
    let t = vx_core::tasks::Task::detached("t", h.app.ctx.bus.clone());
    h.app
        .horizon
        .channels
        .before_launch(&instance(&h, &iid), &Span::whole(&t), &|_| {});
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn auto_update_only_when_on_and_never_blocks() {
    let h = hz!();
    let iid = nightly(&h);
    let calls = fake_setup(&h);
    let notes: Mutex<Vec<String>> = Mutex::default();
    let note = |t: &str| notes.lock().unwrap().push(t.to_string());
    let t = vx_core::tasks::Task::detached("t", h.app.ctx.bus.clone());
    let ch = &h.app.horizon.channels;
    ch.before_launch(&instance(&h, &iid), &Span::whole(&t), &note);
    assert_eq!(*calls.lock().unwrap(), 0);
    ok(
        &h.app,
        "update_instance",
        json!([iid, {"horizon_auto_update": true}]),
    );
    ch.before_launch(&instance(&h, &iid), &Span::whole(&t), &note);
    assert_eq!(*calls.lock().unwrap(), 1);
    assert!(notes.lock().unwrap()[0].contains("Updating"));
    *h.app.horizon.horizon.setup_hook.lock().unwrap() =
        Some(Box::new(|_| Err(vx_core::VxError::network("offline"))));
    ch.before_launch(&instance(&h, &iid), &Span::whole(&t), &note);
    assert!(notes
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .contains("playing the installed build"));
}

#[cfg(unix)]
#[test]
fn moving_the_base_is_asked_for_and_needs_a_rebuild() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    assert_eq!(h.build(&iid).state(), "done");
    fake_setup(&h);
    assert_eq!(
        ok(&h.app, "horizon_native_base_status", json!([iid]))["newer"],
        true
    );
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "up_to_date"
    );
    err(&h.app, "horizon_native_move_base", json!([iid, false]));
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_native_move_base", json!([iid, true]))
        )
        .state(),
        "done"
    );
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "needs_rebuild"
    );
    // the old build keeps playing until then
    assert!(h
        .native()
        .client_for(&instance(&h, &iid))
        .unwrap()
        .is_some());
}

// --- convert ---
#[cfg(unix)]
fn fill(h: &hz::Hz, iid: &str) -> std::path::PathBuf {
    let game = h.game(iid);
    for name in [
        "saves/w/level.dat",
        "options.txt",
        "horizon-mods/a.hmod",
        "logs/x.log",
    ] {
        std::fs::create_dir_all(game.join(name).parent().unwrap()).unwrap();
        std::fs::write(game.join(name), "x").unwrap();
    }
    std::os::unix::fs::symlink("/etc", game.join("saves/link")).unwrap();
    game
}

#[cfg(unix)]
fn tree(p: &std::path::Path) -> Vec<String> {
    let mut out = vec![];
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
        let path = e.path();
        out.push(path.to_string_lossy().into_owned());
        if e.file_type().unwrap().is_dir() {
            out.extend(tree(&path));
        }
    }
    out.sort();
    out
}

#[cfg(unix)]
#[test]
fn convert_copies_worlds_not_mods_and_leaves_the_original() {
    let h = hz!();
    let iid = h.make("Mine");
    h.add_mod(&iid, "zoom", json!({}));
    let game = fill(&h, &iid);
    let before = tree(&game);
    err(&h.app, "horizon_convert_instance", json!([iid, false]));
    let done = wait(
        &h.app,
        &ok(&h.app, "horizon_convert_instance", json!([iid, true])),
    );
    assert_eq!(done.state(), "done");
    let made = done.result().unwrap();
    assert_eq!(made["horizon_channel"], "nightly");
    assert_eq!(made["name"], "Mine (Nightly)");
    let copy = h
        .app
        .launch
        .instances
        .game_dir(made["id"].as_str().unwrap())
        .unwrap();
    assert!(copy.join("saves/w/level.dat").is_file() && copy.join("options.txt").is_file());
    for gone in [
        "horizon-mods",
        "horizon-native-mods",
        "logs",
        ".vortex",
        "saves/link",
    ] {
        assert!(
            std::fs::symlink_metadata(copy.join(gone)).is_err(),
            "{gone}"
        );
    }
    assert_eq!(tree(&game), before);
    assert_eq!(instance(&h, &iid)["horizon_channel"], "native");
    h.app
        .horizon
        .horizon
        .require_prepared(&instance(&h, made["id"].as_str().unwrap()), false)
        .unwrap();
}

#[test]
fn convert_refused_while_running() {
    let h = hz!();
    let iid = nightly(&h);
    *h.app.horizon.channels.is_active.lock().unwrap() = Arc::new(|_| true);
    let done = wait(
        &h.app,
        &ok(&h.app, "horizon_convert_instance", json!([iid, true])),
    );
    assert_eq!(done.state(), "error");
    assert!(
        done.to_value()["error"]
            .as_str()
            .unwrap_or("")
            .contains("Stop the game"),
        "{:?}",
        done.to_value()
    );
}

#[test]
fn leftover_build_record_is_not_a_mod() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".vortex")).unwrap();
    std::fs::write(d.path().join(".vortex/horizon-native.json"), "{}").unwrap();
    assert!(vx_game::instances::horizon_has_mods(d.path()) && !horizon_has_mods_only(d.path()));
}
