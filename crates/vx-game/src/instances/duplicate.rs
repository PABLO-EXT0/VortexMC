//! Copy an instance folder under a new id and name, with its play statistics reset.

use super::{clean_name, new_id, Instances};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use vx_core::{VxError, VxResult};

/// Game folders that hold logs and crash reports of the old instance, not its content.
const SKIP: [&str; 2] = ["minecraft/logs", "minecraft/crash-reports"];

/// Copies `src` into `dst` (already created). Symlinks are skipped, never followed.
fn copy_tree(src: &Path, dst: &Path, rel: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let child_rel = rel.join(entry.file_name());
        if SKIP.iter().any(|s| child_rel == Path::new(s)) {
            continue;
        }
        let to = dst.join(entry.file_name());
        if ft.is_dir() {
            std::fs::create_dir(&to)?;
            copy_tree(&entry.path(), &to, &child_rel)?;
        } else if ft.is_file() {
            std::fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

impl Instances {
    /// Copies the instance `id` under a new id. `name` is the new name; empty or missing means "<name> (copy)".
    pub fn duplicate(&self, id: &str, name: &Value) -> VxResult<Value> {
        let source = self.get(id)?;
        let name = match name.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            Some(_) => clean_name(name)?,
            None => {
                let base: String = source["name"]
                    .as_str()
                    .unwrap_or(id)
                    .trim()
                    .chars()
                    .take(57)
                    .collect();
                clean_name(&json!(format!("{base} (copy)")))?
            }
        };
        let new_id = new_id(&name);
        let from = self.dir(id)?;
        let to: PathBuf = self.dir(&new_id)?;

        let _g = self.lock.lock().unwrap();
        std::fs::create_dir(&to)
            .map_err(|e| VxError::fs(format!("Could not copy the instance: {e}")))?;
        let copied = copy_tree(&from, &to, Path::new(""))
            .map_err(|e| VxError::fs(format!("Could not copy the instance: {e}")));
        let mut data = source;
        data["id"] = json!(new_id);
        data["name"] = json!(name);
        // The launcher draws a copy as the same island.
        data["copied_from"] = json!(id);
        data["created"] = json!(vx_core::now());
        data["last_played"] = Value::Null;
        data["playtime_s"] = json!(0);
        data["sessions"] = json!(0);
        data["longest_session_s"] = json!(0);
        let result = copied.and_then(|_| self.write(&new_id, &data));
        if let Err(e) = result {
            let _ = std::fs::remove_dir_all(&to);
            return Err(e);
        }
        Ok(data)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CreateSpec, Instances};
    use serde_json::json;

    fn make(root: &std::path::Path, name: &str) -> (Instances, String) {
        let inst = Instances::new(root);
        let data = inst
            .create(CreateSpec {
                name: &json!(name),
                mc_version: "1.21.1",
                memory_mb: &json!(4096),
                kind: "vanilla",
                loader: "",
                loader_version: "",
                channel: "nightly",
                fast: false,
            })
            .unwrap();
        let id = data["id"].as_str().unwrap().to_string();
        let game = inst.game_dir(&id).unwrap();
        std::fs::create_dir_all(game.join("saves/world")).unwrap();
        std::fs::write(game.join("saves/world/level.dat"), b"world").unwrap();
        std::fs::create_dir_all(game.join("logs")).unwrap();
        std::fs::write(game.join("logs/latest.log"), b"log").unwrap();
        std::fs::create_dir_all(game.join("crash-reports")).unwrap();
        std::fs::write(game.join("crash-reports/c.txt"), b"crash").unwrap();
        inst.record_play(&id, 120.0);
        (inst, id)
    }

    #[test]
    fn duplicate_copies_content_and_resets_stats() {
        let t = tempfile::tempdir().unwrap();
        let (inst, id) = make(t.path(), "Survival");
        let copy = inst.duplicate(&id, &json!("Survival two")).unwrap();
        let new_id = copy["id"].as_str().unwrap();
        assert_ne!(new_id, id);
        assert_eq!(copy["name"], json!("Survival two"));
        assert_eq!(inst.get(new_id).unwrap()["copied_from"], json!(id));
        assert_eq!(copy["playtime_s"], json!(0));
        assert_eq!(copy["sessions"], json!(0));
        assert_eq!(copy["longest_session_s"], json!(0));
        assert_eq!(copy["last_played"], json!(null));
        assert_eq!(copy["mc_version"], json!("1.21.1"));
        let game = inst.game_dir(new_id).unwrap();
        assert_eq!(
            std::fs::read(game.join("saves/world/level.dat")).unwrap(),
            b"world"
        );
        assert!(!game.join("logs").exists());
        assert!(!game.join("crash-reports").exists());
        // the source is untouched
        assert_eq!(inst.get(&id).unwrap()["playtime_s"], json!(120));
        assert_eq!(inst.get(new_id).unwrap()["id"], json!(new_id));
    }

    #[test]
    fn duplicate_default_name_is_name_plus_copy() {
        let t = tempfile::tempdir().unwrap();
        let (inst, id) = make(t.path(), "Survival");
        let copy = inst.duplicate(&id, &json!("  ")).unwrap();
        assert_eq!(copy["name"], json!("Survival (copy)"));
    }

    #[test]
    fn duplicate_default_name_fits_long_names() {
        let t = tempfile::tempdir().unwrap();
        let long = "x".repeat(64);
        let (inst, id) = make(t.path(), &long);
        let copy = inst.duplicate(&id, &json!(null)).unwrap();
        let name = copy["name"].as_str().unwrap();
        assert!(name.chars().count() <= 64);
        assert!(name.ends_with(" (copy)"));
    }

    #[test]
    fn duplicate_rejects_long_explicit_name_and_unknown_id() {
        let t = tempfile::tempdir().unwrap();
        let (inst, id) = make(t.path(), "Survival");
        assert!(inst.duplicate(&id, &json!("y".repeat(65))).is_err());
        assert!(inst.duplicate("missing-000000", &json!("A")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn duplicate_skips_symlinks() {
        let t = tempfile::tempdir().unwrap();
        let (inst, id) = make(t.path(), "Survival");
        let game = inst.game_dir(&id).unwrap();
        std::os::unix::fs::symlink(t.path(), game.join("outside")).unwrap();
        let copy = inst.duplicate(&id, &json!("Linked")).unwrap();
        let new_game = inst.game_dir(copy["id"].as_str().unwrap()).unwrap();
        assert!(!new_game.join("outside").exists());
        assert!(new_game.join("saves/world/level.dat").is_file());
    }
}
