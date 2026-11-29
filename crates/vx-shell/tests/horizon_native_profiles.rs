//! tests/test_horizon_native_profiles.py: build profiles (performance, dev, release) and trying mods made for another
//! Horizon version.

mod hz;

#[cfg(unix)]
use hz::wait;
use hz::{err, ok, A, B, MIX};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use vx_horizon::build as hb;
use vx_horizon::bundle::Native;
use vx_horizon::profiles::{self as hp, Options};
use vx_horizon::trust::fingerprint;

fn two_groups(h: &hz::Hz, iid: &str) {
    h.add_mod(iid, "zoom", json!({"horizon": A}));
    h.add_mod(iid, "hud", json!({"horizon": B}));
}

#[cfg(unix)]
/// Review with these options, confirm, build with the same options, wait. (task, review)
fn run(h: &hz::Hz, iid: &str, options: Value) -> (Arc<vx_core::tasks::Task>, Value) {
    let data = ok(&h.app, "horizon_native_review", json!([iid, options]));
    let token = ok(
        &h.app,
        "horizon_native_confirm",
        json!([data["review_id"], data["fingerprint"], true]),
    );
    let started = ok(&h.app, "horizon_native_build", json!([iid, token, options]));
    (wait(&h.app, &started), data)
}

#[cfg(unix)]
fn error(t: &vx_core::tasks::Task) -> String {
    t.to_value()["error"].as_str().unwrap_or("").to_string()
}

fn status(h: &hz::Hz, iid: &str) -> Value {
    ok(&h.app, "horizon_native_view", json!([iid]))["status"].clone()
}

#[cfg(unix)]
fn record(h: &hz::Hz, t: &vx_core::tasks::Task) -> Value {
    let v = t.result().unwrap()["version"].as_str().unwrap().to_string();
    serde_json::from_str(
        &std::fs::read_to_string(h.layout().versions().join(v).join("native-mods.json")).unwrap(),
    )
    .unwrap()
}

#[cfg(unix)]
type CommitOf = Box<dyn Fn(&str, &str) -> vx_core::VxResult<Value> + Send + Sync>;

#[cfg(unix)]
fn dated(newer: &'static str) -> CommitOf {
    Box::new(move |_, r| {
        let date = if r == newer {
            "2026-06-01T00:00:00Z"
        } else {
            "2026-01-01T00:00:00Z"
        };
        Ok(json!({"sha": r, "commit": {"committer": {"date": date}}}))
    })
}

// --- pure rules ---
#[test]
fn cargo_profile_table() {
    assert_eq!(hp::cargo_for("performance", true), ("fast", vec![]));
    assert_eq!(
        hp::cargo_for("dev", true),
        (
            "fast",
            vec![
                "--config".to_string(),
                "profile.fast.package.horizon-client.opt-level=0".to_string()
            ]
        )
    );
    assert_eq!(hp::cargo_for("release", true), ("release", vec![]));
    for p in hp::PROFILES {
        assert_eq!(hp::cargo_for(p, false), ("release", vec![])); // no [profile.fast] in that revision
    }
}

#[test]
fn old_records_name_the_cargo_profile() {
    assert_eq!(hp::clean_profile(&json!("fast")), "performance");
    assert_eq!(hp::clean_profile(&json!("release")), "release");
    assert_eq!(hp::clean_profile(&json!("turbo")), "");
}

#[test]
fn options_refuse_anything_else() {
    for bad in [
        json!("dev"),
        json!({"profile": "turbo"}),
        json!({"strategy": "force"}),
        json!({"isolate": "yes"}),
        json!({"flags": ["-x"]}),
        json!({"profile": ["dev"]}),
    ] {
        assert_eq!(Options::read(&bad).unwrap_err().code, "validation", "{bad}");
    }
}

#[test]
fn options_read() {
    assert_eq!(Options::read(&Value::Null).unwrap(), Options::default());
    assert_eq!(
        Options::read(&json!({"profile": "dev", "strategy": "newest", "isolate": true})).unwrap(),
        Options {
            profile: "dev".into(),
            strategy: "newest".into(),
            isolate: true,
            commit: String::new()
        }
    );
    assert_eq!(
        Options::read(&json!({}))
            .unwrap()
            .with_profile(&json!("release"))
            .profile,
        "release"
    );
    assert_eq!(
        Options {
            profile: "dev".into(),
            ..Default::default()
        }
        .with_profile(&json!("release"))
        .profile,
        "dev"
    );
}

