//! Installing an instance zip: nothing exists until the install passes its checks, and every failure after that removes
//! the half-made instance again.

mod common;
use common::*;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use vx_core::events::EventBus;
use vx_core::tasks::Task;

fn opts(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn task() -> Arc<Task> {
    Task::detached("import", EventBus::new())
}

fn pick(env: &Env, bytes: &[u8]) -> (String, std::path::PathBuf, tempfile::TempDir) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("pack.zip");
    std::fs::write(&p, bytes).unwrap();
    let h = env.files.from_disk(&p).unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    (h, p, d)
}

#[test]
fn a_good_zip_installs_as_a_new_instance_and_the_handle_is_used_up() {
    let env = Env::new();
    let mut zip = good_instance();
    zip.push(e(
        "content.json",
        br#"{"files": {"mods/a.jar": {"verified": true}}}"#,
    )); // outside minecraft/: never carried
    zip.push(e("minecraft/mods/b.jar", b"bb"));
    let (h, _p, _d) = pick(&env, &raw_zip(&zip));
    let review = env.zip.review(&h).unwrap();
    assert_eq!(
        env.instance_dirs(),
        Vec::<String>::new(),
        "a review creates nothing"
    );
    assert_eq!(review["overrides"]["files"], 4);
    let (instance, job) = env
        .zip
        .prepare_install(&h, &opts(json!({"name": "My Copy"})))
        .unwrap();
    assert_eq!(instance["name"], "My Copy");
    assert_eq!(instance["memory_mb"], 3072);
    let out = job(&task()).unwrap();
    assert_eq!(out["instance_id"], instance["id"]);
    let game = env
        .instances
        .game_dir(instance["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(std::fs::read(game.join("mods/b.jar")).unwrap(), b"bb");
    assert!(game.join("saves/World/level.dat").is_file());
    assert!(
        !game.join(".vortex").exists() && !game.join("content.json").exists(),
        "provenance from the file is never imported"
    );
    assert_eq!(
        env.zip.review(&h).unwrap_err().code,
        "not_found",
        "the handle is used up"
    );
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
}

#[test]
fn install_refusals_create_no_instance() {
    let env = Env::new();
    let (h, ..) = pick(
        &env,
        &raw_zip(&[
            e("minecraft/run.sh", b"#!/bin/sh"),
            e("minecraft/mods/a.jar", b"x"),
        ]),
    );
    let err = env
        .zip
        .prepare_install(&h, &opts(json!({"mc_version": "1.21.1"})))
        .err()
        .unwrap();
    assert_eq!(
        (err.code, err.details["needs"].clone()),
        ("validation", json!("accept_programs"))
    );
    let err = env
        .zip
        .prepare_install(&h, &opts(json!({"accept_programs": true})))
        .err()
        .unwrap();
    assert_eq!(err.details["needs"], "mc_version");
    let err = env
        .zip
        .prepare_install(
            &h,
            &opts(json!({"accept_programs": true, "mc_version": "9.9.9"})),
        )
        .err()
        .unwrap();
    assert_eq!(err.code, "not_found");
    let err = env
        .zip
        .prepare_install(
            &h,
            &opts(json!({"accept_programs": true, "mc_version": "../x"})),
        )
        .err()
        .unwrap();
    assert_eq!(err.details["needs"], "mc_version");
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    let (h2, ..) = pick(
        &env,
        &raw_zip(&[
            e(
                "instance.json",
                br#"{"mc_version": "1.20.1", "loader": "fabric", "loader_version": "../../x"}"#,
            ),
            e("minecraft/mods/a.jar", b"x"),
        ]),
    );
    assert_eq!(
        env.zip
            .prepare_install(&h2, &opts(json!({})))
            .err()
            .unwrap()
            .message,
        "The zip names an invalid loader version"
    );
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
}

#[test]
fn jvm_arguments_are_applied_only_when_asked_for() {
    for (ask, want) in [(false, ""), (true, "-Dfrom=zip")] {
        let env = Env::new();
        let (h, ..) = pick(&env, &raw_zip(&[e("instance.json", br#"{"mc_version": "1.21.1", "jvm_args": "-Dfrom=zip", "java_path": "/evil/java"}"#), e("minecraft/mods/a.jar", b"x")]));
        let review = env.zip.review(&h).unwrap();
        assert_eq!(review["jvm_args"], "-Dfrom=zip", "shown either way");
        let (instance, job) = env
            .zip
            .prepare_install(&h, &opts(json!({"use_args": ask})))
            .unwrap();
        job(&task()).unwrap();
        let now = env.instances.get(instance["id"].as_str().unwrap()).unwrap();
        assert_eq!(now["jvm_args"], want);
        assert_eq!(
            now["java_path"], "",
            "a Java path from a zip is never applied"
        );
    }
}

#[test]
fn an_unpack_failure_removes_the_half_made_instance() {
    let env = Env::new();
    // a file named like a folder another entry needs: the review (names only) passes, the unpack cannot
    let (h, ..) = pick(
        &env,
        &raw_zip(&[
            e("instance.json", br#"{"mc_version": "1.21.1"}"#),
            e("minecraft/mods", b"i am a file"),
            e("minecraft/mods/a.jar", b"x"),
        ]),
    );
    env.zip.review(&h).unwrap();
    let (_, job) = env.zip.prepare_install(&h, &opts(json!({}))).unwrap();
    assert_eq!(env.instance_dirs().len(), 1);
    let err = job(&task()).unwrap_err();
    assert_eq!(err.code, "validation");
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
    assert_eq!(
        env.zip.review(&h).unwrap_err().code,
        "not_found",
        "the handle is dropped after a failure too"
    );
}

#[test]
fn a_cancel_removes_the_half_made_instance() {
    let env = Env::new();
    let (h, ..) = pick(&env, &raw_zip(&good_instance()));
    let (_, job) = env.zip.prepare_install(&h, &opts(json!({}))).unwrap();
    let t = task();
    t.request_cancel("cancel");
    assert_eq!(job(&t).unwrap_err().code, "cancelled");
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    assert_eq!(env.tmp_leftovers(), Vec::<String>::new());
}

#[test]
fn an_archive_swapped_after_the_review_is_not_unpacked() {
    let env = Env::new();
    let (h, _p, _d) = pick(&env, &raw_zip(&good_instance()));
    env.zip.review(&h).unwrap();
    let (instance, job) = env.zip.prepare_install(&h, &opts(json!({}))).unwrap();
    // the picked copy in the temp folder is replaced by another archive with the same file names but other contents
    let swapped = raw_zip(&[
        e("instance.json", br#"{"mc_version":"1.21.1"}"#),
        e("minecraft/mods/a.jar", &vec![9u8; 5000]),
        e("minecraft/options.txt", b"x"),
        e("minecraft/saves/World/level.dat", b"y"),
    ]);
    let stored = env.files.get(&h).unwrap().path;
    std::fs::write(&stored, swapped).unwrap();
    let err = job(&task()).unwrap_err();
    assert!(
        err.message
            .starts_with("The zip changed after it was reviewed"),
        "{}",
        err.message
    );
    assert_eq!(env.instance_dirs(), Vec::<String>::new());
    let _ = instance;
}

#[test]
fn bad_handles_are_refused() {
    let env = Env::new();
    for h in [
        "",
        "short",
        "../../../etc/passwd",
        "ZZZZZZZZZZZZZZZZ",
        "0123456789abcdef",
    ] {
        let e = env.zip.review(h).unwrap_err();
        assert!(
            matches!(e.code, "validation" | "not_found"),
            "{h}: {}",
            e.message
        );
    }
    assert_eq!(
        env.zip.review("../../../etc/passwd").unwrap_err().message,
        "Bad modpack handle"
    );
    // only .zip and .mrpack files are picked, and a missing file is a readable error
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("x.exe"), b"MZ").unwrap();
    assert_eq!(
        env.files
            .from_disk(&d.path().join("x.exe"))
            .unwrap_err()
            .message,
        "Pick a .mrpack (Modrinth) or .zip (CurseForge) modpack file"
    );
    assert!(env
        .files
        .from_disk(&d.path().join("missing.zip"))
        .unwrap_err()
        .message
        .starts_with("Could not read that file"));
}

// --- test_trust_features.py: what the review says --------------------------------------------------------------
#[test]
fn cfg_files_layouts_and_what_the_review_shows() {
    let cfg = vx_import::formats::parse_cfg("a=1\n# c\nb = two\n");
    assert_eq!(
        (cfg.len(), cfg["a"].as_str(), cfg["b"].as_str()),
        (2, "1", "two")
    );
    let layout = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        vx_import::zipimport::find_layout(&names).unwrap().0
    };
    assert_eq!(
        layout(&["minecraft/mods/a.jar", "instance.cfg"]),
        "minecraft"
    );
    assert_eq!(layout(&["mods/a.jar", "options.txt"]), "");
    let env = Env::new();
    let pack = json!({"components": [{"uid": "net.minecraft", "version": "1.21.1"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.16.9"}]}).to_string();
    let (h, ..) = pick(
        &env,
        &raw_zip(&[
            e("mmc-pack.json", pack.as_bytes()),
            e("instance.cfg", b"name=Pack One\nOverrideJavaArgs=true\nJvmArgs=-Xss4M -javaagent:a.jar\nJavaPath=/evil/java\nPreLaunchCommand=run.sh\n"),
            e("minecraft/mods/a.jar", b"A"),
            e("minecraft/options.txt", b"fov:70"),
        ]),
    );
    let r = env.zip.review(&h).unwrap();
    assert_eq!(
        (&r["kind"], &r["name"], &r["mc_version"], &r["loader"]),
        (
            &json!("instance"),
            &json!("Pack One"),
            &json!("1.21.1"),
            &json!("fabric")
        )
    );
    assert_eq!(
        (&r["hosts"], &r["total_files"], &r["program_count"]),
        (&json!([]), &json!(2), &json!(0))
    );
    assert!(r["total_bytes"].as_u64().unwrap() > 0);
    assert!(r["jvm_args"].as_str().unwrap().contains("-javaagent:a.jar"));
    assert!(r["args"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["level"] == "red"));
    assert!(vx_core::bridge::truthy(&r["launch_commands"]));
    // programs outside mods are listed
    let (h, ..) = pick(
        &env,
        &raw_zip(&[
            e("mods/a.jar", b"A"),
            e("tools/setup.bat", b"x"),
            e("libs/helper.jar", b"J"),
            e("run.sh", b"x"),
        ]),
    );
    let r = env.zip.review(&h).unwrap();
    let mut programs: Vec<&str> = r["programs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    programs.sort();
    assert_eq!(programs, ["libs/helper.jar", "run.sh", "tools/setup.bat"]);
    assert_eq!(r["program_count"], 3);
    // not a zip, and a handle nobody gave out
    let (h, ..) = pick(&env, b"not a zip");
    assert_eq!(env.zip.review(&h).unwrap_err().code, "validation");
    assert_eq!(
        env.zip.review("0000000000000000").unwrap_err().code,
        "not_found"
    );
}
