//! startup.js `reportStartup`: the same marks the webview build sends to `report_startup`
//! (first_paint, interactive, splash_ms, boot_ms, kind, splash), so `startup.json` and the log read the same.
//! "warm" means this install has started the UI before; the webview kept that in localStorage, here it is a file.

use serde_json::{json, Map, Value};
use std::path::Path;

pub struct Marks {
    /// ms from process start to the first frame on screen.
    pub first_paint: Option<u64>,
    /// ms when the UI was ready and visible (with the splash: when it let go).
    pub revealed_at: u64,
    pub ready_at: u64,
    pub splash_shown: bool,
    pub splash_ms: u64,
}

/// First call is `cold`, every later one `warm` (marker file next to the data).
pub fn kind(marker: &Path) -> &'static str {
    let warm = marker.exists();
    if !warm {
        let _ = std::fs::write(marker, b"1"); // no storage: always cold
    }
    if warm {
        "warm"
    } else {
        "cold"
    }
}

/// The argument of `report_startup`; null marks are left out like the JS filter does.
pub fn marks_value(m: &Marks, kind: &str) -> Value {
    let mut out = Map::new();
    if let Some(p) = m.first_paint {
        out.insert("first_paint".into(), json!(p));
    }
    out.insert(
        "interactive".into(),
        json!(if m.splash_shown {
            m.revealed_at
        } else {
            m.ready_at
        }),
    );
    out.insert(
        "splash_ms".into(),
        json!(if m.splash_shown { m.splash_ms } else { 0 }),
    );
    out.insert("boot_ms".into(), json!(m.ready_at));
    out.insert("kind".into(), json!(kind));
    out.insert("splash".into(), json!(m.splash_shown));
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_with_and_without_splash() {
        let m = Marks {
            first_paint: Some(80),
            revealed_at: 1900,
            ready_at: 1200,
            splash_shown: true,
            splash_ms: 1400,
        };
        assert_eq!(
            marks_value(&m, "cold"),
            json!({"first_paint": 80, "interactive": 1900, "splash_ms": 1400, "boot_ms": 1200, "kind": "cold", "splash": true})
        );
        let m = Marks {
            first_paint: None,
            revealed_at: 0,
            ready_at: 300,
            splash_shown: false,
            splash_ms: 999,
        };
        let v = marks_value(&m, "warm");
        assert_eq!(
            (
                v["interactive"].as_u64(),
                v["splash_ms"].as_u64(),
                v.get("first_paint")
            ),
            (Some(300), Some(0), None)
        );
    }

    #[test]
    fn cold_then_warm() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("ui_warm");
        assert_eq!((kind(&f), kind(&f), kind(&f)), ("cold", "warm", "warm"));
    }
}
