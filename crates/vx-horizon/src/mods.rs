//! The Mods tab of a Horizon instance (horizon_mods.py): every installed mod with what is known about it, updates with
//! rollback, and the registry browser's installs. Installing or updating never compiles: native mods wait for one
//! prepare run behind the trust gate.

use crate::browser::{blocked, clean, image_url, Browser};
use crate::compat::{capability_lines, check};
use crate::history::History;
use crate::native::{HorizonNative, IsActive};
use crate::registry::{Registry, RegistryView};
use crate::store::{set_enabled, ModStore, NativeFile};
use crate::Span;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use vx_content::mods::icons::ModIcons;
use vx_core::audit::AuditLog;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_BATCH: usize = 40;

pub struct HorizonMods {
    pub native: Arc<HorizonNative>,
    pub instances: Arc<Instances>,
    pub audit: Arc<AuditLog>,
    pub is_active: IsActive,
    pub registry: Arc<Registry>,
    pub browser: Browser,
    pub history: History,
    /// The shared mod picture cache: a package's own `icon.png`, extracted once (see `view`).
    pub icons: Arc<ModIcons>,
    /// registry resource packs go through the Packs page's installer
    pub resource_packs: OnceLock<Arc<crate::resource_packs::HorizonResourcePacks>>,
}

fn game_of(instance: &Value) -> String {
    if vx_core::bridge::truthy(&instance["mc_version"]) {
        crate::pystr(&instance["mc_version"])
    } else {
        String::new()
    }
}

impl HorizonMods {
    pub fn new(
        native: Arc<HorizonNative>,
        instances: Arc<Instances>,
        audit: Arc<AuditLog>,
        is_active: IsActive,
        icons: Arc<ModIcons>,
    ) -> Arc<Self> {
        let registry = native.registry.clone();
        Arc::new(Self {
            browser: Browser {
                registry: registry.clone(),
            },
            history: History {
                instances: instances.clone(),
            },
            native,
            instances,
            audit,
            is_active,
            registry,
            icons,
            resource_packs: OnceLock::new(),
        })
    }

    /// From the build's name when it has one: this must not reach the network.
    fn base_commit(&self, instance_id: &str) -> String {
        let Ok(b) = self.native.base_of(instance_id) else {
            return String::new();
        };
        let id = crate::pystr(&b["id"]);
        let short = id.rsplit('-').next().unwrap_or("").to_string();
        if short.chars().count() >= 7 && short.chars().all(|c| "0123456789abcdef".contains(c)) {
            short
        } else {
            String::new()
        }
    }

    fn update_of(
        &self,
        registry: &RegistryView,
        sources: &serde_json::Map<String, Value>,
        row: &Value,
        game: &str,
    ) -> Value {
        let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
        if !vx_core::bridge::truthy(&row["id"]) || !vx_core::bridge::truthy(&row["sha256"]) {
            return Value::Null;
        }
        // not a registry file (or a version it dropped): never replace it by id alone
        let Some((project, _)) = registry.file(&id, &sha) else {
            return Value::Null;
        };
        let Some(newest) = self.registry.newest(project, game) else {
            return Value::Null;
        };
        if newest["file"]["sha256"] == sha.as_str() {
            return Value::Null;
        }
        let versions = Registry::versions(project);
        let at = versions
            .iter()
            .position(|v| v["file"]["sha256"] == sha.as_str())
            .map(|i| i as i64)
            .unwrap_or(-1);
        let newest_at = versions.iter().position(|v| *v == newest).unwrap_or(0) as i64;
        if at <= newest_at {
            return Value::Null; // newest first: anything else would be a downgrade
        }
        let note = sources.get(&crate::pystr(&row["file"])).cloned();
        let pinned = note
            .as_ref()
            .filter(|n| n.is_object())
            .map(|n| n["key"].clone())
            .unwrap_or(Value::Null);
        let changed = vx_core::bridge::truthy(&pinned) && pinned != project["key"];
        let why = blocked(project, &newest);
        json!({"version": clean(&newest["version"], 64), "published": clean(&newest["published"], 10), "changelog": clean(&newest["changelog"], 6000),
               "blocked": if changed { json!("Its signing key changed, so this update was refused.") } else if why.is_empty() { Value::Null } else { json!(why) }})
    }

