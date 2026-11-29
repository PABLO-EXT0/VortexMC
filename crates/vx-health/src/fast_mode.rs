//! fast_mode.py: a short, fixed list of well-known Fabric performance mods, resolved against Modrinth at install time.
//! Only mods that have a build for the instance's Minecraft version are offered. The UI sends slugs only; the list below
//! is the allowlist and the download itself goes through the normal planner, host check and hash verification.

use serde_json::{json, Value};
use std::sync::Arc;
use vx_content::content::types::pick_best;
use vx_content::content::Content;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const LOADERS: [&str; 1] = ["fabric"];
/// slug, name, what it does, tier
pub const CURATED: [(&str, &str, &str, &str); 6] = [
    ("sodium", "Sodium", "Faster, smoother rendering", "core"),
    (
        "lithium",
        "Lithium",
        "Faster game logic, same behavior",
        "core",
    ),
    ("ferrite-core", "FerriteCore", "Uses less memory", "core"),
    (
        "modernfix",
        "ModernFix",
        "Quicker startup, less memory",
        "core",
    ),
    (
        "immediatelyfast",
        "ImmediatelyFast",
        "Faster text and menu drawing",
        "extra",
    ),
    (
        "entityculling",
        "Entity Culling",
        "Skips drawing what you cannot see",
        "extra",
    ),
];

pub fn slugs() -> Vec<&'static str> {
    CURATED.iter().map(|c| c.0).collect()
}

/// None = everything available. Anything outside the list is refused.
pub fn check_slugs(v: &Value) -> VxResult<Option<Vec<String>>> {
    if v.is_null() {
        return Ok(None);
    }
    match v.as_array() {
        Some(a)
            if a.len() <= CURATED.len()
                && a.iter()
                    .all(|s| s.as_str().is_some_and(|s| slugs().contains(&s))) =>
        {
            let mut out: Vec<String> = vec![];
            for s in a {
                let s = s.as_str().unwrap().to_string();
                if !out.contains(&s) {
                    out.push(s)
                }
            }
            Ok(Some(out))
        }
        _ => Err(VxError::validation("Unknown performance mod")),
    }
}

pub struct FastMode {
    pub content: Arc<Content>,
    pub instances: Arc<Instances>,
    pub is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl FastMode {
    /// Every curated mod with `available` for this Minecraft version (and `installed` for an instance).
    pub fn catalog(&self, mc: &str, instance_id: &str) -> VxResult<Vec<Value>> {
        let client = self.content.client("modrinth")?;
        let loaders: Vec<String> = LOADERS.iter().map(|s| s.to_string()).collect();
        let (client, loaders) = (&client, &loaders);
        let rows: Vec<Value> = std::thread::scope(|s| {
            let hs: Vec<_> = CURATED.iter().map(|(slug, title, does, tier)| s.spawn(move || {
                let mut out = json!({"slug": slug, "title": title, "does": does, "tier": tier, "available": false, "version": "", "installed": false, "reason": ""});
                match client.versions(slug, mc, loaders) {
                    Err(e) if e.code == "not_found" => out["reason"] = json!("Not found on Modrinth."),
                    Err(e) => { out["error"] = json!(e.code); out["reason"] = json!(e.message) }
                    Ok(v) => match pick_best(&v, mc, loaders).filter(|b| b["downloadable"] == true) {
                        None => out["reason"] = json!(format!("No Fabric build for Minecraft {mc} yet.")),
                        Some(best) => {
                            out["available"] = json!(true);
                            out["version"] = best["number"].as_str().filter(|n| !n.is_empty()).map(|n| json!(n)).unwrap_or(best["name"].clone());
                            if !instance_id.is_empty() && self.content.store.find(instance_id, "modrinth", best["project_id"].as_str().unwrap_or("")).ok().flatten().is_some() {
                                out["installed"] = json!(true);
                            }
                        }
                    },
                }
                out
            })).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        if rows.iter().all(|r| r.get("error").is_some()) {
            return Err(VxError::network("Could not reach Modrinth to look up the performance mods. Check the connection and try again."));
        }
        Ok(rows)
    }

    pub fn install(
        &self,
        instance_id: &str,
        chosen: Option<&[String]>,
        task: &Task,
    ) -> VxResult<Value> {
        let inst = self.instances.get(instance_id)?;
        if inst["type"] == "horizon" || inst["loader"] != "fabric" {
            return Err(VxError::validation(
                "Performance mods are for Fabric instances. Switch this instance to Fabric first.",
            ));
        }
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        task.update(Some(0.02), Some("Looking up builds"), None);
        let rows = self.catalog(inst["mc_version"].as_str().unwrap_or(""), instance_id)?;
        let wanted: Vec<String> = chosen
            .map(|c| c.to_vec())
            .unwrap_or_else(|| slugs().into_iter().map(String::from).collect());
        let (mut plans, mut skipped, mut titles) = (vec![], vec![], vec![]);
        for slug in &wanted {
            let row = rows
                .iter()
                .find(|r| r["slug"] == slug.as_str())
                .cloned()
                .unwrap_or(Value::Null);
            let title = row["title"].clone();
            if row["installed"] == true {
                continue;
            }
            if row["available"] != true {
                skipped.push(json!({"slug": slug, "title": title, "reason": row["reason"].as_str().filter(|r| !r.is_empty()).unwrap_or("Not available")}));
                continue;
            }
            match self
                .content
                .plan(instance_id, "modrinth", slug, "mod", "", "")
            {
                Err(e) => skipped.push(json!({"slug": slug, "title": title, "reason": e.message})),
                Ok(plan) => match plan["problems"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|p| p["level"] == "blocking" || p["level"] == "warning")
                {
                    // a conflict or an existing file: leave the decision to the Discover page, never force here
                    Some(bad) => skipped
                        .push(json!({"slug": slug, "title": title, "reason": bad["message"]})),
                    None => {
                        plans.push(plan);
                        titles.push(title)
                    }
                },
            }
        }
        let count = if plans.is_empty() {
            0
        } else {
            self.content
                .applier
                .apply(instance_id, &plans, task, "", None, (0.05, 0.95))?
        };
        let n = titles.len();
        let msg = if n > 0 {
            format!("Added {n} performance mod{}", if n != 1 { "s" } else { "" })
        } else {
            "Nothing new to add".into()
        };
        task.update(
            Some(1.0),
            Some(&format!(
                "{msg}{}",
                if skipped.is_empty() {
                    String::new()
                } else {
                    format!(", {} skipped", skipped.len())
                }
            )),
            None,
        );
        task.set_public(json!({"added": titles, "skipped": skipped}));
        Ok(json!({"added": titles, "skipped": skipped, "files": count}))
    }
}
