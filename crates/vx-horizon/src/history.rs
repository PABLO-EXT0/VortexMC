//! Undo for Horizon mod updates: `instances/<id>/horizon-history/<change>/` (horizon_history.py).
//! Before files are replaced, the old copies, their source notes and whether each was on are kept here, so a whole
//! update-all goes back in one step. The record is on disk, so nothing in it is trusted: paths are re-checked.

use crate::store::{set_enabled, ModStore, FOLDERS};
use crate::{list_dir, name_of, now};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::fsutil::{read_json, replace_file, write_json};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const KEEP: usize = 10;

fn mod_path(game_dir: &Path, relative: &Value) -> VxResult<PathBuf> {
    if let Some(r) = relative.as_str().filter(|r| r.matches('/').count() == 1) {
        for (_, folder, suf) in FOLDERS {
            if r.starts_with(&format!("{folder}/")) && r.ends_with(suf) {
                return safe_join(game_dir, r);
            }
        }
    }
    Err(VxError::validation(
        "That change names a file outside the mod folders",
    ))
}

pub struct Change {
    history: History,
    instance_id: String,
    label: String,
    pub id: String,
    pub dir: PathBuf,
    saved: Vec<Value>,
    added: Vec<String>,
}

impl Change {
    pub fn save(&mut self, row: &Value, note: Option<&Value>) -> VxResult<()> {
        let store = self.history.store(&self.instance_id)?;
        let source = mod_path(&store.game_dir, &row["file"])?;
        let files = self.dir.join("files");
        std::fs::create_dir_all(&files).map_err(|e| crate::fs_err(&e, &files))?;
        let n = self.saved.len();
        std::fs::copy(&source, files.join(n.to_string()))
            .map_err(|e| crate::fs_err(&e, &source))?;
        self.saved.push(json!({"file": row["file"], "n": n, "id": row["id"], "on": vx_core::bridge::truthy(&row["enabled"]),
            "note": note.cloned().unwrap_or(Value::Null), "version": row.get("version").cloned().unwrap_or(json!(""))}));
        Ok(())
    }

    pub fn commit(&self) -> VxResult<String> {
        write_json(
            &self.dir.join("manifest.json"),
            &json!({"id": self.id, "label": self.label, "time": now(), "saved": self.saved, "added": self.added}),
            false,
        )?;
        self.history.prune(&self.instance_id);
        Ok(self.id.clone())
    }

    /// A change that failed part-way: put back what it already touched, then forget it.
    pub fn roll_back(&self) -> VxResult<()> {
        let r = self
            .history
            .put_back(&self.instance_id, &self.dir, &self.saved, &self.added);
        crate::rmtree(&self.dir);
        r
    }
}

#[derive(Clone)]
pub struct History {
    pub instances: Arc<Instances>,
}

impl History {
    pub fn root(&self, instance_id: &str) -> VxResult<PathBuf> {
        let g = self.instances.game_dir(instance_id)?;
        Ok(g.parent().unwrap_or(&g).join("horizon-history"))
    }

    pub fn store(&self, instance_id: &str) -> VxResult<ModStore> {
        Ok(ModStore::new(self.instances.game_dir(instance_id)?))
    }

    pub fn begin(&self, instance_id: &str, label: &str) -> VxResult<Change> {
        let id = format!(
            "{}-{}",
            (now() * 1000.0) as i64,
            &uuid::Uuid::new_v4().simple().to_string()[..4]
        );
        Ok(Change {
            history: self.clone(),
            instance_id: instance_id.into(),
            label: crate::cut(label, 120),
            dir: self.root(instance_id)?.join(&id),
            id,
            saved: vec![],
            added: vec![],
        })
    }

    pub fn list(&self, instance_id: &str) -> Vec<Value> {
        let Ok(root) = self.root(instance_id) else {
            return vec![];
        };
        let mut dirs = list_dir(&root);
        dirs.reverse();
        dirs.into_iter()
            .filter_map(|d| {
                let m = read_json(&d.join("manifest.json")).filter(|m| m.is_object() && m["id"] == name_of(&d).as_str())?;
                let label = m.get("label").map(|l| crate::cutv(l, 120)).unwrap_or_default();
                Some(json!({"id": m["id"], "label": label, "time": m.get("time").cloned().unwrap_or(json!(0)),
                    "files": m["saved"].as_array().map_or(0, |a| a.len())}))
            })
            .collect()
    }

    pub fn prune(&self, instance_id: &str) {
        let Ok(root) = self.root(instance_id) else {
            return;
        };
        for old in self.list(instance_id).iter().skip(KEEP) {
            crate::rmtree(&root.join(crate::pystr(&old["id"])));
        }
    }

    pub fn put_back(
        &self,
        instance_id: &str,
        folder: &Path,
        saved: &[Value],
        added: &[String],
    ) -> VxResult<()> {
        let store = self.store(instance_id)?;
        for relative in added {
            let _ = std::fs::remove_file(mod_path(&store.game_dir, &json!(relative))?);
        }
        for item in saved {
            let source = folder.join("files").join(crate::pystr(&item["n"]));
            if !source.is_file() {
                return Err(VxError::not_found(
                    "The saved files for this change are gone",
                ));
            }
            let target = mod_path(&store.game_dir, &item["file"])?;
            let part = target.with_file_name(format!(".{}.part", name_of(&target)));
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
            }
            std::fs::copy(&source, &part).map_err(|e| crate::fs_err(&e, &source))?;
            replace_file(&part, &target).map_err(|e| crate::fs_err(&e, &target))?;
            if item["note"].is_object() {
                store.note_source(&crate::pystr(&item["file"]), item["note"].clone())?;
            }
            if let Some(id) = item["id"].as_str().filter(|i| !i.is_empty()) {
                set_enabled(&store.game_dir, id, item["on"] == true)?;
            }
        }
        Ok(())
    }

    pub fn undo(&self, instance_id: &str, change_id: &Value) -> VxResult<String> {
        let ok = change_id.as_str().filter(|c| {
            let plain: String = c.replace('-', "");
            !plain.is_empty() && plain.chars().all(char::is_alphanumeric) && c.chars().count() <= 40
        });
        let Some(change_id) = ok else {
            return Err(VxError::validation("Bad change id"));
        };
        let folder = self.root(instance_id)?.join(change_id);
        let Some(m) = read_json(&folder.join("manifest.json"))
            .filter(|m| m.is_object() && m["id"] == change_id)
        else {
            return Err(VxError::not_found("That update can no longer be undone"));
        };
        let saved: Vec<Value> = m["saved"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i.is_object())
            .cloned()
            .collect();
        let added: Vec<String> = m["added"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().map(String::from))
            .collect();
        self.put_back(instance_id, &folder, &saved, &added)?;
        crate::rmtree(&folder);
        Ok(m.get("label").map(crate::pystr).unwrap_or_default())
    }
}
