//! The Horizon services wired together (game.py's Horizon part) and the bridge methods of api_horizon.py (13),
//! api_horizon_mods.py (21) and api_horizon_native.py (17). No method here can start a compile without the token that
//! only `horizon_native_confirm` hands out, and that takes a review made from the files on disk.

use crate::browser::SORTS;
use crate::bundle::{kind_of, suffix, MAX_FILE};
use crate::channels::HorizonChannels;
use crate::config::HorizonConfig;
use crate::mods::{HorizonMods, MAX_BATCH};
use crate::native::{HorizonNative, IsActive};
use crate::packs::HorizonPacks;
use crate::registry::KIND_EXT;
use crate::resource_packs::HorizonResourcePacks;
use crate::runtime::{chosen, removal_blockers, BuildUse, Horizon};
use crate::server::HorizonServer;
use crate::sets::Sets;
use crate::store::ModStore;
use crate::Span;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::bridge::{require_dict, require_int, require_str, Args, Registry};
use vx_core::context::AppContext;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};

pub const ID_LEN: usize = 64;
pub const FILE_LEN: usize = 128;
pub const SHORT: usize = 80;
pub const TOKEN_LEN: usize = 128;
pub const MAX_DROP_TEXT: usize = (MAX_FILE as usize * 4) / 3 + 8;
pub const FILE_TYPES: &[&str] = &[
    "Horizon mods (*.hnmod;*.hmod;*.hpack;*.hshader)",
    "All files (*.*)",
];

/// ("file" | "folder", file types) -> the chosen path, or None when cancelled.
pub type OpenDialog = Arc<dyn Fn(&str, &[&str]) -> VxResult<Option<PathBuf>> + Send + Sync>;

pub const METHODS: &[&str] = &[
    "horizon_status",
    "horizon_setup_status",
    "horizon_check_update",
    "horizon_install",
    "horizon_remove_build",
    "horizon_prepare",
    "horizon_mods",
    "open_horizon_mods",
    "horizon_server_status",
    "horizon_server_setup",
    "horizon_server_start",
    "horizon_server_stop",
    "horizon_server_logs",
    "horizon_server_command",
    "horizon_registry_search",
    "horizon_registry_project",
    "horizon_registry_install",
    "horizon_check_updates",
    "horizon_update_mods",
    "horizon_rollback_mods",
    "horizon_reveal_mod",
    "horizon_sets",
    "horizon_set_save",
    "horizon_set_remove",
    "horizon_set_switch",
    "horizon_set_undo",
    "horizon_pack_review",
    "horizon_pack_install",
    "horizon_pack_discard",
    "horizon_pack_export_plan",
    "horizon_pack_export",
    "horizon_configs",
    "horizon_config_read",
    "horizon_config_write",
    "horizon_config_undo",
    "horizon_native_view",
    "horizon_native_add_file",
    "horizon_native_add_folder",
    "horizon_native_add_dropped",
    "horizon_native_toggle",
    "horizon_native_remove",
    "horizon_native_review",
    "horizon_native_confirm",
    "horizon_native_build",
    "horizon_native_set_profile",
    "horizon_native_log",
    "horizon_instance_builds",
    "horizon_channel_status",
    "horizon_update_instance",
    "horizon_native_base_status",
    "horizon_native_move_base",
    "horizon_use_build",
    "horizon_convert_instance",
];

pub struct HorizonServices {
    pub ctx: Arc<AppContext>,
    pub audit: Arc<vx_core::audit::AuditLog>,
    pub sessions: Arc<vx_game::accounts::sessions::AccountSessions>,
    pub instances: Arc<vx_game::instances::Instances>,
    pub trash: Arc<vx_content::trash::Trash>,
    pub is_active: IsActive,
    pub horizon: Arc<Horizon>,
    pub server: HorizonServer,
    pub native: Arc<HorizonNative>,
    pub channels: Arc<HorizonChannels>,
    pub mods: Arc<HorizonMods>,
    pub packs: Arc<HorizonPacks>,
    pub sets: Arc<Sets>,
    pub config: HorizonConfig,
    pub resource_packs: Arc<HorizonResourcePacks>,
    pub open_dialog: Mutex<Option<OpenDialog>>,
}

