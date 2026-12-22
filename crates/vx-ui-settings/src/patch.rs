//! Maps the Settings page's (key, label) pairs to `set_config` patches using the vx-core schema.
use crate::{SettingsModel, TAB_IDS};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum SettingPatch {
    Supported(Value),
    /// A half-typed value (an accent colour still being entered); nothing to save yet.
    Skip,
    Unsupported(String),
}

/// (page label, config value). Several labels may map to one value; the first entry wins when reading back.
/// Labels the schema lacks map to the nearest value (Compact layout, Spacious).
pub type Table = &'static [(&'static str, &'static str)];

pub fn table(key: &str) -> Option<Table> {
    Some(match key {
        "appearance.blur" => &[
            ("Off", "off"),
            ("Low", "low"),
            ("Medium", "medium"),
            ("High", "high"),
        ],
        "appearance.wallpaper_rotate" => &[
            ("Off", "off"),
            ("Hourly", "hourly"),
            ("Daily", "daily"),
            ("Weekly", "weekly"),
            ("On launch", "on_launch"),
        ],
        "appearance.layout" => &[
            ("VortexMC", "vortexmc"),
            ("Classic", "wide"),
            ("Compact", "vortexmc"),
        ],
        "appearance.navigation" => &[("Top tabs", "top_tabs"), ("Side navigation", "sidebar")],
        "appearance.density" => &[
            ("Comfortable", "comfortable"),
            ("Compact", "compact"),
            ("Spacious", "comfortable"),
        ],
        "appearance.font" => &[("Inter", "inter"), ("System", "system")],
        "launcher.start_on" => &[("Home", "home"), ("Last page", "last")],
        _ => return None,
    })
}

/// The label to show for a config value.
pub fn label_for(key: &str, config: &Value) -> Option<&'static str> {
    let (group, field) = key.split_once('.')?;
    let raw = match &config[group][field] {
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        _ => return None,
    };
    table(key)?.iter().find(|(_, v)| *v == raw).map(|(l, _)| *l)
}

/// Lower-case slug a preset name the way the backend names a theme id.
pub fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    s.trim_matches('-').chars().take(64).collect()
}

fn nest(key: &str, value: Value) -> SettingPatch {
    let (group, field) = key.split_once('.').unwrap_or(("", key));
    let mut inner = Map::new();
    inner.insert(field.into(), value);
    let mut outer = Map::new();
    outer.insert(group.into(), Value::Object(inner));
    SettingPatch::Supported(Value::Object(outer))
}

fn valid_accent(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn config_patch(key: &str, value: &str) -> SettingPatch {
    match key {
        "appearance.reduce_transparency"
        | "appearance.wallpaper_match_accent"
        | "appearance.scenery"
        | "appearance.player_model"
        | "ui.splash"
        | "ui.reduced_motion"
        | "ui.lite" => match value.parse::<bool>() {
            Ok(b) => nest(key, json!(b)),
            Err(_) => SettingPatch::Unsupported(format!("Invalid value for {key}")),
        },
        "appearance.glass" | "appearance.wallpaper_dimming" | "appearance.corner_radius" => {
            match value.parse::<i64>() {
                Ok(n) => nest(
                    key,
                    json!(n.clamp(
                        0,
                        if key.ends_with("corner_radius") {
                            24
                        } else {
                            100
                        }
                    )),
                ),
                Err(_) => SettingPatch::Unsupported(format!("Invalid number for {key}")),
            }
        }
        "appearance.accent" if valid_accent(value) => nest(key, json!(value.to_uppercase())),
        "appearance.accent" if value.len() < 7 => SettingPatch::Skip,
        "appearance.accent" => SettingPatch::Unsupported("Accent must look like #FFBC79".into()),
        "appearance.theme" => nest(key, json!(slug(value))),
        "appearance.theme_name" => match value.trim() {
            name if (1..=32).contains(&name.chars().count()) => nest(key, json!(name)),
            _ => SettingPatch::Skip,
        },
        "appearance.wallpaper" => nest(key, json!(value)),
        "appearance.blur"
        | "appearance.wallpaper_rotate"
        | "appearance.layout"
        | "appearance.navigation"
        | "appearance.density"
        | "appearance.font"
        | "launcher.start_on" => {
            match table(key).and_then(|t| t.iter().find(|(l, _)| *l == value)) {
                Some((_, v)) => nest(key, json!(v)),
                None => {
                    SettingPatch::Unsupported(format!("{value} is not available in this build yet"))
                }
            }
        }
        "ui.motion_style" => match value {
            "lively" | "subtle" => nest(key, json!(value)),
            _ => SettingPatch::Unsupported(format!("{value} is not a motion style")),
        },
        "ui.tabs_order" => nest(
            key,
            json!(value
                .split(',')
                .filter(|id| TAB_IDS.contains(id))
                .collect::<Vec<_>>()),
        ),
        _ => SettingPatch::Unsupported(format!("The current backend does not support {key}")),
    }
}

fn tab_id(label: &str) -> Option<&'static str> {
    TAB_IDS
        .iter()
        .copied()
        .find(|id| *id == label || crate::tab_label(id) == label)
}

