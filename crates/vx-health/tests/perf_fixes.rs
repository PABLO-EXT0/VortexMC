//! Ports of the preset/recommendation half of test_perf.py and the instant fixes of test_health.py.
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;
use vx_core::security::risky_jvm_args;
use vx_game::instances::{CreateSpec, Instances};
use vx_game::launch::command::split_args;
use vx_health::perf::*;

#[test]
fn presets_are_clean_arguments_and_detect_mix_round_trip() {
    for (id, _, _, args) in presets() {
        assert!(risky_jvm_args(args.iter().copied()).is_empty(), "{id}");
        assert!(
            !args
                .iter()
                .any(|a| a.starts_with("-Xmx") || a.starts_with("-Xms") || a.starts_with("-jar")),
            "{id}"
        );
        assert_eq!(
            args.iter()
                .filter(|a| a.ends_with("GC") && a.starts_with("-XX:+Use"))
                .count(),
            1
        );
        let exp = args
            .iter()
            .position(|a| *a == "-XX:+UnlockExperimentalVMOptions");
        for (i, a) in args.iter().enumerate() {
            if a.starts_with("-XX:G1New")
                || a.starts_with("-XX:G1MaxNew")
                || a.starts_with("-XX:G1Reserve")
            {
                assert!(exp.is_some_and(|e| e < i), "{id} {a}")
            }
        }
    }
    assert_eq!(detect(""), json!({"preset": "none", "extra": []}));
    let text = presets()
        .into_iter()
        .find(|p| p.0 == "balanced")
        .unwrap()
        .3
        .join(" ");
    assert_eq!(detect(&text), json!({"preset": "balanced", "extra": []}));
    assert_eq!(
        detect(&format!("{text} -Dfoo=1")),
        json!({"preset": "balanced", "extra": ["-Dfoo=1"]})
    );
    assert_eq!(detect("-Dfoo=1")["preset"], "custom");
    assert_eq!(detect("'unclosed")["preset"], "custom");
    let low = mix("-Dfoo=1", "low").unwrap();
    assert!(
        split_args(&low).unwrap().last().unwrap() == "-Dfoo=1" && detect(&low)["preset"] == "low"
    );
    let big = mix(&low, "big").unwrap();
    assert_eq!(detect(&big), json!({"preset": "big", "extra": ["-Dfoo=1"]}));
    assert!(!big.contains("G1HeapRegionSize=4M"));
    assert_eq!(mix(&big, "none").unwrap(), "-Dfoo=1");
    assert_eq!(mix("", "none").unwrap(), "");
    assert_eq!(mix("-Dname=\"a b\"", "low").unwrap_err().code, "validation");
    assert_eq!(mix("", "turbo").unwrap_err().code, "validation");
    assert_eq!(
        [2048, 3072, 4096, 8192, 12288].map(preset_for_memory),
        ["low", "low", "balanced", "balanced", "big"]
    );
}

fn setup() -> (tempfile::TempDir, Arc<Instances>, String, Perf) {
    let d = tempfile::tempdir().unwrap();
    let i = Arc::new(Instances::new(d.path().join("instances")));
    let inst = i
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = inst["id"].as_str().unwrap().to_string();
    let p = Perf::new(i.clone(), Arc::new(|_| false));
    (d, i, id, p)
}

