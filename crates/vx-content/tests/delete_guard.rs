//! test_launch.py::test_stop_and_delete_guard, the delete half: a running game blocks `delete_instance` with
//! "Stop the game first"; after it stops the instance goes to the trash.
#![cfg(unix)]
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vx_game::instances::CreateSpec;

#[test]
fn a_running_game_blocks_delete_instance_until_it_stops() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let audit = || Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file()));
    let net = vx_net::Net::new(&ctx, audit());
    let accounts = vx_game::accounts::AccountServices::new(&ctx, audit(), Default::default());
    let launch = vx_game::launch::LaunchServices::new(&ctx, &net, &accounts);
    let content = vx_content::services::ContentServices::new(&ctx, audit(), &launch, &net);
    let mut reg = vx_core::bridge::Registry::new();
    vx_content::bridge::register(&mut reg, &content);
    let id = launch
        .instances
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let session =
        vx_game::launch::gameproc::GameSession::new(&id, ctx.bus.clone(), Box::new(|_| {}));
    session
        .attach(
            &["sh", "-c", "echo up; sleep 60"].map(String::from),
            d.path(),
            None,
            &[],
        )
        .unwrap();
    launch.launcher.adopt_session(&id, session.clone());
    let end = Instant::now() + Duration::from_secs(5);
    while session.state() != "running" && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    let delete = |mode: &str| {
        vx_core::envelope(reg.get("delete_instance").unwrap()(
            &vx_core::bridge::Args::new(vec![json!(id), json!(mode)]),
        ))
    };
    // data packs: listed by world, kept while the game runs, removed to the trash and brought back by Undo
    let world = launch.instances.game_dir(&id).unwrap().join("saves/W");
    std::fs::create_dir_all(world.join("datapacks")).unwrap();
    std::fs::write(world.join("level.dat"), b"x").unwrap();
    let pack = world.join("datapacks/dp.zip");
    std::fs::write(&pack, b"zip").unwrap();
    let call = |name: &str, args: Vec<Value>| {
        vx_core::envelope(reg.get(name).unwrap()(&vx_core::bridge::Args::new(args)))
    };
    let listed = call("list_datapacks", vec![json!(id)]);
    assert_eq!(
        listed["data"],
        json!([{"world": "W", "file": "dp.zip", "size": 3}])
    );
    let remove = || {
        call(
            "remove_datapack",
            vec![json!(id), json!("W"), json!("dp.zip")],
        )
    };
    let kept = remove();
    assert_eq!(
        kept["error"]["message"],
        "Stop the game before removing data packs."
    );
    assert!(pack.is_file());
    let blocked = delete("trash");
    assert_eq!(blocked["ok"], false);
    assert_eq!(blocked["error"]["message"], "Stop the game first");
    launch.launcher.stop(&id);
    assert!(session.wait_ended(Duration::from_secs(15)));
    let gone = remove();
    assert_eq!(gone["ok"], true, "{gone}");
    assert!(!pack.exists());
    let back = call("restore_trash", vec![gone["data"]["id"].clone()]);
    assert_eq!(back["ok"], true, "{back}");
    assert!(pack.is_file());
    let done: Value = delete("trash");
    assert_eq!(done["ok"], true, "{done}");
}
