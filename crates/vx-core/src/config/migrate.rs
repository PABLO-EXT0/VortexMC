//! Settings file upgrades (core/config_migrate.py). Each step takes the raw object of one version and returns the next.

use serde_json::{json, Map, Value};

pub const CONFIG_VERSION: i64 = 10;

/// `{**raw, "version": v}`: existing keys keep their place.
fn next(raw: &Map<String, Value>, version: i64) -> Map<String, Value> {
    let mut out = raw.clone();
    out.insert("version".into(), json!(version));
    out
}

/// Each step bumps the version. The current schema supplies new defaults and drops retired keys on load.
pub fn step(version: i64, raw: &Map<String, Value>) -> Option<Map<String, Value>> {
    (1..CONFIG_VERSION).contains(&version).then(|| {
        let mut out = next(raw, version + 1);
        if version == 8 {
            match_accent_on_by_default(&mut out);
        }
        if version == 9 {
            dimming_on_new_scale(&mut out);
        }
        out
    })
}

/// v9: "Match accent to wallpaper" defaults to on. Files from v8 hold the old default `false`, which cannot be told
/// apart from a deliberate choice, so they switch on once. Changes made after this upgrade are kept as saved.
fn match_accent_on_by_default(out: &mut Map<String, Value>) {
    if let Some(Value::Object(appearance)) = out.get_mut("appearance") {
        appearance.insert("wallpaper_match_accent".into(), json!(true));
    }
}

/// v10: background dimming runs 0 to 100 now, and 0 is off. The old setting hid dimming at 50 and below, and at
/// 100 it reached 50% black. `dimming_v10` maps each old value to the new one that looks the same, so a screen
/// does not change on update.
fn dimming_on_new_scale(out: &mut Map<String, Value>) {
    if let Some(Value::Object(appearance)) = out.get_mut("appearance") {
        if let Some(old) = appearance.get("wallpaper_dimming").and_then(Value::as_i64) {
            appearance.insert("wallpaper_dimming".into(), json!(dimming_v10(old)));
        }
    }
}

/// The v10 value that gives the same darkening as the old `wallpaper_dimming` value: the old alpha is
/// `min((old - 50) / 100, 0.5)` and the new one is `new / 100 * 0.75`.
pub fn dimming_v10(old: i64) -> i64 {
    if old <= 50 {
        return 0;
    }
    let alpha = (old.saturating_sub(50) as f64 / 100.0).min(0.5);
    (alpha / 0.75 * 100.0).round() as i64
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimming_keeps_the_same_darkening_after_the_upgrade() {
        assert_eq!(dimming_v10(35), 0, "the old default was not drawn at all");
        assert_eq!(dimming_v10(50), 0);
        assert_eq!(dimming_v10(70), 27);
        assert_eq!(
            dimming_v10(100),
            67,
            "the old maximum, 50% black, is capped"
        );
        // The new alpha is new / 100 * 0.75, which must match the old alpha.
        let old_alpha = (70 - 50) as f64 / 100.0;
        let new_alpha = dimming_v10(70) as f64 / 100.0 * 0.75;
        assert!((old_alpha - new_alpha).abs() < 0.005);
    }

    #[test]
    fn version_9_files_get_the_new_dimming_scale() {
        let raw = json!({"version": 9, "appearance": {"wallpaper_dimming": 70, "glass": 72}});
        let out = migrate(raw.as_object().unwrap()).unwrap();
        assert_eq!(out["version"], CONFIG_VERSION);
        assert_eq!(out["appearance"]["wallpaper_dimming"], 27);
        assert_eq!(out["appearance"]["glass"], 72);
    }
}
