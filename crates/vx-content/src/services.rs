//! What Python's GameServices holds for phase 5: trash, worlds, backups, world trash and transfer, removal, storage
//! usage, screenshots, servers, home servers and notifications.

use crate::backups::Backups;
use crate::content::curseforge::CurseForge;
use crate::content::modrinth::Modrinth;
use crate::content::Content;
use crate::home_servers::HomeServers;
use crate::modpack::{export::Exporter, files::PackFiles, resolve::Lookups, Modpacks};
use crate::mods::{icons::ModIcons, manager::Mods, provenance::Provenance, updates::ModUpdates};
use crate::notifications::{Add, Notifications};
use crate::packs::{formats::PackFormats, manager::Packs, scan::PackScan};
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
use std::time::SystemTime;
use vx_core::audit::AuditLog;
use vx_core::context::AppContext;
use vx_core::VxResult;
use vx_game::launch::LaunchServices;

/// The system's save dialog: (suggested name, file type label) -> chosen path, or None when cancelled.
pub type BuildCheck = Box<dyn Fn(&str, &serde_json::Value) -> vx_core::VxResult<()> + Send + Sync>;
pub type SaveDialog = Arc<dyn Fn(&str, &str) -> vx_core::VxResult<Option<PathBuf>> + Send + Sync>;

/// A system dialog: chosen path, or None when cancelled.
/// The pack file dialog: kind -> chosen path, or None when cancelled.
pub type PackPicker = Arc<dyn Fn(&str) -> vx_core::VxResult<Option<PathBuf>> + Send + Sync>;

/// A system dialog: chosen path, or None when cancelled.
pub type Picker = Arc<dyn Fn() -> vx_core::VxResult<Option<PathBuf>> + Send + Sync>;

/// The real Modrinth and CurseForge clients behind the lookups a modpack needs.
pub struct Sites {
    pub modrinth: Arc<Modrinth>,
    pub curseforge: Arc<CurseForge>,
}

/// game.py: what a hover over a search result or an instance asks for ahead of the click. Metadata only, through the
/// same cached calls the page makes; quiet while a site has asked us to slow down.
pub fn wire_prefetch(
    prefetch: &vx_net::prefetch::Prefetcher,
    updates: ModUpdates,
    host_ok: fn(&str) -> bool,
) {
    let content = updates.content.clone();
    let c = content.clone();
    *prefetch.backing_off.lock().unwrap() = Some(Arc::new(move || {
        c.clients
            .values()
            .any(|s| s.http().is_some_and(|h| h.is_backing_off()))
    }));
    *prefetch.runner.lock().unwrap() = Some(Arc::new(move |kind, r| {
        let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or("");
        if kind == "discover" {
            let client = content.client(s("source"))?;
            if client.http().is_some_and(|h| host_ok(&h.base)) {
                content.versions(
                    s("source"),
                    s("project_id"),
                    s("kind"),
                    s("mc_version"),
                    s("loader"),
                    false,
                )?;
            }
        } else {
            let i = updates.mods.instances.get(s("id"))?;
            if i["type"] != "horizon" && i["loader"].as_str().is_some_and(|l| !l.is_empty()) {
                updates.check(s("id"), &["mod"])?;
            }
        }
        Ok(())
    }));
}

