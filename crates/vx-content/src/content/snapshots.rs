//! services/mod_snapshots.py: undoable changes to an instance's content: `instances/<id>/history/<change>/`. Before a
//! mod is replaced, updated or deleted, its old file and content.json entry are copied here. Undoing a change removes
//! what it added and puts the old files back. The newest KEEP changes are kept.

use super::store::{with_disabled, ContentStore};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_core::fsutil::{inside, read_json, write_json};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const KEEP: usize = 10;

/// One change being recorded. Call `save` before touching a file, `commit` when the change is done.
pub struct Change {
    snaps: Arc<Snapshots>,
    pub instance_id: String,
    pub label: String,
    pub id: String,
    pub dir: PathBuf,
    pub restore: Vec<Value>,
    /// files this change created; `commit` adds them to what it was given
    pub added: Vec<String>,
    /// "packs": listed on the Packs page, not in the mod manager
    pub scope: String,
}

impl Change {
    /// Copy the file at `path` (turned on or off) and its entry, if it exists.
    pub fn save(&mut self, path: &str) -> VxResult<()> {
        let game = self.snaps.instances.game_dir(&self.instance_id)?;
        let plain = inside(&game, path)?;
        for (actual, disabled) in [(plain.clone(), false), (with_disabled(&plain), true)] {
            if actual.is_file() {
                if self
                    .restore
                    .iter()
                    .any(|r| r["path"] == path && r["disabled"] == disabled)
                {
                    continue;
                }
                let n = self.restore.len();
                std::fs::create_dir_all(self.dir.join("files"))?;
                std::fs::copy(&actual, self.dir.join("files").join(n.to_string()))?;
                let entry = self
                    .snaps
                    .store
                    .read(&self.instance_id)?
                    .get(path)
                    .cloned()
                    .unwrap_or(Value::Null);
                self.restore
                    .push(json!({"path": path, "n": n, "disabled": disabled, "entry": entry}));
            }
        }
        Ok(())
    }

    pub fn commit(&self, added: &[String]) -> VxResult<()> {
        let mut all: Vec<String> = vec![];
        for p in self.added.iter().chain(added) {
            if !all.contains(p) {
                all.push(p.clone())
            }
        }
        if self.restore.is_empty() && all.is_empty() {
            return Ok(());
        }
        write_json(
            &self.dir.join("manifest.json"),
            &json!({"id": self.id, "label": self.label, "time": vx_core::now(),
            "restore": self.restore, "added": all, "scope": self.scope}),
            false,
        )?;
        self.snaps.prune(&self.instance_id)
    }

