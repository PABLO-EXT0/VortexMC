//! verify.py: "Verify files": one read-only integrity report for an instance, kept so the page can show it again. Game
//! files are hashed against Mojang's lists (`Repair::check_files`) and the mods VortexMC installed are compared with the
//! hash recorded at install time (`Provenance::drift`). Nothing is changed or downloaded.

use crate::repair::Repair;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_content::mods::provenance::Provenance;
use vx_core::audit::AuditLog;
use vx_core::fsutil::{read_json, write_json};
use vx_core::tasks::Task;
use vx_core::VxResult;
use vx_game::instances::Instances;

pub struct Verifier {
    pub instances: Arc<Instances>,
    pub repair: Arc<Repair>,
    pub provenance: Arc<Provenance>,
    pub audit: Option<Arc<AuditLog>>,
}

impl Verifier {
    fn file(&self, id: &str) -> VxResult<PathBuf> {
        Ok(self
            .instances
            .game_dir(id)?
            .parent()
            .unwrap()
            .join("verify.json"))
    }

    pub fn run(&self, id: &str, task: &Task) -> VxResult<Value> {
        let instance = self.instances.get(id)?;
        let files = self.repair.check_files(id, task)?;
        task.update(
            Some(0.96),
            Some("Comparing mods with what was installed"),
            None,
        );
        let mods = if instance["type"] != "horizon" {
            self.provenance.drift(id, Some(task))?
        } else {
            json!({"checked": 0, "modified": [], "modified_count": 0, "unverified": 0})
        };
        let ok = files["installed"] == true
            && files["damaged_count"] == 0
            && mods["modified_count"] == 0;
        let report = json!({"at": vx_core::now(), "files": files, "mods": mods, "ok": ok});
        if let Ok(f) = self.file(id) {
            let _ = write_json(&f, &report, false); // the report is a convenience; the answer still reaches the task
        }
        if let Some(a) = &self.audit {
            a.record(
                "verify",
                &[
                    ("instance", json!(id)),
                    ("damaged", files["damaged_count"].clone()),
                    ("modified", mods["modified_count"].clone()),
                ],
            );
        }
        task.update(Some(1.0), Some("Done"), None);
        Ok(report)
    }

    pub fn last(&self, id: &str) -> VxResult<Value> {
        self.instances.get(id)?;
        Ok(read_json(&self.file(id)?)
            .filter(|d| d.get("files").is_some())
            .unwrap_or(Value::Null))
    }
}
