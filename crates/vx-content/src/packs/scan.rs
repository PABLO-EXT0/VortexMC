//! services/pack_scan.py (Java part): what is in an instance's resourcepacks/ and shaderpacks/ folders. Reads only. A
//! pack's id is its path inside the game folder (`resourcepacks/x.zip`); ids from the UI are only ever compared with
//! what a listing of the folder finds, so a made-up id reaches nothing. Horizon rows arrive with phase 9.

use super::formats::{fit, PackFormats};
use super::meta::{clean_text, read_folder, read_icon, read_zip, Facts, MANIFEST};
use crate::content::store::ContentStore;
use crate::fsx::tree_size;
use crate::mods::provenance::Provenance;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::imagecheck::parse_head;
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const RESOURCE_DIR: &str = "resourcepacks";
pub const SHADER_DIR: &str = "shaderpacks";
pub const MAX_PACKS: usize = 1000;
const MAX_CACHE: usize = 4000;

pub struct PackScan {
    pub instances: Arc<Instances>,
    store: Arc<ContentStore>,
    pub formats: Arc<PackFormats>,
    pub provenance: Option<Arc<Provenance>>,
    facts: Mutex<HashMap<(PathBuf, u64, u128), Facts>>,
}

fn stamp(p: &Path) -> Option<(u64, u128)> {
    let md = std::fs::metadata(p).ok()?;
    Some((
        md.len(),
        md.modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    ))
}

impl PackScan {
    pub fn new(
        instances: Arc<Instances>,
        store: Arc<ContentStore>,
        formats: Arc<PackFormats>,
        provenance: Option<Arc<Provenance>>,
    ) -> Self {
        Self {
            instances,
            store,
            formats,
            provenance,
            facts: Mutex::new(HashMap::new()),
        }
    }

    pub fn horizon(instance: &Value) -> bool {
        instance["type"] == "horizon"
    }

    pub fn game(&self, id: &str) -> VxResult<PathBuf> {
        self.instances.game_dir(id)
    }

    fn facts(&self, path: &Path) -> Facts {
        let Some((size, mtime)) = stamp(path) else {
            return Facts {
                problem: "This file could not be read".into(),
                ..Default::default()
            };
        };
        let key = (path.to_path_buf(), size, mtime);
        if let Some(f) = self.facts.lock().unwrap().get(&key) {
            return f.clone();
        }
        let f = if path.is_dir() {
            read_folder(path)
        } else {
            read_zip(path)
        };
        let mut c = self.facts.lock().unwrap();
        if c.len() > MAX_CACHE {
            c.clear()
        }
        c.insert(key, f.clone());
        f
    }

    fn size(&self, p: &Path) -> u64 {
        if p.is_dir() {
            tree_size(p, crate::fsx::SIZE_STOP)
        } else {
            std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
        }
    }