impl HorizonServices {
    /// Everything that depends on a build right now: each Horizon instance and the dedicated server (which runs the
    /// build it was set up with, pinned; a server set up before that record runs the newest build).
    fn build_uses(&self) -> VxResult<Vec<BuildUse>> {
        let newest = self
            .horizon
            .build("")
            .map(|b| crate::pystr(&b["id"]))
            .unwrap_or_default();
        let mut uses = Vec::new();
        for inst in self.instances.list().0 {
            if inst["type"] != "horizon" {
                continue;
            }
            let id = crate::pystr(&inst["id"]);
            let running = (self.is_active)(&id);
            let label = crate::pystr(&inst["name"]);
            if inst["horizon_channel"] == "nightly" {
                let pinned = chosen(&inst);
                let build = if pinned.is_empty() {
                    newest.clone()
                } else {
                    pinned
                };
                uses.push(BuildUse {
                    id,
                    label,
                    build,
                    pinned: false,
                    running,
                    until_rebuild: false,
                });
            } else if let Ok(base) = self.native.base_of(&id) {
                let build = crate::pystr(&base["id"]);
                // A modded game built on an older base keeps running on that base until its mods are built again.
                let playing = self.native.playing_base(&id).filter(|p| *p != build);
                let running_here = running && playing.is_none();
                if let Some(old) = playing {
                    uses.push(BuildUse {
                        id: id.clone(),
                        label: label.clone(),
                        build,
                        pinned: true,
                        running: false,
                        until_rebuild: false,
                    });
                    uses.push(BuildUse {
                        id,
                        label,
                        build: old,
                        pinned: true,
                        running,
                        until_rebuild: true,
                    });
                } else {
                    uses.push(BuildUse {
                        id,
                        label,
                        build,
                        pinned: true,
                        running: running_here,
                        until_rebuild: false,
                    });
                }
            }
        }
        if self.server.configured() {
            let running = self.server.status()?["running"] == true;
            let (build, pinned) = match self.server.recorded_build() {
                Some(id) => (id, true),
                None => (newest, false),
            };
            uses.push(BuildUse {
                id: String::new(),
                label: "The Horizon server".into(),
                build,
                pinned,
                running,
                until_rebuild: false,
            });
        }
        Ok(uses)
    }

    /// game.py: Horizon, its server, native mods, channels, mods, packs, sets and config, wired to each other.
    pub fn new(
        ctx: &Arc<AppContext>,
        audit: Arc<vx_core::audit::AuditLog>,
        launch: &vx_game::launch::LaunchServices,
        content: &vx_content::services::ContentServices,
        dl: Arc<vx_net::downloader::Downloader>,
        is_active: IsActive,
    ) -> Arc<Self> {
        let instances = launch.instances.clone();
        let horizon = Horizon::new(
            &ctx.paths,
            dl.clone(),
            launch.mojang.clone(),
            launch.java.clone(),
        );
        let server = HorizonServer::new(horizon.root.join("server"), horizon.clone());
        // a build change backs up every world of the instance first (the backups list shows them with the others)
        let (backups, worlds) = (content.backups.clone(), content.worlds.clone());
        let _ = horizon.world_backup.set(Arc::new(move |instance_id: &str| {
            for world in worlds.list(instance_id)? {
                // create_world takes the folder name (a string), not the whole list entry (UI-HSS-01)
                backups.create_world(
                    instance_id,
                    &world["folder"],
                    &vx_content::progress::Quiet,
                )?;
            }
            Ok(())
        }));
        let native = HorizonNative::new(
            &ctx.paths,
            horizon.clone(),
            instances.clone(),
            dl,
            audit.clone(),
            is_active.clone(),
        );
        let channels = HorizonChannels::new(
            horizon.clone(),
            native.clone(),
            instances.clone(),
            audit.clone(),
            is_active.clone(),
        );
        let mods = HorizonMods::new(
            native.clone(),
            instances.clone(),
            audit.clone(),
            is_active.clone(),
            content.mod_icons.clone(),
        );
        let packs = HorizonPacks::new(&ctx.paths, mods.clone(), audit.clone());
        let resource_packs = Arc::new(HorizonResourcePacks {
            registry: mods.registry.clone(),
            instances: instances.clone(),
            snaps: content.content.snapshots.clone(),
            packs: content.packs.clone(),
            audit: audit.clone(),
        });
        let _ = mods.resource_packs.set(resource_packs.clone());
        let sets = Arc::new(Sets {
            native: native.clone(),
            is_active: is_active.clone(),
            audit: audit.clone(),
        });
        let s2 = sets.clone();
        *native.keep_sets.lock().unwrap() = Some(Box::new(move |id| s2.keep_builds(id)));
        let config = HorizonConfig {
            instances: instances.clone(),
            is_active: is_active.clone(),
        };
        Arc::new(Self {
            ctx: ctx.clone(),
            audit,
            sessions: launch.launcher.sessions.clone(),
            instances,
            trash: content.trash.clone(),
            is_active,
            horizon,
            server,
            native,
            channels,
            mods,
            packs,
            sets,
            config,
            resource_packs,
            open_dialog: Mutex::new(None),
        })
    }