    pub fn rows(&self, instance: &Value, store: &ModStore) -> Vec<Value> {
        let sources = store.sources();
        let mut rows = store.rows_with_sources(&sources);
        let registry = RegistryView::new(&self.registry);
        for row in rows.iter_mut() {
            let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
            let path = store.game_dir.join(crate::pystr(&row["file"]));
            let has = !sha.is_empty();
            row["signature"] = json!(if has {
                registry.signature_status(&id, &sha, &path)
            } else {
                "unsigned"
            });
            row["revoked"] = if has {
                json!(registry.revoked(&id, &sha))
            } else {
                Value::Null
            };
        }
        let (game, base) = (
            game_of(instance),
            self.base_commit(instance["id"].as_str().unwrap_or("")),
        );
        let mut pinned: Vec<(String, Vec<String>)> = Vec::new();
        let enabled = |row: &&Value| row["kind"] == "native" && row["enabled"] == true;
        // a broken enabled native mod made the old strict read fail: no pins then
        let broken = rows
            .iter()
            .filter(enabled)
            .any(|row| !row["error"].is_null() || crate::pystr(&row["horizon"]).is_empty());
        for row in rows
            .iter()
            .filter(enabled)
            .filter(|row| !broken && row["hooks"].is_null())
        {
            let (horizon, id) = (crate::pystr(&row["horizon"]), crate::pystr(&row["id"]));
            match pinned
                .iter_mut()
                .find(|(commit, _)| commit.as_str() == horizon)
            {
                Some((_, ids)) => ids.push(id),
                None => pinned.push((horizon, vec![id])),
            }
        }
        let split: HashSet<String> = if pinned.len() > 1 {
            pinned.iter().flat_map(|(_, ids)| ids.clone()).collect()
        } else {
            HashSet::new()
        };
        for row in rows.iter_mut() {
            let project = registry.project(&crate::pystr(&row["id"]));
            row["compat"] = check(row, &game, &base, split.contains(&crate::pystr(&row["id"])));
            row["update"] = if row["error"].is_null() {
                self.update_of(&registry, &sources, row, &game)
            } else {
                Value::Null
            };
            row["listed"] = json!(project.is_some());
            row["icon"] = json!(project.map(|p| image_url(&p["icon"])).unwrap_or_default());
            row["permissions"] = json!(capability_lines(&row["capabilities"]));
        }
        rows
    }

    pub fn view(&self, instance_id: &str) -> VxResult<Value> {
        let mut view = self.native.view(instance_id)?;
        let (instance, store) = self.native.instance(instance_id)?;
        let mut mods = self.rows(&instance, &store);
        for row in mods.iter_mut() {
            // The package's own picture on disk (cached after the first read), for the UI to decode directly.
            let picture = self
                .icons
                .served_file(&store.game_dir.join(crate::pystr(&row["file"])))
                .map(|(path, _)| path.to_string_lossy().into_owned())
                .unwrap_or_default();
            row["icon_path"] = json!(picture);
        }
        view["mods"] = json!(mods);
        view["history"] = json!(self
            .history
            .list(instance_id)
            .into_iter()
            .take(5)
            .collect::<Vec<_>>());
        Ok(view)
    }

    /// A fresh look at the index (at most every ten minutes), then what is newer than what is here.
    pub fn check_updates(&self, instance_id: &str) -> VxResult<Value> {
        if let Err(e) = self.registry.index(true) {
            tracing::info!("No registry index for the update check: {}", e.message);
        }
        let (instance, store) = self.native.instance(instance_id)?;
        let updates: Vec<Value> = self.rows(&instance, &store).into_iter().filter(|r| vx_core::bridge::truthy(&r["update"])).map(|r| {
            let mut u = json!({"file": r["file"], "id": r["id"], "name": r["name"], "kind": r["kind"], "from": r["version"]});
            for (k, v) in r["update"].as_object().unwrap() {
                u[k] = v.clone();
            }
            u
        }).collect();
        Ok(json!({"updates": updates}))
    }

