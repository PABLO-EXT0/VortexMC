//! services/world_trash.py, world_trash_recover.py, world_trash_clock.py: deleted, replaced and moved-away worlds
//! wait in `trash/worlds/<id>/world` + `meta.json` for a set number of days. Nothing read from meta.json is used as a
//! path; a purge renames to `.purging-<id>` first so a crash is finished on the next start; the size cap never
//! purges by itself.

use crate::clean_text;
use crate::fsx::remove_tree;
use crate::progress::{Progress, Quiet};
use crate::world_copy;
use crate::world_facts::{existing_name, free_folder, level_facts, name_taken, sanitize_folder};
use crate::worlds::{dir_size, png_data_url, IsActive, MAX_ICON};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::fsutil::{read_json, write_json};
use vx_core::paths::Paths;
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const FOLDER: &str = "worlds";
pub const PURGING: &str = ".purging-";
pub const DAY: f64 = 86400.0;
pub const SOON: f64 = DAY;
pub const DEV_SECONDS: &str = "VORTEX_WORLD_TRASH_SECONDS";
pub const REASONS: [&str; 5] = ["delete", "replace", "move", "undo", "adopted"];
const HOUR: f64 = 3600.0;
const FLOOR: f64 = 60.0;

static ITEM_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-f0-9]{12}$").unwrap());
static INSTANCE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,63}$").unwrap());

pub fn world_conflict(msg: impl Into<String>) -> VxError {
    VxError::new("world_conflict", msg)
}
fn no_instance() -> VxError {
    VxError::new(
        "world_trash_no_instance",
        "The instance this world came from no longer exists. Choose one to restore it into.",
    )
}

fn num(v: &Value) -> f64 {
    v.as_f64().filter(|f| f.is_finite()).unwrap_or(0.0)
}

/// meta.json as values we can show and decide on. Paths in it are never used; ids and names are re-checked.
pub fn clean_meta(raw: &Value, item_id: &str) -> Value {
    let m = if raw.is_object() {
        raw.clone()
    } else {
        json!({})
    };
    let iid = m["instance_id"]
        .as_str()
        .filter(|s| INSTANCE_ID.is_match(s))
        .unwrap_or("");
    let dv = m["data_version"]
        .as_i64()
        .filter(|d| *d > 0)
        .map(|d| json!(d))
        .unwrap_or(Value::Null);
    let t = |k: &str, n: usize| json!(m[k].as_str().map(|s| clean_text(s, n)).unwrap_or_default());
    json!({"id": item_id, "instance_id": iid, "instance_name": t("instance_name", 80), "world_name": t("world_name", 80),
        "folder": sanitize_folder(&m["folder"]), "rel": t("rel", 240), "size": num(&m["size"]).max(0.0) as i64,
        "data_version": dv, "version": t("version", 32), "deleted_at": num(&m["deleted_at"]), "purge_at": num(&m["purge_at"]),
        "reason": if REASONS.iter().any(|r| m["reason"] == *r) { m["reason"].clone() } else { json!("delete") },
        "state": if m["state"] == "moving" || m["state"] == "ready" { m["state"].clone() } else { json!("ready") },
        "notified_soon": m["notified_soon"] == true,
        "source_pending": if m["source_pending"].is_object() { m["source_pending"].clone() } else { Value::Null }})
}

/// title, body, tone, key, and the instance the world came from ("" when several or none).
type Notify = Box<dyn Fn(&str, &str, &str, &str, &str) + Send + Sync>;

pub struct WorldTrash {
    _paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    audit: Arc<AuditLog>,
    settings: Box<dyn Fn() -> Value + Send + Sync>,
    bus: Option<Arc<EventBus>>,
    active: IsActive,
    pub clock: Box<dyn Fn() -> f64 + Send + Sync>,
    pub same_volume: Box<dyn Fn(&Path, &Path) -> bool + Send + Sync>,
    pub root: PathBuf,
    lock: Mutex<()>,
    pub notify: Mutex<Option<Notify>>,
    /// tests only: a cap in bytes instead of the configured gigabytes
    pub cap_override: Mutex<Option<i64>>,
}

