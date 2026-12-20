//! The Backups tab settings: the `world_backups` policy read from `get_config`, and the hint line it explains.

use serde_json::Value;
use vx_ui_bridge::Bridge;

/// The `world_backups` settings the Backups tab explains: whether a backup is made when the game closes,
/// and how many automatic backups are kept per world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub auto_on_exit: bool,
    pub keep_auto: i64,
}

impl Default for BackupPolicy {
    fn default() -> Self {
        Self {
            auto_on_exit: true,
            keep_auto: 3,
        }
    }
}

impl BackupPolicy {
    /// Reads the group from `get_config`. Missing fields take the config defaults; the count stays in 1..=20.
    pub fn from_config(config: &Value) -> Self {
        let group = &config["world_backups"];
        let defaults = Self::default();
        Self {
            auto_on_exit: group["auto_on_exit"]
                .as_bool()
                .unwrap_or(defaults.auto_on_exit),
            keep_auto: group["keep_auto"]
                .as_i64()
                .unwrap_or(defaults.keep_auto)
                .clamp(1, 20),
        }
    }
}

/// The one-line hint at the top of the Backups tab.
pub fn backup_hint(policy: BackupPolicy) -> String {
    if policy.auto_on_exit {
        format!(
            "Worlds are backed up automatically when the game closes (last {} kept).",
            policy.keep_auto
        )
    } else {
        "Automatic backups are off. Worlds are only backed up when you choose Create backup.".into()
    }
}

/// Reads the backup settings on a worker. `None` when the config could not be read, so the hint stays hidden.
pub fn load_backup_policy(
    bridge: &Bridge,
    done: impl FnOnce(Option<BackupPolicy>) + Send + 'static,
) {
    bridge.spawn("get_config", vec![], move |result| {
        done(result.ok().map(|config| BackupPolicy::from_config(&config)));
    });
}
