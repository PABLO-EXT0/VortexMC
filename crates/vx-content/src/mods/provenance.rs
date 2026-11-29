//! services/provenance.py: where installed files came from, and whether they are still what was installed.
//! States: verified | modified | unverified | manual. Hashes are cached by (path, size, mtime).

use crate::content::store::{with_disabled, ContentStore};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::security::{hash_file, safe_join};
use vx_core::tasks::Task;
use vx_core::VxResult;
use vx_game::instances::Instances;

pub const MAX_CACHE: usize = 6000;

pub struct Provenance {
    instances: Arc<Instances>,
    store: Arc<ContentStore>,
    hashes: Mutex<HashMap<(PathBuf, u64, u128), String>>,
}

fn source_name(s: &str) -> String {
    match s {
        "modrinth" => "Modrinth".into(),
        "curseforge" => "CurseForge".into(),
        o => o.chars().take(24).collect(),
    }
}

impl Provenance {
    pub fn new(instances: Arc<Instances>, store: Arc<ContentStore>) -> Self {
        Self {
            instances,
            store,
            hashes: Mutex::new(HashMap::new()),
        }
    }

    fn sha1(&self, path: &Path) -> Option<String> {
        let md = std::fs::metadata(path).ok()?;
        let mtime = md
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        let key = (path.to_path_buf(), md.len(), mtime);
        if let Some(h) = self.hashes.lock().unwrap().get(&key) {
            return Some(h.clone());
        }
        let h = hash_file(path, "sha1").ok()?;
        let mut c = self.hashes.lock().unwrap();
        if c.len() > MAX_CACHE {
            c.clear()
        }
        c.insert(key, h.clone());
        Some(h)
    }

    /// {state, source, source_name, reason}: one file. `rel` is the plain path (`mods/x.jar`), on or off.
    pub fn state(&self, game: &Path, rel: &str, entry: Option<&Value>) -> Value {
        let Some(entry) = entry.filter(|e| e.as_object().is_some_and(|o| !o.is_empty())) else {
            return json!({"state": "manual", "source": "", "source_name": "", "reason": "Not installed by VortexMC, so it was never checked against Modrinth or CurseForge."});
        };
        let source = entry["source"].as_str().unwrap_or("");
        let base = |state: &str, reason: &str| json!({"source": source, "source_name": source_name(source), "state": state, "reason": reason});
        let Ok(plain) = safe_join(game, rel) else {
            return base("modified", "The recorded path is not valid.");
        };
        let here = if plain.is_file() {
            plain
        } else {
            with_disabled(&plain)
        };
        let Some(recorded) = entry["sha1"].as_str().filter(|r| r.len() == 40) else {
            return base(
                "unverified",
                "The site published no hash for this file, so it could not be checked.",
            );
        };
        let Ok(md) = std::fs::metadata(&here) else {
            return base("modified", "The file is missing.");
        };
        if let Some(want) = entry["size"].as_u64() {
            if want != md.len() {
                return base(
                    "modified",
                    "The file's size no longer matches what was installed.",
                );
            }
        }
        let Some(current) = self.sha1(&here) else {
            return base("modified", "The file could not be read.");
        };
        if current != recorded.to_lowercase() {
            return base(
                "modified",
                "The file's hash differs from the one checked when it was installed.",
            );
        }
        base(
            "verified",
            "The hash matched the site's when it was installed, and still does.",
        )
    }

    pub fn states(&self, instance_id: &str, paths: &[String]) -> VxResult<HashMap<String, Value>> {
        let game = self.instances.game_dir(instance_id)?;
        let tracked = self.store.read(instance_id)?;
        Ok(paths
            .iter()
            .map(|p| (p.clone(), self.state(&game, p, tracked.get(p))))
            .collect())
    }

    /// Everything tracked in an instance: {checked, modified: [{path, title, reason}], unverified}. Hashes the files.
    pub fn drift(&self, instance_id: &str, task: Option<&Task>) -> VxResult<Value> {
        let game = self.instances.game_dir(instance_id)?;
        let tracked = self.store.read(instance_id)?;
        let (mut modified, mut unverified) = (vec![], 0);
        for (path, entry) in &tracked {
            if let Some(t) = task {
                t.check_cancelled()?
            }
            let st = self.state(&game, path, Some(entry));
            if st["state"] == "modified" {
                let title = entry["title"]
                    .as_str()
                    .filter(|t| !t.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| {
                        Path::new(path)
                            .file_stem()
                            .unwrap()
                            .to_string_lossy()
                            .to_string()
                    });
                modified.push(json!({"path": path, "title": title.chars().take(80).collect::<String>(), "reason": st["reason"]}));
            } else if st["state"] == "unverified" {
                unverified += 1;
            }
        }
        let n = modified.len();
        modified.truncate(200);
        Ok(
            json!({"checked": tracked.len(), "modified": modified, "modified_count": n, "unverified": unverified}),
        )
    }
}
