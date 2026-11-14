//! components/theme_editor.js, theme_editor_fields.js and pages/themelab.js without the widgets: the editor's state and
//! rules. A panel beside the real UI previews every change; nothing is saved until Save; closing puts the look back.
//! The guard (theme_audit) disables Save while any text is unreadable. Widgets are composed from the kit by the panel.

use crate::audit::{audit_look, Fail};
use crate::colorcore as cc;
use crate::presets::{self, Record};
use serde_json::{json, Map, Value};

/// `modeOf`: the base of a theme name.
pub fn mode_of(theme: &str) -> &'static str {
    if theme == "amoled" {
        "amoled"
    } else if cc::is_light(theme) {
        "light"
    } else {
        "dark"
    }
}

/// `themeFor`: the theme name for a mode and a surface choice.
pub fn theme_for(mode: &str, surface: &str) -> String {
    if surface == "glass" {
        if mode == "light" {
            "glass-light"
        } else {
            "glass-dark"
        }
        .into()
    } else {
        mode.into()
    }
}

/// What the glass shows when blur or opacity are left on automatic (-1): the numbers color_core paints.
pub fn auto_blur(values: &Value) -> f64 {
    let mut v = values.clone();
    v["glass_blur"] = json!(-1);
    cc::glass_look(&v, None).blur
}
pub fn auto_opacity(values: &Value) -> i64 {
    let mut v = values.clone();
    v["glass_opacity"] = json!(-1);
    (cc::glass_look(&v, None).a1 * 100.0).round() as i64
}

/// `auditMessage`: i18n keys of the failing thing and the layer it sits on, and the formatted line.
/// `t(key, vars)`.
pub type Tr<'a> = &'a dyn Fn(&str, &[(&str, &str)]) -> String;

pub fn audit_message(f: &Fail, tr: Tr) -> String {
    let what = match f.what.as_str() {
        "text-1" => "appearance.audit_text",
        "text-2" => "appearance.audit_secondary",
        "text-3" => "appearance.audit_tertiary",
        "border-strong" => "appearance.audit_edges",
        "status-danger" => "appearance.audit_danger",
        "status-success" => "appearance.audit_success",
        "status-warning" => "appearance.audit_warning",
        "status-info" => "appearance.audit_info",
        "on-accent" => "appearance.audit_on_accent",
        _ => "appearance.audit_accent_text",
    };
    let on = match f.on.as_str() {
        "bg" => "appearance.on_background",
        "surface-1" => "appearance.on_cards",
        "surface-2" => "appearance.on_raised",
        "surface-3" => "appearance.on_hover",
        "accent" => "appearance.on_accent",
        _ => "appearance.on_glass",
    };
    let (w, o) = (tr(what, &[]), tr(on, &[]));
    tr(
        "appearance.audit_line",
        &[
            ("what", &w),
            ("on", &o),
            ("ratio", &format!("{:.1}", f.ratio)),
            ("need", &format!("{}", f.need)),
        ],
    )
}

/// A saved name is plain: no markup, no URL (`save` of the JS editor); empty is refused too.
pub fn plain_name(name: &str) -> Option<String> {
    let n = name.trim();
    let low = n.to_lowercase();
    (!n.is_empty()
        && !n.contains(['<', '>', '{', '}'])
        && !low.contains("://")
        && !low.contains("url("))
    .then(|| n.to_string())
}

pub fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub struct Guard {
    pub can_save: bool,
    pub failing: Option<Fail>,
}

/// The editor session.
#[derive(Clone, Debug)]
pub struct ThemeEditor {
    /// The look when the editor opened: closing without saving, or Reset, puts it back.
    pub start: Map<String, Value>,
    pub values: Map<String, Value>,
    pub name: String,
    pub record: Option<Record>,
}

impl ThemeEditor {
    pub fn open(ui: &Value, record: Option<Record>, default_name: &str) -> Self {
        let start = presets::capture_theme(ui)
            .as_object()
            .cloned()
            .unwrap_or_default();
        ThemeEditor {
            values: start.clone(),
            start,
            name: record
                .as_ref()
                .map_or(default_name.into(), |r| r.name.clone()),
            record,
        }
    }

    fn look(&self) -> Value {
        Value::Object(self.values.clone())
    }

    /// A change: the patch to preview, and the new guard. `accent` must be a hex colour (the field marks it invalid).
    pub fn set(&mut self, patch: Map<String, Value>) -> Result<Map<String, Value>, String> {
        for (k, v) in &patch {
            presets::check_value(k, v).map_err(|e| format!("{k} {e}"))?;
        }
        for (k, v) in &patch {
            self.values.insert(k.clone(), v.clone());
        }
        Ok(patch)
    }

