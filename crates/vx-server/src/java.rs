//! The Java major a server runs on. The version's own answer wins; the table is only for when that JSON cannot be had.
//! Finding and installing the runtime is vx-game's JavaManager, used as it is.

use serde_json::Value;
use vx_core::tasks::Task;
use vx_core::VxResult;
use vx_game::launch::java::JavaManager;

/// Java for a Minecraft version when its metadata is missing: 1.0-1.16 Java 8, 1.17 Java 16, 1.18-1.20.4 Java 17,
/// 1.20.5 and later Java 21. Year-style versions (26.1 and up) take Java 25.
pub fn fallback_major(mc: &str) -> i64 {
    let key = crate::sources::version_key(mc);
    let first = key.first().copied().unwrap_or(0);
    let minor = key.get(1).copied().unwrap_or(0);
    let patch = key.get(2).copied().unwrap_or(0);
    if first >= 2 {
        return 25;
    }
    match minor {
        0..=16 => 8,
        17 => 16,
        18 | 19 => 17,
        20 if patch < 5 => 17,
        _ => 21,
    }
}

/// The major from the version JSON (`javaVersion`), else the table.
pub fn required_major(mc: &str, meta: &Value) -> i64 {
    crate::sources::vanilla::java_major(meta).unwrap_or_else(|| fallback_major(mc))
}

/// Makes sure a runtime of the right major exists (installing it if needed) and returns that major.
pub fn ensure(java: &JavaManager, mc: &str, meta: &Value, task: &Task) -> VxResult<i64> {
    let major = required_major(mc, meta);
    java.ensure(major, meta, Some(task), (0.6, 0.9))?;
    Ok(major)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn table_follows_the_release_history() {
        assert_eq!(fallback_major("1.7.10"), 8);
        assert_eq!(fallback_major("1.16.5"), 8);
        assert_eq!(fallback_major("1.17.1"), 16);
        assert_eq!(fallback_major("1.18.2"), 17);
        assert_eq!(fallback_major("1.20.1"), 17);
        assert_eq!(fallback_major("1.20.4"), 17);
        assert_eq!(fallback_major("1.20.5"), 21);
        assert_eq!(fallback_major("1.21"), 21);
        assert_eq!(fallback_major("1.21.4"), 21);
        assert_eq!(fallback_major("26.1"), 25);
    }

    #[test]
    fn the_version_json_beats_the_table() {
        let meta = json!({"javaVersion": {"majorVersion": 17}});
        assert_eq!(required_major("1.21.4", &meta), 17);
        assert_eq!(required_major("1.21.4", &json!({})), 21);
        assert_eq!(
            required_major("1.16.5", &json!({"javaVersion": {"majorVersion": 0}})),
            8
        );
    }
}
