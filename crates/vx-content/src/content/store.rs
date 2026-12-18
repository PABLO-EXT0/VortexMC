//! services/content_store.py: what VortexMC installed into each instance: `instances/<id>/content.json`, keyed by path
//! inside minecraft/. It records where each file came from so it can be updated, rolled back and checked.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::fsutil::{inside, read_json_backup, write_json};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

/// A turned-off mod keeps its name with this added; content.json always uses the plain name.
pub const DISABLED: &str = ".disabled";

pub fn with_disabled(p: &Path) -> PathBuf {
    let mut n = p.file_name().unwrap().to_os_string();
    n.push(DISABLED);
    p.with_file_name(n)
}

/// Where the turned-off copy of `p` is. The scan takes `.disabled` in any case, so a file that is on disk as
/// `x.JAR.DISABLED` is found too (on Linux the names differ by case).
pub fn disabled_path(p: &Path) -> PathBuf {
    let want = with_disabled(p);
    if want.is_file() {
        return want;
    }
    let low = want.file_name().unwrap().to_string_lossy().to_lowercase();
    p.parent()
        .and_then(|d| std::fs::read_dir(d).ok())
        .and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|c| {
                c.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase() == low)
            })
        })
        .unwrap_or(want)
}

/// 'enabled', 'disabled' or None for a tracked path.
pub fn on_disk(game: &Path, path: &str) -> VxResult<Option<&'static str>> {
    let plain = inside(game, path)?;
    if plain.is_file() {
        return Ok(Some("enabled"));
    }
    Ok(if disabled_path(&plain).is_file() {
        Some("disabled")
    } else {
        None
    })
}

pub struct ContentStore {
    pub instances: Arc<Instances>,
    lock: Mutex<()>,
}

impl ContentStore {
    pub fn new(instances: Arc<Instances>) -> Self {
        Self {
            instances,
            lock: Mutex::new(()),
        }
    }

    fn file(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("content.json"))
    }

    pub fn read(&self, id: &str) -> VxResult<Map<String, Value>> {
        let data = read_json_backup(&self.file(id)?);
        Ok(data
            .as_ref()
            .and_then(|d| d["files"].as_object())
            .map(|f| {
                f.iter()
                    .filter(|(_, v)| v.is_object())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The installed file for a project, if its file is still on disk.
    pub fn find(
        &self,
        id: &str,
        source: &str,
        project_id: &str,
    ) -> VxResult<Option<(String, Value)>> {
        let game = self.instances.game_dir(id)?;
        for (path, entry) in self.read(id)? {
            if entry["source"] == source
                && entry["project_id"] == project_id
                && on_disk(&game, &path)?.is_some()
            {
                return Ok(Some((path, entry)));
            }
        }
        Ok(None)
    }

    fn write(&self, id: &str, files: Map<String, Value>) -> VxResult<()> {
        write_json(
            &self.file(id)?,
            &json!({"version": 1, "files": files}),
            true,
        )
    }

    pub fn record(
        &self,
        id: &str,
        additions: &Map<String, Value>,
        removed: &[String],
    ) -> VxResult<()> {
        let _g = self.lock.lock().unwrap();
        let mut files = self.read(id)?;
        for p in removed {
            files.shift_remove(p);
        }
        let now = vx_core::now();
        for (path, entry) in additions {
            let mut e = entry.clone();
            e["installed"] = json!(now);
            files.insert(path.clone(), e);
        }
        self.write(id, files)
    }

    /// Write entries back exactly as they were (rollback); `record` stamps a new install time instead.
    pub fn put(&self, id: &str, entries: &Map<String, Value>, remove: &[String]) -> VxResult<()> {
        let _g = self.lock.lock().unwrap();
        let mut files = self.read(id)?;
        for p in remove {
            files.shift_remove(p);
        }
        for (k, v) in entries {
            files.insert(k.clone(), v.clone());
        }
        self.write(id, files)
    }

    pub fn listing(&self, id: &str) -> VxResult<Vec<Value>> {
        let game = self.instances.game_dir(id)?;
        let mut out = vec![];
        for (p, e) in self.read(id)? {
            let state = on_disk(&game, &p)?;
            let mut row = json!({"path": p, "present": state.is_some(), "disabled": state == Some("disabled")});
            for (k, v) in e.as_object().unwrap() {
                row[k] = v.clone();
            }
            out.push(row);
        }
        out.sort_by_key(|e| {
            (
                e["kind"].as_str().unwrap_or("").to_string(),
                e["title"]
                    .as_str()
                    .map(str::to_lowercase)
                    .unwrap_or_default(),
            )
        });
        Ok(out)
    }

    pub fn worlds(&self, id: &str) -> VxResult<Vec<String>> {
        let saves = self.instances.game_dir(id)?.join("saves");
        let mut out: Vec<String> = std::fs::read_dir(&saves)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().is_dir() && e.path().join("level.dat").is_file())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        Ok(out)
    }

    /// Every data pack of every world: a zip, or a folder with a `pack.mcmeta`. Links and hidden names are left alone.
    pub fn datapacks(&self, id: &str) -> VxResult<Vec<Value>> {
        let saves = self.instances.game_dir(id)?.join("saves");
        let mut out = vec![];
        for world in self.worlds(id)? {
            let Ok(rd) = std::fs::read_dir(saves.join(&world).join("datapacks")) else {
                continue;
            };
            let mut found: Vec<(String, u64)> = rd
                .flatten()
                .filter_map(|e| {
                    let kind = e.file_type().ok()?;
                    let name = e.file_name().into_string().ok()?;
                    let zip = kind.is_file() && name.to_lowercase().ends_with(".zip");
                    let folder = kind.is_dir() && e.path().join("pack.mcmeta").is_file();
                    let size = if zip { e.metadata().ok()?.len() } else { 0 };
                    (!name.starts_with('.') && (zip || folder)).then_some((name, size))
                })
                .collect();
            found.sort_by_key(|(n, _)| n.to_lowercase());
            out.extend(
                found
                    .into_iter()
                    .map(|(file, size)| json!({"world": world, "file": file, "size": size})),
            );
        }
        Ok(out)
    }

    /// The path of a data pack the list above holds; any other world or name is refused.
    pub fn datapack(&self, id: &str, world: &str, file: &str) -> VxResult<std::path::PathBuf> {
        if !self
            .datapacks(id)?
            .iter()
            .any(|p| p["world"] == world && p["file"] == file)
        {
            return Err(VxError::not_found("That data pack is already gone"));
        }
        Ok(self
            .instances
            .game_dir(id)?
            .join("saves")
            .join(world)
            .join("datapacks")
            .join(file))
    }
}
