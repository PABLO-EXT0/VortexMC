//! services/content.py: discover + install: one search over Modrinth and CurseForge, versions, install plans and
//! installs. Installs download into a staging folder first and only move into the instance when every file arrived and
//! verified, so a failed dependency never leaves a half-installed mod behind.

use super::apply::Applier;
use super::plan::{PlanRequest, Planner};
use super::snapshots::Snapshots;
use super::source::Source;
use super::store::ContentStore;
use super::types::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;
use vx_net::downloader::Downloader;

pub const PAGE_SIZE: i64 = 20;

/// The message of the error an install with warnings returns until it is forced (`force` = true).
pub const NEEDS_CONFIRMATION: &str = "This install needs your confirmation first.";

pub struct SearchArgs<'a> {
    pub query: &'a str,
    pub kind: &'a str,
    pub sources: &'a [String],
    pub mc: &'a str,
    pub loader: &'a str,
    pub category: &'a str,
    pub sort: &'a str,
    pub page: i64,
    pub show_incompatible: bool,
}

type IsActive = Arc<dyn Fn(&str) -> bool + Send + Sync>;
type KeyFn = Arc<dyn Fn() -> Option<String> + Send + Sync>;
/// Runs with an instance id after a mod is installed or updated (set by the services, see mods::checks).
pub type ModHook = Box<dyn Fn(&str) + Send + Sync>;

pub struct Content {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub clients: HashMap<String, Arc<dyn Source>>,
    pub store: Arc<ContentStore>,
    pub planner: Planner,
    pub snapshots: Arc<Snapshots>,
    pub applier: Applier,
    is_active: IsActive,
    cf_key: KeyFn,
    host_ok: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    /// set by the services once the mod manager exists: duplicate-mod check after a mod install or update
    pub mod_hook: Mutex<Option<ModHook>>,
}

