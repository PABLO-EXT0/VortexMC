//! tests/test_horizon_native_build.py: the whole path with a fake compiler: mismatch, build, cache, cancel, failure,
//! launch.

mod hz;

#[cfg(target_os = "linux")]
use hz::wait;
use hz::{err, ok, A, B};
use serde_json::{json, Value};
#[cfg(unix)]
use std::sync::Mutex;
use vx_horizon::store::ModStore;

#[cfg(unix)]
/// One test sets GITHUB_TOKEN in the process environment; builds of the other tests must not race it.
static SERIAL: Mutex<()> = Mutex::new(());

#[cfg(unix)]
fn lock() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn instance(h: &hz::Hz, iid: &str) -> Value {
    h.app.launch.instances.get(iid).unwrap()
}

#[cfg(unix)]
fn done(h: &hz::Hz, iid: &str) -> (String, Value, String) {
    let t = h.build(iid);
    let v = t.to_value();
    (
        t.state().to_string(),
        t.result().unwrap_or(Value::Null),
        v["error"].as_str().unwrap_or("").to_string(),
    )
}

// --- mismatches ---
#[test]
fn mismatch_stops_review_and_is_reported() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({"horizon": A}));
    h.add_mod(&iid, "hud", json!({"horizon": B}));
    let view = ok(&h.app, "horizon_native_view", json!([iid]));
    assert_eq!(view["status"]["state"], "mismatch");
    assert_eq!(view["status"]["groups"].as_array().unwrap().len(), 2);
    let e = err(&h.app, "horizon_native_review", json!([iid]));
    assert_eq!(e["code"], "commit_mismatch");
    assert!(e["message"].as_str().unwrap().contains("hud"));
    ok(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "horizon-native-mods/hud.hnmod", false]),
    );
    ok(&h.app, "horizon_native_review", json!([iid]));
}

#[test]
fn health_reports_the_mismatch() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({"horizon": A}));
    h.add_mod(&iid, "hud", json!({"horizon": B}));
    let findings = h.app.health.check(&iid, false).unwrap()["findings"].clone();
    let found: Vec<&Value> = findings
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == "horizon_native_commits")
        .collect();
    assert!(!found.is_empty());
    assert_eq!(found[0]["severity"], "red");
    assert!(found[0]["detail"].as_str().unwrap().contains("hud"));
}

// --- building ---
#[cfg(unix)]
#[test]
fn a_build_installs_a_separate_version_and_leaves_the_base_alone() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let client = h
        .app
        .horizon
        .horizon
        .program(hz::BASE, "horizon-client")
        .unwrap();
    let before = std::fs::read(&client).unwrap();
    let (state, result, error) = done(&h, &iid);
    assert_eq!(state, "done", "{error}");
    let version = result["version"].as_str().unwrap().to_string();
    let folder = h.layout().versions().join(&version);
    assert!(version.starts_with(&format!("native-{}-", &A[..7])));
    assert!(
        String::from_utf8_lossy(&std::fs::read(folder.join("horizon-client")).unwrap())
            .contains("modded")
    );
    assert!(
        folder.join("horizon-server").is_file() && !folder.join("vortexmc-build.json").exists()
    );
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join("native-mods.json")).unwrap())
            .unwrap();
    assert_eq!(
        (
            record["horizon"].clone(),
            record["rust"].clone(),
            record["mods"][0]["id"].clone(),
            record["base"].clone()
        ),
        (json!(A), json!("1.99.1"), json!("zoom"), json!(hz::BASE))
    );
    assert_eq!(std::fs::read(&client).unwrap(), before);
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["status"]["state"],
        "up_to_date"
    );
    assert_eq!(
        std::fs::read_to_string(h.layout().stage().join("applied.txt")).unwrap(),
        "zoom"
    );
}

