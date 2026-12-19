//! Filesystem layout (core/paths.py) and the data-folder pointer (core/datadir.py).

use crate::error::{VxError, VxResult};
use crate::fsutil::{read_json, write_json};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const POINTER: &str = "location.json";
const CONFIG_FILE: &str = "config.json";
pub const SUBFOLDER: &str = "VortexMC";
const MAX_PATH: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub root: PathBuf,
}

macro_rules! sub {
    ($($name:ident => $($seg:literal)/+),* $(,)?) => {
        impl Paths {
            $(pub fn $name(&self) -> PathBuf { let mut p = self.root.clone(); $(p.push($seg);)+ p })*
        }
    };
}
sub! {
    config_file => "config.json",
    logs_dir => "logs",
    cache_dir => "cache",
    db_file => "cache" / "vortex.sqlite",
    instances_dir => "instances",
    servers_dir => "servers",
    runtimes_dir => "runtimes",
    shared_dir => "shared",
    backups_dir => "backups",
    tmp_dir => "tmp",
    themes_dir => "themes",
    exports_dir => "exports",
    updates_dir => "updates",
    trash_dir => "trash",
    staging_dir => "tmp" / "downloads",
    audit_file => "audit.log",
    downloads_db => "cache" / "downloads.sqlite",
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn all_dirs(&self) -> Vec<PathBuf> {
        vec![
            self.root.clone(),
            self.logs_dir(),
            self.cache_dir(),
            self.instances_dir(),
            self.runtimes_dir(),
            self.shared_dir(),
            self.backups_dir(),
            self.tmp_dir(),
            self.themes_dir(),
            self.exports_dir(),
            self.updates_dir(),
            self.trash_dir(),
            self.staging_dir(),
        ]
    }

    pub fn ensure(&self) -> VxResult<()> {
        for d in self.all_dirs() {
            std::fs::create_dir_all(&d).map_err(|e| {
                VxError::fs(format!(
                    "Cannot create folder {}: {}",
                    d.display(),
                    crate::fsutil::os_error(&e, &d)
                ))
            })?;
        }
        Ok(())
    }

    /// Folders the UI is allowed to open.
    pub fn folder(&self, key: &str) -> Option<PathBuf> {
        Some(match key {
            "data" => self.root.clone(),
            "logs" => self.logs_dir(),
            "instances" => self.instances_dir(),
            "backups" => self.backups_dir(),
            "cache" => self.cache_dir(),
            "themes" => self.themes_dir(),
            "exports" => self.exports_dir(),
            "updates" => self.updates_dir(),
            "trash" => self.trash_dir(),
            _ => return None,
        })
    }

    pub fn as_dict(&self) -> Value {
        let s = |p: PathBuf| p.to_string_lossy().into_owned();
        json!({"data": s(self.root.clone()), "logs": s(self.logs_dir()), "instances": s(self.instances_dir()),
               "backups": s(self.backups_dir()), "cache": s(self.cache_dir()), "themes": s(self.themes_dir()),
               "config": s(self.config_file())})
    }
}

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn expanduser(p: &str) -> PathBuf {
    match p.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') => {
            home().join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(p),
    }
}

pub fn os_default_dir() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var("APPDATA")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join("AppData").join("Roaming"));
        base.join("VortexMC")
    } else if cfg!(target_os = "macos") {
        home()
            .join("Library")
            .join("Application Support")
            .join("VortexMC")
    } else {
        let base = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local").join("share"));
        base.join("vortexmc")
    }
}

/// VORTEXMC_HOME (also what --home sets) wins; then the folder chosen in the app; then the per-OS default.
pub fn default_data_dir() -> PathBuf {
    if let Ok(over) = std::env::var("VORTEXMC_HOME") {
        if !over.is_empty() {
            return crate::security::resolve(&expanduser(&over));
        }
    }
    let base = os_default_dir();
    read_pointer(&base).unwrap_or(base)
}

pub fn read_pointer(base: &Path) -> Option<PathBuf> {
    let data = read_json(&base.join(POINTER))?;
    let raw = data.as_object()?.get("path")?.as_str()?;
    if raw.is_empty() || raw.chars().count() > MAX_PATH || raw.contains('\0') {
        return None;
    }
    let p = PathBuf::from(raw);
    p.is_absolute().then_some(p)
}

