//! Ports of the backend halves of test_appearance.py and test_theme_system.py: themes, presets, backgrounds and the
//! settings rules, through the bridge. (The node/CSS/JS halves read only vortexmc/ui and stay Python tests.)

use base64::Engine;
use serde_json::{json, Value};
use vx_core::config::ConfigStore;

const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
const WEBP: &[u8] = b"RIFF\0\0\0\0WEBPVP8 ";

fn b64(d: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(d)
}

struct T {
    _d: tempfile::TempDir,
    app: vx_shell::app::App,
}

fn t() -> T {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    let d = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    T { _d: d, app }
}

impl T {
    fn call(&self, m: &str, a: Vec<Value>) -> Value {
        vx_shell::dispatch::dispatch(&self.app.registry, m, a)
    }
    fn ui(&self, patch: Value) -> Value {
        self.call("set_config", vec![json!({"ui": patch})])
    }
    fn bg(&self) -> std::path::PathBuf {
        self.app.ctx.paths.backgrounds_dir()
    }
    fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.bg())
            .map(|r| {
                r.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
}

fn load(dir: &std::path::Path, data: Value) -> (ConfigStore, std::path::PathBuf) {
    let path = dir.join("config.json");
    std::fs::write(&path, data.to_string()).unwrap();
    let c = ConfigStore::new(&path);
    c.load();
    (c, path)
}

// ---------- test_appearance ----------
#[test]
fn old_config_gains_new_keys() {
    let d = tempfile::tempdir().unwrap();
    let (c, _) = load(d.path(), json!({"version": 1, "ui": {"theme": "light"}}));
    let ui = c.get()["ui"].clone();
    assert!(
        ui["theme"] == "light"
            && ui["radius"] == 12
            && ui["colors"] == json!({})
            && c.warnings().is_empty()
    );
    let mut a: Vec<&String> = ui.as_object().unwrap().keys().collect();
    let defaults = vx_core::config::DEFAULTS["ui"].clone();
    let mut b: Vec<&String> = defaults.as_object().unwrap().keys().collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
}

#[test]
fn invalid_appearance_rejected() {
    let t = t();
    for patch in [
        json!({"colors": {"bg": "red"}}),
        json!({"colors": {"nope": "#000000"}}),
        json!({"colors": []}),
        json!({"radius": 25}),
        json!({"radius": 2.5}),
        json!({"bg_dim": 91}),
        json!({"bg_blur": -1}),
        json!({"font": "comic"}),
        json!({"tabs_hidden": ["settings"]}),
        json!({"tabs_order": ["a", "a"]}),
        json!({"tabs_order": ["../x"]}),
        json!({"tabs_order": "home"}),
        json!({"bg_image": "../../secret.png"}),
        json!({"bg_image": "a.png"}),
    ] {
        let r = t.ui(patch.clone());
        assert!(
            r["ok"] == false && r["error"]["code"] == "validation",
            "{patch}: {r}"
        );
    }
}

#[test]
fn colors_replace_rather_than_merge() {
    let t = t();
    t.ui(json!({"colors": {"bg": "#111111", "text": "#EEEEEE"}}));
    let r = t.ui(json!({"colors": {"bg": "#222222"}}));
    assert_eq!(r["data"]["ui"]["colors"], json!({"bg": "#222222"}));
}

#[test]
fn defaults_are_not_shared_with_config() {
    let d = tempfile::tempdir().unwrap();
    let c = ConfigStore::new(d.path().join("config.json"));
    c.load();
    let mut got = c.get();
    got["ui"]["colors"]["bg"] = json!("#000000");
    assert_eq!(vx_core::config::DEFAULTS["ui"]["colors"], json!({}));
    assert_eq!(c.get()["ui"]["colors"], json!({}));
}

#[test]
fn theme_export_import_roundtrip() {
    let t = t();
    t.ui(json!({"theme": "light", "accent": "#112233", "colors": {"bg": "#fafafa"}, "radius": 4, "font": "serif", "density": "compact"}));
    let first = t.call("export_theme", vec![json!("Cool Theme!")])["data"].clone();
    let second = t.call("export_theme", vec![json!("Cool Theme!")])["data"].clone();
    assert_eq!(
        (first["name"].as_str(), second["name"].as_str()),
        (
            Some("cool-theme.vortextheme.json"),
            Some("cool-theme-2.vortextheme.json")
        )
    );
    let text = std::fs::read_to_string(first["path"].as_str().unwrap()).unwrap();
    t.call("reset_appearance", vec![]);
    let ui = &t.call("import_theme", vec![json!(text)])["data"]["ui"];
    assert_eq!(
        (
            &ui["theme"],
            &ui["accent"],
            &ui["colors"],
            &ui["radius"],
            &ui["font"],
            &ui["density"]
        ),
        (
            &json!("light"),
            &json!("#112233"),
            &json!({"bg": "#fafafa"}),
            &json!(4),
            &json!("serif"),
            &json!("compact")
        )
    );
}

#[test]
fn export_slug_cannot_escape_folder() {
    let t = t();
    assert_eq!(
        t.call("export_theme", vec![json!("../../evil")])["data"]["name"],
        "evil.vortextheme.json"
    );
    assert_eq!(
        t.call("export_theme", vec![json!("   ")])["error"]["code"],
        "validation"
    );
    assert_eq!(
        t.call("export_theme", vec![json!("日本語")])["data"]["name"],
        "custom.vortextheme.json"
    );
    assert!(std::fs::read_dir(t.app.ctx.paths.themes_dir())
        .unwrap()
        .all(|e| e.unwrap().path().parent().unwrap().ends_with("themes")));
}

#[test]
fn import_without_colors_clears_current_colors() {
    let t = t();
    t.ui(json!({"colors": {"bg": "#111111"}}));
    let theme =
        json!({"format": "vortexmc-theme", "version": 1, "theme": "dark", "accent": "#123456"});
    assert_eq!(
        t.call("import_theme", vec![json!(theme.to_string())])["data"]["ui"]["colors"],
        json!({})
    );
}

#[test]
fn bad_theme_files_are_readable_errors() {
    let t = t();
    let cases: Vec<(String, &str)> = vec![
        ("{nope".into(), "not valid JSON"), ("[]".into(), "not a VortexMC theme"), (r#"{"format":"x"}"#.into(), "not a VortexMC theme"),
        (r#"{"format":"vortexmc-theme"}"#.into(), "version"),
        (r##"{"format":"vortexmc-theme","version":99,"theme":"dark","accent":"#000000"}"##.into(), "newer"),
        (r##"{"format":"vortexmc-theme","version":1,"accent":"#000000"}"##.into(), "missing"),
        (r##"{"format":"vortexmc-theme","version":1,"theme":"pink","accent":"#000000"}"##.into(), "theme"),
        (r##"{"format":"vortexmc-theme","version":1,"theme":"dark","accent":"#000000","colors":{"x":"#000000"}}"##.into(), "colors"),
        ("x".repeat(300000), "too large"),
    ];
    for (text, needle) in cases {
        let before = t.call("get_config", vec![]);
        let r = t.call("import_theme", vec![json!(text)]);
        assert!(
            r["ok"] == false && r["error"]["message"].as_str().unwrap().contains(needle),
            "{needle}: {r}"
        );
        assert_eq!(t.call("get_config", vec![]), before);
    }
}

fn is_hex16(name: &str, ext: &str) -> bool {
    name.strip_suffix(ext)
        .is_some_and(|h| h.len() == 16 && h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
}

#[test]
fn background_lifecycle() {
    let t = t();
    let one = t.call("set_background", vec![json!(b64(PNG))])["data"]["ui"]["bg_image"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(is_hex16(&one, ".png") && std::fs::read(t.bg().join(&one)).unwrap() == PNG);
    let two = t.call("set_background", vec![json!(b64(WEBP))])["data"]["ui"]["bg_image"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(two.ends_with(".webp") && t.files() == [two.clone()]);
    assert_eq!(
        t.call("clear_background", vec![])["data"]["ui"]["bg_image"],
        ""
    );
    assert!(t.files().is_empty());
}

#[test]
fn a_look_has_its_own_background_next_to_the_main_one() {
    let t = t();
    let main = t.call("set_background", vec![json!(b64(PNG))])["data"]["ui"]["bg_image"]
        .as_str()
        .unwrap()
        .to_string();
    t.app.ctx.config.update(&json!({"ui": {"presets": [{"id": "i-abc", "name": "Mine", "values": {"theme_id": "dark"}}]}})).unwrap();
    let ui = t.call(
        "set_look_background",
        vec![json!("i-abc"), json!(b64(WEBP))],
    )["data"]["ui"]
        .clone();
    let own = ui["presets"][0]["values"]["bg_image"]
        .as_str()
        .unwrap()
        .to_string();
    let mut both = vec![main.clone(), own.clone()];
    both.sort();
    assert!(own.ends_with(".webp") && ui["bg_image"] == json!(main) && t.files() == both); // both kept
    assert_eq!(
        t.call("set_look_background", vec![json!("nope"), json!(b64(PNG))])["ok"],
        false
    );
    assert_eq!(t.files(), both);
    let ui = t.call("clear_look_background", vec![json!("i-abc")])["data"]["ui"].clone();
    assert!(ui["presets"][0]["values"].get("bg_image").is_none() && ui["bg_image"] == json!(main));
    assert_eq!(t.files(), [main]);
}

#[test]
fn bad_backgrounds_rejected() {
    let t = t();
    let cases: Vec<(Value, &str)> = vec![
        (json!(""), "No image"),
        (json!(123), "No image"),
        (json!("!!!notbase64"), "damaged"),
        (json!(b64(b"<svg onload=alert(1)>")), "PNG, JPEG"),
        (json!(b64(b"plain text")), "PNG, JPEG"),
        (json!("A".repeat(15 * 1024 * 1024)), "too large"),
    ];
    for (data, needle) in cases {
        let r = t.call("set_background", vec![data]);
        assert!(
            r["ok"] == false && r["error"]["message"].as_str().unwrap().contains(needle),
            "{needle}: {r}"
        );
        assert!(t.files().is_empty());
    }
}

#[test]
fn reset_clears_appearance_but_keeps_other_settings() {
    let t = t();
    t.call("set_config", vec![json!({"ui": {"nav": "top", "tabs_hidden": ["discover"], "radius": 0}, "downloads": {"max_parallel": 3}})]);
    t.call("set_background", vec![json!(b64(PNG))]);
    let cfg = t.call("reset_appearance", vec![])["data"].clone();
    assert_eq!(cfg["ui"], vx_core::config::DEFAULTS["ui"]);
    assert_eq!(cfg["downloads"]["max_parallel"], 3);
    assert!(t.files().is_empty());
}

#[test]
fn boot_query_carries_appearance() {
    let mut ui = vx_core::config::DEFAULTS["ui"].clone();
    ui["colors"] = json!({"bg": "#101010"});
    ui["bg_image"] = json!("ab.png");
    ui["radius"] = json!(3);
    let q = vx_shell::boot::boot_query(&ui, false);
    assert!(
        q.contains("radius=3") && q.contains("bg_image=ab.png") && q.contains("colors=%7B%22bg%22")
    );
    let plain = vx_shell::boot::boot_query(&vx_core::config::DEFAULTS["ui"], false);
    assert!(!plain.contains("colors") && !plain.contains("bg_image"));
}

#[test]
fn window_bg_prefers_custom_color() {
    assert_eq!(
        vx_shell::boot::window_bg(&json!({"theme": "light", "colors": {}})),
        "#f1f5f8"
    );
    assert_eq!(
        vx_shell::boot::window_bg(&json!({"theme": "light", "colors": {"bg": "#123456"}})),
        "#123456"
    );
}

// ---------- test_theme_system: migration ----------
#[test]
fn a_v1_config_keeps_its_accent_and_font_and_selects_no_preset() {
    let d = tempfile::tempdir().unwrap();
    let (c, path) = load(
        d.path(),
        json!({"version": 1, "ui": {"theme": "light", "accent": "#123456", "font": "serif"}}),
    );
    let ui = c.get()["ui"].clone();
    assert_eq!(
        (
            &ui["theme"],
            &ui["accent"],
            &ui["font"],
            &ui["preset_id"],
            &ui["theme_id"]
        ),
        (
            &json!("light"),
            &json!("#123456"),
            &json!("serif"),
            &json!(""),
            &json!("light")
        )
    );
    let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(on_disk["version"], vx_core::config::CONFIG_VERSION);
    let bak: Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join("config.json.bak")).unwrap())
            .unwrap();
    assert_eq!(bak["version"], 1);
}

#[test]
fn amber_and_onest_are_for_new_installs_only() {
    let d = tempfile::tempdir().unwrap();
    let fresh = ConfigStore::new(d.path().join("none.json"));
    fresh.load();
    let u = fresh.get()["ui"].clone();
    assert_eq!(
        (&u["accent"], &u["font"], &u["preset_id"]),
        (&json!("#f7a830"), &json!("onest"), &json!("ember"))
    );
    let (c, _) = load(d.path(), json!({"version": 1, "ui": {"theme": "dark"}}));
    assert_eq!(
        (
            c.get()["ui"]["accent"].clone(),
            c.get()["ui"]["font"].clone()
        ),
        (json!("#7c8cff"), json!("system"))
    );
}

#[test]
fn stored_colors_become_my_theme_and_stay_on_screen() {
    for colors in [
        json!({"bg": "#161010", "surface": "#201716"}),
        json!({"bg": "#0b1418", "surface": "#111e24"}),
    ] {
        let d = tempfile::tempdir().unwrap();
        let (c, _) = load(
            d.path(),
            json!({"version": 1, "ui": {"theme": "dark", "accent": "#ff9d5c", "colors": colors, "radius": 4}}),
        );
        let ui = c.get()["ui"].clone();
        assert!(
            ui["colors"] == colors
                && ui["accent"] == "#ff9d5c"
                && ui["theme_id"] == "my-theme"
                && ui["preset_id"] == ""
        );
        let r = &ui["themes"][0];
        assert!(
            r["name"] == "My theme"
                && r["values"]["colors"] == colors
                && r["values"]["radius"] == 4
        );
    }
}

#[test]
fn migration_runs_once_and_keeps_later_changes() {
    let d = tempfile::tempdir().unwrap();
    let (c, path) = load(d.path(), json!({"version": 1, "ui": {"accent": "#123456"}}));
    c.update(&json!({"ui": {"accent": "#654321"}})).unwrap();
    let again = ConfigStore::new(&path);
    again.load();
    assert!(again.get()["ui"]["accent"] == "#654321" && again.get()["version"] == 7);
}

#[test]
fn a_broken_v1_file_still_upgrades_without_a_crash() {
    let d = tempfile::tempdir().unwrap();
    let (c, _) = load(d.path(), json!({"version": "x", "ui": "nope"}));
    assert!(c.get()["ui"]["theme"] == "dark" && c.get()["ui"]["accent"] == "#7c8cff");
}

// ---------- records ----------
#[test]
fn bad_records_and_values_are_refused() {
    let t = t();
    let dup = json!({"id": "a", "name": "x", "values": {}});
    for patch in [
        json!({"themes": [{"id": "a", "name": "x"}]}),
        json!({"themes": [{"id": "a", "name": "x", "values": {"nope": 1}}]}),
        json!({"themes": [{"id": "a", "name": "x", "values": {"accent": "url(http://x)"}}]}),
        json!({"themes": [{"id": "a", "name": "<b>", "values": {}}]}),
        json!({"themes": [{"id": "a", "name": "https://evil", "values": {}}]}),
        json!({"themes": [{"id": "../a", "name": "x", "values": {}}]}),
        json!({"themes": [dup.clone(), dup]}),
        json!({"presets": [{"id": "a", "name": "x", "values": {"bg_image": "../../x.png"}}]}),
        json!({"instance_presets": {"../x": "ember"}}),
        json!({"tint_hue": 361}),
        json!({"tint_strength": -1}),
        json!({"ui_scale": 200}),
        json!({"surface_style": "chrome"}),
    ] {
        let r = t.ui(patch.clone());
        assert!(
            r["ok"] == false && r["error"]["code"] == "validation",
            "{patch}: {r}"
        );
    }
}

#[test]
fn record_limit() {
    let t = t();
    let many: Vec<Value> = (0..33)
        .map(|i| json!({"id": format!("t{i}"), "name": "x", "values": {}}))
        .collect();
    assert_eq!(t.ui(json!({"themes": many}))["ok"], false);
}

#[test]
fn reset_keeps_saved_work() {
    let t = t();
    let keep = json!({"themes": [{"id": "a", "name": "Mine", "values": {"accent": "#112233"}}], "presets": [{"id": "b", "name": "Mine", "values": {}}], "instance_presets": {"inst": "b"}});
    let mut patch = keep.clone();
    patch["tint_strength"] = json!(40);
    t.ui(patch);
    let ui = t.call("reset_appearance", vec![])["data"]["ui"].clone();
    assert_eq!(ui["tint_strength"], 0);
    for k in ["themes", "presets", "instance_presets"] {
        assert_eq!(ui[k], keep[k]);
    }
}

#[test]
fn a_picture_a_preset_points_at_survives_a_background_change() {
    let t = t();
    let first = t.call("set_background", vec![json!(b64(PNG))])["data"]["ui"]["bg_image"]
        .as_str()
        .unwrap()
        .to_string();
    t.ui(json!({"presets": [{"id": "p", "name": "Pic", "values": {"bg_image": first}}]}));
    t.call("set_background", vec![json!(b64(WEBP))]);
    assert!(t.bg().join(&first).exists());
}

// ---------- theme and preset files ----------
#[test]
fn theme_file_holds_the_new_values_and_lands_as_a_saved_theme() {
    let t = t();
    t.ui(json!({"tint_hue": 200, "tint_strength": 33, "surface_style": "frosted"}));
    let res = t.call("export_theme", vec![json!("Sea")])["data"].clone();
    assert_eq!(res["name"], "sea.vortextheme.json");
    let text = std::fs::read_to_string(res["path"].as_str().unwrap()).unwrap();
    let file: Value = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<&str> = file
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let mut want: Vec<&str> = ["format", "version", "name"]
        .into_iter()
        .chain(vx_core::config::rules::THEME_RULES.iter().map(|(k, _)| *k))
        .collect();
    keys.sort();
    want.sort();
    assert!(file["version"] == 2 && keys == want);
    t.call("reset_appearance", vec![]);
    let ui = t.call("import_theme", vec![json!(text)])["data"]["ui"].clone();
    assert_eq!(
        (&ui["tint_hue"], &ui["tint_strength"], &ui["surface_style"]),
        (&json!(200), &json!(33), &json!("frosted"))
    );
    assert!(
        ui["themes"][0]["name"] == "Sea"
            && ui["theme_id"] == ui["themes"][0]["id"]
            && ui["preset_id"] == ""
    );
    assert_eq!(
        t.call("import_theme", vec![json!(text)])["data"]["ui"]["themes"]
            .as_array()
            .unwrap()
            .len(),
        1
    ); // the same file twice is one theme
}

#[test]
fn old_theme_files_still_import() {
    let t = t();
    let old = json!({"format": "vortexmc-theme", "version": 1, "name": "Old", "theme": "light", "accent": "#123456", "colors": {"bg": "#fafafa"}, "density": "compact", "radius": 4, "font": "serif", "glass_intensity": 25});
    let ui = t.call("import_theme", vec![json!(old.to_string())])["data"]["ui"].clone();
    assert_eq!(
        (&ui["theme"], &ui["accent"], &ui["colors"]),
        (
            &json!("light"),
            &json!("#123456"),
            &json!({"bg": "#fafafa"})
        )
    );
}

#[test]
fn theme_files_are_values_only() {
    for extra in [
        json!({"background": "url(http://evil/x.png)"}),
        json!({"css": "body{}"}),
        json!({"script": "x"}),
        json!({"bg_image": "aaaaaaaaaaaaaaaa.png"}),
    ] {
        let t = t();
        let before = t.call("get_config", vec![]);
        let mut doc =
            json!({"format": "vortexmc-theme", "version": 2, "theme": "dark", "accent": "#000000"});
        doc.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let r = t.call("import_theme", vec![json!(doc.to_string())]);
        assert!(
            r["ok"] == false
                && r["error"]["code"] == "validation"
                && t.call("get_config", vec![]) == before,
            "{extra}"
        );
    }
}

#[test]
fn a_hostile_name_falls_back() {
    let t = t();
    let doc = json!({"format": "vortexmc-theme", "version": 2, "name": "<img src=x>", "theme": "dark", "accent": "#000000"});
    assert_eq!(
        t.call("import_theme", vec![json!(doc.to_string())])["data"]["ui"]["themes"][0]["name"],
        "Imported theme"
    );
}

#[test]
fn preset_roundtrip_leaves_local_files_behind() {
    let t = t();
    let values = json!({"theme": "dark", "accent": "#112233", "bg_image": format!("{}.png", "a".repeat(16)), "theme_id": "dark", "hero_skin": false});
    t.ui(json!({"presets": [{"id": "p", "name": "Night run", "values": values}]}));
    let res = t.call("export_preset", vec![json!("p")])["data"].clone();
    assert_eq!(res["name"], "night-run.vortexpreset.json");
    let text = std::fs::read_to_string(res["path"].as_str().unwrap()).unwrap();
    assert!(!text.contains("bg_image") && !text.contains("theme_id"));
    let accent = t.call("get_config", vec![])["data"]["ui"]["accent"].clone();
    let ui = t.call("import_preset", vec![json!(text)])["data"]["ui"].clone();
    assert!(
        ui["presets"].as_array().unwrap().len() == 2
            && ui["presets"][1]["values"]["hero_skin"] == false
            && ui["accent"] == accent
    );
    assert_eq!(t.call("export_preset", vec![json!("gone")])["ok"], false);
}

#[test]
fn bad_preset_files() {
    let t = t();
    let cases: Vec<(String, &str)> = vec![
        ("{nope".into(), "not valid JSON"), (r#"{"format":"x"}"#.into(), "not a VortexMC preset"), ("x".repeat(300000), "too large"),
        (r#"{"format":"vortexmc-preset","version":9,"values":{}}"#.into(), "newer"),
        (r#"{"format":"vortexmc-preset","version":1,"values":{"bg_image":"aaaaaaaaaaaaaaaa.png"}}"#.into(), "unknown"),
        (r#"{"format":"vortexmc-preset","version":1,"values":{},"css":"x"}"#.into(), "unknown"),
        (r#"{"format":"vortexmc-preset","version":1,"values":{"accent":"red"}}"#.into(), "color"),
    ];
    for (data, needle) in cases {
        let r = t.call("import_preset", vec![json!(data)]);
        assert!(
            r["ok"] == false && r["error"]["message"].as_str().unwrap().contains(needle),
            "{needle}: {r}"
        );
    }
}

#[test]
fn preset_import_ids_come_from_the_content_and_the_32_limit_holds() {
    // the id is u- plus 12 hex of sha256 over the sorted-key JSON: the same file is the same record in Python and Rust
    let text = json!({"format": "vortexmc-preset", "version": 1, "name": "Cool", "values": {"accent": "#123456", "radius": 3}}).to_string();
    let rec = vx_home::appearance::parse_preset(&text).unwrap();
    let (list, id) = vx_home::appearance::add_record(&json!([]), &rec, "preset").unwrap();
    assert_eq!(id, "u-5a77e69c544e"); // computed by Python's add_record for the same file
    assert_eq!(id.len(), 14);
    assert_eq!(
        vx_home::appearance::add_record(&list, &rec, "preset")
            .unwrap()
            .0
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let full: Vec<Value> = (0..32)
        .map(|i| json!({"id": format!("p{i}"), "name": "x", "values": {}}))
        .collect();
    let e = vx_home::appearance::add_record(&Value::Array(full), &rec, "preset").unwrap_err();
    assert_eq!(
        e.message,
        "You already have 32 saved presets. Delete one first."
    );
}

#[test]
fn files_in_use_survive_tidying() {
    let ui = json!({"bg_image": "a.png", "skin_file": "b.png", "cape_file": "", "flat_file": "", "presets": [{"values": {"skin_file": "c.png"}}]});
    let want: std::collections::BTreeSet<String> =
        ["a.png", "b.png", "c.png"].map(String::from).into();
    assert_eq!(vx_home::appearance::backgrounds_in_use(&ui), want);
}

// ---------- boot ----------
#[test]
fn boot_query_carries_only_changed_look_values() {
    let defaults = vx_core::config::DEFAULTS["ui"].clone();
    let plain = vx_shell::boot::boot_query(&defaults, false).replace("transparency", "");
    for name in ["hue", "strength", "scale", "surface", "gblur"] {
        assert!(!plain.contains(&format!("{name}=")), "{name}");
    }
    let mut ui = defaults.clone();
    ui["tint_strength"] = json!(40);
    ui["tint_hue"] = json!(210);
    ui["ui_scale"] = json!(110);
    ui["surface_style"] = json!("glass");
    let q = vx_shell::boot::boot_query(&ui, false);
    for x in ["strength=40", "hue=210", "scale=110", "surface=glass"] {
        assert!(q.contains(x), "{x} in {q}");
    }
    assert!(vx_shell::boot::BOOT_LOOK
        .iter()
        .all(|(k, _)| defaults.get(*k).is_some()));
}

#[test]
fn preboot_reads_every_boot_value() {
    let ui = vx_core::testing::repo_root().join("vortexmc/ui");
    let text = std::fs::read_to_string(ui.join("js/preboot.js")).unwrap();
    for (_, name) in vx_shell::boot::BOOT_LOOK {
        assert!(text.contains(&format!("q.get('{name}')")), "{name}");
    }
    // sources, then the bundled page: color_core.js, then preboot.js, then the first stylesheet
    for (page, first_style) in [
        ("index.dev.html", "css/tokens.css"),
        ("index.html", "dist/app.css"),
    ] {
        let html = std::fs::read_to_string(ui.join(page)).unwrap();
        let at = |s: &str| html.find(s).unwrap_or_else(|| panic!("{s} in {page}"));
        assert!(
            at("color_core.js") < at("preboot.js") && at("preboot.js") < at(first_style),
            "{page}"
        );
    }
}

/// test_glass.py::test_glass_values_roundtrip_through_theme_export
#[test]
fn glass_values_roundtrip_and_the_accessibility_choice_is_never_imported() {
    let t = t();
    t.ui(json!({"theme": "glass-light", "glass_intensity": 25, "reduced_transparency": true}));
    let made = t.call("export_theme", vec![json!("Glassy")])["data"].clone();
    let text = std::fs::read_to_string(made["path"].as_str().unwrap()).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["glass_intensity"], 25);
    assert!(!text.contains("reduced_transparency"));
    t.call("reset_appearance", vec![]);
    let ui = &t.call("import_theme", vec![json!(text)])["data"]["ui"];
    assert_eq!(
        (&ui["theme"], &ui["glass_intensity"]),
        (&json!("glass-light"), &json!(25))
    );
    assert_eq!(ui["reduced_transparency"], false);
}
