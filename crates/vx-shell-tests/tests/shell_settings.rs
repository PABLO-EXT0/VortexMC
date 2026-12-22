//! The settings cases of the old shell tests that shell.rs does not have: old settings upgrade without changing the
//! window, and the palette's recent list refuses anything but short ids. (The static checks on the JS UI files went
//! with the vortexmc/ui tree.)

use serde_json::{json, Value};
use vx_core::config::ConfigStore;

#[test]
fn old_settings_upgrade_without_changing_the_window() {
    let raw = json!({"version": 3, "ui": {"splash": false, "instances_view": "list"}});
    let out = vx_core::config::migrate::migrate(raw.as_object().unwrap()).unwrap();
    assert!(out["version"] == vx_core::config::CONFIG_VERSION && out["version"] == 10);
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
