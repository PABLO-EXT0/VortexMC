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
        let mut it = i.clone();
        it["action"] = json!(if prev.is_some() { "replace" } else { "install" });
        it["replaces"] = replaces.map_or(Value::Null, Value::from);
        install.push(it);
    }
    let (mut remove, mut kept_changed) = (vec![], 0u64);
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
    Ok(
        json!({"items": included, "install": install, "remove": remove, "write": write, "removed_by_player": removed_by_player,
        "kept_changed": kept_changed, "kept_overrides": kept_overrides, "remove_overrides": dropped.remove,
        "keep_overrides": kept_entries(&dropped.keep)}),
    )
}