/// Build tab settings against the live config so one change keeps the other tabs' state.
pub fn tab_patch(config: &Value, operation: &str, tab: &str, value: &str) -> SettingPatch {
    let Some(id) = tab_id(tab) else {
        return SettingPatch::Unsupported(format!("Unknown tab {tab}"));
    };
    let strings = |v: &Value| {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|e| e.as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    match operation {
        "move" => {
            let mut order = SettingsModel {
                config: config.clone(),
                ..Default::default()
            }
            .tab_order();
            if SettingsModel::move_tab(&mut order, id, value) {
                nest("ui.tabs_order", json!(order))
            } else {
                SettingPatch::Skip
            }
        }
        // Dropped at a place in the list, counted from the top.
        "place" => {
            let mut order = SettingsModel {
                config: config.clone(),
                ..Default::default()
            }
            .tab_order();
            let Ok(to) = value.parse::<usize>() else {
                return SettingPatch::Skip;
            };
            order.retain(|entry| entry != id);
            order.insert(to.min(order.len()), id.to_owned());
            nest("ui.tabs_order", json!(order))
        }
        "visibility" => {
            let hidden = SettingsModel::hidden_tabs(
                &strings(&config["ui"]["tabs_hidden"]),
                id,
                value == "visible",
            );
            nest("ui.tabs_hidden", json!(hidden))
        }
        _ => SettingPatch::Unsupported(format!("Unknown tab operation {operation}")),
    }
}

/// Backdrop blur radius in logical pixels for an `appearance.blur` label: Off 0, Low 8, Medium 18, High 32.
/// Any other label uses Medium, the default.
pub fn blur_radius_px(label: &str) -> u32 {
    match label {
        "Off" => 0,
        "Low" => 8,
        "High" => 32,
        _ => 18,
    }
}

/// Drawn alpha of a glass panel at a glass intensity: 0.55 at 0, 0.90 at 72 (the default), 1.0 at 100, linear
/// between. The shader multiplies Tokens.glass by the strength, so the strength is this alpha over 0.90.
pub fn glass_strength(glass: i64) -> f32 {
    let g = glass.clamp(0, 100) as f32;
    let alpha = if g <= 72.0 {
        0.55 + 0.35 * g / 72.0
    } else {
        0.90 + 0.10 * (g - 72.0) / 28.0
    };
    (alpha / 0.90).clamp(0.0, 1.5)
}

/// Glass tint multiplier with Reduce transparency: on pins it to 1.5, the most opaque glass.
pub fn effective_glass_strength(glass: i64, reduce_transparency: bool) -> f32 {
    if reduce_transparency {
        1.5
    } else {
        glass_strength(glass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_labels_map_to_radius() {
        assert_eq!(blur_radius_px("Off"), 0);
        assert_eq!(blur_radius_px("Low"), 8);
        assert_eq!(blur_radius_px("Medium"), 18);
        assert_eq!(blur_radius_px("High"), 32);
        assert_eq!(blur_radius_px("Bogus"), 18);
    }

    #[test]
    fn motion_style_accepts_lively_and_subtle_only() {
        assert_eq!(
            config_patch("ui.motion_style", "subtle"),
            SettingPatch::Supported(json!({"ui": {"motion_style": "subtle"}}))
        );
        assert_eq!(
            config_patch("ui.motion_style", "lively"),
            SettingPatch::Supported(json!({"ui": {"motion_style": "lively"}}))
        );
        assert!(matches!(
            config_patch("ui.motion_style", "off"),
            SettingPatch::Unsupported(_)
        ));
        assert!(matches!(
            config_patch("ui.motion_style", "Subtle"),
            SettingPatch::Unsupported(_)
        ));
    }

    /// The drawn alpha the shader gets: 0.90 times the strength, kept within the 0.55 to 1.0 range.
    fn drawn_alpha(glass: i64) -> f32 {
        (0.90 * glass_strength(glass)).clamp(0.55, 1.0)
    }

    #[test]
    fn glass_default_is_unity_and_the_alpha_runs_0_55_to_1() {
        assert_eq!(glass_strength(72), 1.0);
        assert!((drawn_alpha(0) - 0.55).abs() < 1e-6);
        assert!((drawn_alpha(72) - 0.90).abs() < 1e-6);
        assert!((drawn_alpha(100) - 1.0).abs() < 1e-6);
        assert!((drawn_alpha(36) - 0.725).abs() < 1e-4, "linear below 72");
        assert!((drawn_alpha(86) - 0.95).abs() < 1e-4, "linear above 72");
        assert_eq!(glass_strength(-5), glass_strength(0));
        assert_eq!(glass_strength(10_000), glass_strength(100));
    }

    #[test]
    fn glass_steps_are_visible_across_the_whole_slider() {
        // Every 4 steps must change the drawn alpha; the old curve was flat below 44 and above 80.
        for g in (0..=96).step_by(4) {
            assert!(drawn_alpha(g + 4) > drawn_alpha(g), "step {g}");
        }
    }

    #[test]
    fn reduce_transparency_pins_the_glass_solid() {
        assert_eq!(effective_glass_strength(36, true), 1.5);
        assert_eq!(effective_glass_strength(0, true), 1.5);
        assert!((effective_glass_strength(36, false) - glass_strength(36)).abs() < 1e-6);
    }
}
