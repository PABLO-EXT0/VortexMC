//! What a native build can be asked to do: its profile, and whether to try mods made for another Horizon
//! (horizon_profiles.py). Pure: everything a page may choose is a name from a short list, never a flag, path or commit.

use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;
use vx_core::{VxError, VxResult};

pub const PROFILES: &[&str] = &["performance", "dev", "release"];
pub const DEFAULT_PROFILE: &str = "performance";
pub const STRATEGIES: &[&str] = &["", "newest", "base", "pin"];
static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{7,40}$").unwrap());
pub const DEV_OPT: &str = "profile.fast.package.horizon-client.opt-level=0";
/// one build, then at most two without the mods that stopped it
pub const MAX_TRIES: usize = 3;
pub const OTHER_VERSION: &str = "other_version";
pub const STOPPED: &str = "stopped";

/// A profile id, or "" when it is not one. Old records name the Cargo profile, so `fast` reads as performance.
pub fn clean_profile(value: &Value) -> String {
    match value.as_str() {
        Some("fast") => "performance".into(),
        Some(v) if PROFILES.contains(&v) => v.into(),
        _ => String::new(),
    }
}

/// (the Cargo profile folder, extra `--config` arguments). Fixed strings only.
pub fn cargo_for(profile: &str, has_fast: bool) -> (&'static str, Vec<String>) {
    if !has_fast || profile == "release" {
        return ("release", vec![]);
    }
    if profile == "dev" {
        return ("fast", vec!["--config".into(), DEV_OPT.into()]);
    }
    ("fast", vec![])
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// "" = the instance's saved choice
    pub profile: String,
    pub strategy: String,
    pub isolate: bool,
    /// only with strategy "pin"
    pub commit: String,
}

impl Options {
    /// From the bridge. Unknown keys or values are refused, not ignored.
    pub fn read(data: &Value) -> VxResult<Options> {
        let d = match data {
            Value::Null => return Ok(Options::default()),
            Value::Object(d) if d.keys().all(|k| ["profile", "strategy", "isolate", "commit"].contains(&k.as_str())) => d,
            _ => return Err(VxError::validation(
                "Build options are a profile, a strategy and whether to leave out mods that stop the build",
            )),
        };
        let empty = json!("");
        let profile = d.get("profile").unwrap_or(&empty);
        let known_profile = profile.as_str().is_some_and(|p| PROFILES.contains(&p));
        if *profile != "" && !known_profile {
            return Err(VxError::validation(format!(
                "Unknown build profile. Use one of: {}",
                PROFILES.join(", ")
            )));
        }
        let strategy = d.get("strategy").unwrap_or(&empty);
        let Some(strategy) = strategy.as_str().filter(|s| STRATEGIES.contains(s)) else {
            return Err(VxError::validation(
                "Unknown strategy for mods made for other Horizon versions",
            ));
        };
        let isolate = match d.get("isolate") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return Err(VxError::validation("isolate must be true or false")),
        };
        let commit = d.get("commit").unwrap_or(&empty);
        if strategy == "pin" {
            if !commit.as_str().is_some_and(|c| HEX.is_match(c)) {
                return Err(VxError::validation(
                    "Name the commit to build on (7 to 40 hex characters)",
                ));
            }
        } else if *commit != "" {
            return Err(VxError::validation(
                "A commit goes only with the pin strategy",
            ));
        }
        Ok(Options {
            profile: profile.as_str().unwrap_or("").into(),
            strategy: strategy.into(),
            isolate,
            commit: commit.as_str().unwrap_or("").into(),
        })
    }

    pub fn with_profile(&self, saved: &Value) -> Options {
        let p = if !self.profile.is_empty() {
            self.profile.clone()
        } else {
            match clean_profile(saved) {
                s if s.is_empty() => DEFAULT_PROFILE.into(),
                s => s,
            }
        };
        Options {
            profile: p,
            ..self.clone()
        }
    }
}

/// Does a failure name this mod by where its files sit while building (`incoming/<id>/`, `mixins/<id>/`)?
fn named(text: &str, mod_id: &str) -> bool {
    // (?![A-Za-z0-9_]) in Python: after the id, a separator, the end, or a character that is not a word character
    let re = Regex::new(&format!(
        r"(?:incoming|mixins|mods)[/\\]{}",
        regex::escape(mod_id)
    ))
    .unwrap();
    let found = re
        .find_iter(text)
        .any(|m| match text[m.end()..].chars().next() {
            None => true,
            Some(c) => c == '/' || c == '\\' || !(c.is_ascii_alphanumeric() || c == '_'),
        });
    found
}

/// Which mods to leave out after a failed build: [{id, reason}]. Mods the failure names by path first; with none
/// named, the ones built on a commit other than their own. Never every mod.
pub fn culprits(text: &str, mods: &[Value], foreign: &HashSet<String>) -> Vec<Value> {
    let ids: Vec<String> = mods.iter().map(|m| crate::pystr(&m["id"])).collect();
    let mut chosen: Vec<(String, &str)> = ids
        .iter()
        .filter(|i| named(text, i))
        .map(|i| {
            (
                i.clone(),
                if foreign.contains(i) {
                    OTHER_VERSION
                } else {
                    STOPPED
                },
            )
        })
        .collect();
    if chosen.is_empty() {
        chosen = ids
            .iter()
            .filter(|i| foreign.contains(*i))
            .map(|i| (i.clone(), OTHER_VERSION))
            .collect();
    }
    if chosen.len() >= ids.len() {
        return vec![];
    }
    chosen
        .into_iter()
        .map(|(i, r)| json!({"id": i, "reason": r}))
        .collect()
}
