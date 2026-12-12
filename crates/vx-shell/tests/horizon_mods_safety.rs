//! test_horizon_mods_safety.py: Horizon Safe mode, .hpack review and export, health rules with their fixes, the
//! trust gate, config files.

mod hz;

use serde_json::json;
use vx_horizon::compat::check;

// --- Safe mode ---

// --- .hpack ---

// --- health ---

#[test]
fn wrong_game_and_mod_api() {
    assert_eq!(
        check(
            &json!({"kind": "native", "game": "1.21"}),
            "26.3",
            "",
            false
        )["state"],
        "bad"
    );
    assert_eq!(
        check(&json!({"kind": "content", "api": "9.9"}), "26.3", "", false)["state"],
        "warn"
    );
    assert_eq!(
        check(
            &json!({"kind": "content", "capabilities": ["chat"]}),
            "26.3",
            "",
            false
        )["state"],
        "bad"
    );
    assert_eq!(
        check(
            &json!({"kind": "native", "horizon": "a".repeat(40)}),
            "26.3",
            "abc1234",
            true
        )["state"],
        "bad"
    );
    assert_eq!(
        check(
            &json!({"kind": "native", "horizon": "a".repeat(40), "hooks": 3}),
            "26.3",
            "",
            false
        )["state"],
        "ok"
    );
}

// --- trust gate ---

/// The registry, mods, sets, packs and config handlers never reach the builder or the gate: only
/// `horizon_native_build` starts a compile (the Python test reads api_horizon_mods.py; here the bridge's source).
#[test]
fn the_new_bridge_module_never_touches_the_builder() {
    let text = std::fs::read_to_string(
        vx_core::testing::repo_root().join("crates/vx-horizon/src/bridge.rs"),
    )
    .unwrap();
    let start = text.find("// --- api_horizon_mods.py ---").unwrap();
    let end = text.find("// --- api_horizon_native.py ---").unwrap();
    let code = &text[start..end];
    assert!(!code.contains("builder") && !code.contains("gate") && !code.contains("native.start("));
}

// --- config files ---

// --- odds and ends ---

