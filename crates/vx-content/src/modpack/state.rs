//! modpack_state.py: what a modpack installed into an instance, and what an update would change. The record lives at
//! `<game dir>/.vortex/modpack.json` (inside the game folder so one Undo restores it with the mods): the pack's source,
//! version, and the checksum of every file and override it wrote. An update compares it with the new pack so it never
//! overwrites what the player changed, never brings back what they removed, and only deletes files still exactly as
//! the pack left them.

use super::prune::{dropped_overrides, kept_entries};
use crate::content::store::{on_disk, with_disabled};
use serde_json::{json, Map, Value};
use std::path::Path;
use vx_core::fsutil::{inside, read_json, write_json};
use vx_core::security::hash_file;
use vx_core::{VxError, VxResult};

pub const RECORD: &str = ".vortex/modpack.json";
const SOURCES: [&str; 2] = ["modrinth", "curseforge"];

pub fn read_record(game: &Path) -> Option<Value> {
    read_json(&game.join(RECORD)).filter(|d| d.get("files").is_some_and(Value::is_object))
}

pub fn write_record(
    game: &Path,
    pack: &Value,
    origin: &Value,
    items: &[Value],
    overrides: &[Value],
    chosen: &std::collections::HashSet<String>,
    loader_version: &str,
) -> VxResult<()> {
    let mut files = Map::new();
    for i in items {
        let p = i["path"].as_str().unwrap_or("");
        files.insert(
            p.into(),
            json!({"sha1": i["file"]["sha1"], "source": i["source"], "project_id": i["project_id"],
            "optional": chosen.contains(p) && i["optional"] == true}),
        );
    }
    let mut ov = Map::new();
    for o in overrides {
        ov.insert(o["path"].as_str().unwrap_or("").into(), o["sha1"].clone());
    }
    let od = |k: &str| {
        origin
            .get(k)
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| json!(if k == "source" { "file" } else { "" }))
    };
    write_json(
        &game.join(RECORD),
        &json!({"version": 1, "format": pack["format"], "name": pack["name"], "pack_version": pack["version"], "installed": vx_core::now(),
        "source": od("source"), "project_id": od("project_id"), "version_id": od("version_id"), "mc_version": pack["mc_version"], "loader": pack["loader"],
        "loader_version": loader_version, "files": files, "overrides": ov}),
        false,
    )
}

/// What the UI may show about an installed pack.
pub fn view(record: Option<&Value>) -> Value {
    let Some(r) = record else { return Value::Null };
    let s = |k: &str| match r.get(k) {
        Some(Value::String(s)) => json!(s),
        _ => json!(""),
    };
    json!({"name": s("name"), "version": s("pack_version"), "format": s("format"), "source": r.get("source").cloned().unwrap_or(json!("file")),
        "project_id": s("project_id"), "version_id": s("version_id"), "installed": r.get("installed").cloned().unwrap_or(Value::Null),
        "files": r["files"].as_object().map_or(0, Map::len),
        "can_update": r["source"].as_str().is_some_and(|s| SOURCES.contains(&s)) && r["project_id"].as_str().is_some_and(|p| !p.is_empty())})
}

pub(super) fn sha1_on_disk(game: &Path, path: &str) -> VxResult<Option<String>> {
    let plain = inside(game, path)?;
    for f in [plain.clone(), with_disabled(&plain)] {
        if f.is_file() {
            return Ok(hash_file(&f, "sha1").ok());
        }
    }
    Ok(None)
}

