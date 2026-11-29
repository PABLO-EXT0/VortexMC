//! What a native build will be: which commit, which key, how long (horizon_build.py). Pure decisions, no tools run.
//!
//! Where Horizon's own launcher offers "Build anyway", VortexMC refuses and names the mods until the player picks a way
//! to try (`profiles` strategies). A mod with `hooks` builds on any Horizon whose hook points are new enough.

use crate::bundle::Native;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;
use vx_core::fsutil::read_json;
use vx_core::{VxError, VxResult};

pub const PREFIX: &str = "native-";
pub static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^native-[0-9a-f]{7}-[0-9a-f]{12}$").unwrap());
/// upstream's MIXINS_REV: for a bundle that names none
pub const MIXINS_DEFAULT: &str = "e8cd0aa38cffef49cb2e088ef716baa107148c02";
pub const HOOKS_FILE: &str = "crates/horizon-client/src/game/native_hooks.rs";
static HOOKS_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"pub\(crate\) const NATIVE_HOOKS_API: u32 = (\d+);").unwrap());
pub const RECORD: &str = "native-mods.json";
pub const GIB: u64 = 1024 * 1024 * 1024;
const FIRST_BUILD: ((i64, i64), u64) = ((20, 30), 6 * GIB);
const WINDOWS_TOOLS: u64 = (1.3 * GIB as f64) as u64;
const REBUILD: ((i64, i64), u64) = ((1, 4), 2 * GIB);
const UP_TO_DATE: ((i64, i64), u64) = ((0, 0), 0);

/// commit -> its committer date (GitHub's API, kept in commits.json)
pub type DateOf<'a> = &'a dyn Fn(&str) -> VxResult<String>;

pub fn commit_mismatch(message: String, details: Value) -> VxError {
    VxError::new("commit_mismatch", message).with_details(details)
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub commit: String,
    pub mixins: String,
    /// {id, version, sha256, path}
    pub mods: Vec<Value>,
    pub key: String,
    pub version: String,
    /// up_to_date | rebuild | first
    pub case: String,
    pub hooks: i64,
    pub crates: bool,
    pub estimate: Value,
    pub profile: String,
    /// "" | newest | base | pin, see `profiles`
    pub strategy: String,
    pub isolate: bool,
    /// {id, commit}: mods built on a commit other than their own pin
    pub foreign: Vec<Value>,
}

impl Plan {
    /// How the build was asked for. Part of the trust fingerprint: asking differently needs a new yes.
    pub fn tag(&self) -> String {
        format!("{}|{}|{}", self.profile, self.strategy, self.isolate as i32)
    }
}

/// Pinning mods by the commit they pin (insertion order kept). Mods with `hooks` follow the others.
pub fn groups(mods: &[Native]) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for m in mods.iter().filter(|m| m.hooks.is_none()) {
        match found.iter_mut().find(|(c, _)| *c == m.horizon) {
            Some((_, ids)) => ids.push(m.id.clone()),
            None => found.push((m.horizon.clone(), vec![m.id.clone()])),
        }
    }
    found
}

pub fn mismatch_details(found: &[(String, Vec<String>)]) -> Vec<Value> {
    let sorted: BTreeMap<&String, &Vec<String>> = found.iter().map(|(c, i)| (c, i)).collect();
    sorted
        .into_iter()
        .map(|(commit, ids)| {
            let mut ids = ids.clone();
            ids.sort();
            json!({"commit": crate::cut(commit, 7), "mods": ids})
        })
        .collect()
}