    /// Facts the health rules read about one Horizon instance (game.py `_horizon_facts`).
    pub fn facts(&self, instance_id: &str) -> VxResult<Value> {
        let (instance, store) = self.native.instance(instance_id)?;
        let on = crate::mods::on_native(&store);
        Ok(
            json!({"rows": self.mods.rows(&instance, &store), "status": self.native.status(&store, &on), "requires": self.packs.requires(&store)}),
        )
    }

    /// The native mods turned on in a game folder as the health rules want them: [{id, horizon, hooks}].
    pub fn native_mods(game_dir: &Path) -> VxResult<Vec<Value>> {
        Ok(ModStore::new(game_dir)
            .enabled_native()?
            .into_iter()
            .map(|(_, n, _)| json!({"id": n.id, "horizon": n.horizon, "hooks": n.hooks}))
            .collect())
    }

    fn take_file(&self, instance_id: &str, store: &ModStore, path: &Path) -> VxResult<Value> {
        // A pack opens its review; nothing from it is installed until the player says so.
        if suffix(&crate::name_of(path)).to_lowercase() == ".hpack" {
            return Ok(json!({"review": self.packs.review_file(instance_id, path)?}));
        }
        let info = store.add(path, &json!({"source": "local"}), "")?;
        Ok(self.added(instance_id, &info))
    }

    fn added(&self, instance_id: &str, info: &crate::bundle::Info) -> Value {
        self.audit.record(
            "horizon_mod_installed",
            &[
                ("instance", json!(instance_id)),
                ("mod", json!(info.id)),
                ("sha256", json!(crate::cut(&info.sha256, 16))),
                ("source", json!("local")),
            ],
        );
        json!({"id": info.id, "kind": info.kind, "version": info.version})
    }

    fn dialog(&self, kind: &str, types: &[&str]) -> VxResult<Option<PathBuf>> {
        match self.open_dialog.lock().unwrap().as_ref() {
            Some(d) => d(kind, types),
            None => Err(VxError::validation(
                "Choosing a file is not available here.",
            )),
        }
    }

    /// `_not_while_running`
    fn not_while_running(&self, instance_id: &str) -> VxResult<()> {
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        Ok(())
    }

    /// Starts `work` as a task whose result the UI can read (`_shared`).
    fn shared(
        self: &Arc<Self>,
        name: &str,
        work: impl FnOnce(&Arc<Self>, &Span) -> VxResult<Value> + Send + 'static,
    ) -> Value {
        let me = self.clone();
        self.ctx
            .tasks
            .start(name, true, move |t: &Task| {
                let out = work(&me, &Span::whole(t))?;
                t.set_public(out.clone());
                Ok(out)
            })
            .to_value()
    }

    /// `shared` for work that changes one instance: under the busy lock, and with `game`, refused while its game runs.
    fn shared_on(
        self: &Arc<Self>,
        iid: String,
        game: bool,
        name: &str,
        work: impl FnOnce(&Arc<Self>, &Span) -> VxResult<Value> + Send + 'static,
    ) -> VxResult<Value> {
        let me = self.clone();
        let running = |i: &str| (self.is_active)(i);
        let game_check: Option<&dyn Fn(&str) -> bool> = if game { Some(&running) } else { None };
        let label = self.instance_name(&iid);
        let task = self.ctx.tasks.try_start_instance(
            iid.clone(),
            &label,
            name,
            true,
            game_check,
            move |t: &Task| {
                let out = work(&me, &Span::whole(t))?;
                t.set_public(out.clone());
                Ok(out)
            },
        )?;
        Ok(task.to_value())
    }

    /// Runs a quick change to one instance under the busy lock (see `TaskManager::guard_instance`).
    fn guard_op<R>(&self, iid: &str, game: bool, op: impl FnOnce() -> VxResult<R>) -> VxResult<R> {
        let running = |i: &str| (self.is_active)(i);
        let game_check: Option<&dyn Fn(&str) -> bool> = if game { Some(&running) } else { None };
        self.ctx
            .tasks
            .guard_instance(iid, &self.instance_name(iid), game_check, op)
    }

    /// The instance's display name, for refusals (its id when the record cannot be read).
    fn instance_name(&self, iid: &str) -> String {
        self.instances
            .get(iid)
            .ok()
            .and_then(|i| i["name"].as_str().map(str::to_string))
            .unwrap_or_else(|| iid.to_string())
    }
}

fn hid(a: &Args, i: usize) -> VxResult<String> {
    require_str(a.get(i), "instance_id", ID_LEN, false)
}

