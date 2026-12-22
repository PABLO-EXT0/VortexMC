//! Automatic world backups when a game closes. The exit recorder calls `AutoBackup::on_exit`, which only starts a
//! task: the task waits for the game to finish writing, backs up each world whose level.dat changed during the
//! session, then keeps the newest `keep_auto` automatic backups of that world. Manual backups are never pruned.

use crate::backups::Backups;
use crate::progress::Progress;
use crate::worlds::{IsActive, Worlds};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};
use vx_core::context::AppContext;
use vx_core::{VxError, VxResult};

pub const TASK_NAME: &str = "Backing up worlds";
pub const DEFAULT_KEEP: usize = 3;
pub const KEEP_MIN: usize = 1;
pub const KEEP_MAX: usize = 20;
/// How long the task waits for the game to close before it gives up on this session.
const WAIT_LIMIT: Duration = Duration::from_secs(60);
/// Backups store world names clipped to this many characters (see `Backups::list`).
const NAME_LIMIT: usize = 200;

/// (auto_on_exit, keep_auto) from the `world_backups` settings section, with the schema's defaults.
pub fn settings(section: &Value) -> (bool, usize) {
    let on = section["auto_on_exit"].as_bool().unwrap_or(true);
    let keep = section["keep_auto"]
        .as_i64()
        .unwrap_or(DEFAULT_KEEP as i64)
        .clamp(KEEP_MIN as i64, KEEP_MAX as i64) as usize;
    (on, keep)
}

/// The names whose stamp is after `since`, sorted. Pure, so the mtime rule can be tested without a disk.
pub fn newer_than(stamps: &[(String, f64)], since: f64) -> Vec<String> {
    let mut out: Vec<String> = stamps
        .iter()
        .filter(|(_, t)| *t > since)
        .map(|(n, _)| n.clone())
        .collect();
    out.sort();
    out
}

/// World folders in `saves` whose level.dat was written after `since` (seconds since the epoch). Links, loose
/// files and folders without a level.dat are skipped.
pub fn changed_worlds(saves: &Path, since: f64) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(saves) else {
        return vec![];
    };
    let stamps: Vec<(String, f64)> = rd
        .flatten()
        .filter_map(|e| {
            let dir = e.path();
            if !std::fs::symlink_metadata(&dir).ok()?.is_dir() {
                return None;
            }
            let md = std::fs::symlink_metadata(dir.join("level.dat")).ok()?;
            if !md.is_file() {
                return None;
            }
            let at = md.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
            Some((
                e.file_name().to_string_lossy().to_string(),
                at.as_secs_f64(),
            ))
        })
        .collect();
    newer_than(&stamps, since)
}

/// The automatic backups of one world beyond the newest `keep`. `(id, created)` in, ids out. Ids are
/// timestamps, so a tie on `created` falls back to the id.
pub fn prune_victims(auto: &[(String, f64)], keep: usize) -> Vec<String> {
    let mut sorted = auto.to_vec();
    sorted.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.0.cmp(&a.0))
    });
    sorted.into_iter().skip(keep).map(|(id, _)| id).collect()
}

/// The `(id, created)` of the automatic world backups of `world` in a `list_backups` result. Manual backups and
/// backups of other worlds are left out.
pub fn auto_entries(listed: &[Value], world: &str) -> Vec<(String, f64)> {
    let name: String = world.chars().take(NAME_LIMIT).collect();
    listed
        .iter()
        .filter(|b| b["auto"] == true && b["world"].as_str() == Some(name.as_str()))
        .filter_map(|b| {
            Some((
                b["id"].as_str()?.to_string(),
                b["created"].as_f64().unwrap_or(0.0),
            ))
        })
        .collect()
}

