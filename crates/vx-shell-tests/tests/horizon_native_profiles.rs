//! test_horizon_native_profiles.py: build profiles (performance, dev, release) and trying mods made for another
//! Horizon version.

mod hz;

use hz::{A, B, MIX};
use serde_json::{json, Value};
use vx_horizon::build as hb;
use vx_horizon::bundle::Native;
use vx_horizon::profiles::{self as hp, Options};
use vx_horizon::trust::fingerprint;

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
        flat: false,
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

// --- trying mods made for another Horizon ---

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
