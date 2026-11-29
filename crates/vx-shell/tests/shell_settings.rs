//! The settings and static-UI cases of test_shell.py that shell.rs did not have: old settings upgrade without changing the
//! window, the palette's recent list refuses anything but short ids, and three static checks on UI files.

use serde_json::{json, Value};
use vx_core::config::{rules::PALETTE_RECENT_MAX, ConfigStore};

fn ui() -> std::path::PathBuf {
    vx_core::testing::repo_root().join("vortexmc/ui")
}

#[test]
fn old_settings_upgrade_without_changing_the_window() {
    let raw = json!({"version": 3, "ui": {"theme": "light", "nav": "top"}});
    let out = vx_core::config::migrate::migrate(raw.as_object().unwrap()).unwrap();
    assert!(out["version"] == vx_core::config::CONFIG_VERSION && out["version"] == 7);
    assert_eq!(out["ui"], raw["ui"]);
}

#[test]
fn palette_recent_refuses_anything_but_short_ids() {
    let long: Vec<Value> = (0..7).map(|_| json!("go:home")).collect();
    for bad in [
        json!("x"),
        json!(["../../etc"]),
        Value::Array(long),
        json!([1]),
        json!(["a:b;c"]),
        json!(["javascript:alert(1)"]),
    ] {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("config.json");
        std::fs::write(
            &path,
            json!({"version": 4, "ui": {"palette_recent": bad}}).to_string(),
        )
        .unwrap();
        let c = ConfigStore::new(&path);
        c.load();
        assert_eq!(c.get()["ui"]["palette_recent"], json!([]), "{bad}");
    }
}

#[test]
fn palette_recent_keeps_good_ids() {
    let d = tempfile::tempdir().unwrap();
    let c = ConfigStore::new(d.path().join("config.json"));
    c.load();
    c.update(&json!({"ui": {"palette_recent": ["go:home", "open:abc-1", "preset:ember"]}}))
        .unwrap();
    assert_eq!(
        c.get()["ui"]["palette_recent"],
        json!(["go:home", "open:abc-1", "preset:ember"])
    );
}

#[test]
fn palette_limits_match_the_backend() {
    let js = std::fs::read_to_string(ui().join("js/components/palette.js")).unwrap();
    assert!(js.contains(&format!("RECENT_MAX = {PALETTE_RECENT_MAX};")));
    assert!(js.contains(r"STORABLE = /^[a-z]{2,8}:[A-Za-z0-9_.-]{1,64}$/"));
}

#[test]
fn mark_is_a_plain_mask_with_no_script_or_link() {
    let svg = std::fs::read_to_string(ui().join("assets/mark.svg")).unwrap();
    let plain = svg.replace("xmlns=\"http://www.w3.org/2000/svg\"", "");
    assert!(
        !svg.contains("<script")
            && !plain.contains("href")
            && !svg
                .replace("http://www.w3.org/2000/svg", "")
                .contains("http")
    );
}

#[test]
fn nothing_uses_the_old_popovers_in_the_top_bar() {
    for name in ["presetchip", "accountmenu", "notify", "tasks"] {
        let text = std::fs::read_to_string(ui().join(format!("js/components/{name}.js"))).unwrap();
        assert!(!text.contains("./popover.js"), "{name}");
    }
}