/// Deletes the automatic backups of `world` beyond the newest `keep`. Manual backups are left alone.
pub fn prune_world(
    backups: &Backups,
    instance_id: &str,
    world: &str,
    keep: usize,
) -> VxResult<Vec<String>> {
    let auto = auto_entries(&backups.list(instance_id)?, world);
    let mut removed = Vec::new();
    for id in prune_victims(&auto, keep) {
        match backups.delete(instance_id, &json!(id)) {
            Ok(()) => removed.push(id),
            Err(e) => tracing::error!("Could not remove an old automatic backup: {}", e.message),
        }
    }
    Ok(removed)
}

fn wait_until_stopped(is_active: &IsActive, instance_id: &str, t: &dyn Progress) -> VxResult<()> {
    let until = Instant::now() + WAIT_LIMIT;
    while is_active(instance_id) {
        t.check()?;
        if Instant::now() >= until {
            return Err(VxError::validation(
                "The game is still running, so its worlds were not backed up.",
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// The task body: back up each world changed since `started`, then prune that world's automatic backups.
/// A world that fails (for example, not enough disk space) is logged and skipped; the others still run.
fn run(
    backups: &Backups,
    worlds: &Worlds,
    is_active: &IsActive,
    instance_id: &str,
    started: f64,
    keep: usize,
    t: &dyn Progress,
) -> VxResult<Value> {
    wait_until_stopped(is_active, instance_id, t)?;
    let names = changed_worlds(&worlds.saves(instance_id)?, started);
    let (mut saved, mut skipped) = (Vec::new(), Vec::new());
    let total = names.len().max(1) as f64;
    for (i, name) in names.iter().enumerate() {
        t.check()?;
        t.update(
            Some(i as f64 / total),
            Some(&format!("Backing up {name}")),
            None,
        );
        match backups.create_world_auto(instance_id, &json!(name), t) {
            Ok(_) => {
                saved.push(name.clone());
                if let Err(e) = prune_world(backups, instance_id, name, keep) {
                    tracing::error!("Could not tidy automatic backups of {name}: {}", e.message);
                }
            }
            Err(e) => {
                tracing::error!("Automatic backup of {name} was skipped: {}", e.message);
                skipped.push(name.clone());
            }
        }
    }
    Ok(json!({"backed_up": saved, "skipped": skipped}))
}

pub struct AutoBackup {
    ctx: Arc<AppContext>,
    backups: Arc<Backups>,
    worlds: Arc<Worlds>,
    is_active: IsActive,
}

impl AutoBackup {
    pub fn new(
        ctx: Arc<AppContext>,
        backups: Arc<Backups>,
        worlds: Arc<Worlds>,
        is_active: IsActive,
    ) -> Self {
        Self {
            ctx,
            backups,
            worlds,
            is_active,
        }
    }

    /// Called from the exit recorder with the session's start time. Never blocks or fails: it starts a task and
    /// returns. The task takes the instance's busy lock, so Play waits for it (the game check runs inside `run`).
    /// Horizon worlds are backed up too: manual world backups of them are allowed.
    pub fn on_exit(&self, instance_id: &str, started: f64) {
        let (on, keep) = settings(&self.ctx.config.section("world_backups"));
        if !on {
            return;
        }
        let name = match self.backups.instances.get(instance_id) {
            Ok(inst) => inst["name"].as_str().unwrap_or("").to_string(),
            Err(e) => {
                tracing::error!("Automatic backup skipped: {}", e.message);
                return;
            }
        };
        let backups = self.backups.clone();
        let worlds = self.worlds.clone();
        let is_active = self.is_active.clone();
        let iid = instance_id.to_string();
        let started_task = self.ctx.tasks.try_start_instance(
            iid.clone(),
            &name,
            TASK_NAME,
            false,
            None,
            move |t| run(&backups, &worlds, &is_active, &iid, started, keep, t),
        );
        if let Err(e) = started_task {
            tracing::warn!("Automatic backup skipped: {}", e.message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(id: &str, at: f64) -> (String, f64) {
        (id.to_string(), at)
    }

    #[test]
    fn settings_default_and_clamp() {
        assert_eq!(settings(&json!({})), (true, 3));
        assert_eq!(
            settings(&json!({"auto_on_exit": false, "keep_auto": 7})),
            (false, 7)
        );
        assert_eq!(settings(&json!({"keep_auto": 0})).1, 1);
        assert_eq!(settings(&json!({"keep_auto": 99})).1, 20);
    }

    #[test]
    fn prune_keeps_the_newest_and_only_returns_the_rest() {
        let backups = vec![
            auto("20240101-000000-aaaa", 100.0),
            auto("20240103-000000-cccc", 300.0),
            auto("20240102-000000-bbbb", 200.0),
            auto("20240104-000000-dddd", 400.0),
        ];
        assert_eq!(
            prune_victims(&backups, 2),
            vec!["20240102-000000-bbbb", "20240101-000000-aaaa"]
        );
        assert!(prune_victims(&backups, 4).is_empty());
        assert!(prune_victims(&backups, 9).is_empty());
        assert_eq!(prune_victims(&backups, 1).len(), 3);
    }

    #[test]
    fn auto_entries_leave_out_manual_and_other_worlds() {
        let listed = vec![
            json!({"id": "a", "kind": "world", "auto": true, "world": "Survival", "created": 1.0}),
            json!({"id": "b", "kind": "world", "auto": false, "world": "Survival", "created": 2.0}),
            json!({"id": "c", "kind": "world", "world": "Survival", "created": 3.0}),
            json!({"id": "d", "kind": "world", "auto": true, "world": "Creative", "created": 4.0}),
            json!({"id": "e", "kind": "instance", "auto": false, "world": "", "created": 5.0}),
        ];
        assert_eq!(
            auto_entries(&listed, "Survival"),
            vec![("a".to_string(), 1.0)]
        );
        assert!(auto_entries(&listed, "Nobody").is_empty());
    }

    #[test]
    fn prune_keeps_only_newest_auto_per_world_with_manual_untouched() {
        let listed = vec![
            json!({"id": "20240101-000000-aaaa", "auto": true, "world": "S", "created": 1.0}),
            json!({"id": "20240102-000000-bbbb", "auto": true, "world": "S", "created": 2.0}),
            json!({"id": "20240103-000000-cccc", "auto": true, "world": "S", "created": 3.0}),
            json!({"id": "20240104-000000-dddd", "auto": false, "world": "S", "created": 0.5}),
        ];
        let victims = prune_victims(&auto_entries(&listed, "S"), 2);
        assert_eq!(victims, vec!["20240101-000000-aaaa"]);
    }

    #[test]
    fn prune_breaks_ties_by_id_newest_first() {
        let same = vec![
            auto("20240101-000000-aaaa", 5.0),
            auto("20240101-000000-zzzz", 5.0),
        ];
        assert_eq!(prune_victims(&same, 1), vec!["20240101-000000-aaaa"]);
    }

    #[test]
    fn changed_detection_uses_the_stamp_strictly_after_the_session_start() {
        let stamps = vec![
            ("Old".to_string(), 100.0),
            ("Same".to_string(), 200.0),
            ("New".to_string(), 201.5),
            ("Alpha".to_string(), 300.0),
        ];
        assert_eq!(newer_than(&stamps, 200.0), vec!["Alpha", "New"]);
    }

    #[test]
    fn changed_worlds_reads_level_dat_mtimes_on_disk() {
        let root = std::env::temp_dir().join(format!(
            "vx-auto-backup-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let saves = root.join("saves");
        let touch = |world: &str, at: std::time::SystemTime| {
            let dir = saves.join(world);
            std::fs::create_dir_all(&dir).unwrap();
            let file = std::fs::File::create(dir.join("level.dat")).unwrap();
            file.set_modified(at).unwrap();
        };
        let before = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        let after = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(2_000);
        touch("Played", after);
        touch("Untouched", before);
        std::fs::create_dir_all(saves.join("NoLevel")).unwrap();
        assert_eq!(changed_worlds(&saves, 1_500.0), vec!["Played"]);
        assert!(changed_worlds(&root.join("missing"), 0.0).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