/// The one commit this set builds on. Pins that disagree raise `commit_mismatch` naming every mod and commit, unless
/// the player chose to try anyway: `newest` takes the latest-committed pin, `base` the Horizon the instance sits on.
pub fn resolve_commit(
    mods: &[Native],
    base_commit: &dyn Fn() -> VxResult<String>,
    strategy: &str,
    date_of: Option<DateOf>,
    pick: &str,
) -> VxResult<String> {
    if strategy == "base" {
        return base_commit();
    }
    let found = groups(mods);
    if strategy == "pin" {
        let chosen: Vec<&String> = found
            .iter()
            .map(|(c, _)| c)
            .filter(|c| !pick.is_empty() && c.starts_with(pick))
            .collect();
        if chosen.len() != 1 {
            return Err(VxError::error("That commit is not one the mods pin"));
        }
        return Ok(chosen[0].clone());
    }
    if found.len() > 1 {
        if let (true, Some(date_of)) = (strategy == "newest", date_of) {
            let mut best: Option<(String, String)> = None;
            for (c, _) in &found {
                let key = (date_of(c)?, c.clone());
                if best.as_ref().is_none_or(|b| key > *b) {
                    best = Some(key);
                }
            }
            return Ok(best.unwrap().1);
        }
        let details = mismatch_details(&found);
        let names = details
            .iter()
            .map(|g| {
                let mods: Vec<String> = g["mods"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(crate::pystr)
                    .collect();
                format!("{} ({})", mods.join(", "), crate::pystr(&g["commit"]))
            })
            .collect::<Vec<_>>()
            .join("; ");
        return Err(commit_mismatch(
            format!("These mods were made for different Horizon commits: {names}. Turn off all but one group, or try building anyway."),
            json!({"groups": details}),
        ));
    }
    match found.first() {
        Some((c, _)) => Ok(c.clone()),
        None => base_commit(),
    }
}

/// Mods that will be built on a commit that is not the one they were made for. Hook-point mods never pin, so never.
pub fn foreign_mods(mods: &[Native], commit: &str) -> Vec<Value> {
    mods.iter()
        .filter(|m| m.hooks.is_none() && m.horizon != commit)
        .map(|m| json!({"id": m.id, "commit": crate::cut(&m.horizon, 7)}))
        .collect()
}

/// The newest horizon-mixins the mods name: it stays compatible forward, so one tool applies them all.
pub fn resolve_mixins(
    mods: &[Native],
    committed: &dyn Fn(&str) -> VxResult<String>,
) -> VxResult<String> {
    let named: BTreeSet<&String> = mods.iter().map(|m| &m.mixins).collect();
    match named.len() {
        0 => Ok(MIXINS_DEFAULT.into()),
        1 => Ok(named.into_iter().next().unwrap().clone()),
        _ => {
            let mut best: Option<(String, String)> = None;
            for r in named {
                let key = (committed(r)?, r.clone());
                if best.as_ref().is_none_or(|b| key > *b) {
                    best = Some(key);
                }
            }
            Ok(best.unwrap().1)
        }
    }
}

/// Same commit, tool, Rust, profile and mod bytes means the same game. Mod order does not matter.
pub fn cache_key(
    commit: &str,
    mixins: &str,
    rust: &str,
    profile: &str,
    mods: &[(String, String)],
) -> String {
    let mut sorted = mods.to_vec();
    sorted.sort();
    // json.dumps(..., sort_keys=True)
    let data = json!({
        "commit": commit, "mixins": mixins,
        "mods": sorted.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "profile": profile, "rust": rust,
    });
    let text = vx_core::pyjson::dumps(&data, vx_core::pyjson::Style::Default);
    crate::cut(&hex::encode(Sha256::digest(text.as_bytes())), 12)
}

pub fn version_name(commit: &str, key: &str) -> String {
    format!("{PREFIX}{}-{key}", crate::cut(commit, 7))
}

pub fn hooks_in(text: &str) -> Option<i64> {
    HOOKS_LINE.captures(text).and_then(|c| c[1].parse().ok())
}

pub fn estimate(case: &str, windows: bool, have_rust: bool, have_target: bool, free: u64) -> Value {
    let base = match case {
        "up_to_date" => UP_TO_DATE,
        "rebuild" => REBUILD,
        _ => FIRST_BUILD,
    };
    let mut need = base.1;
    if case == "first" && have_target {
        need = REBUILD.1;
    } else if case == "first" && windows && !have_rust {
        need += WINDOWS_TOOLS;
    }
    let minutes = if case == "first" && have_target {
        (3, 10)
    } else {
        base.0
    };
    json!({"minutes_low": minutes.0, "minutes_high": minutes.1, "bytes": need, "free_bytes": free})
}

pub fn read_record(version_dir: &Path) -> Option<Value> {
    read_json(&version_dir.join(RECORD))
        .filter(|d| d.is_object() && version_dir.join(".installed").is_file())
}

/// A built game is current only for exactly these mods, by file hash. A mod the build left out counts as covered.
pub fn record_matches(record: Option<&Value>, mods: &[(String, String)]) -> bool {
    let Some(record) = record else { return false };
    let Some(built_mods) = record["mods"].as_array() else {
        return false;
    };
    let left = record["left_out"].as_array().cloned().unwrap_or_default();
    let mut built: Vec<(String, String)> = built_mods
        .iter()
        .chain(left.iter())
        .filter(|m| m.is_object())
        .map(|m| (crate::pystr(&m["id"]), crate::pystr(&m["sha256"])))
        .collect();
    built.sort();
    let mut want = mods.to_vec();
    want.sort();
    built == want
}

/// Downloaded packages of a Cargo.lock; workspace members have no source.
pub fn registry_packages(lock_text: &str) -> VxResult<BTreeSet<(String, String, String, String)>> {
    let data: toml::Table = lock_text.parse().map_err(|e: toml::de::Error| {
        VxError::error(format!("Cargo.lock is not readable: {}", e.message()))
    })?;
    let data = crate::bundle::from_toml(toml::Value::Table(data));
    Ok(data["package"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p.is_object() && vx_core::bridge::truthy(&p["source"]))
        .map(|p| {
            (
                crate::pystr(&p["name"]),
                crate::pystr(&p["version"]),
                crate::pystr(&p["source"]),
                crate::pystr(&p["checksum"]),
            )
        })
        .collect())
}

/// Horizon's own Cargo.lock is the allow list: a mod's crate may not bring a package the game does not already ship.
pub fn locked_crates_only(source_lock: &str, stage_lock: &str) -> VxResult<Vec<String>> {
    let src = registry_packages(source_lock)?;
    let mut extra: Vec<String> = registry_packages(stage_lock)?
        .difference(&src)
        .map(|(n, v, _, _)| format!("{n} {v}"))
        .collect();
    extra.sort();
    Ok(extra)
}
