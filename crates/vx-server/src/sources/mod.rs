//! Where each kind gets its server jar. Each vendor module has pure parsers for its JSON (tested on fixtures, no network)
//! and a thin `resolve`/`list` that fetches and calls them. Every host is on the vx-net allowlist.

pub mod fabric;
pub mod paper;
pub mod purpur;
pub mod vanilla;

use crate::kind::ServerKind;
use regex::Regex;
use serde_json::Value;
use std::cmp::Reverse;
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};
use vx_net::net::fetch_json;

static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9A-Za-z][0-9A-Za-z._-]{0,31}$").unwrap());

/// What to download for one server: the URL and whatever hash the vendor published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub kind: ServerKind,
    pub mc_version: String,
    /// Paper build id, Purpur build number, Fabric loader version; empty for Vanilla.
    pub build: String,
    pub url: String,
    pub size: Option<u64>,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub md5: Option<String>,
}

/// A version or build name that is safe to put in a URL path and a folder name.
pub fn token(what: &str, v: &str) -> VxResult<String> {
    if TOKEN.is_match(v) {
        Ok(v.to_string())
    } else {
        Err(VxError::validation(format!("That {what} is not valid")))
    }
}

/// "1.21.4" -> [1, 21, 4]. Non-numeric parts count as 0, so "1.14-pre5" sorts next to 1.14.
pub fn version_key(v: &str) -> Vec<u64> {
    v.split(['.', '-'])
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

/// Newest first, without repeats.
pub fn sort_desc(versions: &mut Vec<String>) {
    versions.sort_by_key(|v| Reverse(version_key(v)));
    versions.dedup();
}

/// A JSON id as a string, whether the vendor sent it as a number or a string.
pub fn id_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub fn get_json(url: &str) -> VxResult<Value> {
    fetch_json(url, None).map(|(v, _)| v)
}

/// The Minecraft versions a kind can host, newest first (Vanilla lists releases only).
pub fn list_versions(kind: ServerKind) -> VxResult<Vec<String>> {
    match kind {
        ServerKind::Vanilla => vanilla::list(&get_json(vanilla::MANIFEST_URL)?),
        ServerKind::Paper => paper::list(&get_json(paper::PROJECT_URL)?),
        ServerKind::Purpur => purpur::list(&get_json(purpur::PROJECT_URL)?),
        ServerKind::Fabric => fabric::game_list(&get_json(fabric::GAME_URL)?),
    }
}

/// The jar to download. `meta` is the Mojang version JSON for `mc` (only Vanilla reads it; others ignore it).
/// `build` pins a Paper build, a Purpur build or a Fabric loader version; None takes the latest stable one.
pub fn resolve(
    kind: ServerKind,
    mc: &str,
    build: Option<&str>,
    meta: &Value,
) -> VxResult<Resolved> {
    let mc = token("Minecraft version", mc)?;
    let build = match build {
        Some(b) => Some(token("build", b)?),
        None => None,
    };
    match kind {
        ServerKind::Vanilla => vanilla::resolve(&mc, meta),
        ServerKind::Paper => paper::resolve(&mc, build.as_deref()),
        ServerKind::Purpur => purpur::resolve(&mc, build.as_deref()),
        ServerKind::Fabric => fabric::resolve(&mc, build.as_deref()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_sort_newest_first() {
        let mut v = vec![
            "1.9".to_string(),
            "1.21.1".into(),
            "1.21".into(),
            "1.21.1".into(),
        ];
        sort_desc(&mut v);
        assert_eq!(v, ["1.21.1", "1.21", "1.9"]);
    }

    #[test]
    fn tokens_reject_paths_and_spaces() {
        assert!(token("x", "1.21.4").is_ok());
        assert!(token("x", "../1.21").is_err());
        assert!(token("x", "1.21 ").is_err());
        assert!(token("x", "").is_err());
    }

    #[test]
    fn numeric_and_text_ids_are_both_text() {
        assert_eq!(id_text(&serde_json::json!(2140)).as_deref(), Some("2140"));
        assert_eq!(id_text(&serde_json::json!("2140")).as_deref(), Some("2140"));
        assert_eq!(id_text(&serde_json::json!(null)), None);
    }
}
