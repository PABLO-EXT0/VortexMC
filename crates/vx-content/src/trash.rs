//! services/trash.py: deleted items move to `trash/<id>/item` + `meta.json`, expire after `keep_days`, are purged
//! oldest-first past `max_mb`, and restore without overwriting.

use crate::fsx::{mv, remove_tree, tree_size};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::fsutil::{read_json, write_json};
use vx_core::paths::Paths;
use vx_core::security::{safe_join, safe_relative};
use vx_core::{VxError, VxResult};

pub const KINDS: [&str; 7] = [
    "mod",
    "pack",
    "screenshot",
    "world",
    "instance",
    "file",
    "server",
];
pub const RESTORE_BASES: [&str; 2] = ["instances", "servers"];
pub const MAX_EXTRA: usize = 8_000;
pub const RESERVED: [&str; 1] = ["worlds"];

pub type Restorer = Box<dyn Fn(&Value, &Path, bool) + Send + Sync>;

fn conflict(msg: impl Into<String>) -> VxError {
    VxError::new("trash_conflict", msg)
}

fn server_exists() -> VxError {
    conflict("A server with this folder already exists")
}

/// A turned-off mod is `x.jar.disabled`: its suffix is the whole `.jar.disabled`, whatever the case.
const DISABLED_MOD_SUFFIX: &str = ".jar.disabled";

