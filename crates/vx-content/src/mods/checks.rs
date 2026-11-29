//! services/mod_checks.py: problems with the mods in one instance. Only one kind is reported: the same mod installed
//! twice. Dependency, conflict and loader checks are left out on purpose (version ranges need the versions).

use super::meta::pick;
use crate::content::types::loader_pref;
use serde_json::{json, Value};

/// `mods`: scan results (path, title, enabled, variants, mtime). Only turned-on mods are checked.
pub fn analyze(mods: &[Value], loader: &str) -> Vec<Value> {
    let accepted = loader_pref(loader);
    let mut by_id: Vec<(String, Vec<&Value>)> = vec![];
    for m in mods {
        if m["enabled"] != true || !m["error"].is_null() {
            continue;
        }
        if let Some(meta) = pick(&m["variants"], &accepted) {
            let id = meta["id"].as_str().unwrap_or("").to_string();
            match by_id.iter_mut().find(|(k, _)| *k == id) {
                Some((_, g)) => g.push(m),
                None => by_id.push((id, vec![m])),
            }
        }
    }
    let mut out = vec![];
    for (mod_id, mut group) in by_id {
        if group.len() > 1 {
            group.sort_by(|a, b| {
                a["mtime"]
                    .as_f64()
                    .partial_cmp(&b["mtime"].as_f64())
                    .unwrap()
            });
            let names: Vec<String> = group
                .iter()
                .take(3)
                .map(|x| {
                    format!(
                        "{} {}",
                        x["title"].as_str().unwrap_or(""),
                        x["version"].as_str().unwrap_or("")
                    )
                    .trim()
                    .to_string()
                })
                .collect();
            out.push(json!({"level": "warning", "code": "duplicate", "basis": "declared", "paths": group.iter().map(|x| x["path"].clone()).collect::<Vec<_>>(),
                "message": format!("{} are the same mod ({mod_id}), so the game may refuse to start.", names.join(" and ")),
                "fix": {"type": "disable", "path": group[0]["path"]}}));
        }
    }
    for (n, f) in out.iter_mut().enumerate() {
        f["id"] = json!(n)
    }
    out
}
