//! safe_mode.py (Java instances): start an instance with every mod turned off and the launcher's own JVM defaults, then
//! put it back. Mods are turned off the way the mod manager does it (`x.jar` becomes `x.jar.disabled`; if that name is
//! taken, `x.jar.safemode`) and a record of exactly which files were renamed is written to `instances/<id>/safe_mode.json`
//! first, so the next start of the launcher can put them back even after a crash. The instance's own JVM arguments and
//! Java path are not used for this run, and its memory is capped. On Horizon nothing is renamed: the `mod.<id>` lines of
//! horizon-mods.txt are noted first, then taken out (through `HorizonSwitches`, which vx-horizon provides).

use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;
use vx_game::launch::launcher::SafeRun;

const DISABLED: &str = ".disabled";
const FALLBACK: &str = ".safemode";
pub const SAFE_MEMORY_MB: i64 = 4096;
const MAX_FILES: usize = 5000;

/// Horizon's mod switches (vx-horizon's horizon_store `read_enabled` and `set_many`).
pub trait HorizonSwitches: Send + Sync {
    fn read_enabled(&self, game_dir: &std::path::Path) -> std::collections::BTreeSet<String>;
    fn set_many(
        &self,
        game_dir: &std::path::Path,
        wanted: &std::collections::BTreeMap<String, bool>,
    ) -> VxResult<()>;
}

static ID: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^[a-z0-9_]{1,64}$").unwrap());

pub struct SafeMode {
    pub instances: Arc<Instances>,
    pub audit: Option<Arc<AuditLog>>,
    lock: Mutex<()>,
    pub horizon: std::sync::OnceLock<Box<dyn HorizonSwitches>>,
}

impl SafeMode {
    pub fn new(instances: Arc<Instances>, audit: Option<Arc<AuditLog>>) -> Self {
        Self {
            instances,
            audit,
            lock: Mutex::new(()),
            horizon: Default::default(),
        }
    }

