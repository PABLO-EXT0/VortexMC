//! services/content_apply.py: carry out install plans: download to staging, verify, then move into the instance. Used
//! by single installs, version switches and update-all. Nothing is moved until every file arrived and verified, and
//! anything that replaces an existing file is first copied into a Change so it can be undone. A mod that was turned
//! off stays turned off after it is replaced.

use super::snapshots::{Change, Snapshots};
use super::store::{on_disk, with_disabled, ContentStore};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::audit::AuditLog;
use vx_core::fsutil::inside;
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;
use vx_net::downloader::{Downloader, Item, RunOpts};

/// Backup links from a plan item that pass the download host check. Others are dropped without a message:
/// the primary link is still the one that must pass.
fn usable_mirrors(list: &Value, host_ok: &dyn Fn(&str) -> bool) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|u| host_ok(u))
        .map(String::from)
        .collect()
}

fn kind_label(k: &str) -> &'static str {
    match k {
        "mod" => "mods",
        "modpack" => "modpack",
        "resourcepack" => "resource packs",
        "shader" => "shaders",
        "datapack" => "data packs",
        _ => "files",
    }
}

/// Put `src` at `dst` so that `dst` is never half-written: the bytes go to a temp name next to it first, then one
/// rename. A failed copy leaves only the temp name, which is removed.
pub(crate) fn move_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = dst.with_file_name(format!(".{name}.vx-part"));
    let _ = std::fs::remove_file(&tmp);
    if let Err(e) = crate::fsx::mv(src, &tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, dst).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Move every staged file into the instance. `touched` gets each path before it is changed (so a caller's rollback
/// knows about it, even if the move then fails), `added` each path that was placed, `removed` each replaced path.
#[allow(clippy::too_many_arguments)]
fn place_items(
    game: &Path,
    staged: &[(&str, &Value, PathBuf)],
    instance: &Value,
    ch: &mut Change,
    touched: &mut Vec<String>,
    added: &mut Vec<String>,
    removed: &mut Vec<String>,
    entries: &mut Map<String, Value>,
) -> VxResult<()> {
    for (kind, i, src) in staged {
        let path = i["path"].as_str().unwrap_or("");
        let final_path = inside(game, path)?;
        let old = i["replaces"].as_str();
        for gone in [old, Some(path)].into_iter().flatten() {
            ch.save(gone)?; // keep copies before anything is overwritten or deleted
            touched.push(gone.to_string());
        }
        let mut was_off = false;
        for p in [old, Some(path)].into_iter().flatten() {
            was_off |= is_off(game, p)?;
        }
        if let Some(p) = final_path.parent() {
            std::fs::create_dir_all(p)?
        }
        move_file(src, &final_path)?;
        if let Some(old) = old {
            let plain = inside(game, old)?;
            let _ = std::fs::remove_file(&plain);
            let _ = std::fs::remove_file(with_disabled(&plain));
            removed.push(old.to_string());
        }
        let _ = std::fs::remove_file(with_disabled(&final_path));
        if was_off {
            std::fs::rename(&final_path, with_disabled(&final_path))?;
        }
        added.push(path.to_string());
        let loader = if *kind == "mod" {
            instance["loader"].as_str().unwrap_or("")
        } else {
            ""
        };
        entries.insert(path.to_string(), json!({"source": i["source"], "project_id": i["project_id"], "version_id": i["version_id"],
        "title": i["title"], "kind": kind, "version": i["version"], "role": i["role"], "sha1": i["file"]["sha1"], "size": i["file"]["size"],
        "loader": loader, "mc_version": instance["mc_version"]}));
    }
    Ok(())
}

fn is_off(game: &Path, path: &str) -> VxResult<bool> {
    let plain = inside(game, path)?;
    Ok(!plain.is_file() && with_disabled(&plain).is_file())
}

pub struct Applier {
    pub paths: Arc<Paths>,
    pub dl: Arc<Downloader>,
    pub instances: Arc<Instances>,
    pub store: Arc<ContentStore>,
    pub snaps: Arc<Snapshots>,
    pub host_ok: Box<dyn Fn(&str) -> bool + Send + Sync>,
    pub audit: Option<Arc<AuditLog>>,
}

impl Applier {
    /// Install every non-skipped item of the plans. `history` names the undoable change ("" = only if something is
    /// replaced). A caller that passes its own `change` (a modpack update, which also changes other files) commits or
    /// discards it itself. Returns the number of files written.
    pub fn apply(
        &self,
        instance_id: &str,
        plans: &[Value],
        task: &Task,
        history: &str,
        change: Option<&mut Change>,
        span: (f64, f64),
    ) -> VxResult<usize> {
        let (mut todo, mut seen) = (
            Vec::<(String, Value)>::new(),
            std::collections::HashSet::<String>::new(),
        );
        for plan in plans {
            for i in plan["items"].as_array().into_iter().flatten() {
                let path = i["path"].as_str().unwrap_or("").to_string();
                if i["action"] != "skip" && seen.insert(path) {
                    todo.push((plan["kind"].as_str().unwrap_or("").to_string(), i.clone()));
                }
            }
        }
        if todo.is_empty() {
            return Ok(0);
        }
        for (_, i) in &todo {
            if !(self.host_ok)(i["file"]["url"].as_str().unwrap_or("")) {
                return Err(VxError::validation(format!(
                    "Refusing to download {}: the link is not on a trusted download host.",
                    i["file"]["name"].as_str().unwrap_or("")
                )));
            }
        }
        let game = self.instances.game_dir(instance_id)?;
        let instance = self.instances.get(instance_id)?;
        let stage = self.paths.tmp_dir().join(format!(
            "content-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..10]
        ));
        let mut own: Option<Change> = None;
        let mine = change.is_none();
        let r = self.run(
            instance_id,
            &todo,
            task,
            history,
            change,
            &mut own,
            span,
            &game,
            &instance,
            &stage,
        );
        if r.is_err() && mine {
            // a failed run that already replaced files rolled itself back; never delete copies it could not restore
            if let Some(c) = own.as_ref().filter(|c| c.restore.is_empty()) {
                c.discard()
            }
        }
        let _ = std::fs::remove_dir_all(&stage);
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn run(
        &self,
        instance_id: &str,
        todo: &[(String, Value)],
        task: &Task,
        history: &str,
        change: Option<&mut Change>,
        own: &mut Option<Change>,
        span: (f64, f64),
        game: &Path,
        instance: &Value,
        stage: &Path,
    ) -> VxResult<usize> {
        let staged: Vec<(&str, &Value, PathBuf)> = todo
            .iter()
            .enumerate()
            .map(|(n, (k, i))| {
                let name = Path::new(i["path"].as_str().unwrap_or(""))
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                (k.as_str(), i, stage.join(format!("{n}-{name}")))
            })
            .collect();
        let kinds: std::collections::BTreeSet<&str> = staged.iter().map(|(k, _, _)| *k).collect();
        let label = if kinds.len() == 1 {
            format!("Downloading {}", kind_label(kinds.iter().next().unwrap()))
        } else {
            "Downloading".to_string()
        };
        let items: Vec<Item> = staged
            .iter()
            .map(|(_, i, dest)| {
                Item {
                    url: i["file"]["url"].as_str().unwrap_or("").into(),
                    dest: dest.clone(),
                    size: i["file"]["size"].as_u64(),
                    sha1: i["file"]["sha1"].as_str().map(String::from),
                    md5: i["file"]["md5"].as_str().map(String::from),
                    sha512: i["file"]["sha512"].as_str().map(String::from),
                    ..Default::default()
                }
                .with_mirrors(usable_mirrors(&i["file"]["mirrors"], &*self.host_ok))
            })
            .collect();
        self.dl.run(
            &items,
            Some(task),
            RunOpts {
                label: &label,
                span,
                thorough: true,
                ..Default::default()
            },
        )?;
        task.check_cancelled()?;
        let given = change.is_some();
        if !given {
            *own = Some(self.snaps.begin(
                instance_id,
                if history.is_empty() {
                    "Replaced content"
                } else {
                    history
                },
            )?);
        }
        let ch: &mut Change = match change {
            Some(c) => c,
            None => own.as_mut().unwrap(),
        };
        let (mut added, mut removed, mut entries) =
            (Vec::<String>::new(), Vec::<String>::new(), Map::new());
        let mut touched = Vec::<String>::new();
        let r = place_items(
            game,
            &staged,
            instance,
            ch,
            &mut touched,
            &mut added,
            &mut removed,
            &mut entries,
        )
        .and_then(|_| self.store.record(instance_id, &entries, &removed));
        if let Err(e) = r {
            if !given {
                // put every replaced file back from the saved copies before they are discarded
                let _ = ch.commit(&touched);
                let _ = self.snaps.undo(instance_id, &ch.id);
            } else {
                // the caller's rollback needs to know which files to remove: every path that was touched,
                // including one whose move failed halfway (it has no file yet, or the saved copy puts it back)
                ch.added.extend(touched.iter().cloned());
            }
            return Err(e);
        }
        if let Some(a) = &self.audit {
            let join = |f: &dyn Fn(&Value) -> String| {
                let mut v: Vec<String> = entries.values().map(f).collect();
                v.sort();
                v.dedup();
                v.join(",")
            };
            a.record(
                "install",
                &[
                    ("instance", json!(instance_id)),
                    ("files", json!(entries.len())),
                    ("replaced", json!(removed.len())),
                    (
                        "sources",
                        json!(join(&|e| e["source"].as_str().unwrap_or("").to_string())),
                    ),
                    (
                        "kinds",
                        json!(join(&|e| e["kind"].as_str().unwrap_or("").to_string())),
                    ),
                ],
            );
        }
        if given {
            ch.added.extend(added);
        } else if !history.is_empty() || !ch.restore.is_empty() {
            ch.commit(&added)?;
        } else {
            ch.discard();
        }
        let _ = on_disk;
        Ok(todo.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_game::instances::CreateSpec;

    #[test]
    fn a_move_that_fails_midway_leaves_the_old_files_restorable() {
        let tmp = tempfile::tempdir().unwrap();
        let instances = Arc::new(Instances::new(tmp.path().join("instances")));
        let inst = instances
            .create(CreateSpec {
                name: &json!("Rollback"),
                mc_version: "1.21.4",
                memory_mb: &json!(4096),
                kind: "vanilla",
                loader: "",
                loader_version: "",
                channel: "nightly",
                fast: false,
            })
            .unwrap();
        let id = inst["id"].as_str().unwrap().to_string();
        let game = instances.game_dir(&id).unwrap();
        let mods = game.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a.jar"), b"old a").unwrap();
        std::fs::write(mods.join("b.jar"), b"old b").unwrap();
        // staged downloads: a.jar arrived, b.jar never did, so its move fails after a.jar was replaced
        let src_a = tmp.path().join("staged-a");
        std::fs::write(&src_a, b"new a").unwrap();
        let src_b = tmp.path().join("staged-b");
        let (item_a, item_b) = (json!({"path": "mods/a.jar"}), json!({"path": "mods/b.jar"}));
        let staged = vec![("mod", &item_a, src_a.clone()), ("mod", &item_b, src_b)];
        let store = Arc::new(ContentStore::new(instances.clone()));
        let snaps = Snapshots::new(instances.clone(), store.clone());
        let mut ch = snaps.begin(&id, "Update modpack").unwrap();
        let (mut touched, mut added, mut removed, mut entries) =
            (Vec::new(), Vec::new(), Vec::new(), Map::new());
        let r = place_items(
            &game,
            &staged,
            &inst,
            &mut ch,
            &mut touched,
            &mut added,
            &mut removed,
            &mut entries,
        );
        assert!(r.is_err());
        // no temp file is left behind, and the failed target was never half-written
        assert!(!mods.join(".b.jar.vx-part").exists());
        assert_eq!(std::fs::read(mods.join("b.jar")).unwrap(), b"old b");
        // the error path of `run` records every touched path so the undo removes what was placed
        ch.commit(&touched).unwrap();
        snaps.undo(&id, &ch.id).unwrap();
        assert_eq!(std::fs::read(mods.join("a.jar")).unwrap(), b"old a");
        assert_eq!(std::fs::read(mods.join("b.jar")).unwrap(), b"old b");
        assert!(!mods.join(".a.jar.vx-part").exists());
    }
}