impl Lookups for Sites {
    fn titles(
        &self,
        ids: &[String],
    ) -> vx_core::VxResult<std::collections::HashMap<String, String>> {
        use crate::content::source::Source;
        self.modrinth.titles(ids)
    }
    fn files_by_ids(
        &self,
        ids: &[String],
    ) -> vx_core::VxResult<std::collections::HashMap<String, serde_json::Value>> {
        self.curseforge.files_by_ids(ids)
    }
    fn projects_by_ids(
        &self,
        ids: &[String],
    ) -> vx_core::VxResult<std::collections::HashMap<String, serde_json::Value>> {
        self.curseforge.projects_by_ids(ids)
    }
    fn files_by_hashes(
        &self,
        sha1s: &[String],
    ) -> vx_core::VxResult<std::collections::HashMap<String, serde_json::Value>> {
        self.modrinth.files_by_hashes(sha1s)
    }
}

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
    pub audit: Arc<AuditLog>,
    pub content: Arc<Content>,
    pub mods: Arc<Mods>,
    pub mod_updates: ModUpdates,
    pub provenance: Arc<Provenance>,
    pub pack_scan: Arc<PackScan>,
    pub packs: Arc<Packs>,
    pub mod_icons: Arc<ModIcons>,
    pub modpacks: Arc<Modpacks>,
    pub pack_install: crate::packs::install::PackInstall,
    pub pack_updates: crate::packs::updates::PackUpdates,
    /// set by the shell once a window exists; asked with the pack kind (`resourcepack` or `shader`)
    pub pick_pack: Mutex<Option<PackPicker>>,
    pub exporter: Exporter,
    /// the one store of archives waiting for review, shared with the instance zip import
    pub pack_files: Arc<PackFiles>,
    /// set by the shell once a window exists; without it `pick_modpack_file` is "not available here"
    pub pick_modpack: Mutex<Option<Picker>>,
    /// set once the UI server has its per-run token; screenshots are served only under it
    pub shots_token: Mutex<String>,
    /// set by the shell once a window exists (Python's `_window`); without it saving a file is "not available here"
    pub save_dialog: Mutex<Option<SaveDialog>>,
    /// what the build picker may store on a Horizon instance (vx-horizon's channels.check_build)
    pub horizon_build_check: std::sync::OnceLock<BuildCheck>,
    /// which build a Horizon instance plays, in a few words (vx-horizon's channels.subtitle)
    pub horizon_subtitle:
        std::sync::OnceLock<Box<dyn Fn(&serde_json::Value) -> String + Send + Sync>>,
}

