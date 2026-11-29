//! tests/test_world_transfer_horizon.py: world transfer with Horizon instances. Horizon keeps vanilla-format saves in
//! `<instance>/minecraft/saves`, opens a copied older Java world and rewrites its DataVersion.

mod common;

use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::Ordering;
use vx_game::instances::CreateSpec;

const HZ_DV: i32 = 5023;
const JAVA_DV: i32 = 4903;

/// worldmovefx.client_jar
fn client_jar(path: &Path, world_version: i32) -> std::path::PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    w.start_file("version.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    w.write_all(
        json!({"id": "x", "world_version": world_version})
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    w.finish().unwrap();
    path.to_path_buf()
}

fn make(env: &Env, name: &str, mc: &str, kind: &str, loader: &str, lv: &str) -> Value {
    env.instances
        .create(CreateSpec {
            name: &json!(name),
            mc_version: mc,
            memory_mb: &json!(4096),
            kind,
            loader,
            loader_version: lv,
            channel: "nightly",
            fast: false,
        })
        .unwrap()
}

/// the `hz` fixture: (java 26.2 Fabric instance, Horizon 26.3 instance)
fn hz(env: &Env) -> (Value, Value) {
    let root = env.paths.root.join("jars");
    env.jars
        .lock()
        .unwrap()
        .insert("26.3".into(), client_jar(&root.join("26.3.jar"), HZ_DV));
    env.jars
        .lock()
        .unwrap()
        .insert("26.2".into(), client_jar(&root.join("26.2.jar"), JAVA_DV));
    (
        make(env, "Pack", "26.2", "vanilla", "fabric", "0.18.0"),
        make(env, "Horizon", "26.3", "horizon", "", ""),
    )
}

fn codes(plan: &Value) -> Vec<Value> {
    plan["targets"][0]["worlds"]["World1"]["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["code"].clone())
        .collect()
}

fn run(env: &Env, from: &Value, to: &Value, mode: &str, opts: Value) -> vx_core::VxResult<Value> {
    env.transfer.run(
        &Env::id(from),
        &json!(["World1"]),
        &json!([Env::id(to)]),
        mode,
        &opts,
        &env.task(),
    )
}

fn plan(env: &Env, from: &Value, to: &Value, mode: &str) -> Value {
    env.transfer
        .plan(
            &Env::id(from),
            &json!(["World1"]),
            &json!([Env::id(to)]),
            mode,
        )
        .unwrap()
}

#[test]
fn an_older_java_world_copies_into_horizon_saves_and_mods_are_marked_as_left_behind() {
    let env = Env::new();
    let (java, hz) = hz(&env);
    env.world(&java, "World1", 5000, "My World", "26.2", JAVA_DV, true);
    let p = plan(&env, &java, &hz, "copy");
    assert_eq!(p["blocked"], json!([]));
    assert_eq!(codes(&p), vec![json!("older"), json!("horizon_mods")]);
    assert_eq!(p["targets"][0]["worlds"]["World1"]["worst"], "amber");
    let out = run(&env, &java, &hz, "copy", json!({})).unwrap();
    let copy = env.saves(&hz).join("World1");
    assert_eq!(out["done"][0]["how"], "copy");
    assert!(copy.join("level.dat").is_file());
    assert_eq!(
        env.worlds
            .list(&Env::id(&hz))
            .unwrap()
            .iter()
            .map(|w| w["folder"].clone())
            .collect::<Vec<_>>(),
        vec![json!("World1")]
    );
    env.transfer
        .undo(out["undo_id"].as_str().unwrap(), &env.task())
        .unwrap();
    assert!(!copy.exists());
    assert_eq!(env.trash.list()[0]["instance_id"], hz["id"]);
}

#[test]
fn a_world_newer_than_horizon_is_refused_even_with_accept_risk() {
    let env = Env::new();
    let (java, hz) = hz(&env);
    env.world(
        &java,
        "World1",
        5000,
        "My World",
        "27.1",
        HZ_DV + 100,
        false,
    );
    let p = plan(&env, &java, &hz, "copy");
    assert_eq!(
        codes(&p),
        vec![json!("horizon_newer"), json!("horizon_mods")]
    );
    assert_eq!(p["targets"][0]["blocked"], json!(["horizon_newer"]));
    let e = run(&env, &java, &hz, "copy", json!({"accept_risk": true})).unwrap_err();
    assert!(
        e.code == "transfer_blocked" && e.message.contains("newer Minecraft"),
        "{}",
        e.message
    );
    assert!(!env.saves(&hz).join("World1").exists());
}

#[test]
fn a_horizon_world_to_an_older_java_instance_needs_the_usual_confirm() {
    let env = Env::new();
    let (java, hz) = hz(&env);
    env.world(&hz, "World1", 5000, "My World", "26.3", HZ_DV, false);
    let p = plan(&env, &hz, &java, "move");
    assert_eq!(p["blocked"], json!([]));
    assert_eq!(codes(&p)[0], "newer");
    let e = run(&env, &hz, &java, "move", json!({})).unwrap_err();
    assert!(
        e.code == "transfer_blocked" && e.message.contains("Confirm"),
        "{}",
        e.message
    );
    let out = run(&env, &hz, &java, "move", json!({"accept_risk": true})).unwrap();
    assert_eq!(out["done"][0]["how"], "rename");
    assert!(!env.saves(&hz).join("World1").exists());
}

#[test]
fn horizon_to_horizon_same_version_and_cross_disk_move_uses_the_world_trash() {
    let env = Env::new();
    let (_, hz) = hz(&env);
    env.same.store(false, Ordering::SeqCst);
    let other = make(&env, "Horizon 2", "26.3", "horizon", "", "");
    env.world(&hz, "World1", 5000, "My World", "26.3", HZ_DV, false);
    let p = plan(&env, &hz, &other, "move");
    assert_eq!(p["blocked"], json!([]));
    assert!(codes(&p).is_empty());
    let out = run(&env, &hz, &other, "move", json!({})).unwrap();
    assert_eq!(out["done"][0]["how"], "move_copy");
    assert_eq!(env.trash.list()[0]["instance_exists"], true);
    env.transfer
        .undo(out["undo_id"].as_str().unwrap(), &env.task())
        .unwrap();
    assert!(env.saves(&hz).join("World1/level.dat").is_file());
}

#[test]
fn a_running_horizon_target_blocks() {
    let env = Env::new();
    let (java, hz) = hz(&env);
    env.world(&java, "World1", 5000, "My World", "26.2", JAVA_DV, false);
    env.set_active(&Env::id(&hz));
    assert_eq!(
        plan(&env, &java, &hz, "copy")["targets"][0]["blocked"],
        json!(["target_running"])
    );
}
