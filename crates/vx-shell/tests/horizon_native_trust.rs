//! tests/test_horizon_native_trust.py: the trust gate, alone and through the bridge. No path starts a build without a
//! fresh yes from the dialog.

mod hz;

#[cfg(unix)]
use hz::wait;
use hz::{err, ok, A, B, MIX};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vx_horizon::trust::{fingerprint, TrustGate, TTL};

// --- the gate on its own ---
#[test]
fn gate_rules() {
    let start = Instant::now();
    let clock = Arc::new(Mutex::new(start));
    let c = clock.clone();
    let gate = TrustGate::new(Arc::new(move || *c.lock().unwrap()));
    let refused = |r: vx_core::VxResult<()>| assert_eq!(r.unwrap_err().code, "trust_required");
    let review = gate.review("i", "print");
    assert_eq!(
        gate.confirm(&review, "print", &json!("yes"))
            .unwrap_err()
            .code,
        "trust_required"
    ); // exactly true
    assert_eq!(
        gate.confirm(&review, "print", &json!(true))
            .unwrap_err()
            .code,
        "trust_required"
    ); // a failed confirm spends the review
    let token = gate
        .confirm(&gate.review("i", "print"), "print", &json!(true))
        .unwrap();
    refused(gate.consume(&json!(token), "other", "print"));
    refused(gate.consume(&json!(token), "i", "print")); // spent by the refused try
    let token = gate
        .confirm(&gate.review("i", "print"), "print", &json!(true))
        .unwrap();
    *clock.lock().unwrap() += TTL + Duration::from_secs(1);
    refused(gate.consume(&json!(token), "i", "print"));
    assert_eq!(
        gate.confirm(&gate.review("i", "print"), "other", &json!(true))
            .unwrap_err()
            .code,
        "trust_required"
    );
    let token = gate
        .confirm(&gate.review("i", "print"), "print", &json!(true))
        .unwrap();
    gate.consume(&json!(token), "i", "print").unwrap();
    refused(gate.consume(&json!(token), "i", "print"));
}

#[test]
fn fingerprint_covers_every_shown_field() {
    let row = json!({"id": "a", "version": "1", "sha256": "s", "signature": "unsigned", "source": "local"});
    let with = |k: &str, v: &str| {
        let mut r = row.clone();
        r[k] = json!(v);
        r
    };
    let base = fingerprint(std::slice::from_ref(&row), A, MIX, "1.99.1", "");
    for other in [
        with("sha256", "t"),
        with("signature", "minisign"),
        with("version", "2"),
    ] {
        assert_ne!(base, fingerprint(&[other], A, MIX, "1.99.1", ""));
    }
    assert_ne!(
        base,
        fingerprint(std::slice::from_ref(&row), B, MIX, "1.99.1", "")
    );
    assert_ne!(
        base,
        fingerprint(std::slice::from_ref(&row), A, A, "1.99.1", "")
    );
    assert_ne!(base, fingerprint(&[row], A, MIX, "1.99.2", ""));
}

/// The fingerprint is Python's: the same rows give the same hex digest.
#[test]
fn fingerprint_equals_pythons() {
    let row = json!({"id": "a", "version": "1", "sha256": "s", "signature": "unsigned", "source": "local"});
    let Some(_python) = vx_core::testing::Oracle::start() else {
        return;
    };
    let script = format!(
        "import sys; sys.path.insert(0,sys.argv[1]); from vortexmc.services.horizon_trust import fingerprint; print(fingerprint([{row}], '{A}', '{MIX}', '1.99.1', 'performance||0'))",
        row = row
    );
    let out = std::process::Command::new(std::env::var("VX_PYTHON").unwrap_or("python3".into()))
        .args(["-c", &script])
        .arg(vx_core::testing::repo_root())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let py = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(py, fingerprint(&[row], A, MIX, "1.99.1", "performance||0"));
}

// --- the gate through the bridge ---
#[test]
fn bridge_cannot_build_without_a_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    for token in [
        json!(""),
        json!("guess"),
        json!("x".repeat(64)),
        Value::Null,
        json!(5),
        json!({"token": 1}),
    ] {
        assert_eq!(
            hz::call(&h.app, "horizon_native_build", json!([iid, token]))["ok"],
            false
        );
    }
    assert!(!h.layout().log().exists() && !h.layout().versions().exists());
}

