use super::*;

#[test]
fn timed_rotation_modes_have_real_intervals() {
    assert_eq!(rotation_interval_secs("hourly"), Some(3600));
    assert_eq!(rotation_interval_secs("daily"), Some(86400));
    assert_eq!(rotation_interval_secs("weekly"), Some(7 * 86400));
    assert_eq!(rotation_interval_secs("on_launch"), None);
    assert_eq!(rotation_interval_secs("off"), None);
}

#[test]
fn preset_names_do_not_escape_the_presets_folder() {
    assert!(clean_name("../outside").is_ok());
    assert_eq!(safe_slug("../outside"), "outside");
    assert!(clean_name(" ").is_err());
    assert!(clean_name(&"a".repeat(33)).is_err());
}

#[test]
fn imported_preset_values_use_the_config_validator() {
    let valid =
        json!({"version":1,"name":"Evening","appearance":vx_core::config::DEFAULTS["appearance"]});
    assert!(valid_preset(&valid));
    let mut invalid = valid;
    invalid["appearance"]["accent"] = json!("orange");
    assert!(!valid_preset(&invalid));
    assert!(!valid_id("../wallpaper"));
    assert!(valid_id("user-0123abcd"));
}

#[test]
fn distinct_preset_names_cannot_overwrite_a_shared_slug() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("night-sky.json");
    vx_core::fsutil::write_json(
        &path,
        &json!({"version":1,"name":"Night Sky","appearance":vx_core::config::DEFAULTS["appearance"]}),
        false,
    ).unwrap();
    assert!(ensure_preset_target(&path, "Night Sky").is_ok());
    assert!(ensure_preset_target(&path, "Night-Sky").is_err());
}

#[test]
fn preset_with_a_missing_wallpaper_keeps_the_rest() {
    let mut gone = json!({"wallpaper":"user-deadbeef","accent":"#FFBC79","blur":12});
    drop_missing_wallpaper(&mut gone, |_| false);
    assert!(gone.get("wallpaper").is_none());
    assert_eq!(gone["blur"], json!(12));

    let mut present = json!({"wallpaper":"lakeside"});
    drop_missing_wallpaper(&mut present, |id| id == "lakeside");
    assert_eq!(present["wallpaper"], json!("lakeside"));
}

#[test]
fn removed_legacy_wallpaper_falls_back_to_windmill_dusk() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = AppContext::create(Some(dir.path().to_path_buf())).unwrap();
    for legacy in ["cherry-dusk", "cherry-grove"] {
        ctx.config
            .update(&json!({"appearance": {"wallpaper": legacy}}))
            .unwrap();
        let appearance = Appearance::new(ctx.clone());
        let listed = appearance.list_wallpapers().unwrap();
        assert_eq!(listed["selected"], "windmill-dusk", "list for {legacy}");
        let current = appearance.current_wallpaper().unwrap();
        assert_eq!(current["id"], "windmill-dusk", "current for {legacy}");
        assert!(
            Path::new(current["path"].as_str().unwrap()).is_file(),
            "fallback path exists for {legacy}"
        );
    }
}
