//! pack_updates.py: updates, version switches and installs that go through the Discover pipeline: staged,
//! hash-checked, one undoable change. On a Horizon instance check and update go to
//! Horizon's own pack code (vx-horizon's resource_packs, pack_horizon.py).

use super::manager::{Packs, SCOPE};
use crate::content::types::{loaders_for, pick_best};
use crate::content::Content;
use crate::mods::updates::ModUpdates;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};

const KINDS: [&str; 2] = ["resourcepack", "shader"];
pub const IRIS_SLUG: &str = "iris";
pub const OPTIFINE_URL: &str = "https://optifine.net/downloads";

/// Horizon's registry resource packs (vx-horizon), which Horizon instances use instead of Discover.
pub trait HorizonPackUpdates: Send + Sync {
    fn check(&self, instance_id: &str) -> VxResult<Value>;
    fn update(&self, instance_id: &str, pack_ids: &[String], task: &Task) -> VxResult<Value>;
}

pub struct PackUpdates {
    pub content: Arc<Content>,
    pub updates: ModUpdates,
    pub packs: Arc<Packs>,
    pub horizon: std::sync::OnceLock<Arc<dyn HorizonPackUpdates>>,
}

fn name_of(p: &str) -> String {
    p.rsplit('/').next().unwrap_or(p).to_string()
}

fn horizon_gap() -> VxError {
    VxError::validation(
        "Horizon resource packs are handled by the Horizon features, which are not ported yet.",
    )
}

impl PackUpdates {
    fn on_horizon(&self, id: &str) -> VxResult<bool> {
        Ok(self.packs.instances.get(id)?["type"] == "horizon")
    }

    pub fn check(&self, instance_id: &str) -> VxResult<Value> {
        if self.on_horizon(instance_id)? {
            return match self.horizon.get() {
                Some(h) => h.check(instance_id),
                None => Err(horizon_gap()),
            };
        }
        self.updates.check(instance_id, &KINDS)
    }

    fn apply(
        &self,
        instance_id: &str,
        plans: &[Value],
        label: &str,
        task: &Task,
    ) -> VxResult<Value> {
        let instance = self.packs.instances.get(instance_id)?;
        let mut change = self.content.snapshots.begin(instance_id, label)?;
        change.scope = SCOPE.to_string();
        let renames: Vec<Value> = plans.iter().flat_map(|p| p["items"].as_array().into_iter().flatten().map(move |i| (p, i)))
            .filter(|(_, i)| i["action"] != "skip" && i["replaces"].as_str().is_some_and(|r| !r.is_empty()))
            .map(|(p, i)| json!({"old": name_of(i["replaces"].as_str().unwrap_or("")), "new": name_of(i["path"].as_str().unwrap_or("")), "shader": p["kind"] == "shader"})).collect();
        let r = self
            .content
            .applier
            .apply(instance_id, plans, task, "", Some(&mut change), (0.0, 1.0))
            .and_then(|_| self.packs.note_renames(&change.dir, &renames))
            .and_then(|_| change.commit(&[]));
        if let Err(e) = r {
            if change.restore.is_empty() && change.added.is_empty() {
                change.discard();
            } else if let Err(u) = change
                .commit(&[])
                .and_then(|_| self.content.snapshots.undo(instance_id, &change.id))
            {
                tracing::warn!("Could not roll back the failed update: {}", u.message);
            }
            return Err(e);
        }
        for r in &renames {
            self.packs.rename(
                &instance,
                r["old"].as_str().unwrap_or(""),
                r["new"].as_str().unwrap_or(""),
                r["shader"] == true,
            )?;
        }
        Ok(json!({"change_id": change.id, "label": label}))
    }

    /// The chosen packs, or every pack with an update when `pack_ids` is empty. Anything that needs a decision is
    /// left out and named.
    pub fn update(&self, instance_id: &str, pack_ids: &[String], task: &Task) -> VxResult<Value> {
        if (self.packs.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        if self.on_horizon(instance_id)? {
            let Some(h) = self.horizon.get() else {
                return Err(horizon_gap());
            };
            let out = h.update(instance_id, pack_ids, task)?;
            task.set_public(out.clone());
            return Ok(out);
        }
        task.update(Some(0.02), Some("Looking for updates"), None);
        let found = self.check(instance_id)?;
        let wanted: Vec<Value> = found["updates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|u| {
                u["downloadable"] == true
                    && (pack_ids.is_empty() || pack_ids.iter().any(|p| u["path"] == p.as_str()))
            })
            .cloned()
            .collect();
        if wanted.is_empty() {
            task.update(Some(1.0), Some("Everything is up to date"), None);
            let out = json!({"updated": 0, "skipped": [], "change_id": ""});
            task.set_public(out.clone());
            return Ok(out);
        }
        let (mut plans, mut skipped) = (vec![], vec![]);
        for u in &wanted {
            task.check_cancelled()?;
            let s = |k: &str| u[k].as_str().unwrap_or("");
            match self.content.plan(
                instance_id,
                s("source"),
                s("project_id"),
                s("kind"),
                s("version_id"),
                "",
            ) {
                Err(e) if e.code != "cancelled" => {
                    skipped.push(json!({"title": u["title"], "reason": e.message}))
                }
                Err(e) => return Err(e),
                Ok(plan) => match plan["problems"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["level"] == "blocking" || p["level"] == "warning")
                {
                    Some(p) => skipped.push(json!({"title": u["title"], "reason": p["message"]})),
                    None => plans.push(plan),
                },
            }
        }
        if plans.is_empty() {
            return Err(VxError::validation(
                skipped
                    .first()
                    .and_then(|s| s["reason"].as_str())
                    .unwrap_or("Nothing could be updated"),
            ));
        }
        let label = if plans.len() == 1 {
            format!("Updated {}", wanted[0]["title"].as_str().unwrap_or(""))
        } else {
            format!("Updated {} packs", plans.len())
        };
        let done = self.apply(instance_id, &plans, &label, task)?;
        task.update(Some(1.0), Some(&label), None);
        let out =
            json!({"updated": plans.len(), "skipped": skipped, "change_id": done["change_id"]});
        task.set_public(out.clone());
        Ok(out)
    }