    /// The mode segmented control: dark, light, AMOLED; the surface decides glass.
    pub fn set_mode(&mut self, mode: &str) -> Map<String, Value> {
        let surface = cc::surface_of(&self.look());
        let mut p = Map::new();
        p.insert("theme".into(), json!(theme_for(mode, surface)));
        self.set(p).unwrap_or_default()
    }

    pub fn set_surface(&mut self, surface: &str) -> Map<String, Value> {
        let mode = mode_of(self.values["theme"].as_str().unwrap_or("dark"));
        let mut p = Map::new();
        p.insert("surface_style".into(), json!(surface));
        p.insert("theme".into(), json!(theme_for(mode, surface)));
        self.set(p).unwrap_or_default()
    }

    pub fn guard(&self) -> Guard {
        let fails = audit_look(&self.look());
        Guard {
            can_save: fails.is_empty(),
            failing: fails.into_iter().next(),
        }
    }

    /// Reset: back to the look the editor opened with.
    pub fn reset(&mut self) -> Map<String, Value> {
        self.values = self.start.clone();
        self.start.clone()
    }

    /// Close without saving: the patch that puts the look back.
    pub fn cancel(&self) -> Map<String, Value> {
        self.start.clone()
    }

    /// Save (`as_new`: save as a new theme even when editing one). Returns the ui patch to commit, or why not.
    pub fn save(&self, ui: &Value, as_new: bool, seed: u64) -> Result<Map<String, Value>, String> {
        if !self.guard().can_save {
            return Err("cannot_save".into());
        }
        let name = plain_name(&self.name).ok_or_else(|| "name_plain".to_string())?;
        let mut themes = ui["themes"].as_array().cloned().unwrap_or_default();
        let taken: std::collections::BTreeSet<String> = themes
            .iter()
            .filter_map(|r| r["id"].as_str().map(String::from))
            .collect();
        let id = match (&self.record, as_new) {
            (Some(r), false) => r.id.clone(),
            _ => presets::new_id(seed, &taken),
        };
        let entry = json!({"id": id, "name": name, "values": self.values});
        match themes.iter_mut().find(|r| r["id"] == json!(id)) {
            Some(slot) => *slot = entry,
            None => themes.push(entry),
        }
        let mut patch = self.values.clone();
        patch.insert("themes".into(), Value::Array(themes));
        patch.insert("theme_id".into(), json!(id));
        patch.insert("preset_id".into(), json!(""));
        Ok(patch)
    }
}

// ---- themelab ---------------------------------------------------------------------------------------------------------

/// The token groups the Theme Lab lists (group key, i18n key of its name, tokens).
pub const LAB_TOKENS: [(&str, &str, &[&str]); 7] = [
    (
        "color",
        "lab.group_color",
        &[
            "--bg",
            "--surface-1",
            "--surface-2",
            "--border",
            "--text-1",
            "--text-2",
            "--accent",
            "--status-danger",
            "--status-success",
        ],
    ),
    (
        "type",
        "lab.group_type",
        &["--font-sans", "--fs-md", "--fs-xl", "--lh-base"],
    ),
    (
        "space",
        "lab.group_space",
        &["--space-2", "--space-4", "--space-5", "--control-h"],
    ),
    (
        "shape",
        "lab.group_shape",
        &["--radius-sm", "--radius-md", "--radius-lg"],
    ),
    (
        "blur",
        "lab.group_blur",
        &["--glass-blur", "--overlay-blur", "--bg-blur"],
    ),
    ("shadow", "lab.group_shadow", &["--shadow-1", "--shadow-3"]),
    (
        "motion",
        "lab.group_motion",
        &["--dur-2", "--dur-3", "--motion-scale", "--ease-out"],
    ),
];