impl ContentServices {
    pub fn new(
        ctx: &Arc<AppContext>,
        audit: Arc<AuditLog>,
        launch: &Arc<LaunchServices>,
        net: &Arc<vx_net::Net>,
    ) -> Arc<Self> {
        let paths = Arc::new(ctx.paths.clone());
        let instances = launch.instances.clone();
        let l = launch.launcher.clone();
        let active: IsActive = Arc::new(move |i: &str| l.is_active(i));
        let c = ctx.clone();
        let trash = Arc::new(Trash::new(
            paths.clone(),
            audit.clone(),
            move || c.config.section("trash"),
            Some(Arc::new(ctx.bus.clone())),
            {
                let a = active.clone();
                move |i| a(i)
            },
        ));
        let worlds = Arc::new(Worlds::new(instances.clone(), active.clone()));
        let backups = Arc::new(Backups::new(
            paths.clone(),
            instances.clone(),
            worlds.clone(),
            active.clone(),
        ));
        let c = ctx.clone();
        let world_trash = Arc::new(WorldTrash::new(
            paths.clone(),
            instances.clone(),
            audit.clone(),
            move || c.config.section("world_trash"),
            Some(Arc::new(ctx.bus.clone())),
            active.clone(),
        ));
        let removal = Removal::new(
            instances.clone(),
            worlds.clone(),
            backups.clone(),
            trash.clone(),
            audit.clone(),
            active.clone(),
            Some(world_trash.clone()),
        );
        let m = launch.mojang.clone();
        let world_transfer = WorldTransfer::new(
            instances.clone(),
            worlds.clone(),
            world_trash.clone(),
            backups.clone(),
            audit.clone(),
            active.clone(),
            move |mc| m.client_jar(mc),
        );
        let servers = Arc::new(Servers::new(instances.clone(), active.clone()));
        let home_servers = Arc::new(HomeServers::new(paths.root.join("home_servers.json")));
        let quick = crate::quickplay::QuickPlay {
            worlds: worlds.clone(),
            servers: servers.clone(),
            home_servers: home_servers.clone(),
        };
        let _ = launch
            .quickplay
            .set(Box::new(move |iid, req| quick.resolve(iid, req)));
        let notifications =
            Notifications::new(paths.root.join("notifications.json"), ctx.bus.clone());
        notifications.attach();
        let inst = instances.clone();
        *notifications.instance_name.lock().unwrap() = Some(Arc::new(move |iid: &str| {
            let v = inst.get(iid).ok()?;
            v["name"].as_str().map(str::to_owned)
        }));
        let n = notifications.clone();
        // The instance id in the action names the source line in the notification.
        *world_trash.notify.lock().unwrap() =
            Some(Box::new(move |title, body, tone, key, from| {
                let action = if from.is_empty() {
                    json!({"type": "open_world_trash"})
                } else {
                    json!({"type": "open_world_trash", "instance_id": from})
                };
                n.add(
                    "trash",
                    title,
                    body,
                    Add {
                        tone,
                        action,
                        key,
                        ..Default::default()
                    },
                );
            }));
        let c = ctx.clone();
        let key: Arc<dyn Fn() -> vx_core::VxResult<String> + Send + Sync> = Arc::new(move || {
            c.secrets.curseforge_proxy().ok_or_else(|| {
                vx_core::VxError::not_configured(
                    "CurseForge is not configured. Set CURSEFORGE_PROXY_URL to your CurseForge proxy (see proxy/README.md).",
                )
                .with_details(json!({"secret": "curseforge_proxy_url"}))
            })
        });
        let c = ctx.clone();
        let cf_key: Arc<dyn Fn() -> Option<String> + Send + Sync> =
            Arc::new(move || c.secrets.curseforge_proxy());
        let cf_base = format!(
            "{}/v1",
            ctx.secrets
                .curseforge_proxy()
                .unwrap_or_else(|| vx_core::release_info::CURSEFORGE_PROXY_PLACEHOLDER.to_string())
        );
        let (a2, a3) = (active.clone(), active.clone());
        let _ = a3;
        let sites = Arc::new(Sites {
            modrinth: Arc::new(Modrinth::new(
                net.api_cache.clone(),
                crate::content::modrinth::API,
            )),
            curseforge: Arc::new(CurseForge::new(net.api_cache.clone(), key, &cf_base)),
        });
        let mut content = Content::new(
            paths.clone(),
            net.downloader.clone(),
            instances.clone(),
            a2,
            cf_key,
            sites.modrinth.clone(),
            sites.curseforge.clone(),
            Arc::new(|u: &str| crate::content::types::download_host_ok(&json!(u))),
        );
        content.applier.audit = Some(audit.clone());
        let content = Arc::new(content);
        let mods = Mods::new(
            instances.clone(),
            content.store.clone(),
            content.snapshots.clone(),
            active.clone(),
            trash.clone(),
        );
        *content.mod_hook.lock().unwrap() = Some(crate::mods::checks::after_change(
            mods.clone(),
            notifications.clone(),
        ));
        let provenance = Arc::new(Provenance::new(instances.clone(), content.store.clone()));
        let p2 = provenance.clone();
        *mods.provenance.lock().unwrap() = Some(Box::new(move |iid, paths| p2.states(iid, paths)));
        let m = launch.mojang.clone();
        let formats = Arc::new(PackFormats::new(move |mc| m.client_jar(mc)));
        let pack_scan = Arc::new(PackScan::new(
            instances.clone(),
            content.store.clone(),
            formats,
            Some(provenance.clone()),
        ));
        let packs = Packs::new(
            pack_scan.clone(),
            content.store.clone(),
            content.snapshots.clone(),
            trash.clone(),
            audit.clone(),
            active.clone(),
            instances.clone(),
            mods.clone(),
        );
        let mod_updates = ModUpdates {
            content: content.clone(),
            mods: mods.clone(),
        };
        let gd = instances.clone();
        let pack_files = Arc::new(PackFiles::new(paths.tmp_dir()));
        let mut modpacks = Modpacks::new(
            paths.clone(),
            net.downloader.clone(),
            instances.clone(),
            content.clone(),
            Arc::new(crate::modpack::RealMeta {
                mojang: launch.mojang.clone(),
                loaders: launch.loaders.clone(),
            }),
            active.clone(),
            sites.clone(),
            pack_files.clone(),
        );
        modpacks.audit = Some(audit.clone());
        modpacks.set_audit(audit.clone());
        let exporter = Exporter {
            paths: paths.clone(),
            instances: instances.clone(),
            store: content.store.clone(),
            look: sites.clone(),
            is_active: active.clone(),
        };
        let pack_install = crate::packs::install::PackInstall {
            instances: instances.clone(),
            audit: audit.clone(),
            is_active: active.clone(),
            horizon_add: Default::default(),
        };
        let pack_updates = crate::packs::updates::PackUpdates {
            content: content.clone(),
            updates: ModUpdates {
                content: content.clone(),
                mods: mods.clone(),
            },
            packs: packs.clone(),
            horizon: Default::default(),
        };
        let mod_icons = Arc::new(ModIcons::new(
            paths.cache_dir().join("modicons"),
            move |id| gd.game_dir(id),
        ));
        wire_prefetch(
            &net.prefetch,
            ModUpdates {
                content: content.clone(),
                mods: mods.clone(),
            },
            vx_net::hosts::url_allowed,
        );
        Arc::new(Self {
            audit: audit.clone(),
            content,
            mods,
            mod_updates,
            provenance,
            mod_icons,
            pack_scan,
            packs,
            ctx: ctx.clone(),
            modpacks: Arc::new(modpacks),
            pack_install,
            pack_updates,
            pick_pack: Mutex::new(None),
            exporter,
            pack_files,
            pick_modpack: Mutex::new(None),
            launch: launch.clone(),
            storage_usage: StorageUsage::new(paths.clone(), instances.clone()),
            screenshots: Screenshots::new(
                instances.clone(),
                trash.clone(),
                Some(paths.cache_dir().join("thumbs")),
            ),
            servers,
            home_servers,
            world_clock: WorldTrashClock::new(world_trash.clone()),
            trash,
            worlds,
            backups,
            world_trash,
            removal,
            world_transfer,
            notifications,
            shots_token: Mutex::new(String::new()),
            save_dialog: Mutex::new(None),
            horizon_build_check: Default::default(),
            horizon_subtitle: Default::default(),
        })
    }

