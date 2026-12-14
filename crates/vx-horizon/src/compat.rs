//! Does an installed Horizon mod fit this game? Pure: facts in, a chip out (horizon_compat.py).

use serde_json::{json, Value};

pub const CONTENT_APIS: &[&str] = &["0.2"];
/// what a content mod may ask for; anything else means code VortexMC will not load
pub const CODE_FREE: &[&str] = &["registries"];

fn capability_text(c: &str) -> Option<&'static str> {
    (c == "registries")
        .then_some("May add blocks, items, mob effects and entity types to your worlds.")
}

/// What a mod declares it may do, as written: an unknown capability is shown raw rather than hidden.
pub fn capability_lines(caps: &Value) -> Vec<Value> {
    let Value::Array(a) = caps else { return vec![] };
    a.iter()
        .take(16)
        .map(|c| match c.as_str().and_then(capability_text) {
            Some(t) => json!(t),
            None => json!(crate::cutv(c, 60)),
        })
        .collect()
}

fn text(v: &Value) -> String {
    if vx_core::bridge::truthy(v) {
        crate::pystr(v)
    } else {
        String::new()
    }
}

/// {state: ok|warn|bad, text}. `game` is the instance's Minecraft version, `base_commit` the Horizon it sits on (may
/// be unknown), `mismatch` says this mod's pin disagrees with other mods turned on.
pub fn check(row: &Value, game: &str, base_commit: &str, mismatch: bool) -> Value {
    let chip = |state: &str, t: String| json!({"state": state, "text": t});
    let wanted = text(&row["game"]);
    if !wanted.is_empty() && !game.is_empty() && wanted != game {
        return chip("bad", format!("Made for {wanted}, this game is {game}"));
    }
    match row["kind"].as_str() {
        Some("native") => {
            if mismatch {
                return chip(
                    "bad",
                    format!(
                        "Pinned to {}, other mods need a different commit",
                        crate::cut(&crate::pystr(&row["horizon"]), 7)
                    ),
                );
            }
            if vx_core::bridge::truthy(&row["hooks"]) {
                return chip(
                    "ok",
                    format!(
                        "Builds on hook points {} or newer",
                        crate::pystr(&row["hooks"])
                    ),
                );
            }
            let commit = text(&row["horizon"]);
            if !base_commit.is_empty()
                && !commit.is_empty()
                && !commit.starts_with(base_commit)
                && !base_commit.starts_with(&commit)
            {
                return chip(
                    "ok",
                    format!(
                        "Pinned to {}, built from that source",
                        crate::cut(&commit, 7)
                    ),
                );
            }
            chip(
                "ok",
                if commit.is_empty() {
                    "Fits this game".into()
                } else {
                    format!("Pinned to {}", crate::cut(&commit, 7))
                },
            )
        }
        Some("content") => {
            let api = text(&row["api"]);
            let caps = row["capabilities"].as_array().cloned().unwrap_or_default();
            if caps.iter().any(|c| !CODE_FREE.iter().any(|f| c == f)) {
                return chip(
                    "bad",
                    "Holds code, which content mods can no longer run".into(),
                );
            }
            if row["wasm"] == true {
                return chip("warn", "Runs code in the game".into());
            }
            if !api.is_empty() && !CONTENT_APIS.contains(&api.as_str()) {
                return chip(
                    "warn",
                    format!(
                        "Written for mod API {api}, this game has {}",
                        CONTENT_APIS[CONTENT_APIS.len() - 1]
                    ),
                );
            }
            chip("ok", "Fits this game".into())
        }
        _ => chip("ok", "Fits this game".into()),
    }
}