/// The live token table: (group, token, value or "-").
pub fn token_table(theme: &crate::theme::Theme) -> Vec<(&'static str, &'static str, String)> {
    LAB_TOKENS
        .iter()
        .flat_map(|(g, _, names)| {
            names.iter().map(move |n| {
                (
                    *g,
                    *n,
                    theme
                        .text(n)
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "-".into()),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn ui() -> Value {
        json!({"theme": "dark", "accent": "#f7a830", "colors": {}, "density": "comfortable", "radius": 12, "font": "onest",
            "glass_intensity": 60, "tint_hue": 72, "tint_strength": 0, "warmth": 0, "surface_style": "auto", "glass_blur": -1,
            "glass_opacity": -1, "glass_sat": 180, "border_strength": 50, "shadow_strength": 100, "ui_scale": 100, "themes": []})
    }
    fn patch(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn modes_and_surfaces_map_to_theme_names() {
        assert_eq!(
            (
                mode_of("glass-light"),
                mode_of("amoled"),
                mode_of("high-contrast")
            ),
            ("light", "amoled", "dark")
        );
        assert_eq!(theme_for("light", "glass"), "glass-light");
        assert_eq!(theme_for("amoled", "frosted"), "amoled");
        let mut e = ThemeEditor::open(&ui(), None, "My theme");
        assert_eq!(e.set_surface("glass")["theme"], "glass-dark");
        assert_eq!(e.set_mode("light")["theme"], "glass-light");
        assert_eq!(e.set_surface("solid")["theme"], "light");
        assert!(auto_blur(&json!({"theme": "glass-dark"})) == 18.0);
        assert!((1..=100).contains(&auto_opacity(&json!({"theme": "glass-dark"}))));
    }

    #[test]
    fn the_guard_blocks_unreadable_looks_and_names_the_first_failure() {
        let mut e = ThemeEditor::open(&ui(), None, "My theme");
        assert!(e.guard().can_save);
        e.set(patch(json!({"colors": {"text": "#101010"}})))
            .unwrap();
        let g = e.guard();
        assert!(!g.can_save);
        let f = g.failing.unwrap();
        let tr = |k: &str, v: &[(&str, &str)]| {
            let mut s = crate::i18n::t(k);
            for (n, x) in v {
                s = s.replace(&format!("{{{n}}}"), x);
            }
            s
        };
        let msg = audit_message(&f, &tr);
        assert!(
            msg.contains(":1 and needs 4.5:1") || msg.contains(":1 and needs 3:1"),
            "{msg}"
        );
        assert!(e.save(&ui(), false, 1).is_err());
        assert!(e.set(patch(json!({"accent": "red"}))).is_err());
        assert!(e.set(patch(json!({"radius": 99}))).is_err());
    }

    #[test]
    fn reset_and_cancel_put_the_look_back() {
        let mut e = ThemeEditor::open(&ui(), None, "T");
        e.set(patch(json!({"accent": "#7c8cff", "radius": 4})))
            .unwrap();
        assert_eq!(e.values["radius"], 4);
        let back = e.reset();
        assert_eq!(back["radius"], 12);
        assert_eq!(e.values["accent"], "#f7a830");
        e.set(patch(json!({"radius": 2}))).unwrap();
        assert_eq!(e.cancel()["radius"], 12);
    }

    #[test]
    fn save_adds_or_replaces_and_save_as_new_keeps_the_old() {
        let mut e = ThemeEditor::open(&ui(), None, "Mine");
        e.set(patch(json!({"accent": "#7c8cff"}))).unwrap();
        let p = e.save(&ui(), false, 77).unwrap();
        let id = p["theme_id"].as_str().unwrap().to_string();
        assert_eq!(p["themes"][0]["name"], "Mine");
        assert_eq!(p["themes"][0]["values"]["accent"], "#7c8cff");
        assert_eq!(p["preset_id"], "");
        let mut saved_ui = ui();
        saved_ui["themes"] = p["themes"].clone();
        let rec = Record {
            id: id.clone(),
            name: "Mine".into(),
            builtin: false,
            values: p["themes"][0]["values"].clone(),
        };
        let mut edit = ThemeEditor::open(&saved_ui, Some(rec), "x");
        assert_eq!(edit.name, "Mine");
        edit.set(patch(json!({"radius": 6}))).unwrap();
        let same = edit.save(&saved_ui, false, 1).unwrap();
        assert_eq!(same["themes"].as_array().unwrap().len(), 1);
        assert_eq!(same["themes"][0]["values"]["radius"], 6);
        let new = edit.save(&saved_ui, true, 1).unwrap();
        assert_eq!(new["themes"].as_array().unwrap().len(), 2);
        assert_ne!(new["theme_id"], json!(id));
        edit.name = "<b>bad</b>".into();
        assert_eq!(edit.save(&saved_ui, false, 1).unwrap_err(), "name_plain");
        assert!(
            plain_name(" ok ").is_some()
                && plain_name("a://b").is_none()
                && plain_name("URL(x)").is_none()
                && plain_name("  ").is_none()
        );
    }

    #[test]
    fn a_saved_theme_file_exports_and_imports() {
        let mut e = ThemeEditor::open(&ui(), None, "Round");
        e.set(patch(
            json!({"accent": "#4fd0d8", "colors": {"bg": "#101010"}, "tint_strength": 20}),
        ))
        .unwrap();
        let file = presets::build_theme("Round", &Value::Object(e.values.clone()));
        let back = presets::parse_theme(&file.to_string()).unwrap();
        assert_eq!(Value::Object(back), Value::Object(e.values.clone()));
    }

    #[test]
    fn the_lab_lists_every_token_with_its_live_value() {
        let t = Theme::new();
        let rows = token_table(&t);
        assert_eq!(rows.len(), 9 + 4 + 4 + 3 + 3 + 2 + 4);
        let bg = rows.iter().find(|r| r.1 == "--bg").unwrap();
        assert_eq!(bg.2, "#081116");
        assert!(rows
            .iter()
            .any(|r| r.1 == "--dur-2" && r.2.contains("150ms")));
    }
}