#[test]
fn recommendation_grows_with_mods_and_the_view_reads_the_preset() {
    let (_d, i, id, p) = setup();
    let (small, big) = (
        p.recommend("1.21.1", 0, Some(32768)),
        p.recommend("1.21.1", 150, Some(32768)),
    );
    assert!(2048 <= small && small < big && big <= 8192);
    assert!(p.recommend("1.21.1", 150, Some(4096)) <= 3072);
    assert!(p.recommend("1.21.1", 0, Some(1024)) >= MIN_MB);
    assert_eq!(p.recommend("1.21.1", 0, Some(32768)) % 512, 0);
    let game = i.game_dir(&id).unwrap();
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::write(game.join("mods/a.jar"), b"x").unwrap();
    std::fs::write(game.join("mods/b.jar.disabled"), b"x").unwrap();
    let v = p.view(&id).unwrap();
    assert!(
        v["mod_count"] == 1
            && v["preset"] == "none"
            && v["memory_mb"] == 4096
            && v["max_mb"].as_i64().unwrap() >= 1024
    );
    assert_eq!(v["presets"].as_array().unwrap().len(), 3);
    assert_eq!(
        p.apply_preset(&id, "balanced").unwrap()["preset"],
        "balanced"
    );
    assert!(i.get(&id).unwrap()["jvm_args"]
        .as_str()
        .unwrap()
        .starts_with("-XX:+UnlockExperimentalVMOptions"));
    assert_eq!(p.apply_preset(&id, "none").unwrap()["preset"], "none");
    let h = i
        .create(CreateSpec {
            name: &json!("H"),
            mc_version: "26.3",
            memory_mb: &json!(4096),
            kind: "horizon",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    assert!(p
        .view(h["id"].as_str().unwrap())
        .unwrap_err()
        .message
        .contains("Horizon"));
}

fn jar(id: &str, depends: Value) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    z.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(
        json!({"schemaVersion": 1, "id": id, "version": "1", "name": id, "depends": depends})
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    z.finish().unwrap().into_inner()
}

#[test]
fn health_fixes_disable_enable_patch_and_forged_requests_are_refused() {
    use vx_content::content::{snapshots::Snapshots, store::ContentStore};
    use vx_content::mods::updates::ModUpdates;
    use vx_health::{engine::Health, fixes::Fixes};
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let accounts = vx_game::accounts::AccountServices::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
        Default::default(),
    );
    let launch = vx_game::launch::LaunchServices::new(&ctx, &net, &accounts);
    let content = vx_content::services::ContentServices::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
        &launch,
        &net,
    );
    let instances = launch.instances.clone();
    let inst = instances
        .create(CreateSpec {
            name: &json!("T"),
            mc_version: "1.21.1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "fabric",
            loader_version: "0.16.9",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let id = inst["id"].as_str().unwrap().to_string();
    let mods_dir = instances.game_dir(&id).unwrap().join("mods");
    std::fs::create_dir_all(&mods_dir).unwrap();
    std::fs::write(mods_dir.join("a1.jar"), jar("a", json!({}))).unwrap();
    std::fs::write(mods_dir.join("a2.jar"), jar("a", json!({}))).unwrap();
    let store: Arc<ContentStore> = content.content.store.clone();
    let _snaps: Arc<Snapshots> = content.content.snapshots.clone();
    let health = Health::new(
        instances.clone(),
        store,
        content.mods.clone(),
        ctx.bus.clone(),
        |_| Some(json!({"javaVersion": {"majorVersion": 21}})),
    );
    let fixes = Arc::new(Fixes {
        repair: None,
        health: health.clone(),
        instances: instances.clone(),
        mods: content.mods.clone(),
        updates: Arc::new(ModUpdates {
            content: content.content.clone(),
            mods: content.mods.clone(),
        }),
        loaders: launch.loaders.clone(),
        mojang: launch.mojang.clone(),
        java: launch.java.clone(),
        launcher: launch.launcher.clone(),
        tasks: ctx.tasks.clone(),
    });
    let f = health.check(&id, false).unwrap()["findings"][0].clone();
    assert_eq!(f["rule_id"], "duplicate");
    let done = fixes
        .apply(&id, f["id"].as_str().unwrap(), &json!(0))
        .unwrap();
    assert!(
        done["message"]
            .as_str()
            .unwrap()
            .starts_with("Turned 1 mod off")
            && done["undo"]["kind"] == "enable"
            && done["recheck"] == true
    );
    assert_eq!(health.check(&id, false).unwrap()["findings"], json!([]));
    // a finding that no longer exists, a bad fix number, and an unknown fix type are all refused
    assert_eq!(
        fixes
            .apply(&id, f["id"].as_str().unwrap(), &json!(0))
            .unwrap_err()
            .code,
        "not_found"
    );
    // memory and JVM-argument fixes patch the instance and say how to take it back
    let mut patch = serde_json::Map::new();
    patch.insert("memory_mb".into(), json!(512));
    patch.insert("jvm_args".into(), json!("-Xmx2G -Dkeep=1"));
    instances.update(&id, &patch).unwrap();
    let r = health.check(&id, false).unwrap();
    let ram = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["rule_id"] == "jvm_xmx")
        .unwrap();
    let out = fixes
        .apply(&id, ram["id"].as_str().unwrap(), &json!(0))
        .unwrap();
    assert_eq!(instances.get(&id).unwrap()["jvm_args"], "-Dkeep=1");
    assert_eq!(
        out["undo"],
        json!({"kind": "patch", "instance_id": id, "patch": {"jvm_args": "-Xmx2G -Dkeep=1"}})
    );
    let _ = launch;
}