    /// Another build of a pack, older or newer. Undoable.
    pub fn switch(
        &self,
        instance_id: &str,
        pack_id: &str,
        version_id: &str,
        force: bool,
        task: &Task,
    ) -> VxResult<Value> {
        if (self.packs.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let store = self.content.store.read(instance_id)?;
        let entry = store
            .get(pack_id)
            .filter(|e| {
                KINDS.contains(&e["kind"].as_str().unwrap_or(""))
                    && e["project_id"].as_str().is_some_and(|p| !p.is_empty())
            })
            .ok_or_else(|| {
                VxError::validation("Only packs installed through VortexMC can switch version")
            })?;
        let s = |k: &str| entry[k].as_str().unwrap_or("").to_string();
        let plan = self.content.plan(
            instance_id,
            &s("source"),
            &s("project_id"),
            &s("kind"),
            version_id,
            "",
        )?;
        let problems = plan["problems"].as_array().cloned().unwrap_or_default();
        if let Some(b) = problems.iter().find(|p| p["level"] == "blocking") {
            return Err(VxError::validation(b["message"].as_str().unwrap_or("")));
        }
        if let Some(w) = problems.iter().find(|p| p["level"] == "warning") {
            if !force {
                return Err(VxError::validation(w["message"].as_str().unwrap_or("")));
            }
        }
        let title = entry["title"]
            .as_str()
            .filter(|t| !t.is_empty())
            .unwrap_or(pack_id)
            .to_string();
        let done = self.apply(
            instance_id,
            &[plan],
            &format!("Changed version of {title}"),
            task,
        )?;
        let out = json!({"change_id": done["change_id"]});
        task.set_public(out.clone());
        Ok(out)
    }

    /// Iris, and Sodium through its declared dependency: the normal planner, host check and hash check. Never forced.
    pub fn install_engine(&self, instance_id: &str, task: &Task) -> VxResult<Value> {
        let instance = self.packs.instances.get(instance_id)?;
        if self.packs.detect(&instance)?["offer"] != "iris" {
            return Err(VxError::validation("Iris does not fit this instance"));
        }
        if (self.packs.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        task.update(Some(0.02), Some("Looking up Iris"), None);
        let plan = self
            .content
            .plan(instance_id, "modrinth", IRIS_SLUG, "mod", "", "")?;
        if let Some(p) = plan["problems"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["level"] == "blocking" || p["level"] == "warning")
        {
            return Err(VxError::validation(p["message"].as_str().unwrap_or("")));
        }
        let count = self.content.applier.apply(
            instance_id,
            &[plan],
            task,
            "Added Iris",
            None,
            (0.05, 0.95),
        )?;
        task.update(Some(1.0), Some(&format!("Added {count} mods")), None);
        let out = json!({"added": count});
        task.set_public(out.clone());
        Ok(out)
    }

    /// Is there an Iris build for this instance? `{available, version, reason}`. A network failure does not say no.
    pub fn lookup(&self, instance: &Value) -> VxResult<Value> {
        let offer = self.packs.detect(instance)?;
        // the offer for an instance without an engine; `detect` says "iris" only when none is installed
        if offer["offer"] != "iris" {
            return Ok(json!({"available": false, "version": "", "reason": ""}));
        }
        let (mc, loader) = (
            instance["mc_version"].as_str().unwrap_or(""),
            instance["loader"].as_str().unwrap_or(""),
        );
        let loaders = loaders_for("mod", loader);
        let client = self.content.client("modrinth")?;
        match client.versions(IRIS_SLUG, mc, &loaders) {
            Err(e) => {
                tracing::info!("No Iris lookup: {}", e.message);
                Ok(json!({"available": true, "version": "", "reason": ""}))
            }
            Ok(versions) => {
                match pick_best(&versions, mc, &loaders).filter(|b| b["downloadable"] == true) {
                    None => Ok(
                        json!({"available": false, "version": "", "reason": format!("Iris has no {loader} build for Minecraft {mc} yet.")}),
                    ),
                    Some(b) => Ok(
                        json!({"available": true, "version": b["number"].as_str().filter(|n| !n.is_empty()).or(b["name"].as_str()).unwrap_or(""), "reason": ""}),
                    ),
                }
            }
        }
    }
}