    pub fn entries(
        &self,
        game: &Path,
        folder: &str,
        wanted: &dyn Fn(&Path) -> bool,
    ) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(game.join(folder)) else {
            return vec![];
        };
        let mut found: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().unwrap().to_string_lossy();
                !n.starts_with('.')
                    && !std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
                    && wanted(p)
            })
            .collect();
        found.sort_by_key(|p| p.file_name().unwrap().to_string_lossy().to_lowercase());
        found.truncate(MAX_PACKS);
        found
    }

    /// The pack with this id, found by listing. Refuses anything a listing would not show.
    pub fn path_of(&self, instance_id: &str, pack_id: &Value, folder: &str) -> VxResult<PathBuf> {
        let id = match pack_id.as_str() {
            Some(s) if s.starts_with(&format!("{folder}/")) && s.matches('/').count() == 1 => s,
            _ => return Err(VxError::validation("Bad pack id")),
        };
        let name = id.split_once('/').unwrap().1;
        let game = self.game(instance_id)?;
        let path = if name.is_empty() {
            None
        } else {
            Some(safe_join(&game, &format!("{folder}/{name}"))?)
        };
        let link = path.as_ref().is_some_and(|p| {
            std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
        });
        match path {
            Some(p) if (p.is_file() || p.is_dir()) && !link && !name.starts_with('.') => Ok(p),
            _ => Err(VxError::not_found(
                "That pack is no longer in this instance",
            )),
        }
    }

    /// pack.png as a data: URL, only when its bytes really are a PNG of a sane size.
    pub fn thumbnail(&self, instance_id: &str, pack_id: &Value) -> VxResult<Value> {
        let folder = if pack_id.as_str().is_some_and(|s| s.starts_with(SHADER_DIR)) {
            SHADER_DIR
        } else {
            RESOURCE_DIR
        };
        let path = self.path_of(instance_id, pack_id, folder)?;
        let Some(data) = read_icon(&path) else {
            return Ok(Value::Null);
        };
        match parse_head(&data[..data.len().min(4096)]) {
            Some(("png", _, _)) => Ok(json!(format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&data)
            ))),
            _ => Ok(Value::Null),
        }
    }

    fn origin(
        &self,
        instance_id: &str,
        rel: &str,
        tracked: &serde_json::Map<String, Value>,
    ) -> VxResult<serde_json::Map<String, Value>> {
        let entry = tracked.get(rel);
        let prov = match &self.provenance {
            Some(p) => p.state(&self.game(instance_id)?, rel, entry),
            None => Value::Null,
        };
        let m = if let Some(e) = entry {
            json!({"tracked": true, "source": e["source"].as_str().unwrap_or(""), "project_id": e["project_id"].as_str().unwrap_or(""), "version_id": e["version_id"].as_str().unwrap_or(""),
                "version": clean_text(&e["version"], 64), "title": clean_text(&e["title"], 120), "prov": prov})
        } else {
            json!({"tracked": false, "source": "manual", "project_id": "", "version_id": "", "version": "", "title": "", "prov": prov})
        };
        Ok(m.as_object().unwrap().clone())
    }

    fn listing(
        &self,
        instance: &Value,
        folder: &str,
        wanted: &dyn Fn(&Path) -> bool,
        current: Option<(i64, i64)>,
    ) -> VxResult<Vec<Value>> {
        let id = instance["id"].as_str().unwrap();
        let game = self.game(id)?;
        let tracked = self.store.read(id)?;
        let mut rows = vec![];
        for path in self.entries(&game, folder, wanted) {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            let rel = format!("{folder}/{name}");
            let mut origin = self.origin(id, &rel, &tracked)?;
            let facts = self.facts(&path);
            let title = origin
                .remove("title")
                .and_then(|t| t.as_str().filter(|s| !s.is_empty()).map(String::from))
                .unwrap_or_else(|| {
                    if path.is_file() {
                        path.file_stem().unwrap().to_string_lossy().to_string()
                    } else {
                        name.clone()
                    }
                });
            let mut row = json!({"id": rel, "file": name, "folder": path.is_dir(), "title": clean_text(&json!(title), 120), "description": facts.description,
                "size": self.size(&path), "problem": facts.problem, "icon": facts.has_icon, "compat": fit(facts.declared.as_ref(), current),
                "formats": facts.declared.as_ref().map(|d| d.text()).unwrap_or_default()});
            for (k, v) in origin {
                row[k] = v
            }
            rows.push(row);
        }
        Ok(rows)
    }

    pub fn resource(&self, instance: &Value) -> VxResult<Vec<Value>> {
        let current = self
            .formats
            .of(instance["mc_version"].as_str().unwrap_or(""));
        self.listing(
            instance,
            RESOURCE_DIR,
            &|p| {
                (p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
                    || (p.is_dir() && p.join(MANIFEST).is_file())
            },
            current,
        )
    }

    pub fn shaders(&self, instance: &Value) -> VxResult<Vec<Value>> {
        let mut rows = self.listing(
            instance,
            SHADER_DIR,
            &|p| {
                (p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
                    || (p.is_dir() && p.join("shaders").is_dir())
            },
            None,
        )?;
        for r in &mut rows {
            let o = r.as_object_mut().unwrap();
            o.remove("compat");
            o.remove("formats");
        }
        Ok(rows)
    }
}
