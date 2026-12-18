//! Integration coverage for the Home and Instances settings added to the UI config.

use serde_json::json;
use vx_core::config::{ConfigStore, DEFAULTS};

#[test]
fn home_and_instances_settings_have_defaults_and_accept_boundary_values() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("config.json");
    let config = ConfigStore::new(&path);
    config.load();

    assert_eq!(
        config.get()["ui"]["home"],
        json!({"selected_instance": "", "java_major": 21})
    );
    assert_eq!(
        config.get()["ui"]["instances"],
        json!({"filter_tab": "all", "last_install_to": ""})
    );
    assert_eq!(DEFAULTS["ui"]["home"]["java_major"], 21);
    assert_eq!(DEFAULTS["ui"]["instances"]["filter_tab"], "all");

    // Text limits count Unicode scalar values, and the numeric bounds are inclusive.
    let selected = "界".repeat(64);
    let last_target = "x".repeat(64);
    let saved = config
        .update(&json!({"ui": {
            "home": {"selected_instance": selected, "java_major": 8},
            "instances": {"filter_tab": "horizon", "last_install_to": last_target}
        }}))
        .unwrap();
    assert_eq!(
        saved["ui"]["home"]["selected_instance"]
            .as_str()
            .unwrap()
            .chars()
            .count(),
        64
    );
    assert_eq!(saved["ui"]["home"]["java_major"], 8);
    assert_eq!(saved["ui"]["instances"]["filter_tab"], "horizon");
    assert_eq!(saved["ui"]["instances"]["last_install_to"], "x".repeat(64));

    config
        .update(&json!({"ui": {
            "home": {"java_major": 99},
            "instances": {"filter_tab": "modded"}
        }}))
        .unwrap();
    assert_eq!(config.get()["ui"]["home"]["java_major"], 99);
    assert_eq!(config.get()["ui"]["instances"]["filter_tab"], "modded");
}

#[test]
fn invalid_new_ui_settings_reject_the_whole_patch_without_mutating_config() {
    let bad_patches = [
        json!({"ui": {"home": {"selected_instance": "x".repeat(65)}}}),
        json!({"ui": {"home": {"selected_instance": null}}}),
        json!({"ui": {"home": {"java_major": 7}}}),
        json!({"ui": {"home": {"java_major": 100}}}),
        json!({"ui": {"home": {"java_major": 21.0}}}),
        json!({"ui": {"home": {"java_major": true}}}),
        json!({"ui": {"instances": {"filter_tab": "other"}}}),
        json!({"ui": {"instances": {"filter_tab": null}}}),
        json!({"ui": {"instances": {"last_install_to": "x".repeat(65)}}}),
        json!({"ui": {"instances": {"last_install_to": ["id"]}}}),
        json!({"ui": {"home": {"unknown": "value"}}}),
        json!({"ui": {"instances": {"unknown": "value"}}}),
    ];

    for patch in bad_patches {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("config.json");
        let config = ConfigStore::new(&path);
        config.load();
        config
            .update(&json!({"ui": {"home": {"java_major": 17}}}))
            .unwrap();
        let before = config.get();
        assert_eq!(
            config.update(&patch).unwrap_err().code,
            "validation",
            "{patch}"
        );
        assert_eq!(
            config.get(),
            before,
            "rejected patch changed memory: {patch}"
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(path).unwrap()).unwrap(),
            before,
            "rejected patch changed persisted state: {patch}"
        );
    }
}
