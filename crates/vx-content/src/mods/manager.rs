//! services/mods.py: the mod manager: what is in an instance's mods folder, turning mods on and off, deleting,
//! undoing. Files stay where they are: turning a mod off renames `x.jar` to `x.jar.disabled`; content.json keeps using
//! the plain name, so a mod keeps its source and version while it is off.

use super::meta::{pick, read_mod};
use crate::content::snapshots::Snapshots;
use crate::content::store::{disabled_path, ContentStore, DISABLED};
use crate::content::types::loader_pref;
use crate::trash::Trash;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::fsutil::inside;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_FILES: usize = 3000;
pub const TRASH_PREFIX: &str = "trash-";
static PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^mods/[^/\\:]{1,190}\.jar$").unwrap());

/// Shared, so `list` can clone it out of the lock and run the health check without holding `problems`.
type Problems = Arc<dyn Fn(&str) -> VxResult<HashMap<String, Vec<Value>>> + Send + Sync>;
type Marks = Box<dyn Fn(&str, &[String]) -> VxResult<HashMap<String, Value>> + Send + Sync>;

pub struct Mods {
    pub instances: Arc<Instances>,
    pub store: Arc<ContentStore>,
    pub snaps: Arc<Snapshots>,
    is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    pub trash: Arc<Trash>,
    /// set by the services: health findings per mod (phase 7)
    pub problems: Mutex<Option<Problems>>,
    /// set by the services: "hash verified" / "modified since install" marks
    pub provenance: Mutex<Option<Marks>>,
    meta: Mutex<HashMap<(PathBuf, u64, u128), Value>>,
}

impl Mods {
    pub fn new(
        instances: Arc<Instances>,
        store: Arc<ContentStore>,
        snaps: Arc<Snapshots>,
        is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
        trash: Arc<Trash>,
    ) -> Arc<Self> {
        let st = store.clone();
        trash.restorers.lock().unwrap().insert(
            "mod".into(),
            Box::new(move |meta, _t, renamed| restored(&st, meta, renamed)),
        );
        Arc::new(Self {
            instances,
            store,
            snaps,
            is_active,
            trash,
            problems: Mutex::new(None),
            provenance: Mutex::new(None),
            meta: Mutex::new(HashMap::new()),
        })
    }