#[test]
fn a_review_id_is_not_a_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let review = ok(&h.app, "horizon_native_review", json!([iid]));
    assert_eq!(
        err(
            &h.app,
            "horizon_native_build",
            json!([iid, review["review_id"]])
        )["code"],
        "trust_required"
    );
    assert!(review.get("token").is_none());
}

#[test]
fn confirm_needs_the_shown_fingerprint_and_a_real_yes() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    for (accepted, shown) in [
        (json!(false), None),
        (json!("true"), None),
        (json!(1), None),
        (Value::Null, None),
        (json!(true), Some("0".repeat(64))),
    ] {
        let review = ok(&h.app, "horizon_native_review", json!([iid]));
        let shown = shown
            .map(Value::from)
            .unwrap_or(review["fingerprint"].clone());
        assert_eq!(
            hz::call(
                &h.app,
                "horizon_native_confirm",
                json!([review["review_id"], shown, accepted])
            )["ok"],
            false
        );
    }
}

#[cfg(unix)]
#[test]
fn a_token_is_single_use() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let token = h.token(&iid);
    assert_eq!(
        wait(
            &h.app,
            &ok(&h.app, "horizon_native_build", json!([iid, token]))
        )
        .state(),
        "done"
    );
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([iid, token]))["code"],
        "trust_required"
    );
}

#[test]
fn a_changed_mod_voids_the_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let token = h.token(&iid);
    h.add_mod(&iid, "zoom", json!({"version": "1.0.1"}));
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([iid, token]))["code"],
        "trust_required"
    );
}

#[test]
fn a_new_mod_voids_the_token() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let token = h.token(&iid);
    h.add_mod(&iid, "hud", json!({}));
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([iid, token]))["code"],
        "trust_required"
    );
}

#[test]
fn a_token_is_for_one_instance() {
    let h = hz!();
    let (one, two) = (h.make("A"), h.make("B"));
    h.add_mod(&one, "zoom", json!({}));
    h.add_mod(&two, "zoom", json!({}));
    let token = h.token(&one);
    assert_eq!(
        err(&h.app, "horizon_native_build", json!([two, token]))["code"],
        "trust_required"
    );
}

#[test]
fn a_forged_source_note_does_not_change_trust() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    std::fs::write(
        h.game(&iid).join(".vortex/horizon-sources.json"),
        json!({"horizon-native-mods/zoom.hnmod": {"source": "registry"}}).to_string(),
    )
    .unwrap();
    let data = ok(&h.app, "horizon_native_review", json!([iid]));
    assert_eq!(data["mods"][0]["signature"], "unsigned");
    assert_eq!(data["mods"][0]["source"], "unverified");
    assert!(vx_core::bridge::truthy(&data["warning"]));
}

#[test]
fn review_says_the_sentence() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    let data = ok(&h.app, "horizon_native_review", json!([iid]));
    assert_eq!(
        data["sentence"],
        "This compiles and runs code from these mods on your computer."
    );
    for k in ["id", "version", "sha256", "signature", "source"] {
        assert!(data["mods"][0].get(k).is_some(), "{k}");
    }
}

#[test]
fn no_bridge_method_can_set_trust() {
    let names: Vec<&&str> = vx_shell::registered_methods()
        .iter()
        .filter(|n| n.to_lowercase().contains("trust"))
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

#[test]
fn never_as_admin() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    *h.native().admin.lock().unwrap() = Box::new(|| true);
    let token = h.token(&iid);
    let e = err(&h.app, "horizon_native_build", json!([iid, token]));
    assert_eq!(e["code"], "build_refused");
    assert!(e["message"].as_str().unwrap().contains("administrator"));
}

#[test]
fn missing_prerequisites_stop_the_build_with_the_command() {
    let h = hz!();
    let iid = h.make("H");
    h.add_mod(&iid, "zoom", json!({}));
    *h.native().toolchains.prereq_hook.lock().unwrap() = Some(Box::new(|| {
        Some(
            json!({"missing": ["pkg-config"], "command": "sudo apt install x", "message": "Run: sudo apt install x"}),
        )
    }));
    let token = h.token(&iid);
    let e = err(&h.app, "horizon_native_build", json!([iid, token]));
    assert_eq!(e["code"], "build_refused");
    assert!(e["message"].as_str().unwrap().contains("sudo apt"));
    assert!(!h.layout().root.join("tools.log").exists()); // told, never run
}
