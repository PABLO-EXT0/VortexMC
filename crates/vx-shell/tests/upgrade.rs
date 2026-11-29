//! The upgrade half of tools/rust_ledger/upgrade_check.py: open a data folder the Python app wrote, read all of it,
//! change some of it. Run by hand (see that script); ignored in the normal suite.

use serde_json::{json, Value};

#[test]
#[ignore = "cutover audit, run by hand with a folder made by upgrade_check.py"]
fn opens_a_python_data_folder_and_changes_it() {
    let home = std::path::PathBuf::from(
        std::env::var("VX_UPGRADE_HOME")
            .expect("VX_UPGRADE_HOME: the folder upgrade_check.py made"),
    );
    let expect: Value = serde_json::from_str(
        &std::fs::read_to_string(home.parent().unwrap().join("expect.json")).unwrap(),
    )
    .unwrap();
    std::env::set_var("VORTEX_MS_LOGIN", "1");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let ctx = vx_core::context::AppContext::create(Some(home.clone())).unwrap();
    let app = vx_shell::app::App::build(ctx.clone());
    let ok = |m: &str, a: Value| {
        let r = vx_shell::dispatch::dispatch(&app.registry, m, a.as_array().unwrap().clone());
        assert_eq!(r["ok"], true, "{m}: {r}");
        r["data"].clone()
    };
    let cfg = ok("get_config", json!([]));
    assert_eq!(cfg["version"], 7, "upgraded with no prompt");
    assert_eq!(
        (
            &cfg["ui"]["theme"],
            &cfg["ui"]["accent"],
            &cfg["ui"]["layout"]
        ),
        (&json!("light"), &json!("#112233"), &json!("prismlayout"))
    );
    assert_eq!(cfg["downloads"]["max_parallel"], 5);
    assert!(
        ctx.config.warnings().is_empty(),
        "{:?}",
        ctx.config.warnings()
    );
    assert_eq!(
        ok("list_accounts", json!([]))["accounts"],
        expect["accounts"]
    );
    let listed = ok("list_instances", json!([]));
    assert_eq!(listed["broken"], json!([]));
    assert_eq!(listed["instances"].as_array().unwrap().len(), 3);
    let vanilla = ok("get_instance", json!([expect["vanilla"]]));
    assert_eq!(
        (
            &vanilla["memory_mb"],
            &vanilla["jvm_args"],
            &vanilla["playtime_s"]
        ),
        (&json!(3072), &json!("-Dpy=1"), &json!(120))
    );
    let trash = ok("list_trash", json!([]));
    assert_eq!(trash["items"][0]["label"], "Gone mod");
    let downloads = ok("list_downloads", json!([]));
    assert_eq!(
        downloads["groups"].as_array().unwrap().len(),
        1,
        "{downloads}"
    );
    // changes the Python app must be able to read afterwards
    ok(
        "update_instance",
        json!([expect["vanilla"], {"name": "Vanilla (Rust)"}]),
    );
    ok("add_offline_account", json!(["Steve_Rs"]));
    ok("set_config", json!([{"ui": {"density": "compact"}}]));
    app.launch
        .instances
        .create(vx_game::instances::CreateSpec {
            name: &json!("Made by Rust"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let fabric = expect["fabric"].as_str().unwrap();
    let mods = app.launch.instances.game_dir(fabric).unwrap().join("mods");
    std::fs::write(mods.join("rust.jar"), b"rust").unwrap();
    std::fs::write(mods.join("kept.jar"), b"kept").unwrap();
    ok("remove_mod", json!([fabric, "mods/rust.jar"]));
    assert_eq!(
        ok("list_trash", json!([]))["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