/// `_names`: a non-empty list of at most `limit` names.
fn names(value: &Value, what: &str, limit: usize, length: usize) -> VxResult<Vec<String>> {
    match value {
        Value::Array(l) if !l.is_empty() && l.len() <= limit => l
            .iter()
            .map(|v| require_str(v, what, length, false))
            .collect(),
        _ => Err(VxError::validation(format!("Pick some {what} first"))),
    }
}

fn opt_str(a: &Args, i: usize, name: &str, max: usize) -> VxResult<String> {
    // a missing optional argument arrives as the Python default
    require_str(a.get(i), name, max, true)
}

/// The first setup step still open, in roadmap order.
fn setup_next(player: bool, tools: bool, prepared: bool, played: bool) -> &'static str {
    match (player, tools, prepared, played) {
        (false, ..) => "player",
        (_, false, ..) => "tools",
        (_, _, false, _) => "prepare",
        (.., false) => "play",
        _ => "done",
    }
}

pub fn register(reg: &mut Registry, s: &Arc<HorizonServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    // --- api_horizon.py ---
    add!("horizon_status", |s, _a| {
        let mut st = s.horizon.status();
        st["owner"] = json!(s.sessions.horizon_open());
        // What each build is effectively used by: instances that follow the newest build, Native bases and the
        // server. The UI reads "used_by" for the In use badge and "instance_builds" for Ready (BE-HZN-07).
        let uses = s.build_uses().unwrap_or_default();
        if let Some(builds) = st["builds"].as_array_mut() {
            for b in builds {
                let id = crate::pystr(&b["id"]);
                let users: Vec<&str> = uses
                    .iter()
                    .filter(|u| u.build == id && !u.until_rebuild)
                    .map(|u| u.label.as_str())
                    .collect();
                // a game still built on this build, whose instance will move to another build on its next build
                let played: Vec<&str> = uses
                    .iter()
                    .filter(|u| u.build == id && u.until_rebuild)
                    .map(|u| u.label.as_str())
                    .collect();
                b["used_by"] = json!(users);
                b["played_by"] = json!(played);
            }
        }
        let effective: serde_json::Map<String, Value> = uses
            .iter()
            .filter(|u| !u.id.is_empty() && !u.until_rebuild)
            .map(|u| (u.id.clone(), json!(u.build)))
            .collect();
        st["instance_builds"] = Value::Object(effective);
        Ok(st)
    });
    add!("horizon_setup_status", |s, _a| {
        let player = s.sessions.view()["accounts"]
            .as_array()
            .is_some_and(|a| !a.is_empty());
        let builds = s.horizon.builds();
        let tools = !builds.is_empty();
        // the build the first Horizon instance uses; the newest build when there is none or the lookup fails
        let newest = builds.first().is_some_and(|b| b["prepared"] == true);
        let first_use = s.build_uses().ok().and_then(|uses| {
            uses.into_iter()
                .find(|u| !u.id.is_empty() && !u.until_rebuild)
        });
        let prepared = match first_use.and_then(|u| s.horizon.build(&u.build).ok()) {
            Some(b) => b["prepared"] == true,
            None => newest,
        };
        let played = s.instances.list().0.iter().any(|i| {
            i["type"] == "horizon"
                && (i["last_played"].is_string()
                    || i["last_played"].as_f64().is_some_and(|n| n > 0.0)
                    || i["playtime_s"].as_f64().is_some_and(|n| n > 0.0))
        });
        Ok(
            json!({"player": player, "tools": tools, "prepared": prepared, "played": played,
            "next": setup_next(player, tools, prepared, played)}),
        )
    });
    add!("horizon_check_update", |s, _a| {
        let release = s.horizon.latest()?;
        let installed = s
            .horizon
            .builds()
            .iter()
            .any(|b| b["id"] == release.id.as_str());
        Ok(json!({"id": release.id, "title": release.title, "installed": installed}))
    });
    add!("horizon_install", |s, _a| {
        s.sessions.require_owner()?;
        s.channels.hold_followers(None)?;
        let h = s.horizon.clone();
        Ok(s.ctx
            .tasks
            .start("Installing Horizon", true, move |t| {
                h.setup(&Span::whole(t))
            })
            .to_value())
    });
    add!("horizon_remove_build", |s, a| {
        s.sessions.require_owner()?;
        let id = a.str_max(0, "build_id", 64)?;
        let uses = s.build_uses()?;
        let blockers = removal_blockers(&id, &uses);
        if !blockers.is_empty() {
            return Err(VxError::validation(blockers.join(" ")));
        }
        // the instances that would fall onto another build get their worlds backed up first, once each
        let mut backed_up = std::collections::HashSet::new();
        for u in uses.iter().filter(|u| u.build == id && !u.id.is_empty()) {
            if backed_up.insert(u.id.as_str()) {
                s.horizon.before_build_change(&u.id)?;
            }
        }
        s.horizon.remove(&id)?;
        Ok(json!(true))
    });
    add!("horizon_prepare", |s, a| {
        s.sessions.require_owner()?;
        let id = opt_str(a, 0, "build_id", 64)?;
        s.horizon.check_build_id(&id)?;
        let h = s.horizon.clone();
        Ok(s.ctx
            .tasks
            .start("Preparing Horizon", true, move |t| {
                h.prepare(&Span::whole(t), &id)
            })
            .to_value())
    });
    add!("horizon_mods", |s, a| Ok(json!(s
        .horizon
        .mods(&s.instances.folder(&hid(a, 0)?)?))));
    add!("open_horizon_mods", |s, a| {
        let folder = s.instances.folder(&hid(a, 0)?)?.join("horizon-mods");
        std::fs::create_dir_all(&folder).map_err(|e| crate::fs_err(&e, &folder))?;
        vx_core::osutil::open_path(&folder)?;
        Ok(json!(folder.to_string_lossy()))
    });
    add!("horizon_server_status", |s, _a| s.server.status());
    add!("horizon_server_setup", |s, a| {
        s.sessions.require_owner()?;
        let spec = require_dict(a.get(0), "spec")?;
        let world = require_str(
            spec.get("world").unwrap_or(&Value::Null),
            "world",
            48,
            false,
        )?;
        let port = require_int(spec.get("port").unwrap_or(&json!(25565)), "port", 1, 65535)?;
        s.server.setup(
            spec.get("eula") == Some(&json!(true)),
            &world,
            port,
            spec.get("offline") == Some(&json!(true)),
        )
    });
    add!("horizon_server_start", |s, _a| {
        s.sessions.require_owner()?;
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .start("Starting the Horizon server", false, move |_| {
                s2.server.start().map(|_| Value::Null)
            })
            .to_value())
    });
    add!("horizon_server_stop", |s, _a| {
        s.sessions.require_owner()?;
        let s2 = s.clone();
        Ok(s.ctx
            .tasks
            .start("Stopping the Horizon server", false, move |_| {
                s2.server.stop().map(|_| Value::Null)
            })
            .to_value())
    });
    add!("horizon_server_logs", |s, _a| Ok(json!(s.server.logs()?)));
    add!("horizon_server_command", |s, a| {
        s.sessions.require_owner()?;
        Ok(json!(s.server.command(&a.str_max(0, "text", 1000)?)?))
    });

    // --- api_horizon_mods.py ---
    add!("horizon_registry_search", |s, a| {
        let query = opt_str(a, 1, "query", 100)?;
        let kind = opt_str(a, 2, "kind", 16)?;
        let category = opt_str(a, 3, "category", 32)?;
        let sort = a.get(4);
        let known_kind = kind.is_empty() || KIND_EXT.iter().any(|(k, _)| *k == kind);
        let Some(sort) = sort
            .as_str()
            .filter(|x| SORTS.contains(x))
            .filter(|_| known_kind)
        else {
            return Err(VxError::validation("Unknown filter"));
        };
        s.mods.search(&hid(a, 0)?, &query, &kind, &category, sort)
    });
    add!("horizon_registry_project", |s, a| {
        let iid = hid(a, 0)?;
        s.mods.detail(&iid, &a.str_max(1, "project_id", ID_LEN)?)
    });
    add!("horizon_registry_install", |s, a| {
        let iid = hid(a, 0)?;
        s.native.mod_store(&iid)?;
        let ids = names(a.get(1), "mods", MAX_BATCH, ID_LEN)?;
        s.shared_on(
            iid.clone(),
            false,
            "Installing Horizon mods",
            move |s, t| s.mods.install(&iid, &ids, t),
        )
    });
    add!("horizon_check_updates", |s, a| s
        .mods
        .check_updates(&hid(a, 0)?));
    add!("horizon_update_mods", |s, a| {
        let iid = hid(a, 0)?;
        let chosen = if a.get(1).is_null() {
            None
        } else {
            Some(names(a.get(1), "mods", MAX_BATCH, FILE_LEN)?)
        };
        s.native.mod_store(&iid)?;
        s.shared_on(iid.clone(), false, "Updating Horizon mods", move |s, t| {
            s.mods.update(&iid, chosen.as_deref(), t)
        })
    });
    add!("horizon_rollback_mods", |s, a| {
        let iid = hid(a, 0)?;
        let change = a.str_max(1, "change_id", 40)?;
        s.guard_op(&iid, true, || s.mods.rollback(&iid, &change))
    });
    add!("horizon_reveal_mod", |s, a| {
        let iid = hid(a, 0)?;
        let folder = s.mods.reveal(&iid, &a.str_max(1, "file", FILE_LEN)?)?;
        vx_core::osutil::open_path(&folder)?;
        Ok(json!(true))
    });
    add!("horizon_sets", |s, a| s.sets.list(&hid(a, 0)?));
    add!("horizon_set_save", |s, a| {
        let iid = hid(a, 0)?;
        let name = json!(a.str_max(1, "name", SHORT)?);
        s.guard_op(&iid, false, || s.sets.save(&iid, &name))
    });
    add!("horizon_set_remove", |s, a| {
        let iid = hid(a, 0)?;
        let set = a.str_max(1, "set_id", 16)?;
        s.guard_op(&iid, true, || s.sets.remove(&iid, &set))?;
        Ok(json!(true))
    });
    add!("horizon_set_switch", |s, a| {
        let iid = hid(a, 0)?;
        let set = a.str_max(1, "set_id", 16)?;
        s.guard_op(&iid, true, || s.sets.switch(&iid, &set))
    });
    add!("horizon_set_undo", |s, a| {
        let iid = hid(a, 0)?;
        s.guard_op(&iid, true, || s.sets.undo(&iid))
    });
    add!("horizon_pack_review", |s, a| {
        let (iid, pid) = (hid(a, 0)?, a.str_max(1, "project_id", ID_LEN)?);
        s.native.mod_store(&iid)?;
        Ok(s.shared("Reading a modpack", move |s, t| {
            s.packs.review_registry(&iid, &pid, t)
        }))
    });
    add!("horizon_pack_install", |s, a| {
        let (iid, handle) = (hid(a, 0)?, a.str_max(1, "handle", SHORT)?);
        if *a.get(2) != json!(true) {
            return Err(VxError::validation("Review the pack first"));
        }
        s.not_while_running(&iid)?;
        s.packs.entry(&json!(handle), &iid)?;
        s.shared_on(iid.clone(), false, "Installing a modpack", move |s, t| {
            s.packs.install(&iid, &json!(handle), t)
        })
    });
    add!("horizon_pack_discard", |s, a| {
        s.packs.discard(&json!(a.str_max(0, "handle", SHORT)?));
        Ok(json!(true))
    });
    add!("horizon_pack_export_plan", |s, a| s
        .packs
        .export_plan(&hid(a, 0)?));
    add!("horizon_pack_export", |s, a| {
        let iid = hid(a, 0)?;
        s.packs.export(
            &iid,
            &a.str_max(1, "version", 32)?,
            *a.get(2) == json!(true),
        )
    });
    add!("horizon_configs", |s, a| Ok(json!(s
        .config
        .list(&hid(a, 0)?)?)));
    add!("horizon_config_read", |s, a| s
        .config
        .read(&hid(a, 0)?, a.get(1)));
    add!("horizon_config_write", |s, a| s.config.write(
        &hid(a, 0)?,
        a.get(1),
        a.get(2),
        a.get(3)
    ));
    add!("horizon_config_undo", |s, a| Ok(json!(s.config.undo(
        &hid(a, 0)?,
        a.get(1),
        a.get(2)
    )?)));

    // --- api_horizon_native.py ---
    add!("horizon_native_view", |s, a| s.mods.view(&hid(a, 0)?));
    add!("horizon_native_add_file", |s, a| {
        let iid = hid(a, 0)?;
        let store = s.native.mod_store(&iid)?;
        match s.dialog("file", FILE_TYPES)? {
            Some(path) => s.take_file(&iid, &store, &path),
            None => Ok(Value::Null),
        }
    });
    add!("horizon_native_add_folder", |s, a| {
        let iid = hid(a, 0)?;
        let store = s.native.mod_store(&iid)?;
        match s.dialog("folder", &[])? {
            Some(path) => {
                let info = store.add_folder(&path, crate::build::MIXINS_DEFAULT)?;
                Ok(s.added(&iid, &info))
            }
            None => Ok(Value::Null),
        }
    });
    add!("horizon_native_add_dropped", |s, a| {
        let iid = hid(a, 0)?;
        let store = s.native.mod_store(&iid)?;
        let name = a.str_max(1, "name", FILE_LEN)?;
        let suf = suffix(&name).to_lowercase();
        if suf == ".jar" {
            return Err(VxError::validation(
                "Java mods do not run on Horizon. Horizon has its own mods: find them in Discover.",
            ));
        }
        let raw_name = a.get(1).as_str().unwrap_or("");
        if raw_name.contains('/') || raw_name.contains('\\') || kind_of(&suf).is_none() {
            return Err(VxError::validation(
                "VortexMC reads .hmod, .hnmod, .hpack and .hshader files",
            ));
        }
        let Some(data) = a
            .get(2)
            .as_str()
            .filter(|d| d.chars().count() <= MAX_DROP_TEXT)
        else {
            return Err(VxError::validation("Mod files can be 64 MiB at most"));
        };
        let raw = base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|_| VxError::validation("The file could not be read"))?;
        let tmp = s.ctx.paths.tmp_dir();
        std::fs::create_dir_all(&tmp).map_err(|e| crate::fs_err(&e, &tmp))?;
        let work = tmp.join(format!(
            "horizon-drop-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        ));
        std::fs::create_dir_all(&work).map_err(|e| crate::fs_err(&e, &work))?;
        // the name decides nothing: the file says what it is
        let path = work.join(format!("dropped{suf}"));
        let r = std::fs::write(&path, raw)
            .map_err(|e| crate::fs_err(&e, &path))
            .and_then(|_| s.take_file(&iid, &store, &path));
        crate::rmtree(&work);
        r
    });
    add!("horizon_native_toggle", |s, a| {
        let Value::Bool(on) = *a.get(2) else {
            return Err(VxError::validation("on must be true or false"));
        };
        let iid = hid(a, 0)?;
        let file = a.str_max(1, "file", FILE_LEN)?;
        let toggle = || {
            let store = if on {
                s.native.mod_store(&iid)?
            } else {
                s.native.store(&iid)?
            };
            store.toggle(&file, on)
        };
        // turning on takes the busy lock and refuses while the game runs; turning off is always allowed
        if on {
            s.guard_op(&iid, true, toggle)?;
        } else {
            toggle()?;
        }
        Ok(json!(true))
    });
    add!("horizon_native_remove", |s, a| {
        let iid = hid(a, 0)?;
        let file = a.str_max(1, "file", FILE_LEN)?;
        s.guard_op(&iid, true, || {
            s.mods.remove(&iid, &file, &s.trash, "mod", None)
        })
    });
    add!("horizon_native_review", |s, a| s
        .native
        .review(&hid(a, 0)?, a.get(1)));
    add!("horizon_native_confirm", |s, a| {
        let review = a.str_max(0, "review_id", TOKEN_LEN)?;
        let shown = require_str(a.get(1), "fingerprint", TOKEN_LEN, false)?;
        Ok(json!(s.native.confirm(&review, &shown, a.get(2))?))
    });
    add!("horizon_native_build", |s, a| {
        s.sessions.require_owner()?;
        let iid = hid(a, 0)?;
        let token = a.str_max(1, "token", TOKEN_LEN)?;
        s.native.start(&iid, &json!(token), &s.ctx.tasks, a.get(2))
    });
    add!("horizon_native_set_profile", |s, a| s
        .native
        .set_profile(&hid(a, 0)?, a.get(1)));
    add!("horizon_native_log", |s, a| s.native.log_tail(&hid(a, 0)?));
    add!("horizon_instance_builds", |s, a| s
        .channels
        .builds(&hid(a, 0)?));
    add!("horizon_channel_status", |s, a| s
        .channels
        .status(&hid(a, 0)?, *a.get(1) == json!(true)));
    add!("horizon_update_instance", |s, a| {
        let iid = hid(a, 0)?;
        s.sessions.require_owner()?;
        let c = s.channels.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &s.instance_name(&iid),
                "Updating Horizon",
                true,
                Some(&|i: &str| (s.is_active)(i)),
                move |t| c.update(&iid, &Span::whole(t)),
            )?
            .to_value())
    });
    add!("horizon_native_base_status", |s, a| s
        .channels
        .base_status(&hid(a, 0)?));
    add!("horizon_use_build", |s, a| {
        let iid = hid(a, 0)?;
        let build_id = opt_str(a, 1, "build_id", 64)?;
        s.sessions.require_owner()?;
        let c = s.channels.clone();
        let horizon = s.horizon.clone();
        let name = s.instance_name(&iid);
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &name.clone(),
                "Switching Horizon build",
                true,
                Some(&|i: &str| (s.is_active)(i)),
                move |t| {
                    // The build's title for the pill; its id when the build has no title.
                    let build_title = horizon
                        .build(&build_id)
                        .ok()
                        .map(|b| crate::pystr(&b["title"]))
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| build_id.clone());
                    t.set_public(json!({
                        "instance_id": iid.clone(),
                        "instance_name": name,
                        "build_title": build_title,
                    }));
                    c.use_build(&iid, &build_id, &Span::whole(t))
                },
            )?
            .to_value())
    });
    add!("horizon_native_move_base", |s, a| {
        let iid = hid(a, 0)?;
        if *a.get(1) != json!(true) {
            return Err(VxError::validation(
                "Confirm the move first: the game has to be rebuilt",
            ));
        }
        s.native.mod_store(&iid)?;
        s.sessions.require_owner()?;
        let c = s.channels.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &s.instance_name(&iid),
                "Updating Horizon",
                true,
                Some(&|i: &str| (s.is_active)(i)),
                move |t| c.move_base(&iid, &Span::whole(t)),
            )?
            .to_value())
    });
    add!("horizon_convert_instance", |s, a| {
        let iid = hid(a, 0)?;
        if *a.get(1) != json!(true) {
            return Err(VxError::validation("Confirm the conversion first"));
        }
        let c = s.channels.clone();
        Ok(s.ctx
            .tasks
            .try_start_instance(
                iid.clone(),
                &s.instance_name(&iid),
                "Converting the instance",
                true,
                Some(&|i: &str| (s.is_active)(i)),
                move |t| c.convert(&iid, &Span::whole(t)),
            )?
            .to_value())
    });
}

