//! import_run.py: the work of an import, after the review: copy into a stage, swap it in, tell Modrinth (opt-in), then
//! "move". The source is only ever read until the new instance is complete. The move's deletions are the very last step,
//! cover only files that were copied, and skip a file that changed in the meantime. A cancel or a failure before that
//! leaves the source as it was and removes the unfinished instance.

use crate::identify::{identify, Found};
use crate::tree::{
    copy_source_file, is_mod_jar, prune_empty, remove_source_file, CopyError, SrcFile,
    MAX_SOURCE_MEMBER,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_content::content::modrinth::Modrinth;
use vx_content::content::store::ContentStore;
use vx_core::audit::AuditLog;
use vx_core::paths::Paths;
use vx_core::security::safe_join;
use vx_core::tasks::{SubTask, Task};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

const CHECK_EVERY: u64 = 64 * 1024 * 1024; // a cancel is noticed inside a big file too
const COPY_SHARE: f64 = 0.6;
const LOOKUP_SHARE: f64 = 0.65;
const PREPARE_FROM: f64 = 0.7;

/// Game files and the loader, so the first Play has nothing left to fetch.
pub type Prepare = Arc<dyn Fn(&str, &SubTask) -> VxResult<Value> + Send + Sync>;

pub struct Job {
    pub paths: Arc<Paths>,
    pub instances: Arc<Instances>,
    pub kind: String,
    pub root: PathBuf,
    pub instance: Value,
    pub files: Vec<SrcFile>,
    pub identify: bool,
    pub move_files: bool,
    pub use_args: bool,
    pub use_java: bool,
    pub modrinth: Option<Arc<Modrinth>>,
    pub store: Option<Arc<ContentStore>>,
    pub audit: Option<Arc<AuditLog>>,
    pub prepare: Option<Prepare>,
}

/// Copy every file; returns ({path: sha1 of what was written} for every copied file, files that vanished since the
/// review). A world may be in use, so a file that is gone is skipped; anything that looks like tampering stops the
/// whole import.
fn copy_all(
    root: &Path,
    files: &[SrcFile],
    stage: &Path,
    task: &Task,
) -> VxResult<(Vec<(String, String)>, usize)> {
    let total = files.iter().map(|f| f.size).sum::<u64>().max(1);
    let (mut done, mut since, mut shas, mut missing) = (0u64, 0u64, vec![], 0usize);
    for (n, f) in files.iter().enumerate() {
        if n % 50 == 0 {
            task.check_cancelled()?;
            task.update(
                Some(COPY_SHARE * (done as f64 / total as f64).min(1.0)),
                Some(&format!("Copying {}", f.category)),
                None,
            );
        }
        let mut cancel: Option<VxError> = None;
        let mut tick = |k: u64| {
            done += k;
            since += k;
            if since >= CHECK_EVERY {
                since = 0;
                if let Err(e) = task.check_cancelled() {
                    cancel.get_or_insert(e);
                }
                task.update(
                    Some(COPY_SHARE * (done as f64 / total as f64).min(1.0)),
                    Some("Copying files"),
                    None,
                );
            }
        };
        let dest = safe_join(stage, &f.path)?;
        match copy_source_file(root, &f.path, &dest, MAX_SOURCE_MEMBER, &mut tick) {
            Ok(sha) => shas.push((f.path.clone(), sha)),
            Err(CopyError::Missing) => missing += 1,
            Err(CopyError::Fail(e)) => return Err(e),
            Err(CopyError::Io(e)) => {
                return Err(VxError::fs(format!("Could not copy the instance: {e}")))
            }
        }
        if let Some(e) = cancel {
            return Err(e); // noticed inside a big file: the unfinished file is not kept
        }
    }
    Ok((shas, missing))
}

/// "move" only: re-read every copied file from disk, flush it, and compare it with the hash of what was written.
/// Any mismatch stops the import before a single source file is removed.
fn verify_copies(game: &Path, copied: &[(String, String)], task: &Task) -> VxResult<()> {
    use sha1::Digest;
    use std::io::Read;
    for (n, (rel, sha)) in copied.iter().enumerate() {
        if n % 200 == 0 {
            task.check_cancelled()?;
            task.update(None, Some("Checking the copy"), None);
        }
        let io = |e: std::io::Error| VxError::fs(format!("Could not check the copy: {e}"));
        let mut opts = std::fs::OpenOptions::new();
        opts.read(true);
        // Unix flushes through a read-only descriptor, so a read-only copy still checks. Windows needs write access.
        #[cfg(windows)]
        opts.write(true);
        let mut f = opts.open(safe_join(game, rel)?).map_err(io)?;
        let mut digest = sha1::Sha1::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let k = f.read(&mut buf).map_err(io)?;
            if k == 0 {
                break;
            }
            digest.update(&buf[..k]);
        }
        f.sync_all().map_err(io)?;
        if hex::encode(digest.finalize()) != *sha {
            return Err(VxError::fs(format!(
                "The copy of {} does not match the original, so nothing was removed from the source.",
                rel.chars().take(80).collect::<String>()
            )));
        }
    }
    Ok(())
}

/// "move" refuses while a world is open: the game holds session.lock on it while it runs.
fn refuse_if_open(root: &Path) -> VxResult<()> {
    let Ok(rd) = std::fs::read_dir(root.join("saves")) else {
        return Ok(());
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && vx_content::world_facts::session_locked(&p) {
            return Err(VxError::validation(format!(
                "\"{}\" is open in a game right now, so it cannot be moved. Close the game and try again, or import with copy.",
                e.file_name().to_string_lossy()
            )));
        }
    }
    Ok(())
}

