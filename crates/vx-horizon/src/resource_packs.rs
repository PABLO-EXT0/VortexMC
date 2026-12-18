//! Resource packs from Horizon's registry: `resourcepacks/<name>.zip` (pack_horizon.py). Same checks as every registry
//! file (URL shape, size, SHA-256, signature when the project has a key), then the zip's own structure. Updates are one
//! undoable change.

use crate::browser::{blocked, clean};
use crate::registry::Registry;
use crate::store::ModStore;
use crate::Span;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_content::content::snapshots::Snapshots;
use vx_content::packs::manager::{Packs, SCOPE};
use vx_content::packs::meta::check_pack_zip;
use vx_content::packs::scan::RESOURCE_DIR;
use vx_core::audit::AuditLog;
use vx_core::fsutil::replace_file;
use vx_core::security::{hash_file, safe_join};
use vx_core::VxResult;
use vx_game::instances::Instances;

pub struct HorizonResourcePacks {
    pub registry: Arc<Registry>,
    pub instances: Arc<Instances>,
    pub snaps: Arc<Snapshots>,
    pub packs: Arc<Packs>,
    pub audit: Arc<AuditLog>,
}

impl HorizonResourcePacks {
    fn place(
        &self,
        instance: &Value,
        project: &Value,
        version: &Value,
        task: &Span,
    ) -> VxResult<(String, Value)> {
        let path = self.registry.fetch(project, version, task, (0.0, 1.0))?;
        self.registry.verify_download(&path, project, version)?;
        check_pack_zip(&path, "resourcepack")?;
        let game = self
            .instances
            .game_dir(instance["id"].as_str().unwrap_or(""))?;
        let name = crate::pystr(&version["file"]["name"]);
        let target = safe_join(&game, &format!("{RESOURCE_DIR}/{name}"))?;
        if let Some(p) = target.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        let staged = target.with_file_name(format!(".{name}.part"));
        std::fs::copy(&path, &staged).map_err(|e| crate::fs_err(&e, &path))?;
        replace_file(&staged, &target).map_err(|e| {
            let _ = std::fs::remove_file(&staged);
            crate::fs_err(&e, &target)
        })?;
        let key = if vx_core::bridge::truthy(&project["key"]) {
            project["key"].clone()
        } else {
            json!("")
        };
        let note = json!({"source": "registry", "project": project["id"], "version": clean(&version["version"], 64), "key": key,
                          "sha256": hash_file(&target, "sha256").map_err(|e| crate::fs_err(&e, &target))?});
        ModStore::new(&game).note_source(&format!("{RESOURCE_DIR}/{name}"), note.clone())?;
        Ok((name, note))
    }

    pub fn install(
        &self,
        instance: &Value,
        project: &Value,
        version: &Value,
        task: &Span,
    ) -> VxResult<Value> {
        let (_, note) = self.place(instance, project, version, task)?;
        self.audit.record(
            "horizon_mod_installed",
            &[
                ("instance", instance["id"].clone()),
                ("mod", project["id"].clone()),
                ("sha256", json!(crate::cutv(&note["sha256"], 16))),
                ("source", json!("registry")),
            ],
        );
        Ok(json!({"id": project["id"], "kind": "resourcepack", "version": note["version"]}))
    }