fn native(i: &str, horizon: &str, hooks: Option<i64>) -> Native {
    Native {
        id: i.into(),
        version: "1".into(),
        game: "26.3".into(),
        horizon: horizon.into(),
        mixins: MIX.into(),
        hooks,
        crates: false,
        unsupported: vec![],
    }
}

#[test]
fn strategies_pick_a_commit() {
    let mods = [native("a", A, None), native("b", B, None)];
    let base = || Ok("c".repeat(40));
    let dates = |c: &str| Ok(if c == A { "2026-01-01" } else { "2026-03-01" }.to_string());
    assert_eq!(
        hb::resolve_commit(&mods, &base, "", None, "")
            .unwrap_err()
            .code,
        "commit_mismatch"
    );
    assert_eq!(
        hb::resolve_commit(&mods, &base, "newest", Some(&dates), "").unwrap(),
        B
    );
    assert_eq!(
        hb::resolve_commit(&mods, &base, "base", Some(&dates), "").unwrap(),
        "c".repeat(40)
    );
    assert_eq!(
        hb::resolve_commit(&mods[..1], &base, "newest", Some(&dates), "").unwrap(),
        A
    );
    assert_eq!(
        hb::foreign_mods(&mods, B)
            .iter()
            .map(|f| f["id"].clone())
            .collect::<Vec<_>>(),
        vec![json!("a")]
    );
    assert!(hb::foreign_mods(&[native("h", A, Some(1))], B).is_empty());
}

#[test]
fn culprits_prefer_named_mods_then_the_ones_off_their_pin() {
    let mods = [
        json!({"id": "zoom"}),
        json!({"id": "hud"}),
        json!({"id": "map"}),
    ];
    let zoom: std::collections::HashSet<String> = ["zoom".to_string()].into();
    assert_eq!(
        hp::culprits("error --> mixins/hud/hook.rs:1", &mods, &zoom),
        vec![json!({"id": "hud", "reason": "stopped"})]
    );
    assert_eq!(
        hp::culprits("error in game/hud.rs", &mods, &zoom),
        vec![json!({"id": "zoom", "reason": "other_version"})]
    );
    assert!(hp::culprits("error in game/hud.rs", &mods, &Default::default()).is_empty());
    assert!(hp::culprits("x", &[json!({"id": "zoom"})], &zoom).is_empty()); // never every mod
}

#[test]
fn how_it_was_asked_is_in_the_fingerprint() {
    let rows = [
        json!({"id": "zoom", "version": "1", "sha256": "a", "signature": "unsigned", "source": "local"}),
    ];
    let base = fingerprint(&rows, A, MIX, "1.99.1", "");
    assert_ne!(
        fingerprint(&rows, A, MIX, "1.99.1", "performance||0"),
        fingerprint(&rows, A, MIX, "1.99.1", "performance|newest|0")
    );
    assert_ne!(
        fingerprint(&rows, A, MIX, "1.99.1", "dev||0"),
        fingerprint(&rows, A, MIX, "1.99.1", "release||0")
    );
    assert_eq!(base, fingerprint(&rows, A, MIX, "1.99.1", ""));
}

// --- profiles through the app ---
#[cfg(unix)]
#[test]
fn each_profile_compiles_its_own_way() {
    for (profile, folder, config) in [
        ("performance", "fast", false),
        ("dev", "fast", true),
        ("release", "release", false),
    ] {
        let h = hz!();
        let iid = h.make("H");
        h.add_mod(&iid, "zoom", json!({}));
        let (done, _) = run(&h, &iid, json!({"profile": profile}));
        assert_eq!(done.state(), "done", "{}", error(&done));
        let runs = h.tool_log();
        let args = runs.iter().find(|r| r["args"][0] == "build").unwrap()["args"]
            .as_array()
            .unwrap()
            .clone();
        let at = args.iter().position(|a| a == "--profile").unwrap();
        assert_eq!(args[at + 1], folder);
        assert_eq!(
            args.contains(&json!("profile.fast.package.horizon-client.opt-level=0")),
            config
        );
        let r = record(&h, &done);
        assert_eq!(
            (
                r["profile"].clone(),
                r["cargo_profile"].clone(),
                r["first"].clone()
            ),
            (json!(profile), json!(folder), json!(true))
        );
        assert!(r["seconds"].is_i64());
        let view = ok(&h.app, "horizon_native_view", json!([iid]));
        // a build made on purpose becomes the saved choice
        assert_eq!(view["status"]["state"], "up_to_date");
        assert_eq!(view["profile"], profile);
    }
}

