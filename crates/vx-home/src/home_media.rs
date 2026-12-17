//! The Home stats tiles (home_media.py).

use serde_json::{json, Value};

/// Totals over every instance. `mods_of` counts an instance's installed content; a failure there counts as none.
pub fn home_stats(instances: &[Value], mods_of: &dyn Fn(&Value) -> Option<i64>) -> Value {
    let int = |i: &Value, k: &str| {
        i[k].as_i64()
            .or_else(|| i[k].as_f64().map(|f| f as i64))
            .unwrap_or(0)
    };
    json!({"playtime_s": instances.iter().map(|i| int(i, "playtime_s")).sum::<i64>(),
        "instances": instances.len(),
        "launches": instances.iter().map(|i| int(i, "sessions")).sum::<i64>(),
        "mods": instances.iter().map(|i| mods_of(i).unwrap_or(0)).sum::<i64>()})
}
