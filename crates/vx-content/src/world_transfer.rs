//! services/world_transfer.py: copy and move worlds between instances. The plan is always rebuilt here before
//! anything runs. A copy goes to `saves/.vortex-transfer-<random>`, is verified, then renamed into place; move on one
//! disk is a rename; across disks it copies, verifies, then sends the source to the world trash. Every transfer can
//! be undone.

use crate::backups::Backups;
use crate::world_copy::{self, Meter};
use crate::world_facts::{
    existing_name, flags, free_folder, level_facts, name_taken, sanitize_folder, session_locked,
    worst, DataVersions,
};
use crate::world_trash::WorldTrash;
use crate::worlds::{png_data_url, IsActive, Worlds, MAX_ICON};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::audit::AuditLog;
use vx_core::security::safe_join;
use vx_core::tasks::{SubTask, Task};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_WORLDS: usize = 50;
pub const MAX_TARGETS: usize = 10;
pub const UNDO_KEEP: usize = 20;
pub const UNDO_TTL: f64 = 3600.0;
pub const HORIZON_NEWER: &str =
    "Horizon cannot open a world saved by a newer Minecraft than the one it is built on.";
static STAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\.vortex-transfer-[a-f0-9]{8}$").unwrap());

pub fn blocked_error(msg: impl Into<String>) -> VxError {
    VxError::new("transfer_blocked", msg)
}