#[cfg(unix)]
#[test]
fn tools_get_a_scrubbed_environment_and_no_network_when_compiling() {
    let _g = lock();
    let h = hz!();
    std::env::set_var("GITHUB_TOKEN", "ghp_secret");
    std::env::set_var("VORTEX_CF_API_KEY", "k");
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let state = done(&h, &iid).0;
    std::env::remove_var("GITHUB_TOKEN");
    std::env::remove_var("VORTEX_CF_API_KEY");
    assert_eq!(state, "done");
    let runs = h.tool_log();
    assert!(!runs.is_empty());
    for r in &runs {
        assert!(
            r["env"].get("GITHUB_TOKEN").is_none() && r["env"].get("VORTEX_CF_API_KEY").is_none()
        );
        assert!(r["env"]["HOME"].as_str().unwrap().ends_with("home"));
    }
    let compile = runs.iter().find(|r| r["args"][0] == "build").unwrap();
    let args = compile["args"].as_array().unwrap();
    assert_eq!(compile["env"]["CARGO_NET_OFFLINE"], "true");
    assert!(args.contains(&json!("--offline")) && args.contains(&json!("--locked")));
}

#[cfg(unix)]
#[test]
fn unchanged_set_skips_the_build() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    h.build(&iid);
    let size = std::fs::metadata(h.layout().root.join("tools.log"))
        .unwrap()
        .len();
    assert_eq!(
        ok(&h.app, "horizon_native_review", json!([iid]))["case"],
        "up_to_date"
    );
    assert_eq!(done(&h, &iid).0, "done");
    assert_eq!(
        std::fs::metadata(h.layout().root.join("tools.log"))
            .unwrap()
            .len(),
        size
    );
}

#[cfg(unix)]
#[test]
fn hook_mods_build_on_the_games_commit() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({"horizon": B, "hooks": 1}));
    let (_, result, error) = done(&h, &iid);
    assert!(
        result["version"]
            .as_str()
            .unwrap_or("")
            .starts_with(&format!("native-{}-", &A[..7])),
        "{error}"
    );
    assert!(
        std::fs::read_to_string(h.layout().incoming().join("zoom/horizon-mixin.toml"))
            .unwrap()
            .contains(A)
    );
}

#[cfg(unix)]
#[test]
fn failure_keeps_the_base_and_says_why() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("fail");
    let (state, _, error) = done(&h, &iid);
    assert!(
        state == "error" && error.contains("mismatched types"),
        "{state} {error}"
    );
    let view = ok(&h.app, "horizon_native_view", json!([iid]));
    assert_eq!(view["status"]["state"], "failed");
    assert!(view["status"]["error"]
        .as_str()
        .unwrap()
        .contains("mismatched"));
    assert!(h.versions().is_empty());
    let lines = ok(&h.app, "horizon_native_log", json!([iid]))["lines"].clone();
    assert!(lines
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l.as_str().unwrap().contains("mismatched types")));
    ok(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "horizon-native-mods/zoom.hnmod", false]),
    );
    assert!(h
        .native()
        .client_for(&instance(&h, &iid))
        .unwrap()
        .is_none()); // the base plays
}

