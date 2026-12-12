//! test_horizon_native_trust.py: the trust gate, alone and through the bridge. No path starts a build without a
//! fresh yes from the dialog.

mod hz;

use hz::{A, B, MIX};
use serde_json::json;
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

// --- the gate through the bridge ---

#[test]
fn no_bridge_method_can_set_trust() {
    let names: Vec<&&str> = vx_shell::registered_methods()
        .iter()
        .filter(|n| n.to_lowercase().contains("trust"))
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

