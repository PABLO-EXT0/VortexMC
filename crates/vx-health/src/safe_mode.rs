//! safe_mode.py (Java instances): start an instance with every mod turned off and the launcher's own JVM defaults, then
//! put it back. Mods are turned off the way the mod manager does it (`x.jar` becomes `x.jar.disabled`; if that name is
//! taken, `x.jar.safemode`) and a record of exactly which files were renamed is written to `instances/<id>/safe_mode.json`
//! first, so the next start of the launcher can put them back even after a crash. The instance's own JVM arguments and
//! Java path are not used for this run, and its memory is capped. Horizon's switch-file variant belongs to phase 9.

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

pub struct SafeMode {
    pub instances: Arc<Instances>,
    pub audit: Option<Arc<AuditLog>>,
    lock: Mutex<()>,
}

impl SafeMode {
    pub fn new(instances: Arc<Instances>, audit: Option<Arc<AuditLog>>) -> Self {
        Self {
            instances,
            audit,
            lock: Mutex::new(()),
        }
    }

    fn record(&self, id: &str) -> VxResult<PathBuf> {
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

    /// Put every renamed mod back. A mod whose original name is taken again (the person added it) stays as it is.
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
        let folder = game.join("mods");
        let (mut back, mut stuck) = (0, false);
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
            if src.is_file() && !dst.exists() {
                match std::fs::rename(&src, &dst) {
                    Ok(()) => back += 1,
                    Err(e) => {
                        stuck = true;
                        tracing::warn!("Safe mode could not turn {name} back on: {e}")
                    } // locked by a running game: try again next time
                }
            }
        }
        if !stuck {
            let _ = std::fs::remove_file(&rec_path);
        }
        if let Some(a) = &self.audit {
            a.record(
                "safe_mode_end",
                &[("instance", json!(id)), ("mods_back", json!(back))],
            );
        }
        back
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
            return Err(VxError::validation(
                "Safe mode for Horizon instances arrives with the Horizon features.",
            ));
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