/// Splits a file name into the part that gets " (restored)" and the suffix that keeps its type.
fn split_suffix(name: &str) -> (String, String) {
    let n = name.len();
    if n > DISABLED_MOD_SUFFIX.len()
        && name
            .get(n - DISABLED_MOD_SUFFIX.len()..)
            .is_some_and(|t| t.eq_ignore_ascii_case(DISABLED_MOD_SUFFIX))
    {
        let cut = n - DISABLED_MOD_SUFFIX.len();
        return (name[..cut].to_string(), name[cut..].to_string());
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

fn free_name(path: &Path) -> VxResult<PathBuf> {
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let (stem, suffix) = if path.is_dir() {
        (name.clone(), String::new())
    } else {
        split_suffix(&name)
    };
    for n in 1..100 {
        let label = if n == 1 {
            " (restored)".to_string()
        } else {
            format!(" (restored {n})")
        };
        let c = path.with_file_name(format!("{stem}{label}{suffix}"));
        if !c.exists() {
            return Ok(c);
        }
    }
    Err(conflict("Too many copies of this name already exist"))
}

pub struct Trash {
    pub paths: Arc<Paths>,
    audit: Arc<AuditLog>,
    settings: Box<dyn Fn() -> Value + Send + Sync>,
    bus: Option<Arc<EventBus>>,
    active: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pub root: PathBuf,
    lock: Mutex<()>,
    pub restorers: Mutex<HashMap<String, Restorer>>,
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

impl Trash {
    pub fn new(
        paths: Arc<Paths>,
        audit: Arc<AuditLog>,
        settings: impl Fn() -> Value + Send + Sync + 'static,
        bus: Option<Arc<EventBus>>,
        is_active: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> Self {
        let root = paths.trash_dir();
        Self {
            paths,
            audit,
            settings: Box::new(settings),
            bus,
            active: Box::new(is_active),
            root,
            lock: Mutex::new(()),
            restorers: Mutex::new(HashMap::new()),
        }
    }

    pub fn keep_seconds(&self) -> f64 {
        (self.settings)()["keep_days"].as_i64().unwrap_or(7).max(1) as f64 * 86400.0
    }

    pub fn cap_bytes(&self) -> u64 {
        (self.settings)()["max_mb"].as_i64().unwrap_or(2048).max(1) as u64 * 1024 * 1024
    }

    pub fn fits(&self, size: u64) -> bool {
        size <= self.cap_bytes()
    }

    /// Move `source` into the trash. `trash_too_big` when it alone is over the cap.
    pub fn put(
        &self,
        kind: &str,
        source: &Path,
        label: &str,
        instance_id: &str,
        extra: Option<&Value>,
    ) -> VxResult<Value> {
        if !KINDS.contains(&kind) {
            return Err(VxError::validation(format!("Unknown kind: {kind}")));
        }
        if std::fs::symlink_metadata(source).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(VxError::validation("Links are not moved to the trash"));
        }
        let root = std::fs::canonicalize(&self.paths.root).unwrap_or(self.paths.root.clone());
        let rel = std::fs::canonicalize(source)
            .ok()
            .and_then(|p| {
                p.strip_prefix(&root)
                    .ok()
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
            })
            .ok_or_else(|| {
                VxError::validation(
                    "Only items inside the VortexMC data folder can be moved to the trash",
                )
            })?;
        if !RESTORE_BASES.contains(&rel.split('/').next().unwrap_or("")) {
            return Err(VxError::validation("That folder is not kept in the trash"));
        }
        if !source.exists() {
            return Err(VxError::not_found("That item is already gone"));
        }
        let cap = self.cap_bytes();
        let size = tree_size(source, cap + 1);
        if size > cap {
            return Err(VxError::new("trash_too_big",
                "This is bigger than the trash allows. Raise the trash limit in Settings or delete it for good.")
                .with_details(json!({"size": size, "cap": cap})));
        }
        let id: String = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        let mut meta = json!({"id": id, "kind": kind, "label": label.chars().take(120).collect::<String>(),
            "rel": rel, "is_dir": source.is_dir(), "size": size, "trashed_at": vx_core::now(),
            "instance_id": instance_id.chars().take(64).collect::<String>()});
        if let Some(x) =
            extra.filter(|x| !x.is_null() && x.as_object().is_none_or(|o| !o.is_empty()))
        {
            if x.to_string().len() > MAX_EXTRA {
                return Err(VxError::validation("Too much data to keep with the item"));
            }
            meta["extra"] = x.clone();
        }
        let folder = self.root.join(&id);
        {
            let _g = self.lock.lock().unwrap();
            let r = std::fs::create_dir_all(&folder)
                .map_err(VxError::from)
                .and_then(|_| write_json(&folder.join("meta.json"), &meta, false))
                .and_then(|_| mv(source, &folder.join("item")).map_err(VxError::from));
            if let Err(e) = r {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(VxError::fs(format!(
                    "Could not move {} to the trash: {}",
                    meta["label"].as_str().unwrap(),
                    e.message
                )));
            }
            self.audit.record(
                "trash",
                &[
                    ("kind", json!(kind)),
                    ("label", meta["label"].clone()),
                    ("size", json!(size)),
                    ("instance", meta["instance_id"].clone()),
                ],
            );
            self.enforce_held(&id);
        }
        self.changed();
        Ok(self.view(&meta))
    }

    fn read(&self, id: &Value) -> VxResult<Value> {
        let id = match id.as_str() {
            Some(s) if !s.is_empty() && s.len() <= 24 && s.chars().all(|c| c.is_alphanumeric()) => {
                s
            }
            _ => return Err(VxError::validation("Bad trash id")),
        };
        match read_json(&self.root.join(id).join("meta.json")) {
            Some(m) if m["id"] == id && self.root.join(id).join("item").exists() => Ok(m),
            _ => Err(VxError::not_found("That item is no longer in the trash")),
        }
    }

    fn all(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return out;
        };
        for e in rd.flatten() {
            let d = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if !d.is_dir() || RESERVED.contains(&name.as_str()) {
                continue;
            }
            if let Some(m) = read_json(&d.join("meta.json")) {
                if m["id"] == name && d.join("item").exists() {
                    out.push(m);
                }
            }
        }
        out.sort_by(|a, b| {
            num(&a["trashed_at"])
                .partial_cmp(&num(&b["trashed_at"]))
                .unwrap()
        });
        out
    }

    fn view(&self, m: &Value) -> Value {
        let trashed = num(&m["trashed_at"]);
        json!({"id": m["id"], "kind": m["kind"].as_str().unwrap_or("file"),
            "label": m["label"].as_str().unwrap_or(""), "original": m["rel"].as_str().unwrap_or(""),
            "size": m["size"].as_i64().unwrap_or(0), "trashed_at": trashed,
            "expires_at": trashed + self.keep_seconds(),
            "instance_id": m["instance_id"].as_str().unwrap_or(""),
            "is_dir": vx_core::bridge::truthy(&m["is_dir"])})
    }

    pub fn list(&self) -> Vec<Value> {
        let _g = self.lock.lock().unwrap();
        self.all().iter().rev().map(|m| self.view(m)).collect()
    }

    pub fn stats(&self) -> Value {
        let items = self.all();
        json!({"count": items.len(), "size": items.iter().map(|m| m["size"].as_i64().unwrap_or(0)).sum::<i64>(),
            "keep_days": (self.keep_seconds() / 86400.0) as i64, "max_bytes": self.cap_bytes()})
    }

    /// Refuses (without moving anything) when restoring `id` would collide with something already in place, or
    /// its instance is running. Lets a multi-item undo check every item before it moves the first one.
    pub fn check_restorable(&self, id: &Value) -> VxResult<()> {
        let _g = self.lock.lock().unwrap();
        let m = self.read(id)?;
        let rel = safe_relative(m["rel"].as_str().unwrap_or(""))?;
        if !RESTORE_BASES.contains(&rel.split('/').next().unwrap()) {
            return Err(VxError::validation(
                "This item cannot be restored to that place",
            ));
        }
        let t = safe_join(&self.paths.root, &rel)?;
        let inst = m["instance_id"].as_str().unwrap_or("");
        if !inst.is_empty() && (self.active)(inst) {
            return Err(VxError::validation("Stop the game first"));
        }
        if t.exists() || std::fs::symlink_metadata(&t).is_ok() {
            if m["kind"] == "server" {
                return Err(server_exists());
            }
            let n = t.file_name().unwrap().to_string_lossy().to_string();
            return Err(
                conflict(format!("{n} already exists. Restore it under a new name?"))
                    .with_details(json!({"name": n})),
            );
        }
        Ok(())
    }

    pub fn restore(&self, id: &Value, on_conflict: &str) -> VxResult<Value> {
        if on_conflict != "ask" && on_conflict != "copy" {
            return Err(VxError::validation("on_conflict must be ask or copy"));
        }
        let (meta, target, instance_id, renamed);
        {
            let _g = self.lock.lock().unwrap();
            let m = self.read(id)?;
            let rel = safe_relative(m["rel"].as_str().unwrap_or(""))?;
            if !RESTORE_BASES.contains(&rel.split('/').next().unwrap()) {
                return Err(VxError::validation(
                    "This item cannot be restored to that place",
                ));
            }
            let mut t = safe_join(&self.paths.root, &rel)?;
            let inst = m["instance_id"].as_str().unwrap_or("").to_string();
            if !inst.is_empty() && (self.active)(&inst) {
                return Err(VxError::validation("Stop the game first"));
            }
            let is_server = m["kind"] == "server";
            if m["kind"] != "instance" && !is_server {
                let home = rel.split('/').take(2).collect::<Vec<_>>().join("/");
                if !safe_join(&self.paths.root, &home)?.is_dir() {
                    return Err(VxError::not_found(
                        "The instance this came from no longer exists, so it cannot be put back",
                    ));
                }
            }
            let mut ren = false;
            if t.exists() || std::fs::symlink_metadata(&t).is_ok() {
                // a server folder is named by its id, so it is never renamed
                if is_server {
                    return Err(server_exists());
                }
                if on_conflict == "ask" {
                    let n = t.file_name().unwrap().to_string_lossy().to_string();
                    return Err(conflict(format!(
                        "{n} already exists. Restore it under a new name?"
                    ))
                    .with_details(json!({"name": n})));
                }
                t = free_name(&t)?;
                ren = true;
            }
            let item = self.root.join(m["id"].as_str().unwrap()).join("item");
            let r = t
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|_| mv(&item, &t));
            if let Err(e) = r {
                return Err(VxError::fs(format!(
                    "Could not restore {}: {e}",
                    m["label"].as_str().unwrap_or("the item")
                )));
            }
            let kind = m["kind"].as_str().unwrap_or("").to_string();
            if let Some(hook) = self.restorers.lock().unwrap().get(&kind) {
                // the files are back; a failed bookkeeping step must not undo that
                let _ =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hook(&m, &t, ren)));
            }
            let _ = std::fs::remove_dir_all(self.root.join(m["id"].as_str().unwrap()));
            self.audit.record(
                "restore",
                &[
                    ("kind", m["kind"].clone()),
                    ("label", m["label"].clone()),
                    ("size", m["size"].clone()),
                    ("instance", json!(inst)),
                    ("renamed", json!(ren)),
                ],
            );
            meta = m;
            target = t;
            instance_id = inst;
            renamed = ren;
        }
        self.changed();
        Ok(
            json!({"id": id, "label": meta["label"].as_str().unwrap_or(""), "renamed": renamed,
            "name": target.file_name().unwrap().to_string_lossy(), "instance_id": instance_id,
            "kind": meta["kind"]}),
        )
    }

    fn purge_item(&self, m: &Value, reason: &str) -> VxResult<()> {
        remove_tree(&self.root.join(m["id"].as_str().unwrap()))?;
        self.audit.record(
            "purge",
            &[
                ("kind", m["kind"].clone()),
                ("label", m["label"].clone()),
                ("size", m["size"].clone()),
                ("reason", json!(reason)),
            ],
        );
        Ok(())
    }

    /// Delete one item for good (the caller has already asked the person).
    pub fn purge(&self, id: &Value) -> VxResult<()> {
        {
            let _g = self.lock.lock().unwrap();
            self.purge_item(&self.read(id)?, "user")?;
        }
        self.changed();
        Ok(())
    }

    pub fn empty(&self) -> VxResult<usize> {
        let n;
        {
            let _g = self.lock.lock().unwrap();
            let items = self.all();
            for m in &items {
                self.purge_item(m, "empty")?;
            }
            self.audit.record(
                "empty",
                &[
                    ("count", json!(items.len())),
                    (
                        "size",
                        json!(items
                            .iter()
                            .map(|m| m["size"].as_i64().unwrap_or(0))
                            .sum::<i64>()),
                    ),
                ],
            );
            n = items.len();
        }
        self.changed();
        Ok(n)
    }

    /// Purge expired items, then the oldest while over the cap. Returns how many went.
    pub fn enforce(&self, keep: &str) -> usize {
        let gone = {
            let _g = self.lock.lock().unwrap();
            self.enforce_held(keep)
        };
        if gone > 0 {
            self.changed();
        }
        gone
    }

    fn enforce_held(&self, keep: &str) -> usize {
        let mut gone = 0;
        let (now, cap, keep_s) = (vx_core::now(), self.cap_bytes() as i64, self.keep_seconds());
        let mut items = self.all();
        let mut kept = Vec::new();
        for m in items.drain(..) {
            if m["id"] != keep
                && now - num(&m["trashed_at"]) > keep_s
                && self.purge_item(&m, "expired").is_ok()
            {
                gone += 1;
                continue;
            }
            kept.push(m);
        }
        let mut total: i64 = kept.iter().map(|m| m["size"].as_i64().unwrap_or(0)).sum();
        for m in &kept {
            if total <= cap {
                break;
            }
            if m["id"] == keep {
                continue;
            }
            if self.purge_item(m, "size limit").is_ok() {
                total -= m["size"].as_i64().unwrap_or(0);
                gone += 1;
            }
        }
        self.sweep_orphans(keep);
        gone
    }

    /// Folders with no readable meta (a crash half-way through a move) hold nothing we can restore.
    fn sweep_orphans(&self, keep: &str) {
        let Ok(rd) = std::fs::read_dir(&self.root) else {
            return;
        };
        for e in rd.flatten() {
            let d = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if !d.is_dir() || name == keep || RESERVED.contains(&name.as_str()) {
                continue;
            }
            let ok = read_json(&d.join("meta.json")).is_some_and(|m| m["id"] == name);
            let old = std::fs::metadata(&d)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|a| a.as_secs() > 3600);
            if !ok && old {
                let _ = std::fs::remove_dir_all(&d);
            }
        }
    }

    fn changed(&self) {
        if let Some(b) = &self.bus {
            b.emit("trash", self.stats());
        }
    }
}