#[cfg(target_os = "linux")]
#[test]
fn cancel_kills_the_whole_tree() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("hang");
    let token = h.token(&iid);
    let started = ok(&h.app, "horizon_native_build", json!([iid, token]));
    let marker = h.layout().root.join("hanging");
    let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
    while !marker.exists() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(marker.exists());
    let child: u32 = std::fs::read_to_string(h.layout().root.join("child.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    h.app
        .ctx
        .tasks
        .cancel(started["id"].as_str().unwrap(), "")
        .unwrap();
    assert_eq!(wait(&h.app, &started).state(), "cancelled");
    std::thread::sleep(std::time::Duration::from_millis(200));
    let alive = std::fs::read_to_string(format!("/proc/{child}/stat"))
        .is_ok_and(|s| s.split_whitespace().nth(2) != Some("Z"));
    assert!(!alive);
}

#[cfg(unix)]
#[test]
fn a_file_swapped_after_the_check_is_refused() {
    let h = hz!();
    let iid = h.make("H");
    let info = h.add_mod(&iid, "zoom", json!({}));
    let store = h.native().store(&iid).unwrap();
    let (plan, _) = h.native().plan(&instance(&h, &iid), &store, None).unwrap();
    let plan = plan.unwrap();
    h.fx.hnmod(
        &h.game(&iid).join("horizon-native-mods/zoom.hnmod"),
        json!({"extra": {"mixins/zoom/evil.rs": "fn evil() {}"}}),
    );
    let e = h.native().builder.take_mods(&plan, &plan.mods).unwrap_err();
    assert!(e.message.contains("changed after you confirmed"));
    assert_eq!(plan.mods[0]["sha256"], info.sha256.as_str());
}

#[cfg(unix)]
#[test]
fn old_builds_are_pruned_but_played_ones_stay() {
    let h = hz!();
    let root = h.layout().versions();
    for i in 0..6 {
        let d = root.join(format!("native-aaaaaaa-00000000000{i}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(".installed"), "").unwrap();
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i);
        std::fs::File::options()
            .write(true)
            .open(d.join(".installed"))
            .unwrap()
            .set_modified(t)
            .unwrap();
    }
    h.native()
        .builder
        .prune(&["native-aaaaaaa-000000000000".to_string()].into());
    let mut left: Vec<String> = h
        .versions()
        .iter()
        .map(|p| p.to_string_lossy().chars().last().unwrap().to_string())
        .collect();
    left.sort();
    assert_eq!(left, vec!["0", "3", "4", "5"]);
}

// --- launching ---
#[cfg(unix)]
#[test]
fn launch_plays_the_modded_game_with_the_bases_resources() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let version = done(&h, &iid).1["version"].as_str().unwrap().to_string();
    let plan = h
        .app
        .horizon
        .horizon
        .plan(
            &instance(&h, &iid),
            &json!({"name": "Alex"}),
            &h.game(&iid),
            None,
            &json!({}),
        )
        .unwrap();
    assert_eq!(
        plan.command[0],
        h.layout()
            .versions()
            .join(&version)
            .join("horizon-client")
            .to_string_lossy()
    );
    let at = plan
        .command
        .iter()
        .position(|a| a == "--resources")
        .unwrap();
    assert_eq!(
        plan.command[at + 1],
        h.app
            .horizon
            .horizon
            .prepared_dir(hz::BASE)
            .unwrap()
            .to_string_lossy()
    );
}

#[cfg(unix)]
#[test]
fn a_changed_set_never_runs_the_old_build() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    h.build(&iid);
    h.add_mod(&iid, "hud", json!({}));
    let e = h
        .app
        .horizon
        .horizon
        .require_prepared(&instance(&h, &iid), false)
        .unwrap_err();
    assert!(e.code == "horizon_setup" && e.message.contains("changed since"));
    ok(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "horizon-native-mods/hud.hnmod", false]),
    );
    assert_eq!(
        h.native()
            .client_for(&instance(&h, &iid))
            .unwrap()
            .unwrap()
            .0
            .file_name()
            .unwrap(),
        "horizon-client"
    );
    ok(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "horizon-native-mods/zoom.hnmod", false]),
    );
    let plan = h
        .app
        .horizon
        .horizon
        .plan(
            &instance(&h, &iid),
            &json!({"name": "Alex"}),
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
            .program(hz::BASE, "horizon-client")
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn forged_state_cannot_point_a_launch_elsewhere() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let folder = h.game(&iid);
    std::fs::create_dir_all(folder.join(".vortex")).unwrap();
    for name in ["../../evil", "native-aaaaaaa-000000000000", "/bin/sh"] {
        std::fs::write(
            folder.join(".vortex/horizon-native.json"),
            json!({"version": name}).to_string(),
        )
        .unwrap();
        assert_eq!(
            h.native().client_for(&instance(&h, &iid)).unwrap_err().code,
            "horizon_setup"
        );
    }
}

#[test]
fn a_revoked_mod_is_turned_off_at_launch() {
    let h = hz!();
    let iid = h.make("H");
    let info = h.add_mod(&iid, "zoom", json!({}));
    h.index(
        json!([]),
        json!([{"id": "zoom", "sha256": info.sha256, "reason": "Harmful."}]),
    );
    let e = h.native().client_for(&instance(&h, &iid)).unwrap_err();
    assert!(e.code == "horizon_setup" && e.message.contains("Harmful"));
    assert!(ModStore::new(h.game(&iid))
        .enabled_native()
        .unwrap()
        .is_empty());
}

