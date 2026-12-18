//! The add-on folder on disk: names, the ".disabled" suffix, the scan for manual jars, and toggle and remove.

use super::record::Record;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use vx_core::fsutil::os_error;
use vx_core::{VxError, VxResult};

pub const DISABLED: &str = ".disabled";

/// A plain jar file name: no folders, no hidden names, ends in .jar, no ".disabled" suffix.
pub fn safe_jar_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
        && name.to_ascii_lowercase().ends_with(".jar")
}

/// The enabled name for a name that may carry the ".disabled" suffix. Refuses anything that is not a jar name.
pub fn canonical(file_name: &str) -> VxResult<String> {
    let name = file_name.strip_suffix(DISABLED).unwrap_or(file_name);
    if !safe_jar_name(name) {
        return Err(VxError::validation("That is not an add-on file name"));
    }
    Ok(name.to_string())
}

/// The disabled twin of an enabled path: "x.jar" -> "x.jar.disabled".
pub fn off_path(enabled: &Path) -> PathBuf {
    let mut n = enabled.file_name().unwrap_or_default().to_os_string();
    n.push(DISABLED);
    enabled.with_file_name(n)
}

pub fn fs_err(e: std::io::Error, path: &Path) -> VxError {
    VxError::fs(format!(
        "Could not change the add-on folder: {}",
        os_error(&e, path)
    ))
}

/// Deletes the enabled and the disabled file of `enabled`, whichever exist.
pub fn remove_both(enabled: &Path) -> VxResult<()> {
    for p in [enabled.to_path_buf(), off_path(enabled)] {
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| fs_err(e, &p))?;
        }
    }
    Ok(())
}

/// Every jar in the folder, enabled or disabled, by its enabled name. Sorted.
fn jar_names(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return vec![];
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            canonical(&n).ok()
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The tracked add-ons (from addons.json) and the untracked jars in the folder, which show as manual.
pub fn list(folder: &Path, records: &[Record]) -> Vec<Value> {
    let mut known: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for r in records {
        known.insert(r.file_name.clone());
        let on = folder.join(&r.file_name).is_file();
        let off = off_path(&folder.join(&r.file_name)).is_file();
        out.push(json!({
            "file_name": r.file_name,
            "title": r.title,
            "project_id": r.project_id,
            "version_id": r.version_id,
            "version_number": r.version_number,
            "dependency": r.dependency,
            "enabled": on,
            "manual": false,
            "missing": !on && !off,
        }));
    }
    for name in jar_names(folder) {
        if !known.insert(name.clone()) {
            continue;
        }
        let on = folder.join(&name).is_file();
        let stem = name.strip_suffix(".jar").unwrap_or(&name).to_string();
        out.push(json!({
            "file_name": name,
            "title": stem,
            "project_id": "",
            "version_id": "",
            "version_number": "",
            "dependency": false,
            "enabled": on,
            "manual": true,
            "missing": false,
        }));
    }
    out.sort_by_key(|v| v["title"].as_str().unwrap_or("").to_lowercase());
    out
}

/// Turns the file on or off by renaming it to or from its ".disabled" twin.
pub fn set_enabled(folder: &Path, name: &str, enabled: bool) -> VxResult<()> {
    let on = folder.join(name);
    let off = off_path(&on);
    let (on_there, off_there) = (on.is_file(), off.is_file());
    if on_there && off_there {
        return Err(VxError::validation(format!(
            "{name} and {name}{DISABLED} are both in the folder: remove one first"
        )));
    }
    if (enabled && on_there) || (!enabled && off_there) {
        return Ok(());
    }
    let (from, to) = match (enabled, off_there) {
        (true, true) => (off, on),
        (false, _) if on_there => (on, off),
        _ => return Err(VxError::not_found("No add-on file has that name")),
    };
    std::fs::rename(&from, &to).map_err(|e| fs_err(e, &from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        assert_eq!(canonical("a.jar").unwrap(), "a.jar");
        assert_eq!(canonical("a.jar.disabled").unwrap(), "a.jar");
        assert!(canonical("../a.jar").is_err());
        assert!(canonical("sub/a.jar").is_err());
        assert!(canonical("a.zip").is_err());
        assert!(canonical(".hidden.jar").is_err());
        assert!(canonical("").is_err());
    }
}