impl Job {
    pub fn run(&self, task: &Task) -> VxResult<Value> {
        let iid = self.instance["id"].as_str().unwrap_or("").to_string();
        let stage = self.paths.tmp_dir().join(format!(
            "import-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..10]
        ));
        if self.move_files {
            refuse_if_open(&self.root)?;
        }
        let staged = (|| -> VxResult<(Vec<(String, String)>, usize)> {
            std::fs::create_dir_all(&stage)
                .map_err(|e| VxError::fs(format!("Could not copy the instance: {e}")))?;
            let (copied, missing) = copy_all(&self.root, &self.files, &stage, task)?;
            task.check_cancelled()?;
            let game = self.instances.game_dir(&iid)?;
            let _ = std::fs::remove_dir_all(&game);
            std::fs::rename(&stage, &game)
                .or_else(|_| move_tree(&stage, &game))
                .map_err(|e| VxError::fs(format!("Could not copy the instance: {e}")))?;
            if self.move_files {
                verify_copies(&game, &copied, task)?;
            }
            Ok((copied, missing))
        })();
        let _ = std::fs::remove_dir_all(&stage);
        let (copied, missing) = match staged {
            Ok(v) => v,
            Err(e) => {
                if self.instances.delete(&iid).is_err() {
                    tracing::warn!("Could not remove the unfinished instance {iid}");
                }
                return Err(e);
            }
        };
        // From here on the instance exists and is complete: nothing below may undo it.
        let hashes: Vec<(String, String)> =
            copied.into_iter().filter(|(p, _)| is_mod_jar(p)).collect();
        let mut found = Found::default();
        if self.identify {
            if let (Some(m), Some(s)) = (&self.modrinth, &self.store) {
                task.update(
                    Some(LOOKUP_SHARE),
                    Some("Looking up mods on Modrinth"),
                    None,
                );
                found = identify(m, s, &self.instance, &hashes);
            }
        }
        let (mut prepared, mut prepare_error) = (false, String::new());
        if let Some(prepare) = &self.prepare {
            task.update(
                Some(PREPARE_FROM),
                Some("Downloading the game and its loader"),
                None,
            );
            match prepare(
                &iid,
                &SubTask {
                    task,
                    lo: PREPARE_FROM,
                    hi: 1.0,
                },
            ) {
                Ok(_) => prepared = true,
                Err(e) if e.code == "cancelled" => return Err(e),
                Err(e) => {
                    prepare_error = e.message.chars().take(300).collect();
                    tracing::info!("Import of {iid} is complete, but its game files were not prepared: {prepare_error}");
                }
            }
        }
        let (mut moved, mut kept) = (0usize, 0usize);
        if self.move_files {
            task.update(
                Some(LOOKUP_SHARE),
                Some("Removing the original files"),
                None,
            );
            // A world may have been opened while the copy ran: keep every original then.
            if refuse_if_open(&self.root).is_err() {
                tracing::warn!(
                    "A world of {iid} was opened during the import; the originals were kept"
                );
                kept = self.files.len();
            } else {
                for f in &self.files {
                    if remove_source_file(&self.root, &f.path, f.size, f.mtime) {
                        moved += 1
                    } else {
                        kept += 1
                    }
                }
                prune_empty(
                    &self.root,
                    &self
                        .files
                        .iter()
                        .map(|f| f.path.clone())
                        .collect::<Vec<_>>(),
                );
            }
        }
        let name = self.instance["name"].as_str().unwrap_or("");
        let copied = self.files.len() - missing;
        if let Some(a) = &self.audit {
            a.record(
                "import",
                &[
                    ("kind", json!(self.kind)),
                    ("label", json!(name)),
                    ("instance", json!(iid)),
                    ("files", json!(copied)),
                    ("args", json!(self.use_args)),
                    ("java", json!(self.use_java)),
                    ("identified", json!(found.matched)),
                    ("looked_up", json!(self.identify)),
                    ("moved", json!(moved)),
                ],
            );
        }
        task.update(Some(1.0), Some(&format!("Imported {name}")), None);
        let public = json!({"instance_id": iid, "files": copied, "bytes": self.files.iter().map(|f| f.size).sum::<u64>(), "missing": missing,
            "identified": found.matched, "checked": found.checked, "lookup_failed": found.failed, "moved": moved, "kept": kept,
            "prepared": prepared, "prepare_error": prepare_error});
        task.set_public(public.clone());
        Ok(public)
    }
}

/// Windows: a copy made from a read-only source must stay writable for the check that follows the move.
#[cfg(windows)]
// On Windows this only clears the read-only attribute, which is the point (the lint is about Unix modes).
#[allow(clippy::permissions_set_readonly_false)]
fn clear_read_only(path: &Path) -> std::io::Result<()> {
    let mut perms = std::fs::metadata(path)?.permissions();
    if perms.readonly() {
        // Windows-only: clearing the read-only attribute does not make the file world writable there.
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(path, perms)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn clear_read_only(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// `shutil.move` across file systems: copy the tree, then remove it.
pub(crate) fn move_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fn copy(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            let (from, to) = (e.path(), dst.join(e.file_name()));
            if e.file_type()?.is_dir() {
                copy(&from, &to)?
            } else {
                std::fs::copy(&from, &to)?;
                clear_read_only(&to)?;
            }
        }
        Ok(())
    }
    copy(src, dst)?;
    std::fs::remove_dir_all(src)
}