// --- bridge argument checks ---
#[test]
fn non_horizon_instances_are_refused() {
    let h = hz!();
    let other = h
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
        .unwrap()["id"]
        .clone();
    err(&h.app, "horizon_native_view", json!([other]));
    err(&h.app, "horizon_native_review", json!([other]));
}

#[test]
fn dropped_files_are_checked() {
    let h = hz!();
    let iid = h.make("H");
    for name in ["../../evil.hnmod", "a.exe", "a.jar", "/etc/x.hnmod"] {
        err(
            &h.app,
            "horizon_native_add_dropped",
            json!([iid, name, "AAAA"]),
        );
        let any = std::fs::read_dir(h.game(&iid))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".hnmod"));
        assert!(!any);
    }
}

#[test]
fn a_dropped_file_installs() {
    let h = hz!();
    let iid = h.make("H");
    let raw = std::fs::read(h.fx.hnmod(&h.tmp().join("z.hnmod"), json!({}))).unwrap();
    let reply = ok(
        &h.app,
        "horizon_native_add_dropped",
        json!([iid, "z.hnmod", hz::b64(&raw)]),
    );
    assert_eq!(reply["id"], "zoom");
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["mods"][0]["enabled"],
        true
    );
}

#[test]
fn toggle_and_remove_go_through_checks() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    err(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "../instance.json", true]),
    );
    err(
        &h.app,
        "horizon_native_toggle",
        json!([iid, "horizon-native-mods/zoom.hnmod", "yes"]),
    );
    err(
        &h.app,
        "horizon_native_remove",
        json!([iid, "../../instance.json"]),
    );
    ok(
        &h.app,
        "horizon_native_remove",
        json!([iid, "horizon-native-mods/zoom.hnmod"]),
    );
    assert_eq!(
        ok(&h.app, "horizon_native_view", json!([iid]))["mods"],
        json!([])
    );
}

// --- horizon-prepare's progress ---
#[cfg(unix)]
#[test]
fn prepare_progress_lines() {
    let d = tempfile::tempdir().unwrap();
    let program = d.path().join("prep");
    hz::script(&program, "#!/usr/bin/env python3\nimport json\nprint(json.dumps({\"message\": \"Reading\"}))\nprint(\"noise\")\nprint(\"[1,2]\")\nprint(json.dumps({\"fraction\": 0.5}))\nprint(json.dumps({\"fraction\": True}))\n");
    let t = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::default());
    vx_horizon::prepare::run_preparer(
        &[program.to_string_lossy().into_owned()],
        d.path(),
        &vx_horizon::Span::whole(&t),
        (0.5, 1.0),
    )
    .unwrap();
    // `true` is not a fraction: the last progress stays at 0.75, and the message is the one line that had one
    assert_eq!(t.progress(), Some(0.75));
    assert_eq!(t.message(), "Reading");
    hz::script(&program, "#!/usr/bin/env python3\nimport json, sys\nprint(json.dumps({\"error\": \"pin mismatch\"}))\nsys.exit(1)\n");
    let e = vx_horizon::prepare::run_preparer(
        &[program.to_string_lossy().into_owned()],
        d.path(),
        &vx_horizon::Span::whole(&t),
        (0.0, 1.0),
    )
    .unwrap_err();
    assert!(e.message.contains("pin mismatch"));
}

/// test_build_rechecks.py: "The modded game needs preparing" clears without opening the instance page.
#[cfg(unix)]
#[test]
fn a_finished_build_rechecks_the_instance() {
    let _g = lock();
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let seen = std::sync::Arc::new(Mutex::new(Vec::<Value>::new()));
    let (s2, want) = (seen.clone(), iid.clone());
    h.app.ctx.bus.subscribe(
        move |_, d| {
            if d["instance_id"] == json!(want) {
                s2.lock().unwrap().push(d.clone());
            }
        },
        Some("health"),
    );
    assert_eq!(h.build(&iid).state(), "done");
    for _ in 0..200 {
        if !seen.lock().unwrap().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(
        !seen.lock().unwrap().is_empty(),
        "the app re-checked after the build"
    );
}
