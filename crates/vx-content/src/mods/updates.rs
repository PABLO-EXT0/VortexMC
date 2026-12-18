//! services/mod_updates.py: which installed mods have a newer build, and updating them (all, or chosen ones) as one
//! undoable change.

use super::manager::Mods;
use crate::content::store::on_disk;
use crate::content::types::{loaders_for, pick_best};
use crate::content::Content;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};

pub const WORKERS: usize = 6;

/// The title of the mod a plan updates (its main item). Not `wanted[0]`: that one may have been skipped.
fn plan_title(plan: &Value) -> &str {
    plan["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|i| i["role"] == "main")
        .and_then(|i| i["title"].as_str())
        .unwrap_or("")
}

pub struct ModUpdates {
    pub content: Arc<Content>,
    pub mods: Arc<Mods>,
}

impl ModUpdates {
    fn candidate(&self, instance: &Value, path: &str, entry: &Value) -> VxResult<Option<Value>> {
        let Some(client) = entry["source"]
            .as_str()
            .and_then(|s| self.content.clients.get(s))
        else {
            return Ok(None);
        };
        let Some(pid) = entry["project_id"].as_str().filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let kind = entry["kind"].as_str().unwrap_or("mod");
        let mc = instance["mc_version"].as_str().unwrap_or("");
        let loaders = loaders_for(kind, instance["loader"].as_str().unwrap_or(""));
        let versions = client.versions(pid, mc, &loaders)?;
        let Some(best) = pick_best(&versions, mc, &loaders) else {
            return Ok(None);
        };
        if best["id"] == entry["version_id"] {
            return Ok(None);
        }
        if let Some(mine) = versions.iter().find(|v| v["id"] == entry["version_id"]) {
            if mine["date"].as_str().unwrap_or("") >= best["date"].as_str().unwrap_or("") {
                return Ok(None); // what is installed is as new (or newer, e.g. a chosen beta)
            }
        }
        let title = entry["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or(path);
        let number = if best["number"].as_str().unwrap_or("").is_empty() {
            &best["name"]
        } else {
            &best["number"]
        };
        Ok(Some(
            json!({"path": path, "kind": kind, "title": title, "source": entry["source"], "project_id": pid, "version_id": best["id"],
            "version": number, "current": entry["version"].as_str().unwrap_or(""), "channel": best["channel"], "downloadable": best["downloadable"]}),
        ))
    }

    pub fn check(&self, instance_id: &str, kinds: &[&str]) -> VxResult<Value> {
        let instance = self.mods.instance(instance_id)?;
        let game = self.mods.instances.game_dir(instance_id)?;
        let mut tracked = vec![];
        for (p, e) in self.mods.store.read(instance_id)? {
            if e["kind"].as_str().is_some_and(|k| kinds.contains(&k))
                && on_disk(&game, &p)?.is_some()
            {
                tracked.push((p, e))
            }
        }
        let results: Vec<(String, VxResult<Option<Value>>)> = std::thread::scope(|sc| {
            let mut out = vec![];
            for chunk in tracked.chunks(WORKERS) {
                let hs: Vec<_> = chunk
                    .iter()
                    .map(|(p, e)| {
                        let inst = &instance;
                        sc.spawn(move || (p.clone(), self.candidate(inst, p, e)))
                    })
                    .collect();
                out.extend(hs.into_iter().map(|h| h.join().unwrap()));
            }
            out
        });
        let (mut found, mut failed) = (vec![], vec![]);
        for (path, outcome) in results {
            match outcome {
                Err(e) => failed.push(json!({"path": path, "message": e.message})),
                Ok(Some(c)) => found.push(c),
                Ok(None) => {}
            }
        }
        Ok(json!({"updates": found, "checked": tracked.len(), "failed": failed}))
    }

    /// Update the chosen mods (all with an update when `paths` is empty). One undoable change.
    pub fn update(&self, instance_id: &str, paths: &[String], task: &Task) -> VxResult<Value> {
        self.mods.idle(instance_id)?;
        task.update(Some(0.02), Some("Looking for updates"), None);
        let found = self.check(instance_id, &["mod"])?;
        let wanted: Vec<Value> = found["updates"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|u| {
                (paths.is_empty() || paths.iter().any(|p| u["path"] == p.as_str()))
                    && u["downloadable"] == true
            })
            .cloned()
            .collect();
        if wanted.is_empty() {
            task.update(Some(1.0), Some("Everything is up to date"), None);
            return Ok(json!({"updated": 0, "skipped": []}));
        }
        let (mut plans, mut skipped) = (vec![], vec![]);
        for (n, u) in wanted.iter().enumerate() {
            task.check_cancelled()?;
            task.update(
                Some(0.02 + 0.08 * n as f64 / wanted.len() as f64),
                Some(&format!("Checking {}", u["title"].as_str().unwrap_or(""))),
                None,
            );
            let plan = match self.content.plan(
                instance_id,
                u["source"].as_str().unwrap_or(""),
                u["project_id"].as_str().unwrap_or(""),
                "mod",
                u["version_id"].as_str().unwrap_or(""),
                "",
            ) {
                Ok(p) => p,
                Err(e) => {
                    skipped.push(json!({"title": u["title"], "reason": e.message}));
                    continue;
                }
            };
            if let Some(p) = plan["problems"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["level"] == "blocking" || p["level"] == "warning")
            {
                // anything needing a decision is left for the person to do one by one
                skipped.push(json!({"title": u["title"], "reason": p["message"]}));
                continue;
            }
            plans.push(plan);
        }
        if plans.is_empty() {
            return Err(VxError::validation(
                skipped
                    .first()
                    .and_then(|s| s["reason"].as_str())
                    .unwrap_or("Nothing could be updated"),
            ));
        }
        let label = if plans.len() > 1 {
            format!("Updated {} mods", plans.len())
        } else {
            format!("Updated {}", plan_title(&plans[0]))
        };
        self.content
            .applier
            .apply(instance_id, &plans, task, &label, None, (0.05, 0.95))?;
        self.content.after_mods_changed(instance_id, "mod");
        task.update(
            Some(1.0),
            Some(
                &(label.clone()
                    + &if skipped.is_empty() {
                        String::new()
                    } else {
                        format!(" ({} skipped)", skipped.len())
                    }),
            ),
            None,
        );
        Ok(json!({"updated": plans.len(), "skipped": skipped}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_mod_that_was_updated_not_the_first_candidate() {
        let plan = json!({"items": [
            {"role": "dependency", "title": "Lib"},
            {"role": "main", "title": "Real Mod"},
        ]});
        assert_eq!(plan_title(&plan), "Real Mod");
        assert_eq!(plan_title(&json!({"items": []})), "");
    }
}