/// Decide, file by file, what an update to `items`/`overrides` does. Nothing is touched.
/// Returns `{items, install, remove, write, removed_by_player, kept_changed, kept_overrides, remove_overrides,
/// keep_overrides}`. `keep_overrides` are `{path, sha1}` entries the new record must keep.
pub fn plan_update(
    old: &Value,
    items: &[Value],
    overrides: &[Value],
    game: &Path,
) -> VxResult<Value> {
    let empty = Map::new();
    let old_files = old
        .get("files")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let new_paths: std::collections::HashSet<&str> =
        items.iter().filter_map(|i| i["path"].as_str()).collect();
    let key_of = |e: &Value| (e["source"].clone(), e["project_id"].clone());
    let chosen_keys: Vec<(Value, Value)> = old_files
        .values()
        .filter(|e| {
            e["optional"] == true && e["project_id"].as_str().is_some_and(|s| !s.is_empty())
        })
        .map(key_of)
        .collect();
    let chosen_paths: std::collections::HashSet<&str> = old_files
        .iter()
        .filter(|(_, e)| e["optional"] == true)
        .map(|(p, _)| p.as_str())
        .collect();
    let (mut install, mut included, mut claimed, mut removed_by_player) = (
        vec![],
        vec![],
        std::collections::HashSet::<String>::new(),
        0u64,
    );
    for i in items {
        let path = i["path"].as_str().unwrap_or("");
        let key = i["project_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(|_| (i["source"].clone(), i["project_id"].clone()));
        if i["optional"] == true
            && !chosen_paths.contains(path)
            && !key.as_ref().is_some_and(|k| chosen_keys.contains(k))
        {
            continue; // an optional file the player did not pick the first time
        }
        included.push(i.clone());
        let (mut prev, mut replaces) = (old_files.get(path), None::<String>);
        if prev.is_none() {
            if let Some(key) = &key {
                // same project under a new file name (version in the name): replace the old file
                let gone = old_files
                    .iter()
                    .find(|(p, e)| {
                        !new_paths.contains(p.as_str())
                            && !claimed.contains(*p)
                            && &key_of(e) == key
                    })
                    .map(|(p, _)| p.clone());
                if let Some(g) = gone {
                    claimed.insert(g.clone());
                    prev = old_files.get(&g);
                    replaces = Some(g);
                }
            }
        }
        if let Some(p) = prev {
            if on_disk(game, replaces.as_deref().unwrap_or(path))?.is_none() {
                removed_by_player += 1; // the player took it out: an update does not put it back
                continue;
            }
            if replaces.is_none() && p["sha1"] == i["file"]["sha1"] {
                continue; // same build as before
            }
        }
        // a file in both versions that the player changed by hand: the update still replaces it (the preview says so)
        let player_edited = prev.is_some()
            && replaces.is_none()
            && sha1_on_disk(game, path)?
                .is_some_and(|d| Some(d.as_str()) != prev.and_then(|p| p["sha1"].as_str()));
        let mut it = i.clone();
        it["action"] = json!(if prev.is_some() { "replace" } else { "install" });
        it["replaces"] = replaces.map_or(Value::Null, Value::from);
        it["player_edited"] = json!(player_edited);
        install.push(it);
    }
    let (mut remove, mut kept_changed, mut kept_paths) = (vec![], 0u64, vec![]);
    for (path, e) in old_files {
        if new_paths.contains(path.as_str())
            || claimed.contains(path)
            || on_disk(game, path)?.is_none()
        {
            continue;
        }
        if sha1_on_disk(game, path)?.as_deref() == e["sha1"].as_str() {
            remove.push(path.clone());
        } else {
            kept_changed += 1; // edited or swapped by hand: leave it
            kept_paths.push(path.clone());
        }
    }
    let old_ov = old
        .get("overrides")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let (mut write, mut kept_overrides) = (vec![], 0u64);
    for o in overrides {
        let (path, sha) = (o["path"].as_str().unwrap_or(""), &o["sha1"]);
        let target = inside(game, path)?;
        if target.is_file() {
            let disk = hash_file(&target, "sha1").map_err(|e| VxError::fs(e.to_string()))?;
            if sha.as_str() == Some(&disk) {
                continue;
            }
            if old_ov.get(path).and_then(Value::as_str) != Some(&disk) {
                kept_overrides += 1; // the player changed this file (or it was theirs): keep it
                kept_paths.push(path.to_string());
                continue;
            }
        } else if old_ov.get(path) == Some(sha) {
            continue; // unchanged in the pack and removed by the player
        }
        write.push(o.clone());
    }
    // overrides the new version no longer ships: removed when untouched, kept (and recorded) when the player edited them
    let new_ov_paths: std::collections::HashSet<&str> = overrides
        .iter()
        .filter_map(|o| o["path"].as_str())
        .collect();
    let dropped = dropped_overrides(old_ov, &new_ov_paths, game)?;
    kept_overrides += dropped.keep.len() as u64;
    kept_paths.extend(dropped.keep.iter().map(|(p, _)| p.clone()));
    Ok(
        json!({"items": included, "install": install, "remove": remove, "write": write, "removed_by_player": removed_by_player,
        "kept_changed": kept_changed, "kept_overrides": kept_overrides, "remove_overrides": dropped.remove,
        "keep_overrides": kept_entries(&dropped.keep), "kept_paths": kept_paths}),
    )
}

/// How many names a preview lists per group; the counts are always complete.
pub const PREVIEW_LIST_CAP: usize = 50;

fn plural_mods(n: usize) -> String {
    format!("{n} {}", if n == 1 { "mod" } else { "mods" })
}

/// The file name a preview shows for a planned item: its title when it has one, else the file name.
fn item_name(i: &Value) -> String {
    match i["title"].as_str().filter(|t| !t.is_empty()) {
        Some(t) => t.to_string(),
        None => i["path"]
            .as_str()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string(),
    }
}

/// The preview of a `plan_update` result, shown before an update is confirmed. Pure: nothing is read or written.
/// Returns `{updated, added, removed, kept_edits, overwritten_edits, left_behind, line, details}`, where `details`
/// has `updated`, `added`, `removed` and `kept` (each at most `PREVIEW_LIST_CAP` names). `removed` covers the mods and
/// the pack's own files the update deletes, as the update's own summary does.
pub fn summarize(plan: &Value) -> Value {
    let arr = |k: &str| plan[k].as_array().cloned().unwrap_or_default();
    let install = arr("install");
    let updated: Vec<&Value> = install
        .iter()
        .filter(|i| i["action"] == "replace")
        .collect();
    let added: Vec<&Value> = install
        .iter()
        .filter(|i| i["action"] == "install")
        .collect();
    let overwritten = install
        .iter()
        .filter(|i| i["player_edited"] == true)
        .count();
    let removed: Vec<String> = arr("remove")
        .iter()
        .chain(arr("remove_overrides").iter())
        .filter_map(Value::as_str)
        .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
        .collect();
    let kept: Vec<String> = arr("kept_paths")
        .iter()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    let kept_edits = kept.len();
    let left_behind = plan["removed_by_player"].as_u64().unwrap_or(0);
    let mut line = format!(
        "{} updated, {} added, {} removed",
        plural_mods(updated.len()),
        added.len(),
        removed.len()
    );
    if kept_edits > 0 {
        line += &format!(", {kept_edits} of your edits kept");
    }
    if overwritten > 0 {
        line += &format!(", {overwritten} of your edits will be replaced");
    }
    let names = |v: &[&Value]| -> Vec<String> {
        v.iter()
            .take(PREVIEW_LIST_CAP)
            .map(|i| item_name(i))
            .collect()
    };
    let cap = |v: Vec<String>| -> Vec<String> { v.into_iter().take(PREVIEW_LIST_CAP).collect() };
    json!({"updated": updated.len(), "added": added.len(), "removed": removed.len(), "kept_edits": kept_edits,
        "overwritten_edits": overwritten, "left_behind": left_behind, "line": line,
        "details": {"updated": names(&updated), "added": names(&added), "removed": cap(removed), "kept": cap(kept)}})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, action: &str, edited: bool) -> Value {
        json!({"path": path, "title": path, "action": action, "replaces": null, "player_edited": edited})
    }

    #[test]
    fn summary_counts_and_line_follow_the_plan() {
        let plan = json!({
            "install": [entry("mods/a.jar", "replace", false), entry("mods/b.jar", "replace", true),
                        entry("mods/c.jar", "install", false)],
            "remove": ["mods/old.jar"], "remove_overrides": ["config/x.toml"],
            "kept_paths": ["config/c.toml", "mods/edited.jar"], "removed_by_player": 2,
        });
        let s = summarize(&plan);
        assert_eq!(
            (
                s["updated"].as_u64(),
                s["added"].as_u64(),
                s["removed"].as_u64()
            ),
            (Some(2), Some(1), Some(2))
        );
        assert_eq!(
            (s["kept_edits"].as_u64(), s["overwritten_edits"].as_u64()),
            (Some(2), Some(1))
        );
        assert_eq!(s["left_behind"].as_u64(), Some(2));
        assert_eq!(
            s["line"],
            "2 mods updated, 1 added, 2 removed, 2 of your edits kept, 1 of your edits will be replaced"
        );
        assert_eq!(s["details"]["updated"], json!(["mods/a.jar", "mods/b.jar"]));
        assert_eq!(s["details"]["added"], json!(["mods/c.jar"]));
        assert_eq!(s["details"]["removed"], json!(["old.jar", "x.toml"]));
        assert_eq!(
            s["details"]["kept"],
            json!(["config/c.toml", "mods/edited.jar"])
        );
    }

    #[test]
    fn summary_of_an_empty_plan_says_nothing_changes() {
        let s = summarize(&json!({"install": [], "remove": [], "kept_paths": []}));
        assert_eq!(s["line"], "0 mods updated, 0 added, 0 removed");
        assert_eq!(s["left_behind"].as_u64(), Some(0));
    }

    #[test]
    fn singular_mod_and_lists_are_capped() {
        let many: Vec<Value> = (0..60)
            .map(|n| entry(&format!("mods/m{n}.jar"), "install", false))
            .collect();
        let s = summarize(&json!({"install": many, "remove": [], "kept_paths": []}));
        assert_eq!(s["added"].as_u64(), Some(60));
        assert_eq!(
            s["details"]["added"].as_array().unwrap().len(),
            PREVIEW_LIST_CAP
        );
        assert_eq!(s["details"]["added"][0], "mods/m0.jar");
        let one = summarize(&json!({"install": [entry("mods/a.jar", "replace", false)]}));
        assert_eq!(one["line"], "1 mod updated, 0 added, 0 removed");
    }
}
