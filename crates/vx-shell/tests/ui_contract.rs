//! What the UI's own JS declares must equal what the Rust backend validates: the layouts, the base themes, the fonts and the
//! theme and preset keys (Python: test_layouts.py, test_appearance.py, test_theme_system.py compared them with the Python
//! config). The JS is read by node, so the Rust side never keeps a second copy of it. Skipped without node.

use serde_json::Value;
use std::collections::BTreeSet;
use vx_core::config::rules::{FONTS, LAYOUTS, PRESET_EXTRA, THEMES, THEME_RULES};

fn node(body: &str) -> Option<Value> {
    let js = vx_core::testing::repo_root().join("vortexmc/ui/js");
    // a file: URL has forward slashes on every system, and three of them before `C:` or the first folder
    let uri = |f: &str| {
        let path = js.join(f).to_string_lossy().replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    };
    let script = format!(
        "await import('{c}'); const reg = await import('{r}'); const p = await import('{p}');\n{body}",
        c = uri("color_core.js"),
        r = uri("layouts/registry.js"),
        p = uri("presets.js")
    );
    let out = std::process::Command::new("node")
        .args(["--input-type=module", "-e", &script])
        .output()
        .ok()?;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim().lines().last()?).ok()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn layouts_themes_and_fonts_match_the_js() {
    let Some(j) = node("console.log(JSON.stringify({ layouts: reg.REGISTRY.map((e) => e.id), problems: reg.validate(), bases: p.BASES.map((b) => b.id), fonts: p.FONTS.map((f) => f[0]) }));") else {
        eprintln!("node is not installed: skipped");
        return;
    };
    assert_eq!(j["problems"].as_array().unwrap().len(), 0);
    assert_eq!(strings(&j["layouts"]), LAYOUTS);
    assert_eq!(LAYOUTS[0], "vortex");
    assert_eq!(strings(&j["bases"]), THEMES); // the six base themes, in the picker's order
    assert_eq!(strings(&j["fonts"]), FONTS);
}

#[test]
fn theme_and_preset_keys_match_the_js() {
    let Some(j) = node("console.log(JSON.stringify({ theme: p.THEME_KEYS, preset: p.PRESET_KEYS, look: Object.keys(p.LOOK_DEFAULTS) }));") else {
        eprintln!("node is not installed: skipped");
        return;
    };
    let set = |v: &Value| strings(v).into_iter().collect::<BTreeSet<_>>();
    let theme: BTreeSet<String> = THEME_RULES.iter().map(|(k, _)| k.to_string()).collect();
    let preset: BTreeSet<String> = theme
        .iter()
        .cloned()
        .chain(PRESET_EXTRA.iter().map(|(k, _)| k.to_string()))
        .collect();
    assert_eq!(set(&j["theme"]), theme);
    assert_eq!(set(&j["preset"]), preset);
    assert!(set(&j["look"]).is_subset(&preset));
    let free = [
        "bg_image",
        "theme_id",
        "pano_id",
        "pano_game",
        "skin_source",
        "skin_file",
        "skin_variant",
        "cape_file",
        "flat_file",
    ];
    let look = set(&j["look"]);
    for name in &preset {
        assert!(
            free.contains(&name.as_str())
                || look.contains(name)
                || ["bg_blur", "bg_dim"].contains(&name.as_str()),
            "{name}"
        );
    }
}