fn ids(value: &Value, what: &str, limit: usize) -> VxResult<Vec<String>> {
    let bad = || VxError::validation(format!("Pick between 1 and {limit} {what}"));
    let arr = value
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= limit)
        .ok_or_else(bad)?;
    let mut out: Vec<String> = Vec::new();
    for v in arr {
        match v.as_str() {
            Some(s) if !s.is_empty() && s.chars().count() <= 200 => {
                if !out.contains(&s.to_string()) {
                    out.push(s.to_string())
                }
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}

pub struct WorldTransfer {
    pub instances: Arc<Instances>,
    pub worlds: Arc<Worlds>,
    pub trash: Arc<WorldTrash>,
    pub backups: Arc<Backups>,
    audit: Arc<AuditLog>,
    is_active: IsActive,
    versions: DataVersions,
    pub same_volume: Box<dyn Fn(&Path, &Path) -> bool + Send + Sync>,
    pub free_space: Box<dyn Fn(&Path) -> u64 + Send + Sync>,
    pub clock: Box<dyn Fn() -> f64 + Send + Sync>,
    undo: Mutex<VecDeque<(String, Vec<Value>, f64)>>,
}

impl WorldTransfer {
    pub fn new(
        instances: Arc<Instances>,
        worlds: Arc<Worlds>,
        trash: Arc<WorldTrash>,
        backups: Arc<Backups>,
        audit: Arc<AuditLog>,
        is_active: IsActive,
        jar_of: impl Fn(&str) -> VxResult<PathBuf> + Send + Sync + 'static,
    ) -> Self {
        Self {
            instances,
            worlds,
            trash,
            backups,
            audit,
            is_active,
            versions: DataVersions::new(jar_of),
            same_volume: Box::new(world_copy::same_volume),
            free_space: Box::new(world_copy::free_space),
            clock: Box::new(vx_core::now),
            undo: Mutex::new(VecDeque::new()),
        }
    }

    fn instance(&self, iid: &str) -> VxResult<Value> {
        if iid.chars().count() > 64 {
            return Err(VxError::validation("Pick an instance from the list"));
        }
        self.instances.get(iid)
    }

    pub fn plan(
        &self,
        source_id: &str,
        folders: &Value,
        target_ids: &Value,
        mode: &str,
    ) -> VxResult<Value> {
        if mode != "copy" && mode != "move" {
            return Err(VxError::validation("mode must be copy or move"));
        }
        let folders = ids(folders, "worlds", MAX_WORLDS)?;
        let target_ids = ids(target_ids, "instances", MAX_TARGETS)?;
        if mode == "move" && target_ids.len() != 1 {
            return Err(VxError::validation(
                "A world can move to one instance at a time",
            ));
        }
        let src = self.instance(source_id)?;
        if target_ids.iter().any(|t| t == source_id) {
            return Err(VxError::validation(
                "Pick a different instance as the target",
            ));
        }
        let loader = src["loader"].as_str().unwrap_or("").to_string();
        let (mut worlds, mut blocked) = (Vec::<Value>::new(), Vec::<Value>::new());
        if (self.is_active)(source_id) {
            blocked.push(json!({"code": "source_running", "instance_id": source_id}));
        }
        for name in &folders {
            let path = self.worlds.path(source_id, &json!(name))?;
            let pname = path.file_name().unwrap().to_string_lossy().to_string();
            let facts = level_facts(&path);
            let mut row = json!({"folder": pname, "title": facts["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&pname),
                "version": facts["version"], "data_version": facts["data_version"], "last_played": facts["last_played"],
                "modded": facts["modded"], "damaged": facts["damaged"], "icon": png_data_url(&path.join("icon.png"), MAX_ICON),
                "size": 0, "files": 0, "problem": ""});
            match world_copy::scan(&path, world_copy::MAX_FILES) {
                Ok(s) => {
                    row["size"] = json!(s.bytes);
                    row["files"] = json!(s.count());
                }
                Err(e) if e.code == "world_has_links" => {
                    row["problem"] = json!("links");
                    blocked.push(json!({"code": "links", "world": pname, "message": e.message}));
                }
                Err(e) => {
                    row["problem"] = json!("unreadable");
                    blocked
                        .push(json!({"code": "unreadable", "world": pname, "message": e.message}));
                }
            }
            if session_locked(&path) {
                if row["problem"] == "" {
                    row["problem"] = json!("open");
                }
                blocked.push(json!({"code": "world_open", "world": pname}));
            }
            worlds.push(row);
        }
        let mut targets = Vec::new();
        for t in &target_ids {
            targets.push(self.target_plan(t, &src, &worlds, mode, &loader)?);
        }
        for t in &targets {
            for c in t["blocked"].as_array().unwrap() {
                blocked.push(json!({"code": c, "instance_id": t["id"]}));
            }
        }
        let sum: i64 = worlds.iter().map(|w| w["size"].as_i64().unwrap_or(0)).sum();
        let total = sum
            * if mode == "copy" {
                targets.len() as i64
            } else {
                1
            };
        Ok(
            json!({"mode": mode, "source": {"id": source_id, "name": src["name"].as_str().unwrap_or(""),
            "mc_version": src["mc_version"].as_str().unwrap_or(""), "loader": loader},
            "worlds": worlds, "targets": targets, "total": total, "blocked": blocked}),
        )
    }

    fn target_plan(
        &self,
        target_id: &str,
        src: &Value,
        worlds: &[Value],
        mode: &str,
        loader: &str,
    ) -> VxResult<Value> {
        let inst = self.instance(target_id)?;
        let mut blocked: Vec<Value> = vec![];
        let mut per = serde_json::Map::new();
        let horizon = inst["type"] == "horizon";
        if (self.is_active)(target_id) {
            blocked.push(json!("target_running"));
        }
        let saves = self.instances.game_dir(target_id)?.join("saves");
        let dv = self.versions.of(inst["mc_version"].as_str().unwrap_or(""));
        let src_saves = self
            .instances
            .game_dir(src["id"].as_str().unwrap())?
            .join("saves");
        let moving_whole = mode == "move" && (self.same_volume)(&src_saves, &saves);
        let mut need = 0i64;
        for w in worlds {
            let mut found = flags(w, &inst, dv, loader);
            if horizon {
                found = horizon_flags(found);
            }
            let folder = w["folder"].as_str().unwrap();
            per.insert(folder.to_string(), json!({"flags": found, "worst": worst(&found),
                "conflict": name_taken(&saves, &sanitize_folder(&json!(folder))), "name": free_folder(&saves, folder)?}));
            if !moving_whole {
                need += w["size"].as_i64().unwrap_or(0);
            }
        }
        if horizon
            && per.values().any(|r| {
                r["flags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f["code"] == "horizon_newer")
            })
        {
            blocked.push(json!("horizon_newer"));
        }
        let free = (self.free_space)(&saves);
        let enough = free as i64 - need > world_copy::SPACE_MARGIN as i64 || need == 0;
        if !enough {
            blocked.push(json!("no_space"));
        }
        Ok(
            json!({"id": target_id, "name": inst["name"].as_str().unwrap_or(""), "mc_version": inst["mc_version"].as_str().unwrap_or(""),
            "loader": inst["loader"].as_str().unwrap_or(""), "blocked": blocked, "worlds": per, "need": need, "free": free, "enough": enough}),
        )
    }

    pub fn run(
        &self,
        source_id: &str,
        folders: &Value,
        target_ids: &Value,
        mode: &str,
        options: &Value,
        task: &Task,
    ) -> VxResult<Value> {
        let conflict = options["conflict"].as_str().unwrap_or("rename");
        if !["rename", "replace", "skip"].contains(&conflict) {
            return Err(VxError::validation(
                "conflict must be rename, replace or skip",
            ));
        }
        let (backup_first, accept_risk) = (
            options["backup_first"] == true,
            options["accept_risk"] == true,
        );
        let plan = self.plan(source_id, folders, target_ids, mode)?;
        if let Some(first) = plan["blocked"].as_array().and_then(|b| b.first()) {
            return Err(blocked_error(why(first)).with_details(json!({"blocked": plan["blocked"].as_array().unwrap().iter().take(10).collect::<Vec<_>>()})));
        }
        let red = plan["targets"].as_array().unwrap().iter().any(|t| {
            t["worlds"]
                .as_object()
                .unwrap()
                .values()
                .any(|r| r["worst"] == "red")
        });
        if !accept_risk && red {
            return Err(blocked_error("A world is newer than its target's Minecraft version. Confirm to transfer it anyway.")
                .with_details(json!({"blocked": [{"code": "newer"}]})));
        }
        let total = plan["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["need"].as_u64().unwrap_or(0))
            .sum::<u64>()
            .max(1);
        let label = Arc::new(Mutex::new(String::from(if mode == "copy" {
            "Copying"
        } else {
            "Moving"
        })));
        let l2 = label.clone();
        let meter = Meter::new(
            total,
            Some(Box::new(move |done, speed| {
                task.update(
                    Some((done as f64 / total as f64).min(0.99)),
                    Some(&world_copy::rate_message(
                        &l2.lock().unwrap(),
                        done,
                        total,
                        speed,
                    )),
                    None,
                );
            })),
        );
        task.set_public(json!({"pausable": false}));
        let (mut ops, mut done, mut skipped, mut failed) =
            (Vec::<Value>::new(), vec![], vec![], vec![]);
        for t in plan["targets"].as_array().unwrap() {
            for w in plan["worlds"].as_array().unwrap() {
                task.check_cancelled()?;
                let title: String = w["title"].as_str().unwrap_or("").chars().take(40).collect();
                *label.lock().unwrap() = format!(
                    "{} {title}",
                    if mode == "copy" { "Copying" } else { "Moving" }
                );
                let info = &t["worlds"][w["folder"].as_str().unwrap()];
                let row = json!({"folder": w["folder"], "title": w["title"], "target_id": t["id"], "target_name": t["name"]});
                if info["conflict"] == true && conflict == "skip" {
                    let mut r = row.clone();
                    r["reason"] = json!("exists");
                    skipped.push(r);
                    continue;
                }
                match self.one(
                    source_id,
                    w,
                    t["id"].as_str().unwrap(),
                    mode,
                    conflict,
                    backup_first,
                    &meter,
                    task,
                ) {
                    Err(e) => {
                        if task.cancelled() {
                            return Err(e);
                        }
                        let mut r = row.clone();
                        r["error"] = json!(e.message);
                        failed.push(r);
                    }
                    Ok(op) => {
                        let mut r = row.clone();
                        r["name"] = op["name"].clone();
                        r["how"] = op["kind"].clone();
                        if op["source_kept"].is_string() {
                            r["warning"] = op["source_kept"].clone();
                        }
                        done.push(r);
                        self.audit.record(
                            "world_transfer",
                            &[
                                ("mode", json!(mode)),
                                ("label", w["title"].clone()),
                                ("source", json!(source_id)),
                                ("target", t["id"].clone()),
                                ("size", w["size"].clone()),
                                ("how", op["kind"].clone()),
                                (
                                    "replaced",
                                    json!(op["replaced"].as_str().is_some_and(|s| !s.is_empty())),
                                ),
                            ],
                        );
                        ops.push(op);
                    }
                }
            }
        }
        let undo_id = if ops.is_empty() {
            String::new()
        } else {
            self.remember(ops)
        };
        task.update(Some(1.0), Some(&format!("{} done", done.len())), None);
        Ok(
            json!({"mode": mode, "done": done, "skipped": skipped, "failed": failed, "undo_id": undo_id}),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn one(
        &self,
        source_id: &str,
        w: &Value,
        target_id: &str,
        mode: &str,
        conflict: &str,
        backup_first: bool,
        meter: &Meter<'_>,
        task: &Task,
    ) -> VxResult<Value> {
        let folder = w["folder"].as_str().unwrap();
        let src = self.worlds.path(source_id, &json!(folder))?;
        let saves = self.instances.game_dir(target_id)?.join("saves");
        std::fs::create_dir_all(&saves)?;
        let mut replaced = String::new();
        let mut name = sanitize_folder(&json!(folder));
        if name_taken(&saves, &name) {
            if conflict == "replace" {
                let existing = safe_join(&saves, &existing_name(&saves, &name)?)?;
                let ename = existing.file_name().unwrap().to_string_lossy().to_string();
                if session_locked(&existing) {
                    return Err(blocked_error(format!("{ename} is open in the game")));
                }
                if backup_first && existing.join("level.dat").is_file() {
                    self.backups.create_world(
                        target_id,
                        &json!(ename),
                        &SubTask {
                            task,
                            lo: 0.0,
                            hi: 0.0,
                        },
                    )?;
                }
                replaced = self.trash.put(target_id, &existing, "replace", None)?["id"]
                    .as_str()
                    .unwrap()
                    .to_string();
            } else {
                name = free_folder(&saves, &name)?;
            }
        }
        let dest = safe_join(&saves, &name)?;
        let sname = src.file_name().unwrap().to_string_lossy().to_string();
        // a replaced world is already in the trash: put it back if the new one does not arrive
        let put_back = || {
            if !replaced.is_empty() {
                let _ = self.trash.restore(&json!(replaced), target_id, "ask");
            }
        };
        if mode == "move" && (self.same_volume)(&src, &saves) {
            if let Err(e) = std::fs::rename(&src, &dest) {
                put_back();
                return Err(e.into());
            }
            return Ok(
                json!({"kind": "rename", "source": source_id, "source_folder": sname, "target": target_id, "name": name, "replaced": replaced}),
            );
        }
        if let Err(e) = self.copy(&src, &saves, &dest, meter, task) {
            put_back();
            return Err(e);
        }
        if mode == "copy" {
            return Ok(
                json!({"kind": "copy", "target": target_id, "name": name, "replaced": replaced}),
            );
        }
        match self.trash.put(source_id, &src, "move", None) {
            Ok(put) => {
                let trash_id = put["id"].as_str().unwrap().to_string();
                Ok(
                    json!({"kind": "move_copy", "source": source_id, "target": target_id, "name": name, "trash_id": trash_id, "replaced": replaced}),
                )
            }
            // The copy is in place and the source is still there: keep it as a copy, so Undo removes the copy.
            Err(e) => Ok(
                json!({"kind": "copy", "target": target_id, "name": name, "replaced": replaced, "source_kept": e.message}),
            ),
        }
    }

    fn copy(
        &self,
        src: &Path,
        saves: &Path,
        dest: &Path,
        meter: &Meter<'_>,
        task: &Task,
    ) -> VxResult<()> {
        let plan = world_copy::scan(src, world_copy::MAX_FILES)?;
        let stage = safe_join(
            saves,
            &format!(
                ".vortex-transfer-{}",
                &uuid::Uuid::new_v4().simple().to_string()[..8]
            ),
        )?;
        let r = (|| -> VxResult<()> {
            world_copy::copy_world(src, &stage, &plan, Some(meter), &|| task.check_cancelled())?;
            world_copy::verify(&plan, &stage)?;
            if dest.exists() {
                return Err(VxError::validation(format!(
                    "{} appeared meanwhile. Try again.",
                    dest.file_name().unwrap().to_string_lossy()
                )));
            }
            std::fs::rename(&stage, dest)?;
            Ok(())
        })();
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&stage);
        }
        r
    }

    fn remember(&self, ops: Vec<Value>) -> String {
        let mut u = self.undo.lock().unwrap();
        let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
        u.push_back((id.clone(), ops, (self.clock)()));
        while u.len() > UNDO_KEEP {
            u.pop_front();
        }
        id
    }

    pub fn undo(&self, undo_id: &str, task: &Task) -> VxResult<Value> {
        let ops = {
            let u = self.undo.lock().unwrap();
            match u.iter().find(|r| r.0 == undo_id) {
                Some(r) if (self.clock)() - r.2 <= UNDO_TTL => r.1.clone(),
                _ => return Err(VxError::validation("That transfer can no longer be undone from here. Its worlds are in Trash > Worlds if they were replaced.")),
            }
        };
        let mut touched = std::collections::BTreeSet::new();
        for o in &ops {
            for k in ["source", "target"] {
                if let Some(s) = o[k].as_str().filter(|s| !s.is_empty()) {
                    touched.insert(s.to_string());
                }
            }
        }
        for iid in &touched {
            if (self.is_active)(iid) {
                return Err(blocked_error("Stop the game first"));
            }
        }
        let mut undone = 0;
        for idx in (0..ops.len()).rev() {
            task.check_cancelled()?;
            let op = &ops[idx];
            if op["undone"] == true {
                continue;
            }
            let target = op["target"].as_str().unwrap();
            let saves = self.instances.game_dir(target)?.join("saves");
            let dest = safe_join(&saves, op["name"].as_str().unwrap())?;
            // Each step is recorded as soon as it completes, so a retry after a failure skips what is already undone.
            if op["kind"] == "rename" {
                if op["stepped"] != true {
                    let back = self
                        .instances
                        .game_dir(op["source"].as_str().unwrap())?
                        .join("saves");
                    std::fs::rename(
                        &dest,
                        safe_join(
                            &back,
                            &free_folder(&back, op["source_folder"].as_str().unwrap())?,
                        )?,
                    )?;
                    self.mark_undo(undo_id, idx, "stepped");
                }
            } else if op["stepped"] != true {
                if dest.is_dir() {
                    self.trash.put(target, &dest, "undo", None)?;
                }
                self.mark_undo(undo_id, idx, "stepped");
            }
            if op["kind"] == "move_copy" && op["restored_trash"] != true {
                self.trash
                    .restore(&op["trash_id"], op["source"].as_str().unwrap(), "rename")?;
                self.mark_undo(undo_id, idx, "restored_trash");
            }
            if let Some(r) = op["replaced"].as_str().filter(|s| !s.is_empty()) {
                if op["restored_replaced"] != true {
                    self.trash.restore(&json!(r), target, "rename")?;
                    self.mark_undo(undo_id, idx, "restored_replaced");
                }
            }
            self.mark_undo(undo_id, idx, "undone");
            undone += 1;
        }
        self.undo.lock().unwrap().retain(|r| r.0 != undo_id);
        self.audit
            .record("world_transfer_undo", &[("count", json!(undone))]);
        Ok(json!({"undone": undone}))
    }

    /// Sets `key` on operation `idx` of a remembered transfer, so an undo that fails part way can be retried.
    fn mark_undo(&self, undo_id: &str, idx: usize, key: &str) {
        let mut u = self.undo.lock().unwrap();
        if let Some(r) = u.iter_mut().find(|r| r.0 == undo_id) {
            r.1[idx][key] = json!(true);
        }
    }

    /// Copies a crash left in a target's saves/.vortex-transfer-*: never renamed into place, so never a world yet.
    pub fn sweep(&self) -> usize {
        let mut n = 0;
        let (found, _) = self.instances.list();
        for inst in found {
            let id = inst["id"].as_str().unwrap();
            let Ok(g) = self.instances.game_dir(id) else {
                continue;
            };
            let Ok(rd) = std::fs::read_dir(g.join("saves")) else {
                continue;
            };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !STAGE.is_match(&name)
                    || !e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink())
                {
                    continue;
                }
                if (self.is_active)(id) {
                    break;
                }
                let _ = std::fs::remove_dir_all(e.path());
                n += 1;
            }
        }
        n
    }
}

/// Horizon runs one pinned Minecraft and no Java mods: newer is a hard stop, mods are lost rather than needed.
fn horizon_flags(found: Vec<Value>) -> Vec<Value> {
    found.into_iter().map(|f| match f["code"].as_str().unwrap_or("") {
        "newer" => json!({"level": "red", "code": "horizon_newer"}),
        "modded" | "modded_same" => json!({"level": "blue", "code": "horizon_mods", "loader": f["loader"].as_str().unwrap_or("")}),
        _ => f,
    }).collect()
}

fn why(b: &Value) -> String {
    match b["code"].as_str().unwrap_or("") {
        "source_running" => "Stop the game in the source instance first.".into(),
        "target_running" => "Stop the game in the target instance first.".into(),
        "world_open" => format!(
            "{} is open in the game (its session.lock is held).",
            b["world"].as_str().unwrap_or("A world")
        ),
        "horizon_newer" => HORIZON_NEWER.into(),
        "no_space" => "There is not enough free disk space for this transfer.".into(),
        _ => b["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("This transfer cannot run right now.")
            .into(),
    }
}