#[cfg(unix)]
#[test]
fn picking_a_profile_asks_for_a_rebuild_and_back_again_needs_none() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let first = h.build(&iid).result().unwrap()["version"].clone();
    assert_eq!(status(&h, &iid)["state"], "up_to_date");
    assert_eq!(
        ok(&h.app, "horizon_native_set_profile", json!([iid, "dev"])),
        json!({"profile": "dev", "ready": false})
    );
    let view = ok(&h.app, "horizon_native_view", json!([iid]));
    assert_eq!(
        (
            view["profile"].clone(),
            view["status"]["state"].clone(),
            view["status"]["why"].clone()
        ),
        (json!("dev"), json!("needs_rebuild"), json!("profile"))
    );
    let second = run(&h, &iid, Value::Null).0.result().unwrap()["version"].clone();
    assert_ne!(second, first);
    assert_eq!(status(&h, &iid)["state"], "up_to_date");
    assert_eq!(
        ok(
            &h.app,
            "horizon_native_set_profile",
            json!([iid, "performance"])
        )["ready"],
        true
    ); // that game is still here
    assert_eq!(status(&h, &iid)["state"], "up_to_date");
    let instance = h.app.launch.instances.get(&iid).unwrap();
    assert_eq!(
        h.native()
            .client_for(&instance)
            .unwrap()
            .unwrap()
            .0
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy(),
        first.as_str().unwrap()
    );
}

#[test]
fn set_profile_is_checked() {
    let h = hz!();
    let iid = h.make("H");
    for bad in [
        json!("turbo"),
        json!(""),
        Value::Null,
        json!(["dev"]),
        json!("--config=x"),
    ] {
        err(&h.app, "horizon_native_set_profile", json!([iid, bad]));
    }
    ok(
        &h.app,
        "horizon_native_set_profile",
        json!([iid, "release"]),
    );
    let nightly = h.make_on("N", "nightly");
    err(
        &h.app,
        "horizon_native_set_profile",
        json!([nightly, "dev"]),
    );
}

#[test]
fn a_review_for_one_profile_does_not_start_another() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let token = h.token(&iid);
    assert_eq!(
        err(
            &h.app,
            "horizon_native_build",
            json!([iid, token, {"profile": "release"}])
        )["code"],
        "trust_required"
    );
}

// --- trying mods made for another Horizon ---
#[test]
fn mismatch_is_still_refused_by_default() {
    let h = hz!();
    let iid = h.make("H");
    two_groups(&h, &iid);
    assert_eq!(
        err(&h.app, "horizon_native_review", json!([iid]))["code"],
        "commit_mismatch"
    );
    assert_eq!(status(&h, &iid)["state"], "mismatch");
}

#[cfg(unix)]
#[test]
fn try_anyway_builds_every_mod_on_the_newest_commit() {
    let h = hz!();
    *h.native().commit_of.lock().unwrap() = dated(B);
    let iid = h.make("H");
    two_groups(&h, &iid);
    let review = ok(
        &h.app,
        "horizon_native_review",
        json!([iid, {"strategy": "newest"}]),
    );
    assert_eq!(review["commit"], &B[..7]);
    assert_eq!(
        review["foreign"],
        json!([{"id": "zoom", "commit": &A[..7]}])
    );
    assert!(review["try_warning"].as_str().unwrap().contains("tested"));
    let (done, _) = run(&h, &iid, json!({"strategy": "newest"}));
    assert_eq!(done.state(), "done", "{}", error(&done));
    // repinned, as upstream does
    assert!(
        std::fs::read_to_string(h.layout().incoming().join("zoom/horizon-mixin.toml"))
            .unwrap()
            .contains(B)
    );
    let view = status(&h, &iid);
    assert_eq!(
        (
            view["state"].clone(),
            view["strategy"].clone(),
            view["foreign"].clone()
        ),
        (
            json!("up_to_date"),
            json!("newest"),
            json!([{"id": "zoom", "commit": &A[..7]}])
        )
    );
    let instance = h.app.launch.instances.get(&iid).unwrap();
    assert!(h
        .native()
        .client_for(&instance)
        .unwrap()
        .unwrap()
        .0
        .is_file());
    let findings = h.app.health.check(&iid, false).unwrap()["findings"].clone();
    assert!(!findings
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["rule_id"] == "horizon_native_commits"));
}