    pub fn discard(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub struct Snapshots {
    pub instances: Arc<Instances>,
    pub store: Arc<ContentStore>,
}

impl Snapshots {
    pub fn new(instances: Arc<Instances>, store: Arc<ContentStore>) -> Arc<Self> {
        Arc::new(Self { instances, store })
    }

    pub fn root(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("history"))
    }

    pub fn begin(self: &Arc<Self>, id: &str, label: &str) -> VxResult<Change> {
        let cid = format!(
            "{}-{}",
            (vx_core::now() * 1000.0) as i64,
            &uuid::Uuid::new_v4().simple().to_string()[..4]
        );
        Ok(Change {
            snaps: self.clone(),
            instance_id: id.into(),
            label: label.chars().take(120).collect(),
            dir: self.root(id)?.join(&cid),
            id: cid,
            restore: vec![],
            added: vec![],
            scope: String::new(),
        })
    }

    pub fn list(&self, id: &str) -> VxResult<Vec<Value>> {
        let root = self.root(id)?;
        let mut dirs: Vec<_> = std::fs::read_dir(&root)
            .map(|rd| rd.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        dirs.sort();
        dirs.reverse();
        let mut out = vec![];
        for d in dirs {
            let name = d.file_name().unwrap().to_string_lossy().to_string();
            if let Some(m) = read_json(&d.join("manifest.json")).filter(|m| m["id"] == name) {
                let n = |k: &str| m[k].as_array().map(Vec::len).unwrap_or(0);
                out.push(json!({"id": m["id"], "label": m["label"].as_str().unwrap_or(""), "time": m["time"].as_f64().map(|t| json!(t)).unwrap_or(json!(0)),
                    "files": n("restore") + n("added"), "scope": m["scope"].as_str().unwrap_or("")}));
            }
        }
        Ok(out)
    }

    pub fn prune(&self, id: &str) -> VxResult<()> {
        for old in self.list(id)?.iter().skip(KEEP) {
            let _ = std::fs::remove_dir_all(self.root(id)?.join(old["id"].as_str().unwrap()));
        }
        Ok(())
    }

    /// Delete undo history older than `max_age_s` in every instance (the count cap still applies separately).
    pub fn purge_old(&self, max_age_s: f64) -> usize {
        let (mut gone, now) = (0, vx_core::now());
        let (found, _) = self.instances.list();
        for inst in found {
            let id = inst["id"].as_str().unwrap();
            for c in self.list(id).unwrap_or_default() {
                if now - c["time"].as_f64().unwrap_or(0.0) > max_age_s {
                    let _ = std::fs::remove_dir_all(
                        self.root(id).unwrap().join(c["id"].as_str().unwrap()),
                    );
                    gone += 1;
                }
            }
        }
        gone
    }

    /// Put everything back as it was before the change. Returns its label.
    pub fn undo(&self, id: &str, change_id: &str) -> VxResult<String> {
        if !change_id
            .replace('-', "")
            .chars()
            .all(char::is_alphanumeric)
            || change_id.replace('-', "").is_empty()
        {
            return Err(VxError::validation("Bad change id"));
        }
        let d = self.root(id)?.join(change_id);
        let Some(m) = read_json(&d.join("manifest.json")).filter(Value::is_object) else {
            return Err(VxError::not_found("That change can no longer be undone"));
        };
        let game = self.instances.game_dir(id)?;
        let added: Vec<String> = m["added"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        let restore: Vec<&Value> = m["restore"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r.is_object() && r["path"].is_string())
            .collect();
        for r in &restore {
            // check everything first so an undo never half-happens
            let path = r["path"].as_str().unwrap();
            let plain = inside(&game, path)?;
            if !added.iter().any(|a| a == path)
                && (plain.exists() || with_disabled(&plain).exists())
            {
                return Err(VxError::validation(format!(
                    "{} exists again, so this change cannot be undone safely.",
                    plain.file_name().unwrap().to_string_lossy()
                )));
            }
            if !d.join("files").join(crate::pystr(&r["n"])).is_file() {
                return Err(VxError::not_found(
                    "The saved files for this change are gone",
                ));
            }
        }
        for path in &added {
            let plain = inside(&game, path)?;
            let _ = std::fs::remove_file(&plain);
            let _ = std::fs::remove_file(with_disabled(&plain));
        }
        // restore what can be restored: one file that fails does not stop the others, and its saved copy is kept
        let mut entries = Map::new();
        let mut failed: Vec<String> = vec![];
        for r in &restore {
            let path = r["path"].as_str().unwrap();
            let step = (|| -> VxResult<()> {
                let plain = inside(&game, path)?;
                let target = if r["disabled"] == true {
                    with_disabled(&plain)
                } else {
                    plain
                };
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p)?;
                }
                // a partly written file left at the target is not the original: remove it first
                let _ = std::fs::remove_file(&target);
                crate::fsx::mv(&d.join("files").join(crate::pystr(&r["n"])), &target)?;
                Ok(())
            })();
            match step {
                Ok(()) => {
                    if r["entry"].is_object() {
                        entries.insert(path.to_string(), r["entry"].clone());
                    }
                }
                Err(e) => failed.push(format!("{path}: {e}")),
            }
        }
        let gone: Vec<String> = added
            .iter()
            .filter(|p| !entries.contains_key(*p))
            .cloned()
            .collect();
        self.store.put(id, &entries, &gone)?;
        if !failed.is_empty() {
            // keep the saved copies so the failed files can still be restored by hand
            return Err(VxError::fs(format!(
                "Could not put back {} file(s): {}",
                failed.len(),
                failed.join("; ")
            )));
        }
        let _ = std::fs::remove_dir_all(&d);
        Ok(m["label"].as_str().unwrap_or("").to_string())
    }
}