/// The launcher's view of Horizon (vx-game's `HorizonLaunch`).
pub struct LaunchHook(pub Arc<HorizonServices>);

impl vx_game::launch::launcher::HorizonLaunch for LaunchHook {
    fn require_prepared(&self, instance: &Value, plain: bool) -> VxResult<()> {
        self.0.horizon.require_prepared(instance, plain)
    }
    fn before_launch(&self, instance: &Value, task: &Task, note: &dyn Fn(&str)) {
        self.0
            .channels
            .before_launch(instance, &Span::whole(task), note)
    }
    fn plan(
        &self,
        instance: &Value,
        account: &Value,
        game_dir: &Path,
        session: Option<&Value>,
        look: &Value,
    ) -> VxResult<vx_game::launch::launcher::HorizonLaunchPlan> {
        let p = self
            .0
            .horizon
            .plan(instance, account, game_dir, session, look)?;
        let mut env: Vec<(String, String)> = p.env.unwrap_or_default().into_iter().collect();
        env.sort();
        Ok(vx_game::launch::launcher::HorizonLaunchPlan {
            command: p.command,
            cwd: p.cwd,
            stdin: p.stdin,
            env,
            title: crate::pystr(&p.build["title"]),
        })
    }
    fn exit_hint(&self, code: i32) -> Option<String> {
        crate::runtime::exit_hint(code)
    }
}