    fn candidates(&self, instance: &Value) -> VxResult<Vec<Value>> {
        let game = self
            .instances
            .game_dir(instance["id"].as_str().unwrap_or(""))?;
        let mc = if vx_core::bridge::truthy(&instance["mc_version"]) {
            crate::pystr(&instance["mc_version"])
        } else {
            String::new()
        };
        let mut out = Vec::new();
        for (rel, note) in ModStore::new(&game).sources() {
            if !rel.starts_with(&format!("{RESOURCE_DIR}/"))
                || !note.is_object()
                || !note["project"].is_string()
            {
                continue;
            }
            // not the registry's file: never replaced by id alone
            let Some((project, mine)) = self.registry.find_file(
                &crate::pystr(&note["project"]),
                &crate::pystr(&note["sha256"]),
            ) else {
                continue;
            };
            let Some(newest) = self.registry.newest(&project, &mc) else {
                continue;
            };
            let versions = Registry::versions(&project);
            let (at_mine, at_new) = (
                versions.iter().position(|v| *v == mine),
                versions.iter().position(|v| *v == newest),
            );
            if newest == mine || at_mine <= at_new || !blocked(&project, &newest).is_empty() {
                continue;
            }
            if vx_core::bridge::truthy(&note["key"]) && note["key"] != project["key"] {
                continue; // signed with another key: refused, as for mods
            }
            let title = match clean(&project["name"], 120) {
                t if t.is_empty() => crate::pystr(&project["id"]),
                t => t,
            };
            out.push(json!({"path": rel, "kind": "resourcepack", "title": title, "version": clean(&newest["version"], 64),
                "current": clean(&note["version"], 64), "downloadable": true, "note": note, "project": project, "latest": newest}));
        }
        Ok(out)
    }

    pub fn check(&self, instance_id: &str) -> VxResult<Value> {
        let _ = self.registry.index(true); // the saved index still answers
        let rows = self.candidates(&self.instances.get(instance_id)?)?;
        let updates: Vec<Value> = rows
            .iter()
            .map(|r| {
                Value::Object(
                    [
                        "path",
                        "kind",
                        "title",
                        "version",
                        "current",
                        "downloadable",
                    ]
                    .iter()
                    .map(|k| (k.to_string(), r[*k].clone()))
                    .collect(),
                )
            })
            .collect();
        Ok(json!({"updates": updates, "checked": rows.len(), "failed": []}))
    }

    pub fn update(&self, instance_id: &str, pack_ids: &[String], task: &Span) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        let wanted: Vec<Value> = self
            .candidates(&instance)?
            .into_iter()
            .filter(|r| pack_ids.is_empty() || pack_ids.iter().any(|p| r["path"] == p.as_str()))
            .collect();
        if wanted.is_empty() {
            return Ok(json!({"updated": 0, "skipped": [], "change_id": ""}));
        }
        let game = self.instances.game_dir(instance_id)?;
        let label = if wanted.len() == 1 {
            format!("Updated {}", crate::pystr(&wanted[0]["title"]))
        } else {
            format!("Updated {} packs", wanted.len())
        };
        let mut change = self.snaps.begin(instance_id, &label)?;
        change.scope = SCOPE.to_string();
        let (mut renames, mut added) = (Vec::new(), Vec::new());
        let n_all = wanted.len() as f64;
        let r = (|| -> VxResult<()> {
            for (n, row) in wanted.iter().enumerate() {
                let path = crate::pystr(&row["path"]);
                change.save(&path)?;
                let old = path.rsplit('/').next().unwrap_or(&path).to_string();
                let (name, _) = self.place(
                    &instance,
                    &row["project"],
                    &row["latest"],
                    &task.sub(n as f64 / n_all, (n + 1) as f64 / n_all),
                )?;
                added.push(format!("{RESOURCE_DIR}/{name}"));
                if name != old {
                    let _ = std::fs::remove_file(safe_join(&game, &path)?);
                }
                renames
                    .push(json!({"old": old, "new": name, "shader": false, "note": row["note"]}));
            }
            self.packs.note_renames(&change.dir, &renames)?;
            change.commit(&added)
        })();
        if let Err(e) = r {
            change.discard();
            return Err(e);
        }
        for r in &renames {
            if r["old"] != r["new"] {
                // the change is applied and committed: a failed rename is logged, not an error
                if let Err(e) = self.packs.rename(
                    &instance,
                    &crate::pystr(&r["old"]),
                    &crate::pystr(&r["new"]),
                    false,
                ) {
                    tracing::warn!(
                        "Could not carry over the settings of {}: {}",
                        r["old"],
                        e.message
                    );
                }
            }
        }
        Ok(json!({"updated": wanted.len(), "skipped": [], "change_id": change.id}))
    }
}