#[test]
fn the_yes_is_for_that_strategy_only() {
    let h = hz!();
    let iid = h.make("H");
    two_groups(&h, &iid);
    *h.native().commit_of.lock().unwrap() = Box::new(|_, r| {
        let sha = if r.len() == 40 {
            r.to_string()
        } else {
            "d".repeat(40)
        };
        Ok(json!({"sha": sha, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}))
    });
    let review = ok(
        &h.app,
        "horizon_native_review",
        json!([iid, {"strategy": "newest"}]),
    );
    let token = ok(
        &h.app,
        "horizon_native_confirm",
        json!([review["review_id"], review["fingerprint"], true]),
    );
    assert_eq!(
        err(
            &h.app,
            "horizon_native_build",
            json!([iid, token, {"strategy": "base"}])
        )["code"],
        "trust_required"
    );
    err(
        &h.app,
        "horizon_native_review",
        json!([iid, {"strategy": "force"}]),
    );
}

#[test]
fn base_strategy_builds_on_the_instances_horizon() {
    let h = hz!();
    let base_sha = "d".repeat(40);
    let b2 = base_sha.clone();
    *h.native().commit_of.lock().unwrap() = Box::new(move |_, r| {
        let sha = if r != A && r != B {
            b2.clone()
        } else {
            r.to_string()
        };
        Ok(json!({"sha": sha, "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}))
    });
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({"horizon": A}));
    let review = ok(
        &h.app,
        "horizon_native_review",
        json!([iid, {"strategy": "base"}]),
    );
    assert_eq!(review["commit"], &base_sha[..7]);
    assert_eq!(
        review["foreign"],
        json!([{"id": "zoom", "commit": &A[..7]}])
    );
}

#[cfg(unix)]
#[test]
fn a_mod_that_stops_the_build_is_left_out() {
    let h = hz!();
    *h.native().commit_of.lock().unwrap() = dated(B);
    let iid = h.make("H");
    two_groups(&h, &iid);
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("fail-if-applied:zoom");
    let (done, _) = run(&h, &iid, json!({"strategy": "newest", "isolate": true}));
    assert_eq!(done.state(), "done", "{}", error(&done));
    assert_eq!(
        std::fs::read_to_string(h.layout().stage().join("applied.txt")).unwrap(),
        "hud"
    );
    let st = status(&h, &iid);
    assert_eq!(
        (st["state"].clone(), st["left_out"].clone()),
        (
            json!("up_to_date"),
            json!([{"id": "zoom", "reason": "other_version"}])
        )
    );
    let r = record(&h, &done);
    assert_eq!(
        r["mods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].clone())
            .collect::<Vec<_>>(),
        vec![json!("hud")]
    );
    assert_eq!(
        r["left_out"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["id"].clone())
            .collect::<Vec<_>>(),
        vec![json!("zoom")]
    );
    let lines = ok(&h.app, "horizon_native_log", json!([iid]))["lines"].clone();
    assert!(lines
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l.as_str().unwrap().contains("Leaving out zoom")));
    let instance = h.app.launch.instances.get(&iid).unwrap();
    assert!(h
        .native()
        .client_for(&instance)
        .unwrap()
        .unwrap()
        .0
        .is_file());
}

#[cfg(unix)]
#[test]
fn without_the_option_a_failure_is_just_a_failure() {
    let h = hz!();
    let iid = h.make("H");
    two_groups(&h, &iid);
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("fail-if-applied:zoom");
    let (done, _) = run(&h, &iid, json!({"strategy": "newest"}));
    assert!(
        done.state() == "error" && error(&done).contains("no method"),
        "{}",
        error(&done)
    );
    assert_eq!(status(&h, &iid)["state"], "mismatch");
}

#[cfg(unix)]
#[test]
fn a_named_mod_is_left_out_even_on_one_commit() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    h.add_mod(&iid, "hud", json!({}));
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("fail-if-applied:hud");
    let (done, _) = run(&h, &iid, json!({"isolate": true}));
    assert_eq!(done.state(), "done", "{}", error(&done));
    assert_eq!(
        status(&h, &iid)["left_out"],
        json!([{"id": "hud", "reason": "stopped"}])
    );
}

#[cfg(unix)]
#[test]
fn when_nothing_is_left_the_build_fails() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    std::fs::create_dir_all(h.layout().root).unwrap();
    h.mode("fail-if-applied:zoom");
    let (done, _) = run(&h, &iid, json!({"isolate": true}));
    assert_eq!(done.state(), "error");
    assert!(!h.versions().iter().any(|p| p
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("native-")));
}

