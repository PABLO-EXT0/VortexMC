//! Start-up timings reported by the page (startup_log.py): when it first painted, when it became usable, how long the
//! splash was up. Only these named numbers are kept (milliseconds since the window opened), the last 20 runs.

use serde_json::{json, Map, Value};
use std::path::Path;

pub const KEYS: [&str; 5] = [
    "first_paint",
    "interactive",
    "splash_ms",
    "boot_ms",
    "hero_ms",
];
pub const KEEP: usize = 20;

pub fn clean(marks: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(m) = marks.as_object() else {
        return out;
    };
    for key in KEYS {
        if let Some(v) = m
            .get(key)
            .and_then(Value::as_f64)
            .filter(|v| (0.0..=600_000.0).contains(v))
        {
            out.insert(key.into(), json!((v * 10.0).round() / 10.0));
        }
    }
    if matches!(m.get("kind").and_then(Value::as_str), Some("cold" | "warm")) {
        out.insert("kind".into(), m["kind"].clone());
    }
    if let Some(b) = m.get("splash").filter(|v| v.is_boolean()) {
        out.insert("splash".into(), b.clone());
    }
    out
}

pub fn record(path: &Path, marks: &Value) -> Value {
    let row = clean(marks);
    if row.is_empty() {
        return Value::Object(row);
    }
    tracing::info!(
        "Start-up: {}",
        row.iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let save = || -> std::io::Result<()> {
        let old: Vec<Value> = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut rows: Vec<Value> = old.into_iter().filter(Value::is_object).collect();
        let skip = rows.len().saturating_sub(KEEP - 1);
        rows.drain(..skip);
        rows.push(Value::Object(row.clone()));
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, Value::Array(rows).to_string())?;
        vx_core::fsutil::replace_file(&tmp, path)
    };
    if save().is_err() {
        tracing::debug!("Could not save start-up timings");
    }
    Value::Object(row)
}
