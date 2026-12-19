//! services/removal.py: removing worlds and whole instances. Worlds go to the world trash; instances go to the
//! trash (with Undo) or are deleted for good after the person decides. A recent-enough backup skips the question.

use crate::backups::Backups;
use crate::fsx::{remove_tree, tree_size, SIZE_STOP};
use crate::trash::Trash;
use crate::world_facts::session_locked;
use crate::world_trash::WorldTrash;
use crate::worlds::{IsActive, Worlds};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;
use vx_core::audit::AuditLog;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub struct Removal {
    pub instances: Arc<Instances>,
    pub worlds: Arc<Worlds>,
    pub backups: Arc<Backups>,
    pub trash: Arc<Trash>,
    audit: Arc<AuditLog>,
    is_active: IsActive,
    pub world_trash: Option<Arc<WorldTrash>>,
}

fn check_mode(mode: &str) -> VxResult<()> {
    if mode == "trash" || mode == "permanent" {
        Ok(())
    } else {
        Err(VxError::validation("mode must be trash or permanent"))
    }
}

impl Removal {
    pub fn new(
        instances: Arc<Instances>,
        worlds: Arc<Worlds>,
        backups: Arc<Backups>,
        trash: Arc<Trash>,
        audit: Arc<AuditLog>,
        is_active: IsActive,
        world_trash: Option<Arc<WorldTrash>>,
    ) -> Self {
        Self {
            instances,
            worlds,
            backups,
            trash,
            audit,
            is_active,
            world_trash,
        }
    }

    fn backed_up(&self, instance_id: &str, kind: &str, world: &str) -> usize {
        // a damaged backup folder just means "no known backup"
        self.backups
            .list(instance_id)
            .map(|l| {
                l.iter()
                    .filter(|b| b["kind"] == kind && (kind == "instance" || b["world"] == world))
                    .count()
            })
            .unwrap_or(0)
    }

    fn info(&self, path: &Path, name: &str, backups: usize) -> Value {
        let size = tree_size(path, SIZE_STOP);
        json!({"name": name, "size": size, "fits": self.trash.fits(size), "backups": backups,
            "needs_confirm": backups == 0, "keep_days": (self.trash.keep_seconds() / 86400.0) as i64})
    }

    pub fn instance_info(&self, instance_id: &str) -> VxResult<Value> {
        let inst = self.instances.get(instance_id)?;
        Ok(self.info(
            &self.instances.dir(instance_id)?,
            inst["name"].as_str().unwrap_or(""),
            self.backed_up(instance_id, "instance", ""),
        ))
    }

    pub fn remove_instance(&self, instance_id: &str, mode: &str) -> VxResult<Value> {
        check_mode(mode)?;
        let inst = self.instances.get(instance_id)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let folder = self.instances.dir(instance_id)?;
        if mode == "permanent" {
            let size = tree_size(&folder, SIZE_STOP);
            self.instances.delete(instance_id)?;
            self.audit.record(
                "delete",
                &[
                    ("kind", json!("instance")),
                    ("label", inst["name"].clone()),
                    ("size", json!(size)),
                    ("instance", json!(instance_id)),
                ],
            );
            return Ok(json!({"mode": mode, "trash_id": ""}));
        }
        let item = self.trash.put(
            "instance",
            &folder,
            inst["name"].as_str().unwrap_or(""),
            instance_id,
            None,
        )?;
        Ok(json!({"mode": mode, "trash_id": item["id"]}))
    }

    /// A broken instance folder (one `list_instances` reports) goes to the trash, with Undo.
    pub fn remove_broken_instance(&self, folder: &str) -> VxResult<Value> {
        let path = self.instances.broken_folder(folder)?;
        let item = self.trash.put("instance", &path, folder, folder, None)?;
        Ok(json!({"mode": "trash", "trash_id": item["id"]}))
    }

    pub fn world_info(&self, instance_id: &str, world: &Value) -> VxResult<Value> {
        let folder = self.worlds.path(instance_id, world)?;
        let name = folder.file_name().unwrap().to_string_lossy().to_string();
        let mut info = self.info(&folder, &name, self.backed_up(instance_id, "world", &name));
        if let Some(wt) = &self.world_trash {
            let cap = wt.would_overflow(info["size"].as_i64().unwrap_or(0));
            info["fits"] = json!(true);
            info["keep_days"] = wt.stats()["keep_days"].clone();
            info["world_trash"] = json!(true);
            info["over_cap"] = cap["over"].clone();
            info["make_room"] = cap["ids"].clone();
            info["make_room_names"] = cap["names"].clone();
        }
        Ok(info)
    }

    pub fn remove_world(&self, instance_id: &str, world: &Value, mode: &str) -> VxResult<Value> {
        check_mode(mode)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let folder = self.worlds.path(instance_id, world)?;
        let name = folder.file_name().unwrap().to_string_lossy().to_string();
        if let Some(wt) = &self.world_trash {
            if session_locked(&folder) {
                return Err(VxError::validation(format!(
                    "{name} is open in the game. Close it first."
                )));
            }
            let item = wt.put(instance_id, &folder, "delete", None)?;
            return Ok(json!({"mode": "trash", "trash_id": item["id"], "world_trash": true}));
        }
        if mode == "permanent" {
            let size = tree_size(&folder, SIZE_STOP);
            remove_tree(&folder)?;
            self.audit.record(
                "delete",
                &[
                    ("kind", json!("world")),
                    ("label", json!(name)),
                    ("size", json!(size)),
                    ("instance", json!(instance_id)),
                ],
            );
            return Ok(json!({"mode": mode, "trash_id": ""}));
        }
        let item = self.trash.put("world", &folder, &name, instance_id, None)?;
        Ok(json!({"mode": mode, "trash_id": item["id"]}))
    }
}
