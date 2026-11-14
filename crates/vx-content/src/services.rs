//! What Python's GameServices holds for phase 5: trash, worlds, backups, world trash and transfer, removal, storage
//! usage, screenshots, servers, home servers and notifications.

use crate::backups::Backups;
use crate::home_servers::HomeServers;
use crate::notifications::{Add, Notifications};
use crate::removal::Removal;
use crate::screenshots::Screenshots;
use crate::servers::Servers;
use crate::storage_usage::StorageUsage;
use crate::trash::Trash;
use crate::world_transfer::WorldTransfer;
use crate::world_trash::{WorldTrash, WorldTrashClock};
use crate::worlds::{IsActive, Worlds};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::context::AppContext;
use vx_game::launch::LaunchServices;

/// The system's save dialog: (suggested name, file type label) -> chosen path, or None when cancelled.
pub type SaveDialog = Arc<dyn Fn(&str, &str) -> vx_core::VxResult<Option<PathBuf>> + Send + Sync>;

pub struct ContentServices {
    pub ctx: Arc<AppContext>,
    pub launch: Arc<LaunchServices>,
    pub trash: Arc<Trash>,
    pub worlds: Arc<Worlds>,
    pub storage_usage: StorageUsage,
    pub backups: Arc<Backups>,
    pub world_trash: Arc<WorldTrash>,
    pub world_clock: WorldTrashClock,
    pub removal: Removal,
    pub world_transfer: WorldTransfer,
    pub screenshots: Screenshots,
    pub servers: Arc<Servers>,
    pub home_servers: Arc<HomeServers>,
    pub notifications: Arc<Notifications>,
    /// set once the UI server has its per-run token; screenshots are served only under it
    pub shots_token: Mutex<String>,
    /// set by the shell once a window exists (Python's `_window`); without it saving a file is "not available here"
    pub save_dialog: Mutex<Option<SaveDialog>>,
}

impl ContentServices {
    pub fn new(ctx: &Arc<AppContext>, audit: Arc<AuditLog>, launch: &Arc<LaunchServices>) -> Arc<Self> {
        let paths = Arc::new(ctx.paths.clone());
        let instances = launch.instances.clone();
        let l = launch.launcher.clone();
        let active: IsActive = Arc::new(move |i: &str| l.is_active(i));
        let c = ctx.clone();
        let trash = Arc::new(Trash::new(paths.clone(), audit.clone(), move || c.config.section("trash"), Some(Arc::new(ctx.bus.clone())), {
            let a = active.clone();
            move |i| a(i)
        }));
        let worlds = Arc::new(Worlds::new(instances.clone(), active.clone()));
        let backups = Arc::new(Backups::new(paths.clone(), instances.clone(), worlds.clone(), active.clone()));
        let c = ctx.clone();
        let world_trash = Arc::new(WorldTrash::new(paths.clone(), instances.clone(), audit.clone(), move || c.config.section("world_trash"),
            Some(Arc::new(ctx.bus.clone())), active.clone()));
        let removal = Removal::new(instances.clone(), worlds.clone(), backups.clone(), trash.clone(), audit.clone(), active.clone(), Some(world_trash.clone()));
        let m = launch.mojang.clone();
        let world_transfer = WorldTransfer::new(instances.clone(), worlds.clone(), world_trash.clone(), backups.clone(), audit.clone(), active.clone(),
            move |mc| m.client_jar(mc));
        let servers = Arc::new(Servers::new(instances.clone(), active.clone()));
        let home_servers = Arc::new(HomeServers::new(paths.root.join("home_servers.json")));
        let quick = crate::quickplay::QuickPlay { worlds: worlds.clone(), servers: servers.clone(), home_servers: home_servers.clone() };
        let _ = launch.quickplay.set(Box::new(move |iid, req| quick.resolve(iid, req)));
        let notifications = Notifications::new(paths.root.join("notifications.json"), ctx.bus.clone());
        notifications.attach();
        let n = notifications.clone();
        *world_trash.notify.lock().unwrap() = Some(Box::new(move |title, body, tone, key| {
            n.add("trash", title, body, Add { tone, action: json!({"type": "open_world_trash"}), key, ..Default::default() });
        }));
        Arc::new(Self {
            ctx: ctx.clone(),
            launch: launch.clone(),
            storage_usage: StorageUsage::new(paths.clone(), instances.clone()),
            screenshots: Screenshots::new(instances.clone(), trash.clone(), Some(paths.cache_dir().join("thumbs"))),
            servers,
            home_servers,
            world_clock: WorldTrashClock::new(world_trash.clone()),
            trash, worlds, backups, world_trash, removal, world_transfer, notifications,
            shots_token: Mutex::new(String::new()),
            save_dialog: Mutex::new(None),
        })
    }

    /// Startup housekeeping for the pieces owned here (Python's `GameServices.maintain`); one failure never skips the next.
    pub fn maintain(&self) {
        self.trash.enforce("");
        self.world_transfer.sweep();
        self.world_trash.tick();
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.launch.launcher.is_active(id)
    }

    /// Run after every settings change: retention or the size limit may have changed.
    pub fn config_changed(&self) {
        self.world_clock.poke();
    }

    pub fn stop(&self) {
        self.world_clock.stop();
    }
}
