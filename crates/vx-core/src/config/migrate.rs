//! Settings file upgrades (core/config_migrate.py). Each step takes the raw object of one version and returns the next.

use super::rules::RETIRED;
use serde_json::{json, Map, Value};

pub const CONFIG_VERSION: i64 = 7;
pub const OLD_DEFAULT_ACCENT: &str = "#7c8cff";
pub const OLD_DEFAULT_FONT: &str = "system";
pub const MY_THEME_ID: &str = "my-theme";
pub const MY_THEME_NAME: &str = "My theme";

fn ui_of(raw: &Map<String, Value>) -> Map<String, Value> {
    raw.get("ui")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// `{**raw, "version": v, "ui": ui}`: existing keys keep their place, new ones go last.
fn next(
    raw: &Map<String, Value>,
    version: i64,
    ui: Option<Map<String, Value>>,
) -> Map<String, Value> {
    let mut out = raw.clone();
    out.insert("version".into(), json!(version));
    if let Some(ui) = ui {
        out.insert("ui".into(), Value::Object(ui));
    }
    out
}

fn v1_to_v2(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut ui = ui_of(raw);
    ui.entry("accent").or_insert(json!(OLD_DEFAULT_ACCENT));
    ui.entry("font").or_insert(json!(OLD_DEFAULT_FONT));
    ui.insert("preset_id".into(), json!(""));
    let theme = ui.get("theme").cloned().unwrap_or(json!("dark"));
    ui.insert(
        "theme_id".into(),
        if theme.is_string() {
            theme
        } else {
            json!("dark")
        },
    );
    if ui
        .get("colors")
        .and_then(Value::as_object)
        .is_some_and(|c| !c.is_empty())
    {
        let mut values = Map::new();
        for k in [
            "theme",
            "accent",
            "colors",
            "density",
            "radius",
            "font",
            "glass_intensity",
        ] {
            if let Some(v) = ui.get(k) {
                values.insert(k.into(), v.clone());
            }
        }
        ui.insert(
            "themes".into(),
            json!([{"id": MY_THEME_ID, "name": MY_THEME_NAME, "values": values}]),
        );
        ui.insert("theme_id".into(), json!(MY_THEME_ID));
    }
    next(raw, 2, Some(ui))
}

fn v2_to_v3(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut ui = ui_of(raw);
    if ui.get("hero_particles") == Some(&Value::Bool(false)) {
        ui.entry("ambient_particles").or_insert(json!("off"));
    }
    next(raw, 3, Some(ui))
}

fn v6_to_v7(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut ui = ui_of(raw);
    for key in RETIRED {
        ui.shift_remove(*key);
    }
    for group in ["themes", "presets"] {
        if let Some(Value::Array(records)) = ui.get(group).cloned() {
            let cleaned: Vec<Value> = records
                .into_iter()
                .map(|r| match &r {
                    Value::Object(m) if m.get("values").is_some_and(Value::is_object) => {
                        let mut m = m.clone();
                        let values: Map<String, Value> = m["values"]
                            .as_object()
                            .unwrap()
                            .iter()
                            .filter(|(k, _)| !RETIRED.contains(&k.as_str()))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        m.insert("values".into(), Value::Object(values));
                        Value::Object(m)
                    }
                    _ => r,
                })
                .collect();
            ui.insert(group.into(), Value::Array(cleaned));
        }
    }
    next(raw, 7, Some(ui))
}

/// Every step, by the version it upgrades from.
pub fn step(version: i64, raw: &Map<String, Value>) -> Option<Map<String, Value>> {
    Some(match version {
        1 => v1_to_v2(raw),
        2 => v2_to_v3(raw),
        3 => next(raw, 4, None),
        4 => next(raw, 5, None),
        5 => next(raw, 6, None),
        6 => v6_to_v7(raw),
        _ => return None,
    })
}

/// `None` when nothing changed (Python returns `raw` itself), so the caller knows whether to save. Newer files are
/// left alone.
pub fn migrate(raw: &Map<String, Value>) -> Option<Map<String, Value>> {
    let mut version = match raw.get("version") {
        None => 1,
        Some(Value::Number(n)) if n.is_i64() && n.as_i64().unwrap() >= 1 => n.as_i64().unwrap(),
        Some(Value::Number(n)) if n.is_u64() && n.as_i64().is_none() => i64::MAX, // larger than any step
        _ => 1,
    };
    let mut out: Option<Map<String, Value>> = None;
    while let Some(next) = step(version, out.as_ref().unwrap_or(raw)) {
        out = Some(next);
        version += 1;
    }
    out
}