    fn read(&self, f: &Path) -> Value {
        let md = std::fs::metadata(f).ok();
        let key = md.as_ref().map(|m| {
            (
                f.to_path_buf(),
                m.len(),
                m.modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0),
            )
        });
        if let Some(k) = &key {
            if let Some(v) = self.meta.lock().unwrap().get(k) {
                return v.clone();
            }
        }
        let v = read_mod(f);
        if let Some(k) = key {
            let mut c = self.meta.lock().unwrap();
            if c.len() > 4000 {
                c.clear()
            }
            c.insert(k, v.clone());
        }
        v
    }

    pub fn scan(&self, instance_id: &str, loader: &str) -> VxResult<Vec<Value>> {
        let accepted = loader_pref(loader);
        let game = self.instances.game_dir(instance_id)?;
        let tracked = self.store.read(instance_id)?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(game.join("mods"))
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.sort_by_key(|p| p.file_name().unwrap().to_string_lossy().to_lowercase());
        let mut found: Vec<(String, Value)> = vec![];
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let off = name.to_lowercase().ends_with(&format!(".jar{DISABLED}"));
            let plain = if off {
                name[..name.len() - DISABLED.len()].to_string()
            } else {
                name.clone()
            };
            if !f.is_file() || !plain.to_lowercase().ends_with(".jar") || found.len() >= MAX_FILES {
                continue;
            }
            if off && found.iter().any(|(p, _)| *p == plain) {
                continue;
            } // both exist: the turned-on one wins
            let md = std::fs::metadata(&f)?;
            let meta = self.read(&f);
            let path = format!("mods/{plain}");
            let entry = tracked.get(&path).cloned().unwrap_or(json!({}));
            let info = pick(&meta["variants"], &accepted)
                .cloned()
                .unwrap_or(json!({}));
            let title = [&info["name"], &entry["title"]]
                .iter()
                .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
                .map(String::from)
                .unwrap_or_else(|| {
                    Path::new(&plain)
                        .file_stem()
                        .unwrap()
                        .to_string_lossy()
                        .to_string()
                });
            let mtime = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let s = |v: &Value| v.as_str().unwrap_or("").to_string();
            found.push((plain, json!({"path": path, "file": name, "title": title, "version": s(&info["version"]), "mod_id": s(&info["id"]), "enabled": !off,
                "size": md.len(), "mtime": mtime, "variants": meta["variants"], "error": meta["error"], "tracked": entry.as_object().is_some_and(|o| !o.is_empty()),
                "source": s(&entry["source"]), "project_id": s(&entry["project_id"]), "version_id": s(&entry["version_id"]), "role": s(&entry["role"]),
                "installed": entry["installed"]})));
        }
        Ok(found.into_iter().map(|(_, v)| v).collect())
    }

    pub fn list(&self, instance_id: &str) -> VxResult<Value> {
        self.list_with_problems(instance_id, true)
    }

    /// The native page requests its full health report separately. In that case the first
    /// list can be displayed without running the same checks twice. Launch checks are independent.
    pub fn list_with_problems(&self, instance_id: &str, include_problems: bool) -> VxResult<Value> {
        let instance = self.instance(instance_id)?;
        let loader = instance["loader"].as_str().unwrap_or("");
        let mods = self.scan(instance_id, loader)?;
        // the lock is held only to clone the hook: the check itself runs unlocked, so lists of other instances do not wait
        let hook = if include_problems {
            self.problems.lock().unwrap().clone()
        } else {
            None
        };
        let found = match hook.as_ref().map(|f| f(instance_id)) {
            Some(Ok(f)) => f,
            Some(Err(e)) => {
                tracing::error!("Health check failed while listing mods: {}", e.message);
                HashMap::new()
            }
            None => HashMap::new(),
        };
        let paths: Vec<String> = mods
            .iter()
            .map(|m| m["path"].as_str().unwrap().to_string())
            .collect();
        let marks = match self
            .provenance
            .lock()
            .unwrap()
            .as_ref()
            .map(|f| f(instance_id, &paths))
        {
            Some(Ok(m)) => m,
            Some(Err(e)) => {
                tracing::error!("Could not read where the mods came from: {}", e.message);
                HashMap::new()
            }
            None => HashMap::new(),
        };
        let rows: Vec<Value> = mods.iter().map(|m| {
            let p = m["path"].as_str().unwrap();
            let prob = found.get(p).cloned().unwrap_or_default();
            let mut loaders: Vec<String> = m["variants"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
            loaders.sort();
            json!({"path": p, "file": m["file"], "enabled": m["enabled"], "size": m["size"], "title": m["title"], "version": m["version"], "mod_id": m["mod_id"],
                "loaders": loaders, "source": if m["source"] == "" { json!("manual") } else { m["source"].clone() }, "project_id": m["project_id"],
                "version_id": m["version_id"], "role": m["role"], "tracked": m["tracked"], "damaged": !m["error"].is_null(),
                "prov": marks.get(p).cloned().unwrap_or(Value::Null), "level": prob.first().map(|f| f["severity"].clone()).unwrap_or(json!("")), "problems": prob})
        }).collect();
        let history: Vec<Value> = self
            .snaps
            .list(instance_id)?
            .into_iter()
            .filter(|c| c["scope"] == "")
            .take(10)
            .collect();
        Ok(
            json!({"mods": rows, "history": history, "loader": loader, "mc_version": instance["mc_version"]}),
        )
    }

    pub fn instance(&self, instance_id: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon instances do not use Fabric, Quilt, Forge or NeoForge mods.",
            ));
        }
        Ok(instance)
    }

    pub fn idle(&self, instance_id: &str) -> VxResult<()> {
        if (self.is_active)(instance_id) {
            Err(VxError::validation("Stop the game first"))
        } else {
            Ok(())
        }
    }

    /// (turned-on name, turned-off name) of a mod that exists in the mods folder.
    fn file(&self, instance_id: &str, path: &Value) -> VxResult<(PathBuf, PathBuf)> {
        let p = match path.as_str() {
            Some(p) if PATH.is_match(p) && !p.contains("..") => p,
            _ => return Err(VxError::validation("Bad mod path")),
        };
        let plain = inside(&self.instances.game_dir(instance_id)?, p)?;
        let off = disabled_path(&plain);
        if !plain.is_file() && !off.is_file() {
            return Err(VxError::not_found(
                "That mod is no longer in the mods folder",
            ));
        }
        Ok((plain, off))
    }

    pub fn toggle(&self, instance_id: &str, path: &Value, enabled: bool) -> VxResult<bool> {
        self.instance(instance_id)?;
        self.idle(instance_id)?;
        let (plain, off) = self.file(instance_id, path)?;
        let (src, dst) = if enabled { (off, plain) } else { (plain, off) };
        if !src.is_file() {
            return Ok(enabled);
        } // already in that state
        if dst.exists() {
            return Err(VxError::validation(format!(
                "{} already exists. Remove one of the two files first.",
                dst.file_name().unwrap().to_string_lossy()
            )));
        }
        std::fs::rename(src, dst)?;
        Ok(enabled)
    }

    /// Move a mod to the trash (nothing is deleted for good). Returns the change id that `undo` accepts.
    pub fn delete(&self, instance_id: &str, path: &Value) -> VxResult<String> {
        self.instance(instance_id)?;
        self.idle(instance_id)?;
        let (plain, off) = self.file(instance_id, path)?;
        let p = path.as_str().unwrap();
        let entry = self
            .store
            .read(instance_id)?
            .get(p)
            .cloned()
            .unwrap_or(Value::Null);
        let mut ids = vec![];
        for f in [&plain, &off] {
            if f.is_file() {
                let label = f.file_name().unwrap().to_string_lossy().to_string();
                let item = self.trash.put(
                    "mod",
                    f,
                    &label,
                    instance_id,
                    Some(&json!({"path": p, "entry": entry})),
                )?;
                ids.push(item["id"].as_str().unwrap().to_string());
            }
        }
        self.store
            .put(instance_id, &serde_json::Map::new(), &[p.to_string()])?;
        Ok(format!("{TRASH_PREFIX}{}", ids.join(",")))
    }

    pub fn undo(&self, instance_id: &str, change_id: &str) -> VxResult<String> {
        self.instance(instance_id)?;
        self.idle(instance_id)?;
        if let Some(id) = change_id.strip_prefix(TRASH_PREFIX) {
            let ids: Vec<&str> = id.split(',').collect();
            // every copy is checked first, so a clash on one leaves the others in the trash, not half restored
            for i in &ids {
                self.trash.check_restorable(&json!(i))?;
            }
            let mut label = String::new();
            for i in ids {
                label = self.trash.restore(&json!(i), "ask")?["label"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
            }
            return Ok(label);
        }
        self.snaps.undo(instance_id, change_id)
    }
}

/// A mod came back from the trash: give it its source and version again (not when it came back under a new name).
fn restored(store: &ContentStore, meta: &Value, renamed: bool) {
    let extra = &meta["extra"];
    if !renamed && extra["entry"].is_object() && extra["path"].is_string() {
        let mut m = serde_json::Map::new();
        m.insert(
            extra["path"].as_str().unwrap().to_string(),
            extra["entry"].clone(),
        );
        let _ = store.put(meta["instance_id"].as_str().unwrap_or(""), &m, &[]);
    }
}
