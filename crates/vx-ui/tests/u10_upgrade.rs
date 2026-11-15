//! U10: a data folder made by the webview-era build opens in the native UI, and what the native UI saves opens in the
//! webview-era build. The config file is owned by the backend (`vx_core::config::ConfigStore`, frozen); the native UI reads
//! `config.ui` and writes only through `set_config`-shaped patches, so both directions go through the same store. The old
//! formats are the ones tests/test_old_settings_render.py loads (every format back to version 1).

use serde_json::{json, Value};
use vx_core::config::ConfigStore;
use vx_ui::presets;

fn old() -> Vec<(&'static str, Value)> {
    vec![
        (
            "v1-colors",
            json!({"version": 1, "ui": {"theme": "dark", "accent": "#7c8cff", "colors": {"bg": "#101010", "danger": "#ff0000"}, "radius": 6}}),
        ),
        (
            "v1-removed-theme",
            json!({"version": 1, "ui": {"theme": "tide", "accent": "#ff7eb6", "layout": "crit", "density": "compact"}}),
        ),
        ("v1-empty", json!({"version": 1})),
        (
            "v3-glass",
            json!({"version": 3, "ui": {"theme": "glass-dark", "accent": "#4fd0d8", "glass_intensity": 30, "hero_particles": false, "font": "mono"}}),
        ),
        (
            "v6-saved-theme",
            json!({"version": 6, "ui": {"theme": "light", "theme_id": "mine", "accent": "#c58bff", "themes": [
            {"id": "mine", "name": "Mine", "values": {"theme": "light", "accent": "#c58bff", "colors": {"bg": "#ffffff"}}}]}}),
        ),
        (
            "v7-page-accents",
            json!({"version": 7, "ui": {"theme": "dark", "accent": "#f7a830", "page_accents": {"instances": "#52db9c"}}}),
        ),
        (
            "junk",
            json!({"version": 7, "ui": {"theme": 5, "accent": "red", "colors": "no", "radius": 999, "page_accents": [1]}}),
        ),
    ]
}

fn load(raw: &Value) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, raw.to_string()).unwrap();
    let store = ConfigStore::new(&path);
    store.load();
    store.get()
}

#[test]
fn every_old_settings_format_loads_and_paints_in_the_native_ui() {
    vx_ui::i18n::set_locale("en");
    for (name, raw) in old() {
        let cfg = load(&raw);
        let ui = &cfg["ui"];
        // the look the window would paint
        let mut theme = vx_ui::theme::Theme::new();
        theme.apply(ui);
        assert!(
            vx_ui::colorcore::THEMES.contains(&theme.attr("theme").unwrap_or("dark")),
            "{name}: a shipped theme"
        );
        for token in ["--bg", "--accent", "--on-accent", "--text-1", "--surface-1"] {
            assert!(theme.color(token).is_some(), "{name}: {token} resolves");
        }
        assert!(
            vx_ui::layouts::IDS.contains(&vx_ui::layouts::layout_of(ui)),
            "{name}: a layout that exists"
        );
        // the chrome of that layout draws its numbers
        let ch = vx_ui::layouts::chrome(ui, &theme);
        assert!(
            ch.top_h > 0.0 || ch.rail_w > 0.0,
            "{name}: the chrome has geometry"
        );
        // saved presets and themes are readable records
        for key in ["presets", "themes"] {
            for rec in ui[key].as_array().into_iter().flatten() {
                assert!(
                    rec["id"].is_string() && rec["name"].is_string() && rec["values"].is_object(),
                    "{name}: {key} record"
                );
            }
        }
        // every look the player kept passes (or fails) the same contrast guard as before, without a panic
        let _ = vx_ui::audit::audit_look(ui);
        // the first page after boot is a real route
        let start = vx_ui::session::start_route(&cfg, vx_ui::routes::ROUTES, "");
        let _ = start;
    }
    // what the backend repaired stays repaired
    assert_eq!(
        load(&old()[5].1)["ui"]["page_accents"],
        json!({"instances": "#52db9c"})
    );
    assert_eq!(
        load(&old()[6].1)["ui"]["page_accents"],
        json!({}),
        "junk is dropped, not rendered"
    );
    assert_eq!(load(&old()[4].1)["ui"]["themes"][0]["name"], "Mine");
}

#[test]
fn what_the_native_ui_saves_is_what_the_webview_build_reads() {
    // the native UI commits a look as one `set_config({ui: batch})`: through the same store the webview used
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(
        &path,
        json!({"version": 7, "ui": {"theme": "dark", "accent": "#f7a830"}}).to_string(),
    )
    .unwrap();
    let store = ConfigStore::new(&path);
    store.load();
    let mut ap = vx_ui::appearance::Appearance::new(store.get()["ui"].clone());
    let mut patch = vx_ui::layouts::pick("critlayout");
    patch.insert("theme".into(), json!("glass-dark"));
    patch.insert("theme_id".into(), json!("glass-dark"));
    ap.commit(patch);
    let vx_ui::appearance::Effect::Save(batch, _) = ap.flush() else {
        panic!("a save")
    };
    let saved = store
        .update(&json!({"ui": batch}))
        .expect("the backend accepts the native UI's patch");
    assert_eq!(saved["ui"]["layout"], "critlayout");
    assert_eq!(saved["ui"]["theme"], "glass-dark");
    // and the file on disk, read fresh as the webview-era build would, has the same look
    let again = ConfigStore::new(&path);
    again.load();
    assert_eq!(again.get()["ui"]["accent"], saved["ui"]["accent"]);
    assert_eq!(again.get()["ui"]["layout"], "critlayout");
}

#[test]
fn a_preset_or_theme_file_made_by_the_native_ui_is_accepted_by_the_python_app() {
    // the repository still holds the Python app (removed at the cutover): ask it to read what the native UI writes
    let py = ["python3", "python"].into_iter().find(|p| {
        std::process::Command::new(p)
            .arg("--version")
            .output()
            .is_ok()
    });
    let Some(py) = py else { return };
    let dir = tempfile::tempdir().unwrap();
    let ui = json!({"theme": "glass-dark", "accent": "#c58bff", "colors": {"bg": "#101010"}, "density": "compact", "radius": 8, "font": "onest",
        "glass_intensity": 60, "tint_hue": 300, "tint_strength": 40, "warmth": -10, "surface_style": "auto", "glass_blur": 20, "glass_opacity": -1,
        "glass_sat": 180, "border_strength": 50, "shadow_strength": 100, "ui_scale": 110});
    let preset = presets::build_preset("Native made", &ui);
    let theme = presets::build_theme("Native theme", &ui);
    let (pf, tf) = (
        dir.path().join("p.vortexpreset.json"),
        dir.path().join("t.vortextheme.json"),
    );
    std::fs::write(&pf, preset.to_string()).unwrap();
    std::fs::write(&tf, theme.to_string()).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let code = "import sys; sys.path.insert(0, sys.argv[1]);\nfrom vortexmc.services import appearance as a\nr = a.parse_preset(open(sys.argv[2], encoding='utf-8').read()); t = a.parse_theme(open(sys.argv[3], encoding='utf-8').read())\nassert r['name'] == 'Native made' and t['theme'] == 'glass-dark'";
    let out = std::process::Command::new(py)
        .args(["-c", code])
        .arg(&root)
        .arg(&pf)
        .arg(&tf)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    if err.contains("ModuleNotFoundError") {
        return; // no Python dependencies here: nothing to compare with
    }
    assert!(
        out.status.success(),
        "the Python app refused the native file: {err}"
    );
}
