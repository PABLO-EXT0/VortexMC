//! Text config files of Horizon mods: `<game>/config/` (horizon_config.py). Only small text files, only with the game
//! stopped; every save keeps a backup that can be put back.

use crate::native::IsActive;
use crate::{list_dir, name_of};
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use vx_core::fsutil::replace_file;
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const SUFFIXES: &[&str] = &[
    ".json",
    ".json5",
    ".toml",
    ".txt",
    ".properties",
    ".cfg",
    ".conf",
    ".ini",
    ".yaml",
    ".yml",
];
pub const MAX_BYTES: u64 = 256 * 1024;
pub const MAX_FILES: usize = 300;
pub const MAX_DEPTH: usize = 3;
pub const BACKUPS: &str = ".vortex/config-backups";
pub const KEEP: usize = 5;
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9 ._()+-]{1,96}$").unwrap());

fn sha(raw: &[u8]) -> String {
    hex::encode(Sha256::digest(raw))
}

pub struct HorizonConfig {
    pub instances: Arc<Instances>,
    pub is_active: IsActive,
}

impl HorizonConfig {
    fn root(&self, instance_id: &str) -> VxResult<PathBuf> {
        Ok(self.instances.game_dir(instance_id)?.join("config"))
    }

    fn path(&self, instance_id: &str, relative: &Value) -> VxResult<PathBuf> {
        let pick = || VxError::validation("Pick a config file from the list");
        let Some(rel) = relative.as_str().filter(|r| !r.contains('\\')) else {
            return Err(pick());
        };
        let parts: Vec<&str> = rel.split('/').collect();
        let ok = parts.len() <= MAX_DEPTH
            && parts
                .iter()
                .all(|p| NAME.is_match(p) && !p.starts_with('.'))
            && SUFFIXES.contains(
                &crate::bundle::suffix(parts[parts.len() - 1])
                    .to_lowercase()
                    .as_str(),
            );
        if !ok {
            return Err(pick());
        }
        let path = safe_join(&self.root(instance_id)?, rel)?;
        if crate::is_link(&path) || !path.is_file() {
            return Err(VxError::not_found("That config file is no longer there"));
        }
        Ok(path)
    }

    pub fn list(&self, instance_id: &str) -> VxResult<Vec<Value>> {
        let root = self.root(instance_id)?;
        let mut out = Vec::new();
        self.walk(instance_id, &root, "", 0, &mut out)?;
        Ok(out)
    }

    /// `os.walk` top-down: a folder's files, then its folders in name order. Returns true once the list is full.
    fn walk(
        &self,
        instance_id: &str,
        folder: &Path,
        rel: &str,
        depth: usize,
        out: &mut Vec<Value>,
    ) -> VxResult<bool> {
        let entries = list_dir(folder);
        let (mut dirs, mut files) = (vec![], vec![]);
        for p in entries {
            if p.is_dir() {
                dirs.push(p)
            } else {
                files.push(p)
            }
        }
        for f in files {
            let relative = if rel.is_empty() {
                name_of(&f)
            } else {
                format!("{rel}/{}", name_of(&f))
            };
            let Ok(path) = self.path(instance_id, &json!(relative)) else {
                continue;
            };
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let changed = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            out.push(json!({"file": relative, "size": meta.len(), "editable": meta.len() <= MAX_BYTES, "changed": changed}));
            if out.len() >= MAX_FILES {
                return Ok(true);
            }
        }
        for d in dirs {
            let n = name_of(&d);
            if depth + 1 >= MAX_DEPTH || n.starts_with('.') || crate::is_link(&d) {
                continue;
            }
            let sub = if rel.is_empty() {
                n
            } else {
                format!("{rel}/{n}")
            };
            if self.walk(instance_id, &d, &sub, depth + 1, out)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn read(&self, instance_id: &str, relative: &Value) -> VxResult<Value> {
        let path = self.path(instance_id, relative)?;
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > MAX_BYTES {
            return Err(VxError::validation(
                "That file is too large to edit here (256 KB at most)",
            ));
        }
        let raw = std::fs::read(&path).map_err(|e| crate::fs_err(&e, &path))?;
        let text = String::from_utf8(raw.clone())
            .map_err(|_| VxError::validation("That file is not plain text"))?;
        Ok(json!({"file": relative, "text": text, "sha": sha(&raw)}))
    }

    fn backup_dir(&self, instance_id: &str, relative: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(instance_id)?
            .join(BACKUPS)
            .join(crate::cut(&sha(relative.as_bytes()), 16)))
    }

    /// Refuses if the file changed since it was opened. Returns the backup id for Undo.
    pub fn write(
        &self,
        instance_id: &str,
        relative: &Value,
        text: &Value,
        sha_seen: &Value,
    ) -> VxResult<Value> {
        let path = self.path(instance_id, relative)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation(
                "Stop the game first: it rewrites its config files as it runs",
            ));
        }
        let Some(text) = text.as_str().filter(|t| !t.contains('\0')) else {
            return Err(VxError::validation("That is not plain text"));
        };
        let raw = text.as_bytes();
        if raw.len() as u64 > MAX_BYTES {
            return Err(VxError::validation(
                "That file is too large to edit here (256 KB at most)",
            ));
        }
        let old = std::fs::read(&path).map_err(|e| crate::fs_err(&e, &path))?;
        if *sha_seen != sha(&old).as_str() {
            return Err(VxError::validation(
                "The file changed since you opened it. Open it again.",
            ));
        }
        let backup = ((crate::now() * 1000.0) as i64).to_string();
        let folder = self.backup_dir(instance_id, relative.as_str().unwrap_or(""))?;
        std::fs::create_dir_all(&folder).map_err(|e| crate::fs_err(&e, &folder))?;
        std::fs::write(folder.join(&backup), &old).map_err(|e| crate::fs_err(&e, &folder))?;
        let mut kept = list_dir(&folder);
        kept.sort_by_key(|p| std::cmp::Reverse(name_of(p)));
        for stale in kept.iter().skip(KEEP) {
            let _ = std::fs::remove_file(stale);
        }
        replace(&path, raw)?;
        Ok(json!({"backup": backup, "sha": sha(raw)}))
    }

    pub fn undo(&self, instance_id: &str, relative: &Value, backup: &Value) -> VxResult<bool> {
        let path = self.path(instance_id, relative)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation(
                "Stop the game first: it rewrites its config files as it runs",
            ));
        }
        let Some(backup) = backup
            .as_str()
            .filter(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()) && b.len() <= 16)
        else {
            return Err(VxError::validation("Bad backup id"));
        };
        let saved = self
            .backup_dir(instance_id, relative.as_str().unwrap_or(""))?
            .join(backup);
        if !saved.is_file() {
            return Err(VxError::not_found("That backup is gone"));
        }
        replace(
            &path,
            &std::fs::read(&saved).map_err(|e| crate::fs_err(&e, &saved))?,
        )?;
        Ok(true)
    }
}

fn replace(path: &Path, raw: &[u8]) -> VxResult<()> {
    let part = path.with_file_name(format!(".{}.part", name_of(path)));
    std::fs::write(&part, raw).map_err(|e| crate::fs_err(&e, &part))?;
    replace_file(&part, path).map_err(|e| crate::fs_err(&e, path))
}
