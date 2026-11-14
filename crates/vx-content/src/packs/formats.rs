//! services/pack_formats.py: which pack format a Minecraft version reads, and whether a pack's declared formats fit it.
//! The client jar's own `version.json` (`pack_version`) is the first source; the table only answers when the jar is not
//! there yet. A version found in neither gives None, and None is silent.

use super::meta::Declared;
use crate::world_facts::version_key;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use vx_core::security::{open_jar, read_member, MAX_JAR_BYTES};
use vx_core::VxResult;

pub const MAX_VERSION_JSON: u64 = 256 * 1024;
pub const FIRST_MINOR_FORMAT: i64 = 65;
pub const FIRST_RANGE_FORMAT: i64 = 18;

type V = (u64, u64, u64);
const TABLE: [(V, V, i64); 26] = [
    ((1, 6, 1), (1, 8, 9), 1),
    ((1, 9, 0), (1, 10, 2), 2),
    ((1, 11, 0), (1, 12, 2), 3),
    ((1, 13, 0), (1, 14, 4), 4),
    ((1, 15, 0), (1, 16, 1), 5),
    ((1, 16, 2), (1, 16, 5), 6),
    ((1, 17, 0), (1, 17, 1), 7),
    ((1, 18, 0), (1, 18, 2), 8),
    ((1, 19, 0), (1, 19, 2), 9),
    ((1, 19, 3), (1, 19, 3), 12),
    ((1, 19, 4), (1, 19, 4), 13),
    ((1, 20, 0), (1, 20, 1), 15),
    ((1, 20, 2), (1, 20, 2), 18),
    ((1, 20, 3), (1, 20, 4), 22),
    ((1, 20, 5), (1, 20, 6), 32),
    ((1, 21, 0), (1, 21, 1), 34),
    ((1, 21, 2), (1, 21, 3), 42),
    ((1, 21, 4), (1, 21, 4), 46),
    ((1, 21, 5), (1, 21, 5), 55),
    ((1, 21, 6), (1, 21, 6), 63),
    ((1, 21, 7), (1, 21, 8), 64),
    ((1, 21, 9), (1, 21, 10), 69),
    ((1, 21, 11), (1, 21, 11), 75),
    ((26, 1, 0), (26, 1, 2), 84),
    ((26, 2, 0), (26, 2, 99), 88),
    ((26, 3, 0), (26, 3, 99), 97),
];

pub fn format_of_version(mc: &str) -> Option<(i64, i64)> {
    let key = version_key(mc)?;
    TABLE
        .iter()
        .find(|(a, b, _)| *a <= key && key <= *b)
        .map(|(_, _, n)| (*n, if *n == 97 { 1 } else { 0 }))
}

/// Packs in options.txt are `file/<name>` since 1.13 and plain names before it.
pub fn uses_file_prefix(mc: &str) -> bool {
    version_key(mc).is_none_or(|k| k >= (1, 13, 0))
}

/// `pack_version` of the client's version.json: a number, {resource} or {resource_major, resource_minor}.
pub fn format_in_jar(jar: &Path) -> Option<(i64, i64)> {
    let mut z = open_jar(jar).ok()?;
    let data: Value =
        serde_json::from_slice(&read_member(&mut z, "version.json", MAX_VERSION_JSON).ok()?)
            .ok()?;
    let v = &data["pack_version"];
    if let Some(n) = v.as_i64() {
        return Some((n, 0));
    }
    if v.is_object() {
        for (major, minor) in [("resource_major", "resource_minor"), ("resource", "")] {
            if let Some(m) = v[major].as_i64() {
                let low = if minor.is_empty() {
                    Some(0)
                } else {
                    v[minor].as_i64()
                };
                return Some((m, low.unwrap_or(0)));
            }
        }
    }
    None
}

pub struct PackFormats {
    jar_of: Box<dyn Fn(&str) -> VxResult<PathBuf> + Send + Sync>,
    seen: Mutex<HashMap<(PathBuf, u64, u128), Option<(i64, i64)>>>,
}

impl PackFormats {
    pub fn new(jar_of: impl Fn(&str) -> VxResult<PathBuf> + Send + Sync + 'static) -> Self {
        Self {
            jar_of: Box::new(jar_of),
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn of(&self, mc: &str) -> Option<(i64, i64)> {
        let Ok(jar) = (self.jar_of)(mc) else {
            return format_of_version(mc);
        };
        let Ok(md) = std::fs::metadata(&jar) else {
            return format_of_version(mc);
        };
        if md.len() > MAX_JAR_BYTES {
            return format_of_version(mc);
        }
        let mtime = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let key = (jar.clone(), md.len(), mtime);
        let found = *self
            .seen
            .lock()
            .unwrap()
            .entry(key)
            .or_insert_with(|| format_in_jar(&jar));
        found.or_else(|| format_of_version(mc))
    }
}

/// ok | old (made for an older game) | new (made for a newer game) | unknown.
pub fn fit(declared: Option<&Declared>, current: Option<(i64, i64)>) -> &'static str {
    let (Some(d), Some(cur)) = (declared, current) else {
        return "unknown";
    };
    let Some((low, high)) = d.span(cur.0, FIRST_MINOR_FORMAT, FIRST_RANGE_FORMAT) else {
        return "unknown";
    };
    if cur < low {
        "new"
    } else if cur > high {
        "old"
    } else {
        "ok"
    }
}