    pub fn search(
        &self,
        instance_id: &str,
        query: &str,
        kind: &str,
        category: &str,
        sort: &str,
    ) -> VxResult<Value> {
        let (instance, store) = self.native.instance(instance_id)?;
        self.browser.search(
            query,
            kind,
            category,
            sort,
            &game_of(&instance),
            &store.rows(),
        )
    }

    pub fn detail(&self, instance_id: &str, project_id: &str) -> VxResult<Value> {
        let (instance, store) = self.native.instance(instance_id)?;
        let mut out = self
            .browser
            .detail(project_id, &game_of(&instance), &store.rows())?;
        out["channel"] = instance["horizon_channel"].clone();
        Ok(out)
    }

    pub fn reveal(&self, instance_id: &str, relative: &str) -> VxResult<PathBuf> {
        let p = self.native.store(instance_id)?.path_of(relative)?;
        Ok(p.parent().map(PathBuf::from).unwrap_or(p))
    }

    // --- installing ---
    fn one(
        &self,
        instance: &Value,
        store: &ModStore,
        project_id: &str,
        task: &Span,
    ) -> VxResult<Value> {
        let project = self.registry.project(project_id)?;
        let version = self.registry.newest(&project, &game_of(instance));
        if project["kind"] == "modpack" {
            return Err(VxError::validation("Modpacks open their review first"));
        }
        let version = match version {
            Some(v) if blocked(&project, &v).is_empty() => v,
            Some(v) => return Err(VxError::error(blocked(&project, &v))),
            None => return Err(VxError::error("This project has no version for this game")),
        };
        if project["kind"] == "resourcepack" {
            let packs = self
                .resource_packs
                .get()
                .ok_or_else(|| VxError::error("Resource packs cannot be installed here"))?;
            return packs.install(instance, &project, &version, task);
        }
        let path = self.registry.fetch(&project, &version, task, (0.0, 1.0))?;
        let info = self.registry.verify(&path, &project, &version)?;
        let key = if vx_core::bridge::truthy(&project["key"]) {
            project["key"].clone()
        } else {
            json!("")
        };
        store.add(&path, &json!({"source": "registry", "project": project_id, "version": info.version, "key": key}), "")?;
        self.audit.record(
            "horizon_mod_installed",
            &[
                ("instance", instance["id"].clone()),
                ("mod", json!(info.id)),
                ("sha256", json!(crate::cut(&info.sha256, 16))),
                ("source", json!("registry")),
            ],
        );
        Ok(json!({"id": info.id, "kind": info.kind, "version": info.version}))
    }