impl WorldTrash {
    pub fn new(
        paths: Arc<Paths>,
        instances: Arc<Instances>,
        audit: Arc<AuditLog>,
        settings: impl Fn() -> Value + Send + Sync + 'static,
        bus: Option<Arc<EventBus>>,
        is_active: IsActive,
    ) -> Self {
        let root = paths.trash_dir().join(FOLDER);
        Self {
            _paths: paths,
            instances,
            audit,
            settings: Box::new(settings),
            bus,
            active: is_active,
            clock: Box::new(vx_core::now),
            same_volume: Box::new(world_copy::same_volume),
            root,
            lock: Mutex::new(()),
            notify: Mutex::new(None),
            cap_override: Mutex::new(None),
        }
    }

    pub fn retention(&self) -> f64 {
        if cfg!(debug_assertions) {
            if let Ok(v) = std::env::var(DEV_SECONDS) {
                if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) {
                    return v.parse::<f64>().unwrap_or(0.0).clamp(60.0, 30.0 * DAY);
                }
            }
        }
        let days = (self.settings)()["keep_days"].as_i64().unwrap_or(7);
        days.clamp(1, 30) as f64 * DAY
    }

    pub fn cap_bytes(&self) -> i64 {
        if let Some(c) = *self.cap_override.lock().unwrap() {
            return c;
        }
        (self.settings)()["max_gb"].as_i64().unwrap_or(50).max(1) * 1024 * 1024 * 1024
    }

    fn dir(&self, id: &Value) -> VxResult<PathBuf> {
        let s = match id.as_str() {
            Some(s) if ITEM_ID.is_match(s) => s,
            _ => return Err(VxError::validation("Bad world trash id")),
        };
        let p = self.root.join(s);
        if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(VxError::validation(
                "That trash item is a link and is left alone",
            ));
        }
        Ok(p)
    }

    fn saves(&self, instance_id: &str) -> VxResult<PathBuf> {
        self.instances.get(instance_id)?;
        Ok(self.instances.game_dir(instance_id)?.join("saves"))
    }

    pub fn due(&self, m: &Value) -> f64 {
        num(&m["deleted_at"]) + self.retention()
    }

    /// Move a world folder (inside an instance's saves) here. Same disk: one rename. Otherwise copy, verify, delete.
    pub fn put(
        &self,
        instance_id: &str,
        folder: &Path,
        reason: &str,
        task: Option<&dyn Progress>,
    ) -> VxResult<Value> {
        let saves = self.saves(instance_id)?;
        let link = std::fs::symlink_metadata(folder).is_ok_and(|m| m.file_type().is_symlink());
        let parent_ok = folder.parent().and_then(|p| std::fs::canonicalize(p).ok())
            == std::fs::canonicalize(&saves).ok();
        if link || !parent_ok || !folder.is_dir() {
            return Err(VxError::validation(
                "Only a world folder inside an instance can go to the world trash",
            ));
        }
        let inst = self.instances.get(instance_id)?;
        let facts = level_facts(folder);
        let fname = folder.file_name().unwrap().to_string_lossy().to_string();
        let (size, _) = dir_size(folder, crate::worlds::SIZE_FILE_LIMIT);
        let now = (self.clock)();
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        let mut meta = json!({"id": id, "instance_id": instance_id,
            "instance_name": clean_text(inst["name"].as_str().unwrap_or(""), 80),
            "world_name": facts["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&fname),
            "folder": fname, "rel": format!("instances/{instance_id}/minecraft/saves/{fname}"), "size": size,
            "data_version": facts["data_version"], "version": facts["version"], "deleted_at": now,
            "purge_at": now + self.retention(), "reason": if REASONS.contains(&reason) { reason } else { "delete" },
            "state": "moving", "notified_soon": false});
        let home = self.root.join(&id);
        {
            let _g = self.lock.lock().unwrap();
            std::fs::create_dir_all(&self.root)?;
            std::fs::create_dir(&home)?;
            write_json(&home.join("meta.json"), &meta, false)?;
            let r = (|| -> VxResult<()> {
                if (self.same_volume)(folder, &self.root) {
                    std::fs::rename(folder, home.join("world")).map_err(|e| {
                        VxError::fs(format!("Could not move the world to the trash: {e}"))
                    })?;
                } else {
                    self.copy_in(folder, &home, task)?;
                    meta["source_pending"] = json!({"instance_id": instance_id, "folder": fname});
                    write_json(&home.join("meta.json"), &meta, false)?;
                    remove_tree(folder)?;
                    meta.as_object_mut().unwrap().remove("source_pending");
                }
                Ok(())
            })();
            if let Err(e) = r {
                let _ = std::fs::remove_dir_all(home.join("world.part"));
                if !home.join("world").exists() {
                    let _ = std::fs::remove_dir_all(&home);
                }
                return Err(e);
            }
            meta["state"] = json!("ready");
            write_json(&home.join("meta.json"), &meta, false)?;
            self.audit.record(
                "world_trash",
                &[
                    ("label", meta["world_name"].clone()),
                    ("size", json!(size)),
                    ("instance", json!(instance_id)),
                    ("reason", meta["reason"].clone()),
                ],
            );
        }
        self.changed();
        Ok(self.view(&clean_meta(&meta, &id)))
    }

    fn copy_in(&self, folder: &Path, home: &Path, task: Option<&dyn Progress>) -> VxResult<()> {
        let plan = world_copy::scan(folder, world_copy::MAX_FILES)?;
        let part = home.join("world.part");
        let quiet = Quiet;
        let t: &dyn Progress = task.unwrap_or(&quiet);
        world_copy::copy_world(folder, &part, &plan, None, &|| t.check())?;
        world_copy::verify(&plan, &part)?;
        std::fs::rename(&part, home.join("world"))?;
        Ok(())
    }

    fn load(&self, id: &Value) -> VxResult<Value> {
        let home = self.dir(id)?;
        let w = home.join("world");
        if !w.is_dir() || std::fs::symlink_metadata(&w).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(VxError::not_found("That world is no longer in the trash"));
        }
        Ok(clean_meta(
            &read_json(&home.join("meta.json")).unwrap_or(Value::Null),
            id.as_str().unwrap(),
        ))
    }

    pub fn items(&self) -> Vec<Value> {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return vec![];
        };
        let mut out: Vec<Value> = rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                ITEM_ID
                    .is_match(&n)
                    .then(|| self.load(&json!(n)).ok())
                    .flatten()
            })
            .collect();
        out.sort_by(|a, b| {
            num(&a["deleted_at"])
                .partial_cmp(&num(&b["deleted_at"]))
                .unwrap()
        });
        out
    }

    fn view(&self, m: &Value) -> Value {
        let (now, due) = ((self.clock)(), self.due(m));
        let left = (due - now).max(0.0).min(self.retention());
        let alive = m["instance_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .is_some_and(|s| self.instances.get(s).is_ok());
        let id = m["id"].as_str().unwrap();
        let name = m["world_name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(m["folder"].as_str().unwrap());
        json!({"id": id, "world_name": name, "folder": m["folder"], "instance_id": m["instance_id"],
            "instance_name": m["instance_name"], "instance_exists": alive, "size": m["size"],
            "data_version": m["data_version"], "version": m["version"], "deleted_at": m["deleted_at"],
            "purge_at": now + left, "seconds_left": left, "reason": m["reason"],
            "icon": png_data_url(&self.root.join(id).join("world").join("icon.png"), MAX_ICON)})
    }

    pub fn list(&self) -> Vec<Value> {
        let _g = self.lock.lock().unwrap();
        self.items().iter().rev().map(|m| self.view(m)).collect()
    }

    pub fn stats(&self) -> Value {
        let items = self.items();
        let (total, cap): (i64, i64) = (
            items.iter().map(|m| m["size"].as_i64().unwrap_or(0)).sum(),
            self.cap_bytes(),
        );
        let (mut early, mut over) = (vec![], total - cap);
        for m in &items {
            if over <= 0 {
                break;
            }
            early.push(m["id"].clone());
            over -= m["size"].as_i64().unwrap_or(0);
        }
        let ret = self.retention();
        json!({"count": items.len(), "size": total, "max_bytes": cap, "keep_days": ((ret / DAY).round() as i64).max(1),
            "retention_s": ret, "over_by": (total - cap).max(0), "early": early})
    }

    /// What adding `extra` bytes means for the cap: the oldest worlds that would have to go. Nothing is purged.
    pub fn would_overflow(&self, extra: i64) -> Value {
        let items = self.items();
        let cap = self.cap_bytes();
        let mut over = items
            .iter()
            .map(|m| m["size"].as_i64().unwrap_or(0))
            .sum::<i64>()
            + extra
            - cap;
        let (mut names, mut ids) = (vec![], vec![]);
        for m in &items {
            if over <= 0 {
                break;
            }
            names.push(
                m["world_name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(m["folder"].as_str().unwrap())
                    .to_string(),
            );
            ids.push(m["id"].clone());
            over -= m["size"].as_i64().unwrap_or(0);
        }
        names.truncate(5);
        json!({"over": !ids.is_empty() || extra > cap, "ids": ids, "names": names})
    }

    pub fn restore(
        &self,
        item_id: &Value,
        instance_id: &str,
        on_conflict: &str,
    ) -> VxResult<Value> {
        if !["ask", "rename", "replace"].contains(&on_conflict) {
            return Err(VxError::validation(
                "on_conflict must be ask, rename or replace",
            ));
        }
        let result;
        {
            let _g = self.lock.lock().unwrap();
            let meta = self.load(item_id)?;
            let target = if instance_id.is_empty() {
                meta["instance_id"].as_str().unwrap().to_string()
            } else {
                instance_id.to_string()
            };
            if target.is_empty() {
                return Err(no_instance());
            }
            let saves = match self.saves(&target) {
                Ok(s) => s,
                Err(e) if e.code == "not_found" => return Err(no_instance()),
                Err(e) => return Err(e),
            };
            if (self.active)(&target) {
                return Err(VxError::validation("Stop the game first"));
            }
            let folder = meta["folder"].as_str().unwrap().to_string();
            let (mut name, mut replaced) = (folder.clone(), String::new());
            if name_taken(&saves, &name) {
                match on_conflict {
                    "ask" => {
                        return Err(world_conflict(format!(
                            "A world named {name} already exists there."
                        ))
                        .with_details(json!({"name": name})))
                    }
                    "rename" => name = free_folder(&saves, &name)?,
                    _ => {
                        let ex = safe_join(&saves, &existing_name(&saves, &name)?)?;
                        drop(_g);
                        replaced = self.put(&target, &ex, "replace", None)?["id"]
                            .as_str()
                            .unwrap()
                            .to_string();
                        return self.restore_into(
                            item_id, &meta, &target, &saves, name, replaced, &folder,
                        );
                    }
                }
            }
            result =
                self.restore_into_held(item_id, &meta, &target, &saves, name, replaced, &folder)?;
        }
        self.changed();
        Ok(result)
    }

    fn restore_into(
        &self,
        item_id: &Value,
        meta: &Value,
        target: &str,
        saves: &Path,
        name: String,
        replaced: String,
        folder: &str,
    ) -> VxResult<Value> {
        let r = {
            let _g = self.lock.lock().unwrap();
            self.restore_into_held(item_id, meta, target, saves, name, replaced.clone(), folder)
        };
        let r = match r {
            Ok(v) => v,
            Err(e) => {
                // the world this restore replaced is in the trash now: put it back, as a failed restore leaves nothing new
                if !replaced.is_empty() {
                    let _ = self.restore(&json!(replaced), target, "ask");
                }
                return Err(e);
            }
        };
        self.changed();
        Ok(r)
    }

    #[allow(clippy::too_many_arguments)]
    fn restore_into_held(
        &self,
        item_id: &Value,
        meta: &Value,
        target: &str,
        saves: &Path,
        name: String,
        replaced: String,
        folder: &str,
    ) -> VxResult<Value> {
        std::fs::create_dir_all(saves)?;
        let dest = safe_join(saves, &name)?;
        let src = self.root.join(item_id.as_str().unwrap()).join("world");
        let wn = meta["world_name"].as_str().unwrap_or("");
        let fail = |e: &dyn std::fmt::Display| VxError::fs(format!("Could not restore {wn}: {e}"));
        if (self.same_volume)(&src, saves) {
            std::fs::rename(&src, &dest).map_err(|e| fail(&e))?;
        } else {
            let plan = world_copy::scan(&src, world_copy::MAX_FILES)?;
            let part = safe_join(
                saves,
                &format!(
                    ".vortex-transfer-{}",
                    &uuid::Uuid::new_v4().simple().to_string()[..8]
                ),
            )?;
            let r = world_copy::copy_world(&src, &part, &plan, None, &|| Ok(()))
                .and_then(|_| world_copy::verify(&plan, &part))
                .and_then(|_| std::fs::rename(&part, &dest).map_err(|e| fail(&e)));
            let _ = std::fs::remove_dir_all(&part);
            r?;
        }
        self.remove(item_id)?;
        self.audit.record(
            "world_restore",
            &[
                ("label", meta["world_name"].clone()),
                ("instance", json!(target)),
                ("renamed", json!(name != folder)),
            ],
        );
        Ok(
            json!({"id": item_id, "name": name, "world_name": meta["world_name"], "instance_id": target,
            "renamed": name != folder, "replaced_trash_id": replaced}),
        )
    }

    /// Rename out of the way first (atomic), then delete. A crash in between is finished by recover().
    fn remove(&self, item_id: &Value) -> VxResult<()> {
        let home = self.dir(item_id)?;
        let gone = self
            .root
            .join(format!("{PURGING}{}", item_id.as_str().unwrap()));
        std::fs::rename(&home, &gone)?;
        remove_tree(&gone)
    }

    pub fn purge(&self, item_ids: &[String], reason: &str) -> VxResult<usize> {
        let mut n = 0;
        {
            let _g = self.lock.lock().unwrap();
            for id in item_ids {
                let id = json!(id);
                let meta = self.load(&id)?;
                self.remove(&id)?;
                self.audit.record(
                    "world_purge",
                    &[
                        ("label", meta["world_name"].clone()),
                        ("size", meta["size"].clone()),
                        ("reason", json!(reason)),
                    ],
                );
                n += 1;
            }
        }
        if n > 0 {
            self.changed();
        }
        Ok(n)
    }

    pub fn empty(&self) -> VxResult<usize> {
        let ids: Vec<String> = self
            .items()
            .iter()
            .map(|m| m["id"].as_str().unwrap().to_string())
            .collect();
        self.purge(&ids, "empty")
    }

    /// Startup and hourly: finish interrupted work, purge what is due, warn a day ahead and when over the cap.
    pub fn tick(&self) -> Value {
        self.recover();
        let (now, mut purged, mut warned) = ((self.clock)(), Vec::<(String, String)>::new(), 0);
        let stats;
        {
            let _g = self.lock.lock().unwrap();
            for m in self.items() {
                let due = self.due(&m);
                let id = m["id"].clone();
                let label = m["world_name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(m["folder"].as_str().unwrap())
                    .to_string();
                if now >= due && now >= num(&m["deleted_at"]) {
                    if self.remove(&id).is_err() {
                        tracing::error!("Could not purge a world from the trash");
                        continue;
                    }
                    self.audit.record(
                        "world_purge",
                        &[
                            ("label", m["world_name"].clone()),
                            ("size", m["size"].clone()),
                            ("reason", json!("expired")),
                        ],
                    );
                    purged.push((label, m["instance_id"].as_str().unwrap_or("").to_string()));
                    continue;
                }
                if (num(&m["purge_at"]) - due).abs() > 1.0 {
                    self.patch(&id, &[("purge_at", json!(due))]);
                }
                if due - now <= SOON && m["notified_soon"] != true {
                    let from = m["instance_id"].as_str().unwrap_or("");
                    self.say(&format!("{label} will be deleted tomorrow"),
                        "It has been in the world trash for a while. Restore it from Trash > Worlds to keep it.",
                        "warning", &format!("world_trash_soon:{}", id.as_str().unwrap()), from);
                    self.patch(&id, &[("notified_soon", json!(true))]);
                    warned += 1;
                }
            }
            stats = self.stats();
        }
        if !purged.is_empty() {
            let one = purged.len() == 1;
            // Only one instance's worlds get its name; a mixed batch names none.
            let from = if purged.iter().all(|p| p.1 == purged[0].1) {
                purged[0].1.as_str()
            } else {
                ""
            };
            self.say(
                &if one {
                    format!("{} was permanently deleted", purged[0].0)
                } else {
                    format!("{} worlds were permanently deleted", purged.len())
                },
                if one {
                    "Its time in the world trash ran out."
                } else {
                    "Their time in the world trash ran out."
                },
                "info",
                "",
                from,
            );
            self.changed();
        }
        if stats["over_by"].as_i64().unwrap_or(0) > 0 {
            self.say("The world trash is over its size limit",
                "Nothing is deleted early. Open Trash > Worlds to choose what goes, or raise the limit in Settings.",
                "warning", &format!("world_trash_over:{}", stats["count"]), "");
        }
        json!({"purged": purged.len(), "warned": warned, "over_by": stats["over_by"]})
    }

    /// When tick() next has something to do (a purge or a day-ahead notice), as a clock time.
    pub fn next_event(&self) -> Option<f64> {
        let mut times = vec![];
        for m in self.items() {
            let due = self.due(&m);
            times.push(due);
            if m["notified_soon"] != true {
                times.push(due - SOON);
            }
        }
        times
            .into_iter()
            .fold(None, |a: Option<f64>, t| Some(a.map_or(t, |x| x.min(t))))
    }

    fn patch(&self, id: &Value, fields: &[(&str, Value)]) {
        let Ok(home) = self.dir(id) else { return };
        if let Some(mut raw) = read_json(&home.join("meta.json")) {
            if raw["id"] == *id {
                for (k, v) in fields {
                    raw[*k] = v.clone();
                }
                let _ = write_json(&home.join("meta.json"), &raw, false);
            }
        }
    }

    fn say(&self, title: &str, body: &str, tone: &str, key: &str, from: &str) {
        if let Some(f) = self.notify.lock().unwrap().as_ref() {
            f(title, body, tone, key, from);
        }
    }

    fn changed(&self) {
        if let Some(b) = &self.bus {
            b.emit("world_trash", self.stats());
        }
    }

    // --- crash recovery (world_trash_recover.py) ---
    /// Finish what a crash interrupted: half-done purges, half-done moves in, orphaned item folders.
    pub fn recover(&self) {
        // Held for the whole pass: put() copies a world in under this lock, so its world.part is never removed here.
        let _g = self.lock.lock().unwrap();
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                continue;
            }
            if let Some(rest) = name.strip_prefix(PURGING) {
                if ITEM_ID.is_match(rest) && p.is_dir() {
                    let _ = remove_tree(&p);
                    continue;
                }
            }
            if !(ITEM_ID.is_match(&name) && p.is_dir()) {
                continue;
            }
            if let Err(e) = self.recover_one(&p, &name) {
                tracing::error!("Could not tidy a world trash item: {}", e.message);
            }
        }
    }

    fn recover_one(&self, home: &Path, name: &str) -> VxResult<()> {
        let raw = read_json(&home.join("meta.json"));
        let _ = std::fs::remove_dir_all(home.join("world.part"));
        let age = |p: &Path| {
            std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0)
        };
        let world = home.join("world");
        if !world.is_dir() {
            if raw.as_ref().is_none_or(|r| !r.is_object()) || vx_core::now() - age(home) > 600.0 {
                let _ = std::fs::remove_dir_all(home);
            }
            return Ok(());
        }
        let mut raw = match raw {
            Some(r) if r.is_object() && r["id"] == name => r,
            _ => {
                let facts = level_facts(&world);
                let (size, _) = dir_size(&world, crate::worlds::SIZE_FILE_LIMIT);
                let when = age(home);
                let wn = facts["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("World");
                return write_json(
                    &home.join("meta.json"),
                    &json!({"id": name, "world_name": wn, "folder": "World", "size": size,
                    "data_version": facts["data_version"], "version": facts["version"], "deleted_at": when,
                    "purge_at": when + self.retention(), "reason": "adopted", "state": "ready"}),
                    false,
                );
            }
        };
        let meta = clean_meta(&raw, name);
        let pending = meta["source_pending"].clone();
        if pending.is_object() {
            self.finish_source(&pending, &world)?;
            raw.as_object_mut().unwrap().remove("source_pending");
        }
        if raw["state"] != "ready" || pending.is_object() {
            raw["state"] = json!("ready");
            write_json(&home.join("meta.json"), &raw, false)?;
        }
        Ok(())
    }

    /// The world was copied here and its original was being deleted. Finish only if what is left is part of the copy.
    fn finish_source(&self, pending: &Value, copy: &Path) -> VxResult<()> {
        let (Some(iid), Some(folder)) =
            (pending["instance_id"].as_str(), pending["folder"].as_str())
        else {
            return Ok(());
        };
        if !INSTANCE_ID.is_match(iid) {
            return Ok(());
        }
        let Ok(src) = safe_join(&self.instances.game_dir(iid)?.join("saves"), folder) else {
            return Ok(());
        };
        if !src.is_dir()
            || std::fs::symlink_metadata(&src).is_ok_and(|m| m.file_type().is_symlink())
        {
            return Ok(());
        }
        let (left, kept) = (
            world_copy::scan(&src, world_copy::MAX_FILES)?,
            world_copy::scan(copy, world_copy::MAX_FILES)?,
        );
        if left.files.iter().all(|(k, v)| kept.files.get(k) == Some(v)) {
            remove_tree(&src)?;
        }
        Ok(())
    }
}

/// world_trash_clock.next_wait: an hour, or sooner when something is due (never more often than once a minute).
pub fn next_wait(next_event: Option<f64>, now: f64) -> f64 {
    match next_event {
        None => HOUR,
        Some(t) => HOUR.min(FLOOR.max(t - now)),
    }
}

/// Runs the world trash's tick while the launcher is open (WorldTrashClock).
pub struct WorldTrashClock {
    stop: Arc<(Mutex<(bool, bool)>, std::sync::Condvar)>,
    trash: Arc<WorldTrash>,
    started: Mutex<bool>,
}

impl WorldTrashClock {
    pub fn new(trash: Arc<WorldTrash>) -> Self {
        Self {
            stop: Arc::new((Mutex::new((false, false)), std::sync::Condvar::new())),
            trash,
            started: Mutex::new(false),
        }
    }

    pub fn start(&self) {
        let mut s = self.started.lock().unwrap();
        if *s {
            return;
        }
        *s = true;
        let (stop, trash) = (self.stop.clone(), self.trash.clone());
        std::thread::Builder::new()
            .name("world-trash".into())
            .spawn(move || loop {
                let wait = next_wait(trash.next_event(), (trash.clock)());
                let (m, cv) = &*stop;
                let mut g = m.lock().unwrap();
                if !g.1 && !g.0 {
                    g = cv
                        .wait_timeout(g, std::time::Duration::from_secs_f64(wait))
                        .unwrap()
                        .0;
                }
                g.1 = false;
                if g.0 {
                    return;
                }
                drop(g);
                trash.tick();
            })
            .ok();
    }

    /// Settings changed (retention, cap): look again now.
    pub fn poke(&self) {
        self.stop.0.lock().unwrap().1 = true;
        self.stop.1.notify_all();
    }

    pub fn stop(&self) {
        self.stop.0.lock().unwrap().0 = true;
        self.stop.1.notify_all();
    }
}