/// The health fixes' view of Horizon (vx-health's `HorizonFixes`).
pub struct FixHook(pub Arc<HorizonServices>);

impl FixHook {
    pub fn off(&self, id: &str, files: &[String]) -> VxResult<()> {
        let store = self.0.native.store(id)?;
        for f in files {
            store.toggle(f, false)?;
        }
        self.0.native.adopt_build(id).map(|_| ())
    }
    pub fn remove(&self, id: &str, files: &[String]) -> VxResult<Vec<Value>> {
        let mut items = vec![];
        for f in files {
            items.push(self.0.mods.remove(id, f, &self.0.trash, "mod", None)?["id"].clone());
        }
        self.0.native.adopt_build(id)?;
        Ok(items)
    }
    pub fn update(&self, id: &str, files: &[String], task: &Task) -> VxResult<Value> {
        self.0.mods.update(id, Some(files), &Span::whole(task))
    }
    pub fn install(&self, id: &str, projects: &[String], task: &Task) -> VxResult<Value> {
        self.0.mods.install(id, projects, &Span::whole(task))
    }
}

/// The Packs page's view of Horizon's registry resource packs (vx-content's `HorizonPackUpdates`).
pub struct PackHook(pub Arc<HorizonServices>);

impl vx_content::packs::updates::HorizonPackUpdates for PackHook {
    fn check(&self, instance_id: &str) -> VxResult<Value> {
        self.0.resource_packs.check(instance_id)
    }
    fn update(&self, instance_id: &str, pack_ids: &[String], task: &Task) -> VxResult<Value> {
        self.0
            .resource_packs
            .update(instance_id, pack_ids, &Span::whole(task))
    }
}

#[cfg(test)]
mod setup_tests {
    use super::setup_next;

    #[test]
    fn next_is_the_first_open_step() {
        assert_eq!(setup_next(false, true, true, true), "player");
        assert_eq!(setup_next(true, false, false, false), "tools");
        assert_eq!(setup_next(true, true, false, false), "prepare");
        assert_eq!(setup_next(true, true, true, false), "play");
        assert_eq!(setup_next(true, true, true, true), "done");
    }
}