    /// Any number of mods, then at most one prepare run: nothing here builds. All are checked before the first file.
    pub fn install(
        &self,
        instance_id: &str,
        project_ids: &[String],
        task: &Span,
    ) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let instance = self.instances.get(instance_id)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before adding mods"));
        }
        for pid in project_ids {
            self.registry.project(pid)?;
        }
        let mut done = Vec::new();
        let n_all = project_ids.len() as f64;
        for (n, pid) in project_ids.iter().enumerate() {
            done.push(self.one(
                &instance,
                &store,
                pid,
                &task.sub(n as f64 / n_all, (n + 1) as f64 / n_all),
            )?);
        }
        let natives = done.iter().filter(|d| d["kind"] == "native").count();
        Ok(json!({"installed": done, "natives": natives, "ready": self.ready(&store)}))
    }

    pub fn ready(&self, store: &ModStore) -> bool {
        let s = self.native.status(store, &on_native(store));
        s["state"] == "plain" || s["state"] == "up_to_date"
    }

    // --- updates ---
    /// Everything is downloaded and checked first, so a bad file leaves the instance as it was. One rollback undoes all.
    pub fn update(
        &self,
        instance_id: &str,
        files: Option<&[String]>,
        task: &Span,
    ) -> VxResult<Value> {
        let store = self.native.mod_store(instance_id)?;
        let instance = self.instances.get(instance_id)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before updating mods"));
        }
        let rows: Vec<Value> = self
            .rows(&instance, &store)
            .into_iter()
            .filter(|r| {
                vx_core::bridge::truthy(&r["update"])
                    && !vx_core::bridge::truthy(&r["update"]["blocked"])
                    && files.is_none_or(|f| f.iter().any(|x| r["file"] == x.as_str()))
            })
            .collect();
        if rows.is_empty() {
            return Err(VxError::validation("Nothing to update"));
        }
        let mut fetched = Vec::new();
        let n_all = rows.len() as f64;
        for (n, row) in rows.iter().enumerate() {
            let project = self.registry.project(&crate::pystr(&row["id"]))?;
            let version = self
                .registry
                .newest(&project, &game_of(&instance))
                .ok_or_else(|| VxError::error("This project has no version for this game"))?;
            let path = self.registry.fetch(
                &project,
                &version,
                &task.sub(0.8 * n as f64 / n_all, 0.8 * (n + 1) as f64 / n_all),
                (0.0, 1.0),
            )?;
            let info = self.registry.verify(&path, &project, &version)?;
            fetched.push((row.clone(), project, info, path));
        }
        let s = if rows.len() != 1 { "s" } else { "" };
        let mut change = self
            .history
            .begin(instance_id, &format!("Updated {} mod{s}", rows.len()))?;
        let notes = store.sources();
        let r = (|| -> VxResult<()> {
            for (row, project, info, path) in &fetched {
                change.save(row, notes.get(&crate::pystr(&row["file"])))?;
                let key = if vx_core::bridge::truthy(&project["key"]) {
                    project["key"].clone()
                } else {
                    json!("")
                };
                store.add(path, &json!({"source": "registry", "project": project["id"], "version": info.version, "key": key}), "")?;
                if info.kind == "native" || info.kind == "content" {
                    set_enabled(&store.game_dir, &info.id, row["enabled"] == true)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            if let Err(back) = change.roll_back() {
                return Err(VxError::error(format!(
                    "{} The changes could not be undone either: {}",
                    e.message, back.message
                )));
            }
            return Err(e);
        }
        let change_id = change.commit()?;
        self.native.adopt_build(instance_id)?;
        for (_, _, info, _) in &fetched {
            self.audit.record(
                "horizon_mod_updated",
                &[
                    ("instance", json!(instance_id)),
                    ("mod", json!(info.id)),
                    ("version", json!(info.version)),
                    ("sha256", json!(crate::cut(&info.sha256, 16))),
                ],
            );
        }
        let natives = fetched
            .iter()
            .filter(|(r, ..)| r["kind"] == "native")
            .count();
        Ok(
            json!({"updated": fetched.iter().map(|(_, _, i, _)| i.id.clone()).collect::<Vec<_>>(), "change_id": change_id, "natives": natives, "ready": self.ready(&store)}),
        )
    }

    pub fn rollback(&self, instance_id: &str, change_id: &str) -> VxResult<Value> {
        self.native.store(instance_id)?;
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before rolling back"));
        }
        let label = self.history.undo(instance_id, &json!(change_id))?;
        self.native.adopt_build(instance_id)?;
        self.audit.record(
            "horizon_mod_rollback",
            &[
                ("instance", json!(instance_id)),
                ("change", json!(crate::cut(change_id, 40))),
            ],
        );
        Ok(json!({"label": label}))
    }

    pub fn remove(
        &self,
        instance_id: &str,
        relative: &str,
        trash: &vx_content::trash::Trash,
        kind: &str,
        extra: Option<&Value>,
    ) -> VxResult<Value> {
        let store = self.native.store(instance_id)?;
        let path = store.path_of(relative)?;
        let row = store.rows().into_iter().find(|r| r["file"] == relative);
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before removing mods"));
        }
        let item = trash.put(kind, &path, &crate::name_of(&path), instance_id, extra)?;
        let id = row
            .as_ref()
            .map(|r| crate::pystr(&r["id"]))
            .unwrap_or_default();
        store.forget(relative, &path, &id)?;
        let shown = if id.is_empty() {
            crate::bundle::stem(&crate::name_of(&path))
        } else {
            id
        };
        self.audit.record(
            "horizon_mod_removed",
            &[("instance", json!(instance_id)), ("mod", json!(shown))],
        );
        Ok(item)
    }
}

pub fn on_native(store: &ModStore) -> Vec<NativeFile> {
    store.enabled_native().unwrap_or_default()
}
