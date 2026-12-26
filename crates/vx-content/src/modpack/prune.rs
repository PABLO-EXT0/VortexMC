//! What a modpack update does with the override files the new version no longer ships. An override is a file the pack
//! wrote itself (under `overrides/`). When a new version drops one, it is removed, but only while it is still exactly
//! as the pack left it. A file the player edited is kept and stays in the record, so later updates still know it is
//! theirs. Removals go through `Change::save` first, so Undo in the history puts them back.

use super::state::sha1_on_disk;
use crate::content::snapshots::Change;
use crate::content::store::with_disabled;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::Path;
use vx_core::fsutil::inside;
use vx_core::{VxError, VxResult};

/// The decision for the old overrides that the new version does not ship.
#[derive(Default, Debug, PartialEq)]
pub struct Dropped {
    /// Still exactly as the pack wrote them: to be removed.
    pub remove: Vec<String>,
    /// Edited (or with no recorded checksum): kept on disk, with the checksum the pack wrote, so the record keeps them.
    pub keep: Vec<(String, Value)>,
}

/// Sort the old overrides that are missing from `new_paths`. A file already gone from disk needs nothing and is
/// simply not recorded any more. Nothing is touched here.
pub fn dropped_overrides(
    old_ov: &Map<String, Value>,
    new_paths: &HashSet<&str>,
    game: &Path,
) -> VxResult<Dropped> {
    let mut d = Dropped::default();
    for (path, sha) in old_ov {
        if new_paths.contains(path.as_str()) {
            continue;
        }
        let plain = inside(game, path)?;
        if !plain.is_file() && !with_disabled(&plain).is_file() {
            continue;
        }
        let untouched = match (sha.as_str(), sha1_on_disk(game, path)?) {
            (Some(recorded), Some(disk)) => recorded == disk,
            _ => false,
        };
        if untouched {
            d.remove.push(path.clone());
        } else {
            d.keep.push((path.clone(), sha.clone()));
        }
    }
    Ok(d)
}

/// Remove `paths` (the enabled and the turned-off copy), saving each one into `change` first so undo restores it.
/// A file that is still on disk after the delete is an error, so the caller rolls the whole update back.
pub fn remove_files(change: &mut Change, game: &Path, paths: &[String]) -> VxResult<()> {
    for path in paths {
        change.save(path)?;
        let plain = inside(game, path)?;
        for f in [plain.clone(), with_disabled(&plain)] {
            if let Err(e) = std::fs::remove_file(&f) {
                if f.exists() {
                    return Err(VxError::fs(format!("Could not remove {path}: {e}")));
                }
            }
        }
    }
    Ok(())
}

/// The record entries for kept overrides, in the shape `write_record` stores them.
pub fn kept_entries(keep: &[(String, Value)]) -> Vec<Value> {
    keep.iter()
        .map(|(p, s)| json!({"path": p, "sha1": s}))
        .collect()
}