    pub fn record(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("safe_mode.json"))
    }

    pub fn active(&self, id: &str) -> bool {
        self.record(id).is_ok_and(|p| p.is_file())
    }

    /// Put every renamed mod back. A mod whose original name is taken again (the person added it) is not overwritten:
    /// its pair stays in the record, so the next run can try again and the file is never orphaned.
    pub fn restore_mods(&self, id: &str) -> usize {
        let Ok(rec_path) = self.record(id) else {
            return 0;
        };
        let Some(record) = read_json(&rec_path).filter(Value::is_object) else {
            return 0;
        };
        let Ok(game) = self.instances.game_dir(id) else {
            return 0;
        };
        if record["horizon"] == true {
            return self.restore_horizon(id, &game, &rec_path, &record);
        }
        let folder = game.join("mods");
        let mut back = 0;
        // pairs not put back yet: the original name is taken, or the rename failed (a running game locks the file)
        let mut pending: Vec<Value> = vec![];
        let _g = self.lock.lock().unwrap();
        for pair in record["renamed"].as_array().into_iter().flatten() {
            let (Some(name), Some(target)) = (
                pair.get(0).and_then(Value::as_str),
                pair.get(1).and_then(Value::as_str),
            ) else {
                continue;
            };
            if name.contains(['/', '\\']) || target.contains(['/', '\\']) || name.contains("..") {
                continue; // the record is on disk, so it is not trusted either
            }
            let (src, dst) = (folder.join(target), folder.join(name));
            if !src.is_file() {
                continue; // already back, or removed by the person
            }
            if dst.exists() {
                tracing::warn!(
                    "Safe mode could not turn {name} back on: a file with that name is already there"
                );
                pending.push(pair.clone());
                continue;
            }
            match std::fs::rename(&src, &dst) {
                Ok(()) => back += 1,
                Err(e) => {
                    tracing::warn!("Safe mode could not turn {name} back on: {e}");
                    pending.push(pair.clone());
                }
            }
        }
        if pending.is_empty() {
            let _ = std::fs::remove_file(&rec_path);
        } else {
            let mut rec = record.clone();
            rec["renamed"] = json!(pending);
            let _ = write_json(&rec_path, &rec, false);
        }
        if let Some(a) = &self.audit {
            a.record(
                "safe_mode_end",
                &[("instance", json!(id)), ("mods_back", json!(back))],
            );
        }
        back
    }

    /// Puts back exactly the switches that were on. The record is on disk, so its ids are checked again.
    fn restore_horizon(
        &self,
        id: &str,
        game: &std::path::Path,
        rec_path: &std::path::Path,
        record: &Value,
    ) -> usize {
        let Some(h) = self.horizon.get() else {
            return 0;
        };
        let mods: Vec<String> = record["mods"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().filter(|m| ID.is_match(m)).map(String::from))
            .collect();
        let _g = self.lock.lock().unwrap();
        if let Err(e) = h.set_many(game, &mods.iter().map(|m| (m.clone(), true)).collect()) {
            tracing::warn!(
                "Safe mode could not put the Horizon mods back: {}",
                e.message
            );
            return 0;
        }
        let _ = std::fs::remove_file(rec_path);
        drop(_g);
        if let Some(a) = &self.audit {
            a.record(
                "safe_mode_end",
                &[("instance", json!(id)), ("mods_back", json!(mods.len()))],
            );
        }
        mods.len()
    }

    fn begin_horizon(&self, id: &str) -> VxResult<Value> {
        let h = self.horizon.get().ok_or_else(|| {
            VxError::validation("Safe mode for Horizon instances is not available here.")
        })?;
        let game = self.instances.game_dir(id)?;
        let on = {
            let _g = self.lock.lock().unwrap();
            let rec = self.record(id)?;
            let mut all: std::collections::BTreeSet<String> = read_json(&rec)
                .map(|r| {
                    r["mods"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|m| m.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let on = h.read_enabled(&game);
            all.extend(on.iter().cloned());
            write_json(
                &rec,
                &json!({"version": 1, "horizon": true, "started": vx_core::now(), "mods": all}),
                false,
            )?;
            h.set_many(
                &game,
                &on.iter()
                    .filter(|m| ID.is_match(m))
                    .map(|m| (m.clone(), false))
                    .collect(),
            )?;
            on
        };
        if let Some(a) = &self.audit {
            a.record(
                "safe_mode_start",
                &[("instance", json!(id)), ("mods_off", json!(on.len()))],
            );
        }
        Ok(json!({"disabled": on.len()}))
    }

    /// After a crash of the launcher itself: restore anything a previous run left switched off.
    pub fn recover_all(&self) {
        for i in self.instances.list().0 {
            let id = i["id"].as_str().unwrap_or("");
            if self.active(id) {
                self.restore_mods(id);
            }
        }
    }
}

impl SafeRun for SafeMode {
    fn settings(&self, instance: &Value) -> Value {
        let mem = instance["memory_mb"]
            .as_i64()
            .filter(|m| *m != 0)
            .unwrap_or(SAFE_MEMORY_MB);
        json!({"jvm_args": "", "java_path": "", "memory_mb": mem.min(SAFE_MEMORY_MB)})
    }

    /// Turn every mod off. Safe to call twice: the second call finds nothing left to turn off.
    fn begin(&self, id: &str) -> VxResult<Value> {
        let instance = self.instances.get(id)?;
        if instance["type"] == "horizon" {
            return self.begin_horizon(id);
        }
        let folder = self.instances.game_dir(id)?.join("mods");
        let _g = self.lock.lock().unwrap();
        let rec = self.record(id)?;
        let mut moved: Vec<Value> = read_json(&rec)
            .and_then(|r| r["renamed"].as_array().cloned())
            .unwrap_or_default();
        let mut names: Vec<String> = match std::fs::read_dir(&folder) {
            Ok(rd) => rd
                .flatten()
                .filter(|e| e.path().is_file())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.to_lowercase().ends_with(".jar"))
                .collect(),
            Err(_) => vec![],
        };
        names.sort();
        let mut plan: Vec<(String, String)> = vec![];
        for name in names.into_iter().take(MAX_FILES) {
            let mut target = format!("{name}{DISABLED}");
            if folder.join(&target).exists() {
                target = format!("{name}{FALLBACK}")
            }
            if folder.join(&target).exists() {
                continue;
            }
            plan.push((name, target));
        }
        // The record goes first: a crash between two renames must still leave a way back.
        moved.extend(plan.iter().map(|(a, b)| json!([a, b])));
        write_json(
            &rec,
            &json!({"version": 1, "started": vx_core::now(), "renamed": moved}),
            false,
        )?;
        let mut done = 0;
        for (name, target) in &plan {
            match std::fs::rename(folder.join(name), folder.join(target)) {
                Ok(()) => done += 1,
                Err(e) => tracing::warn!("Safe mode could not turn off {name}: {e}"),
            }
        }
        if let Some(a) = &self.audit {
            a.record(
                "safe_mode_start",
                &[("instance", json!(id)), ("mods_off", json!(done))],
            );
        }
        Ok(json!({"disabled": done}))
    }

    fn restore(&self, id: &str) -> usize {
        self.restore_mods(id)
    }
}