pub fn write_pointer(base: &Path, target: &Path) -> VxResult<()> {
    write_json(
        &base.join(POINTER),
        &json!({"version": 1, "path": target.to_string_lossy()}),
        false,
    )
}

pub fn clear_pointer(base: &Path) -> VxResult<()> {
    match std::fs::remove_file(base.join(POINTER)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(VxError::fs(format!(
            "Could not reset the data folder setting: {}",
            crate::fsutil::os_error(&e, &base.join(POINTER))
        ))),
    }
}

fn probe_writable(folder: &Path) -> VxResult<()> {
    let probe = folder.join(format!(
        ".vortex-write-test-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    std::fs::create_dir_all(folder)
        .and_then(|_| std::fs::write(&probe, b"ok"))
        .and_then(|_| std::fs::remove_file(&probe))
        .map_err(|e| {
            VxError::validation(format!(
                "VortexMC cannot write to that folder: {}",
                crate::fsutil::os_error(&e, &probe)
            ))
        })
}

/// Turn a folder the player picked into the data folder to use (a busy folder gets a `VortexMC` subfolder).
pub fn choose_target(picked: &str, current: &Path) -> VxResult<PathBuf> {
    let mut path = crate::security::resolve(&expanduser(picked));
    if !path.is_absolute() || path.parent().is_none() {
        return Err(VxError::validation("Pick a folder, not a whole drive."));
    }
    if path.is_file() {
        return Err(VxError::validation("That is a file, not a folder."));
    }
    if path.is_dir()
        && std::fs::read_dir(&path)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
        && !path.join("config.json").is_file()
    {
        path = path.join(SUBFOLDER);
    }
    let cur = crate::security::resolve(current);
    if path == cur {
        return Err(VxError::validation("That is already the data folder."));
    }
    if path.starts_with(&cur) || cur.starts_with(&path) {
        return Err(VxError::validation(
            "Pick a folder outside the current data folder (and not one that contains it).",
        ));
    }
    probe_writable(&path)?;
    Ok(path)
}

/// Copy config.json to a target that has none, so the new folder starts with the settings made so far.
pub fn carry_config(current: &Path, target: &Path) -> VxResult<()> {
    let (src, dst) = (current.join("config.json"), target.join("config.json"));
    if src.is_file() && !dst.exists() {
        std::fs::copy(&src, &dst).map_err(|e| {
            VxError::fs(format!(
                "Could not copy your settings to the new folder: {}",
                crate::fsutil::os_error(&e, &src)
            ))
        })?;
    }
    Ok(())
}

/// Files that are never part of a data move: the pointer at the top level and any lock file.
fn skipped_in_move(rel: &Path) -> bool {
    rel.as_os_str() == POINTER || rel.extension().is_some_and(|e| e == "lock")
}

/// Walk `dir` (not following symlinks) and collect the folders to create and the files to copy.
fn collect_tree(
    from: &Path,
    dir: &Path,
    dirs: &mut Vec<PathBuf>,
    files: &mut Vec<(PathBuf, u64)>,
) -> VxResult<()> {
    let entries = std::fs::read_dir(dir).map_err(|e| {
        VxError::fs(format!(
            "Could not read {}: {}",
            dir.display(),
            crate::fsutil::os_error(&e, dir)
        ))
    })?;
    for entry in entries {
        let entry = entry.map_err(|e| VxError::fs(e.to_string()))?;
        let path = entry.path();
        let rel = path.strip_prefix(from).unwrap_or(&path).to_path_buf();
        let kind = entry.file_type().map_err(|e| VxError::fs(e.to_string()))?;
        if kind.is_symlink() || skipped_in_move(&rel) {
            continue;
        }
        if kind.is_dir() {
            dirs.push(rel);
            collect_tree(from, &path, dirs, files)?;
        } else if kind.is_file() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            files.push((rel, size));
        }
    }
    Ok(())
}

/// Copy the data folder `from` into `to` for a data move. Nothing in `from` is changed or deleted; symlinks, the
/// pointer file and `*.lock` files are left out. `progress` gets (copied bytes, total bytes). Afterwards every copied
/// file is checked against its size in `to`, and a mismatch is an error. Returns the bytes copied.
pub fn copy_data_tree(from: &Path, to: &Path, progress: &mut dyn FnMut(u64, u64)) -> VxResult<u64> {
    if to.starts_with(from) {
        return Err(VxError::validation(
            "The new data folder is inside the current one.",
        ));
    }
    let (mut dirs, mut files) = (Vec::new(), Vec::new());
    collect_tree(from, from, &mut dirs, &mut files)?;
    let total: u64 = files.iter().map(|(_, size)| size).sum();
    let fs_err = |e: std::io::Error, p: &Path| {
        VxError::fs(format!(
            "Could not move your data: {}",
            crate::fsutil::os_error(&e, p)
        ))
    };
    std::fs::create_dir_all(to).map_err(|e| fs_err(e, to))?;
    for rel in &dirs {
        let dst = to.join(rel);
        std::fs::create_dir_all(&dst).map_err(|e| fs_err(e, &dst))?;
    }
    progress(0, total);
    let mut done = 0u64;
    let copy_one = |rel: &Path, size: u64, done: &mut u64, progress: &mut dyn FnMut(u64, u64)| {
        let (src, dst) = (from.join(rel), to.join(rel));
        std::fs::copy(&src, &dst).map_err(|e| fs_err(e, &src))?;
        if let Ok(mtime) = std::fs::metadata(&src).and_then(|m| m.modified()) {
            // keeping the modification time is nice to have; a failure here does not stop the move
            let _ = std::fs::OpenOptions::new()
                .write(true)
                .open(&dst)
                .and_then(|f| f.set_modified(mtime));
        }
        *done += size;
        progress(*done, total);
        Ok::<(), VxError>(())
    };
    // config.json goes last (after every other file is copied and checked): DataFolder::copy_in skips a target that
    // has config.json, so an interrupted copy must never leave one behind that looks like a finished folder.
    let (others, config) = split_config(files);
    for (rel, size) in &others {
        copy_one(rel, *size, &mut done, progress)?;
    }
    for (rel, size) in &others {
        check_size(to, rel, *size)?;
    }
    if let Some((rel, size)) = &config {
        copy_one(rel, *size, &mut done, progress)?;
        check_size(to, rel, *size)?;
    }
    Ok(done)
}

/// Split the files of a data move into the ones copied first and the top-level config.json, which is copied last.
type FileEntry = (PathBuf, u64);

fn split_config(mut files: Vec<FileEntry>) -> (Vec<FileEntry>, Option<FileEntry>) {
    let at = files
        .iter()
        .position(|(rel, _)| rel.as_os_str() == CONFIG_FILE);
    let config = at.map(|i| files.remove(i));
    (files, config)
}

/// Compare the size of a copied file with the size it had in the source.
fn check_size(to: &Path, rel: &Path, size: u64) -> VxResult<()> {
    let dst = to.join(rel);
    let got = std::fs::metadata(&dst)
        .map_err(|e| {
            VxError::fs(format!(
                "Could not move your data: {}",
                crate::fsutil::os_error(&e, &dst)
            ))
        })?
        .len();
    if got != size {
        return Err(VxError::fs(format!(
            "Could not move your data: {} is {got} bytes, expected {size}. Your data is still in the old folder.",
            dst.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_json_is_copied_last() {
        let files = vec![
            (PathBuf::from("config.json"), 2),
            (PathBuf::from("instances/a.txt"), 5),
            (PathBuf::from("accounts.json"), 1),
        ];
        let (others, config) = split_config(files);
        assert_eq!(config, Some((PathBuf::from("config.json"), 2)));
        assert_eq!(
            others,
            vec![
                (PathBuf::from("instances/a.txt"), 5),
                (PathBuf::from("accounts.json"), 1),
            ]
        );
    }

    #[test]
    fn a_nested_config_json_is_not_the_top_level_one() {
        let files = vec![(PathBuf::from("instances/x/config.json"), 3)];
        let (others, config) = split_config(files.clone());
        assert_eq!(config, None);
        assert_eq!(others, files);
    }
}