    /// Startup housekeeping for the pieces owned here (Python's `GameServices.maintain`); one failure never skips the next.
    pub fn maintain(&self) {
        use vx_core::tasks::housekeeping_step as step;
        step("trash", || self.trash.enforce(""));
        step("tmp", || {
            sweep_tmp(&self.ctx.paths.tmp_dir(), SystemTime::now())
        });
        step("snapshots", || {
            self.content.snapshots.purge_old(self.trash.keep_seconds())
        });
        step("world transfer", || self.world_transfer.sweep());
        step("world trash", || self.world_trash.tick());
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.launch.launcher.is_active(id)
    }

    /// Runs a quick change to one instance under the busy lock: refused while another task holds the instance, and
    /// with `game`, also while its game runs. `op` must not start tasks (see `TaskManager::guard_instance`).
    pub fn guard_op<R>(
        &self,
        iid: &str,
        game: bool,
        op: impl FnOnce() -> VxResult<R>,
    ) -> VxResult<R> {
        let name = self
            .launch
            .instances
            .get(iid)
            .ok()
            .and_then(|i| i["name"].as_str().map(str::to_string))
            .unwrap_or_else(|| iid.to_string());
        let running = |i: &str| self.is_active(i);
        let game_check: Option<&dyn Fn(&str) -> bool> = if game { Some(&running) } else { None };
        self.ctx.tasks.guard_instance(iid, &name, game_check, op)
    }

    /// Run after every settings change: retention or the size limit may have changed.
    pub fn config_changed(&self) {
        self.world_clock.poke();
    }

    pub fn stop(&self) {
        self.world_clock.stop();
    }
}

/// Working folders a crash left in tmp/ (Python's `GameServices.sweep_tmp`): only our own prefixes, only when older than
/// a day. Partial downloads have their own rules (`Downloader::sweep_staging`).
pub const TMP_KEEP: std::time::Duration = std::time::Duration::from_secs(86400);
pub const TMP_PREFIXES: [&str; 6] = [
    "content-", "modpack-", "import-", "restore-", "backup-", "horizon-",
];

pub fn sweep_tmp(tmp: &std::path::Path, now: SystemTime) {
    let Ok(rd) = std::fs::read_dir(tmp) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !TMP_PREFIXES.iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > TMP_KEEP);
        if old {
            let p = e.path();
            if p.is_dir() {
                let _ = std::fs::remove_dir_all(&p);
            } else {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}