// --- GitHub's API being down ---
#[test]
fn pin_options_are_checked() {
    assert_eq!(
        Options::read(&json!({"strategy": "pin", "commit": &A[..7]}))
            .unwrap()
            .commit,
        &A[..7]
    );
    for bad in [
        json!({"strategy": "pin"}),
        json!({"strategy": "pin", "commit": "zzzzzzz"}),
        json!({"strategy": "pin", "commit": "abc"}),
        json!({"strategy": "newest", "commit": &A[..7]}),
    ] {
        assert_eq!(Options::read(&bad).unwrap_err().code, "validation", "{bad}");
    }
}

#[test]
fn pin_picks_one_of_the_pins_without_dates() {
    let mods = [native("a", A, None), native("b", B, None)];
    let base = || Ok("c".repeat(40));
    assert_eq!(
        hb::resolve_commit(&mods, &base, "pin", None, &B[..7]).unwrap(),
        B
    );
    for pick in ["ccccccc", ""] {
        assert!(hb::resolve_commit(&mods, &base, "pin", None, pick)
            .unwrap_err()
            .message
            .contains("not one the mods pin"));
    }
}

#[cfg(unix)]
#[test]
fn building_on_a_group_needs_no_github() {
    let h = hz!();
    *h.native().commit_of.lock().unwrap() = Box::new(|_, _| {
        Err(vx_core::VxError::error(
            "Could not reach api.github.com: server replied 503",
        ))
    });
    *h.native().lookup_pause.lock().unwrap() = std::time::Duration::ZERO;
    let iid = h.make("H");
    two_groups(&h, &iid);
    let (done, review) = run(
        &h,
        &iid,
        json!({"strategy": "pin", "commit": &B[..7], "isolate": true}),
    );
    assert_eq!(done.state(), "done", "{}", error(&done));
    assert_eq!(review["commit"], &B[..7]);
    assert_eq!(
        review["foreign"],
        json!([{"id": "zoom", "commit": &A[..7]}])
    );
}

#[test]
fn a_busy_github_is_retried_then_explained() {
    let h = hz!();
    *h.native().lookup_pause.lock().unwrap() = std::time::Duration::ZERO;
    let calls = Arc::new(Mutex::new(0));
    let c = calls.clone();
    *h.native().commit_of.lock().unwrap() = Box::new(move |_, _| {
        let mut n = c.lock().unwrap();
        *n += 1;
        if *n < 3 {
            return Err(vx_core::VxError::error(
                "Could not reach api.github.com: server replied 503",
            ));
        }
        Ok(
            json!({"sha": "d".repeat(40), "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}),
        )
    });
    assert_eq!(
        h.native()
            .commit_fact("horizon-rust/horizon", "abc1234")
            .unwrap()["sha"],
        "d".repeat(40)
    );
    assert_eq!(*calls.lock().unwrap(), 3);
    *h.native().commit_of.lock().unwrap() =
        Box::new(|_, _| Err(vx_core::VxError::error("server replied 503")));
    let e = h
        .native()
        .commit_fact("horizon-rust/horizon", "fffffff")
        .unwrap_err();
    assert!(
        e.message.contains("busy or not reachable")
            && e.message.contains("build on one of the mods"),
        "{}",
        e.message
    );
}