impl Content {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        paths: Arc<Paths>,
        dl: Arc<Downloader>,
        instances: Arc<Instances>,
        is_active: IsActive,
        cf_key: KeyFn,
        modrinth: Arc<dyn Source>,
        curseforge: Arc<dyn Source>,
        host_ok: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    ) -> Self {
        let clients: HashMap<String, Arc<dyn Source>> = [
            ("modrinth".to_string(), modrinth),
            ("curseforge".to_string(), curseforge),
        ]
        .into_iter()
        .collect();
        let store = Arc::new(ContentStore::new(instances.clone()));
        let snapshots = Snapshots::new(instances.clone(), store.clone());
        let h = host_ok.clone();
        let applier = Applier {
            paths: paths.clone(),
            dl,
            instances: instances.clone(),
            store: store.clone(),
            snaps: snapshots.clone(),
            host_ok: Box::new(move |u| h(u)),
            audit: None,
        };
        Self {
            paths,
            instances,
            planner: Planner::new(clients.clone(), store.clone()),
            clients,
            store,
            snapshots,
            applier,
            is_active,
            cf_key,
            host_ok,
            mod_hook: Mutex::new(None),
        }
    }

    /// After an install or update that changed the instance: only mods matter here.
    pub fn after_mods_changed(&self, instance_id: &str, kind: &str) {
        if kind == "mod" {
            if let Some(hook) = self.mod_hook.lock().unwrap().as_ref() {
                hook(instance_id);
            }
        }
    }

    fn available(&self, wanted: &[String]) -> (Vec<String>, Vec<Value>) {
        let (mut used, mut notes) = (vec![], vec![]);
        for s in SOURCES {
            if !wanted.iter().any(|w| w == s) {
                continue;
            }
            if s == "curseforge" && (self.cf_key)().is_none_or(|k| k.is_empty()) {
                notes.push(json!({"source": s, "code": "not_configured", "message": "CurseForge is not configured, so only Modrinth results are shown."}));
                continue;
            }
            used.push(s.to_string());
        }
        (used, notes)
    }

    pub fn search(&self, a: &SearchArgs) -> VxResult<Value> {
        check_kind(&json!(a.kind))?;
        if !SORTS.contains(&a.sort) {
            return Err(VxError::validation(format!(
                "Unknown sort order: {}",
                a.sort
            )));
        }
        let wanted: Vec<String> = if a.kind == "world" {
            vec!["curseforge".into()]
        } else if a.sources.is_empty() {
            SOURCES.iter().map(|s| s.to_string()).collect()
        } else {
            a.sources.to_vec()
        };
        let (used, mut errors) = self.available(&wanted);
        if a.kind == "world" && used.is_empty() {
            errors = vec![
                json!({"source": "curseforge", "code": "not_configured", "message": "Worlds are available on CurseForge."}),
            ];
        }
        if used.is_empty() {
            return Ok(
                json!({"hits": [], "page": a.page, "has_more": false, "total": 0, "errors": errors, "stale": false}),
            );
        }
        let loaders = loaders_for(a.kind, a.loader);
        let strict = !a.show_incompatible;
        let limit = PAGE_SIZE / used.len() as i64;
        let cats = if a.category.is_empty() {
            HashMap::new()
        } else {
            self.category_ids(a.kind, a.category, &used, &mut errors)
        };
        type Outcome = Option<Result<(Vec<Value>, i64, bool), VxError>>;
        let outcomes: Vec<(String, Outcome)> = std::thread::scope(|sc| {
            let hs: Vec<_> = used
                .iter()
                .map(|source| {
                    let (cats, loaders) = (&cats, &loaders);
                    sc.spawn(move || {
                        if !a.category.is_empty() && !cats.contains_key(source) {
                            return (source.clone(), None);
                        }
                        let r = self.clients[source].search(
                            a.query,
                            a.kind,
                            if strict { a.mc } else { "" },
                            if strict { loaders } else { &[] },
                            cats.get(source).map(String::as_str).unwrap_or(""),
                            a.sort,
                            a.page * limit,
                            limit,
                        );
                        (source.clone(), Some(r))
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let mut results: HashMap<String, (Vec<Value>, i64, bool)> = HashMap::new();
        for (source, out) in outcomes {
            match out {
                Some(Err(e)) => {
                    errors.push(json!({"source": source, "code": e.code, "message": e.message}))
                }
                Some(Ok(r)) => {
                    results.insert(source, r);
                }
                None => {}
            }
        }
        let lists: Vec<&Vec<Value>> = used
            .iter()
            .filter_map(|s| results.get(s))
            .map(|r| &r.0)
            .collect();
        let (mut hits, mut seen): (Vec<Value>, HashMap<(String, String), usize>) =
            (vec![], HashMap::new());
        let longest = lists.iter().map(|l| l.len()).max().unwrap_or(0);
        for n in 0..longest {
            for l in &lists {
                let Some(h) = l.get(n) else { continue };
                let key = (
                    h["kind"].as_str().unwrap_or("").to_string(),
                    h["slug"].as_str().unwrap_or("").to_lowercase(),
                );
                if let Some(&idx) = seen.get(&key) {
                    let src = h["source"].clone();
                    match hits[idx]["also"].as_array_mut() {
                        Some(arr) => arr.push(src),
                        None => hits[idx]["also"] = json!([src]),
                    }
                    continue;
                }
                let mut h = h.clone();
                h["compatible"] = if strict && (!a.mc.is_empty() || !loaders.is_empty()) {
                    json!(true)
                } else {
                    hit_compatible(&h, a.mc, &loaders)
                        .map(|b| json!(b))
                        .unwrap_or(Value::Null)
                };
                seen.insert(key, hits.len());
                hits.push(h);
            }
        }
        let total: i64 = results.values().map(|r| r.1).sum();
        Ok(
            json!({"hits": hits, "page": a.page, "total": total, "errors": errors,
            "has_more": results.values().any(|r| (a.page + 1) * limit < r.1), "stale": results.values().any(|r| r.2)}),
        )
    }

    fn category_ids(
        &self,
        kind: &str,
        slug: &str,
        used: &[String],
        errors: &mut Vec<Value>,
    ) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for source in used {
            let found = self.clients[source]
                .categories(kind)
                .ok()
                .and_then(|cs| cs.into_iter().find(|c| c["slug"] == slug));
            match found {
                Some(c) => { out.insert(source.clone(), c["id"].as_str().map(String::from).unwrap_or_else(|| slug.to_string())); }
                None => errors.push(json!({"source": source, "code": "skipped", "message": format!("{} has no category \u{201c}{slug}\u{201d}.", super::modrinth::title_case(source))})),
            }
        }
        out
    }

    pub fn categories(&self, kind: &str) -> VxResult<Vec<Value>> {
        check_kind(&json!(kind))?;
        let mut merged: Vec<Value> = vec![];
        let all: Vec<String> = SOURCES.iter().map(|s| s.to_string()).collect();
        for source in self.available(&all).0 {
            if kind == "world" && source != "curseforge" {
                continue;
            }
            match self.clients[&source].categories(kind) {
                Ok(cs) => {
                    for c in cs {
                        let slug = c["slug"].clone();
                        match merged.iter_mut().find(|m| m["slug"] == slug) {
                            Some(m) => m["sources"].as_array_mut().unwrap().push(json!(source)),
                            None => merged.push(
                                json!({"slug": slug, "name": c["name"], "sources": [source]}),
                            ),
                        }
                    }
                }
                Err(e) => tracing::info!("Categories from {source} unavailable: {}", e.message),
            }
        }
        merged.sort_by_key(|c| c["name"].as_str().unwrap_or("").to_lowercase());
        Ok(merged)
    }

    pub fn client(&self, source: &str) -> VxResult<&Arc<dyn Source>> {
        self.clients
            .get(source)
            .ok_or_else(|| VxError::validation(format!("Unknown source: {source}")))
    }

    pub fn versions(
        &self,
        source: &str,
        project_id: &str,
        kind: &str,
        mc: &str,
        loader: &str,
        all: bool,
    ) -> VxResult<Vec<Value>> {
        if kind == "world" {
            return Err(VxError::validation("View world downloads on CurseForge."));
        }
        let client = self.client(source)?;
        let loaders = loaders_for(kind, loader);
        let pid = check_ref(&json!(project_id), "project id")?;
        let mut found = client.versions(
            &pid,
            if all { "" } else { mc },
            if all { &[] } else { &loaders },
        )?;
        for v in &mut found {
            v["compatible"] = json!(version_compatible(v, mc, &loaders))
        }
        found.sort_by(|a, b| {
            b["date"]
                .as_str()
                .unwrap_or("")
                .cmp(a["date"].as_str().unwrap_or(""))
        });
        Ok(found)
    }

    fn target(&self, instance_id: &str, kind: &str, world: &str) -> VxResult<(Value, String)> {
        if kind == "world" {
            return Err(VxError::validation(
                "Download worlds from their CurseForge project pages.",
            ));
        }
        let instance = self.instances.get(instance_id)?;
        if instance["type"] == "horizon" && !horizon_takes(kind) {
            return Err(VxError::validation("Horizon instances take Horizon mods, resource packs and shaders. Mods, data packs and modpacks from Modrinth or CurseForge need a Minecraft instance."));
        }
        if kind == "modpack" {
            return Err(VxError::validation(
                "Installing modpacks is not available yet. Open it on the website for now.",
            ));
        }
        if kind == "mod" && instance["loader"].as_str().unwrap_or("").is_empty() {
            return Err(VxError::validation("Add a mod loader (Fabric, Quilt, Forge or NeoForge) to this instance first, then install mods."));
        }
        if kind == "datapack" {
            if !self.store.worlds(instance_id)?.iter().any(|w| w == world) {
                return Err(VxError::validation("Pick the world this data pack is for. Worlds appear after you create one in the game."));
            }
            return Ok((instance, format!("saves/{world}/datapacks")));
        }
        Ok((instance, target_dir(kind).unwrap_or("").to_string()))
    }

    pub fn plan(
        &self,
        instance_id: &str,
        source: &str,
        project_id: &str,
        kind: &str,
        version_id: &str,
        world: &str,
    ) -> VxResult<Value> {
        self.plan_with(
            instance_id,
            source,
            project_id,
            kind,
            version_id,
            world,
            false,
        )
    }

    /// `anyway`: see `PlanRequest`.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_with(
        &self,
        instance_id: &str,
        source: &str,
        project_id: &str,
        kind: &str,
        version_id: &str,
        world: &str,
        anyway: bool,
    ) -> VxResult<Value> {
        check_kind(&json!(kind))?;
        let (instance, folder) = self.target(instance_id, kind, world)?;
        self.client(source)?;
        let pid = check_ref(&json!(project_id), "project id")?;
        let vid = if version_id.is_empty() {
            String::new()
        } else {
            check_ref(&json!(version_id), "version id")?
        };
        let h = self.host_ok.clone();
        self.planner.plan(PlanRequest {
            instance: &instance,
            source,
            project_id: &pid,
            version_id: &vid,
            kind,
            folder: &folder,
            anyway,
            download_ok: &move |u| h(u),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn install(
        &self,
        instance_id: &str,
        source: &str,
        project_id: &str,
        kind: &str,
        version_id: &str,
        world: &str,
        force: bool,
        task: &Task,
        history: &str,
    ) -> VxResult<Value> {
        self.install_with(
            instance_id,
            source,
            project_id,
            kind,
            version_id,
            world,
            force,
            task,
            history,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn install_with(
        &self,
        instance_id: &str,
        source: &str,
        project_id: &str,
        kind: &str,
        version_id: &str,
        world: &str,
        force: bool,
        task: &Task,
        history: &str,
        anyway: bool,
    ) -> VxResult<Value> {
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        task.update(Some(0.02), Some("Checking what to install"), None);
        let plan = self.plan_with(
            instance_id,
            source,
            project_id,
            kind,
            version_id,
            world,
            anyway,
        )?;
        let problems = plan["problems"].as_array().unwrap();
        if let Some(b) = problems.iter().find(|p| p["level"] == "blocking") {
            return Err(VxError::validation(b["message"].as_str().unwrap_or(""))
                .with_details(json!({"problems": problems})));
        }
        if problems.iter().any(|p| p["level"] == "warning") && !force {
            return Err(
                VxError::validation(NEEDS_CONFIRMATION).with_details(json!({"problems": problems}))
            );
        }
        let count = self.applier.apply(
            instance_id,
            std::slice::from_ref(&plan),
            task,
            history,
            None,
            (0.05, 0.95),
        )?;
        task.update(
            Some(1.0),
            Some(&if count == 0 {
                "Already installed".to_string()
            } else {
                format!(
                    "Installed {count} file{}",
                    if count != 1 { "s" } else { "" }
                )
            }),
            None,
        );
        self.after_mods_changed(instance_id, kind);
        Ok(plan)
    }
}
