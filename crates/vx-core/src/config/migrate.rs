//! Settings file upgrades (core/config_migrate.py). Each step takes the raw object of one version and returns the next.

use serde_json::{json, Map, Value};

pub const CONFIG_VERSION: i64 = 9;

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
