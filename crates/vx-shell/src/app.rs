//! The application object: context, services and the bridge registry. `build` wires every crate's handlers.

use crate::taskbar::{Backend, LinuxTaskbar, Taskbar, WindowTaskbar};
#[cfg(not(windows))]
use crate::window_ctl::NullTray;
use crate::window_ctl::{Tray, WindowController};
use std::sync::{Arc, Mutex};
use vx_core::bridge::Registry;
use vx_core::context::AppContext;

pub type Hook = Box<dyn Fn() + Send + Sync>;

pub struct App {
    pub ctx: Arc<AppContext>,
    pub audit: Arc<vx_core::audit::AuditLog>,
    pub net: Arc<vx_net::Net>,
    pub accounts: Arc<vx_game::accounts::AccountServices>,
    pub launch: Arc<vx_game::launch::LaunchServices>,
    pub content: Arc<vx_content::services::ContentServices>,
    pub health: Arc<vx_health::engine::Health>,
    pub imports: Arc<vx_import::bridge::ImportServices>,
    pub horizon: Arc<vx_horizon::bridge::HorizonServices>,
    pub servers: Arc<vx_server::services::ServerServices>,
    pub safe_mode: Arc<vx_health::safe_mode::SafeMode>,
    pub presence: Arc<crate::presence::Presence>,
    pub home: Arc<crate::home::Home>,
    pub registry: Registry,
    pub window: Arc<WindowController>,
    pub tray: Arc<dyn Tray>,
    pub taskbar: Arc<Taskbar>,
    /// Run after every settings change (Python's `AppServices.apply_config`).
    pub config_hooks: Arc<Mutex<Vec<Hook>>>,
    /// The window-taskbar backend on Windows/macOS, attached to the window once it exists.
    pub window_taskbar: Option<Arc<WindowTaskbar>>,
    /// On close, leave running Minecraft games running (true by default; false once the user picks "Stop all and close").
    pub keep_games: std::sync::atomic::AtomicBool,
}

impl App {
    pub fn build(ctx: Arc<AppContext>) -> App {
        let launcher = {
            let ctx = ctx.clone();
            Arc::new(move || ctx.config.section("launcher"))
                as Arc<dyn Fn() -> serde_json::Value + Send + Sync>
        };
        #[cfg(windows)]
        let tray: Arc<dyn Tray> = Arc::new(crate::tray_win::WinTray::new(
            // the native package ships `assets/` beside the executable
            crate::icon_dir().join("vortexmc.ico"),
            "VortexMC",
        ));
        #[cfg(not(windows))]
        let tray: Arc<dyn Tray> = Arc::new(NullTray);
        let window = WindowController::new(
            &ctx.bus,
            launcher,
            tray.clone(),
            Arc::new(|| None),
            Arc::new(|_| {
                Err(vx_core::VxError::not_found(
                    "Playing from the tray needs the launch service",
                ))
            }),
        );
        let (backend, window_taskbar): (Arc<dyn Backend>, Option<Arc<WindowTaskbar>>) =
            if cfg!(target_os = "linux") {
                (Arc::new(LinuxTaskbar::default()), None)
            } else {
                let w = Arc::new(WindowTaskbar {
                    ops: Mutex::new(None),
                    name: if cfg!(windows) { "windows" } else { "mac" },
                });
                (w.clone(), Some(w))
            };
        let taskbar = Taskbar::new(&ctx.bus, backend);
        let w = window.clone();
        taskbar.set_title_hook(Arc::new(move |t| w.set_title(t)));
        let audit = Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file()));
        let net = vx_net::Net::new(&ctx, audit.clone());
        let accounts =
            vx_game::accounts::AccountServices::new(&ctx, audit.clone(), Default::default());
        let launch = vx_game::launch::LaunchServices::new(&ctx, &net, &accounts);
        let _ = launch
            .launcher
            .injector
            .set(vx_game::launch::authlib::AuthlibInjector::new(
                ctx.paths.root.join("authlib"),
                net.downloader.clone(),
            ));
        let sk = accounts.skins.clone();
        let _ = launch
            .launcher
            .look
            .set(Box::new(move |a| sk.look_with(a, true)));
        let _ = launch
            .launcher
            .skin_mod
            .set(Box::new(vx_content::mods::skin_override::skin_mod_in));
        let content =
            vx_content::services::ContentServices::new(&ctx, audit.clone(), &launch, &net);
        let safe_mode: Option<Arc<vx_health::safe_mode::SafeMode>>;
        let health = {
            let m = launch.mojang.clone();
            let h = vx_health::engine::Health::new(
                launch.instances.clone(),
                content.content.store.clone(),
                content.mods.clone(),
                ctx.bus.clone(),
                move |inst| {
                    let mc = inst["mc_version"].as_str()?;
                    vx_core::fsutil::read_json(&m.version_dir(mc).ok()?.join(format!("{mc}.json")))
                },
            );
            let cache = Arc::new(vx_health::cache::HealthCache::new(
                ctx.paths.root.join("health.db"),
            ));
            let crashes = Arc::new(vx_health::crash::Crashes::new(launch.instances.clone()));
            let n = content.notifications.clone();
            *crashes.on_crash.lock().unwrap() =
                Some(Box::new(move |id, name, parsed| n.crash(id, name, parsed)));
            let c2 = crashes.clone();
            let auto = vx_content::auto_backup::AutoBackup::new(
                ctx.clone(),
                content.backups.clone(),
                content.worlds.clone(),
                content.worlds.is_active.clone(),
            );
            let _ = launch.launcher.recorder.set(Arc::new(Box::new(
                move |id, started, code, crashed, lines| {
                    auto.on_exit(id, started);
                    c2.record_exit(id, started, code as i64, crashed, &lines)
                },
            )));
            let remote = Arc::new(vx_health::remote::Remote {
                cache: cache.clone(),
                modrinth: content.content.clients["modrinth"].clone(),
            });
            let repair = Arc::new(vx_health::repair::Repair {
                instances: launch.instances.clone(),
                mojang: launch.mojang.clone(),
                loaders: launch.loaders.clone(),
                launcher: launch.launcher.clone(),
            });
            h.attach(vx_health::engine::Attached {
                crashes,
                remote,
                repair,
                cache,
            });
            let n = content.notifications.clone();
            *h.on_repair.lock().unwrap() =
                Some(Box::new(move |id, name, f| n.repair_suggested(id, name, f)));
            let safe = Arc::new(vx_health::safe_mode::SafeMode::new(
                launch.instances.clone(),
                Some(audit.clone()),
            ));
            let _ = launch.launcher.safe.set(safe.clone());
            safe_mode = Some(safe);
            let g = h.clone();
            let _ = launch
                .launcher
                .gate
                .set(Box::new(move |id, confirmed| g.gate(id, confirmed)));
            let g = h.clone();
            *content.mods.problems.lock().unwrap() =
                Some(Arc::new(move |id| g.problems_by_mod(id)));
            h
        };
        let imports = vx_import::bridge::ImportServices::new(&ctx, &content, &net);
        let horizon = {
            let l = launch.launcher.clone();
            let active: vx_horizon::native::IsActive = Arc::new(move |i: &str| l.is_active(i));
            let hz = vx_horizon::bridge::HorizonServices::new(
                &ctx,
                audit.clone(),
                &launch,
                &content,
                net.downloader.clone(),
                active,
            );
            let _ = launch
                .launcher
                .horizon
                .set(Arc::new(vx_horizon::bridge::LaunchHook(hz.clone())));
            let _ = health
                .native_mods
                .set(Box::new(vx_horizon::bridge::HorizonServices::native_mods));
            let h2 = hz.clone();
            let _ = health.horizon_facts.set(Box::new(move |id| h2.facts(id)));
            let _ = content
                .pack_updates
                .horizon
                .set(Arc::new(vx_horizon::bridge::PackHook(hz.clone())));
            let _ = content
                .pack_install
                .horizon_add
                .set(Box::new(|game, source| {
                    let info = vx_horizon::store::ModStore::new(game).add(
                        source,
                        &serde_json::json!({"source": "local"}),
                        "",
                    )?;
                    Ok((info.id, info.name))
                }));
            let _ = content
                .pack_scan
                .horizon
                .set(Arc::new(PackRows(hz.clone())));
            let c3 = hz.channels.clone();
            let _ = content
                .horizon_subtitle
                .set(Box::new(move |i| c3.subtitle(i)));
            let c2 = hz.channels.clone();
            let _ = content
                .horizon_build_check
                .set(Box::new(move |id, v| c2.check_build(id, v)));
            // a finished build re-checks the instance and tells the UI
            let g = health.clone();
            *hz.native.on_changed.lock().unwrap() = Some(Box::new(move |id| {
                let _ = g.check(id, true);
            }));
            if let Some(safe) = &safe_mode {
                let _ = safe.horizon.set(Box::new(Switches));
                safe.recover_all(); // after Horizon's switches are known, so its records come back too
            }
            hz
        };
        // A mod build that ends is announced once per task: done, or failed with its error.
        {
            let n = content.notifications.clone();
            let told = Mutex::new(std::collections::HashSet::<String>::new());
            let _ = ctx.bus.subscribe(
                move |_, d| {
                    if d["name"] != "Preparing the modded game" {
                        return;
                    }
                    let finished = match d["state"].as_str() {
                        Some(state @ ("done" | "error")) => state == "done",
                        _ => return,
                    };
                    let Some(id) = d["id"].as_str() else { return };
                    if !told.lock().unwrap().insert(id.to_owned()) {
                        return;
                    }
                    let name = d["public"]["instance_name"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Your instance");
                    let action = serde_json::json!({
                        "type": "open_instance",
                        "instance_id": d["public"]["instance_id"].as_str().unwrap_or(""),
                    });
                    if finished {
                        n.add(
                            "build",
                            &format!("{name} is built"),
                            "The build finished. You can play now.",
                            vx_content::notifications::Add {
                                tone: "success",
                                action,
                                ..Default::default()
                            },
                        );
                    } else {
                        let error = d["error"]
                            .as_str()
                            .filter(|e| !e.is_empty())
                            .unwrap_or("The build stopped before it finished.");
                        n.add(
                            "build",
                            &format!("{name} did not build"),
                            error,
                            vx_content::notifications::Add {
                                tone: "danger",
                                action,
                                ..Default::default()
                            },
                        );
                    }
                },
                Some("task"),
            );
        }
        let presence = {
            let (c1, c2) = (ctx.clone(), ctx.clone());
            let inst = launch.instances.clone();
            Arc::new(crate::presence::Presence::new(
                ctx.bus.clone(),
                Box::new(move || c1.config.section("launcher")),
                Box::new(move || c2.secrets.get("discord_client_id")),
                Box::new(move |id| inst.get(id).ok()),
                None,
                None,
            ))
        };
        let home = {
            let l = launch.launcher.clone();
            let (inst, acc) = (launch.instances.clone(), accounts.accounts.clone());
            Arc::new(crate::home::Home::new(
                &ctx,
                move || l.any_active(),
                // instances or players from before the setup existed: that person has already set VortexMC up
                move || {
                    let (found, broken) = inst.list();
                    !found.is_empty()
                        || !broken.is_empty()
                        || acc.list()["accounts"]
                            .as_array()
                            .is_some_and(|a| !a.is_empty())
                },
            ))
        };
        let servers = vx_server::services::ServerServices::new(
            ctx.clone(),
            net.downloader.clone(),
            launch.java.clone(),
            content.trash.clone(),
        );
        let mut app = App {
            ctx,
            audit,
            net,
            accounts,
            launch,
            content,
            health,
            imports,
            horizon,
            servers,
            safe_mode: safe_mode.expect("built with health"),
            presence,
            home,
            registry: Registry::new(),
            window,
            tray,
            taskbar,
            config_hooks: Arc::default(),
            window_taskbar,
            keep_games: std::sync::atomic::AtomicBool::new(true),
        };
        let mut reg = Registry::new();
        crate::handlers::register(&mut reg, &app);
        crate::home::register(&mut reg, &app);
        vx_net::bridge::register(&mut reg, &app.net, &app.ctx);
        vx_game::accounts::bridge::register(&mut reg, &app.accounts);
        vx_game::accounts::bridge::register_catalog(
            &mut reg,
            &app.accounts,
            &Arc::new(vx_game::accounts::skin_catalog::SkinCatalog::new(
                app.net.api_cache.clone(),
            )),
        );
        vx_game::launch::bridge::register(&mut reg, &app.launch, &app.ctx);
        vx_game::loaders::bridge::register(
            &mut reg,
            &app.launch.loaders,
            &app.launch.launcher,
            &app.ctx,
        );
        vx_content::bridge::register(&mut reg, &app.content);
        vx_content::modpack::bridge::register(&mut reg, &app.content);
        let fixes = Arc::new(vx_health::fixes::Fixes {
            health: app.health.clone(),
            instances: app.launch.instances.clone(),
            mods: app.content.mods.clone(),
            updates: Arc::new(vx_content::mods::updates::ModUpdates {
                content: app.content.content.clone(),
                mods: app.content.mods.clone(),
            }),
            loaders: app.launch.loaders.clone(),
            mojang: app.launch.mojang.clone(),
            java: app.launch.java.clone(),
            launcher: app.launch.launcher.clone(),
            tasks: app.ctx.tasks.clone(),
            repair: Some(Arc::new(vx_health::repair::Repair {
                instances: app.launch.instances.clone(),
                mojang: app.launch.mojang.clone(),
                loaders: app.launch.loaders.clone(),
                launcher: app.launch.launcher.clone(),
            })),
            horizon: Default::default(),
        });
        let l = app.launch.launcher.clone();
        let perf = Arc::new(vx_health::perf::Perf::new(
            app.launch.instances.clone(),
            Arc::new(move |i: &str| l.is_active(i)),
        ));
        let _ = fixes
            .horizon
            .set(Arc::new(HorizonFixes(vx_horizon::bridge::FixHook(
                app.horizon.clone(),
            ))));
        vx_health::bridge::register(&mut reg, &app.health, &fixes, &perf, &app.launch.instances);
        {
            let l = app.launch.launcher.clone();
            let active: Arc<dyn Fn(&str) -> bool + Send + Sync> =
                Arc::new(move |i: &str| l.is_active(i));
            let repair = Arc::new(vx_health::repair::Repair {
                instances: app.launch.instances.clone(),
                mojang: app.launch.mojang.clone(),
                loaders: app.launch.loaders.clone(),
                launcher: app.launch.launcher.clone(),
            });
            let hs = Arc::new(vx_health::services::HealthServices {
                ctx: app.ctx.clone(),
                health: app.health.clone(),
                repair: repair.clone(),
                verifier: Arc::new(vx_health::verify::Verifier {
                    instances: app.launch.instances.clone(),
                    repair,
                    provenance: app.content.provenance.clone(),
                    audit: Some(app.audit.clone()),
                }),
                fast: Arc::new(vx_health::fast_mode::FastMode {
                    content: app.content.content.clone(),
                    instances: app.launch.instances.clone(),
                    is_active: active,
                }),
                perf: perf.clone(),
                security: Arc::new(vx_health::security_center::SecurityCenter {
                    ctx: app.ctx.clone(),
                    audit: app.audit.clone(),
                    sessions: Some(app.accounts.sessions.clone()),
                }),
                diagnostics: Arc::new(vx_health::diagnostics::Diagnostics::new(
                    app.ctx.clone(),
                    app.accounts.accounts.clone(),
                    app.launch.instances.clone(),
                    app.launch.java.clone(),
                    app.audit.clone(),
                )),
                audit: app.audit.clone(),
                instances: app.launch.instances.clone(),
                launcher: app.launch.launcher.clone(),
                mojang: app.launch.mojang.clone(),
                loaders: app.launch.loaders.clone(),
            });
            vx_health::services::register(&mut reg, &hs);
        }
        vx_import::bridge::register(&mut reg, &app.imports);
        vx_horizon::bridge::register(&mut reg, &app.horizon);
        vx_server::bridge::register(&mut reg, &app.servers);
        let content = app.content.clone();
        app.config_hooks
            .lock()
            .unwrap()
            .push(Box::new(move || content.config_changed()));
        let (tray, win, c) = (app.tray.clone(), app.window.clone(), app.ctx.clone());
        app.config_hooks.lock().unwrap().push(Box::new(move || {
            let want = vx_core::bridge::truthy(&c.config.section("launcher")["tray"])
                && crate::tray_win::supported();
            apply_tray(&tray, &win, want);
        }));
        let p = app.presence.clone();
        app.config_hooks
            .lock()
            .unwrap()
            .push(Box::new(move || p.poke()));
        app.registry = reg;
        app
    }

    /// After the window is up, never blocking it (Python's `_housekeeping`): interrupted downloads, staging sweep.
    pub fn housekeeping(&self) -> Option<std::thread::JoinHandle<()>> {
        self.presence.start();
        let downloads = self.net.downloads.clone();
        let sessions = self.accounts.sessions.clone();
        let content = self.content.clone();
        let (home, ctx) = (self.home.clone(), self.ctx.clone());
        // the thread works inside the caller's runtime when there is one (the downloads and the update check need its reactor)
        let runtime = tokio::runtime::Handle::try_current().ok();
        std::thread::Builder::new()
            .name("housekeeping".into())
            .spawn(move || {
                let _in_runtime = runtime.as_ref().map(|h| h.enter());
                downloads.startup(vx_net::center::AUTO_DELAY);
                sessions.renew_due(); // tokens that are due; an outage changes nothing
                content.maintain();
                content.world_clock.start();
                home.auto_check(&ctx); // at most every 6 hours, and only with "check for updates" on
            })
            .ok()
    }

    /// Whether closing leaves running Minecraft games running (see `keep_games`).
    pub fn set_keep_games(&self, keep: bool) {
        self.keep_games
            .store(keep, std::sync::atomic::Ordering::SeqCst);
    }

    /// What closing now would leave running: a server this launcher hosts, and the Horizon server.
    /// Returns (a hosted server runs, the Horizon server runs).
    pub fn running_servers(&self) -> (bool, bool) {
        // Never asks upstream: closing the window must not spawn `horizon-server status`.
        let horizon = self.horizon.server.last_known_running();
        (self.servers.supervisor.any_running(), horizon)
    }

    /// The launcher is closing (Python's `AppServices.stop`, the parts that exist so far).
    pub fn stop(&self) {
        self.net.downloads.stop();
        self.content.stop();
        self.presence.stop();
        self.tray.stop();
        // Games outlive the launcher unless the user chose to stop them when closing (keep_games = false): then they
        // stop and their exit hooks (play time) run.
        self.launch
            .launcher
            .shutdown(self.keep_games.load(std::sync::atomic::Ordering::SeqCst));
        self.servers
            .supervisor
            .stop_all(vx_server::lifecycle::STOP_GRACE); // hosted servers save and stop
        let left = self.ctx.tasks.shutdown(std::time::Duration::from_secs(4));
        if left > 0 {
            tracing::warn!("{left} background task(s) were still running at exit");
        }
        self.taskbar.stop();
    }
}

/// The Packs page's view of Horizon's Mods tab and registry.
struct PackRows(Arc<vx_horizon::bridge::HorizonServices>);

impl vx_content::packs::scan::HorizonPacks for PackRows {
    fn rows(&self, instance: &serde_json::Value) -> Vec<serde_json::Value> {
        match self.0.native.store(instance["id"].as_str().unwrap_or("")) {
            Ok(store) => self.0.mods.rows(instance, &store),
            Err(_) => vec![],
        }
    }
    fn listed(&self, project: &str, sha256: &str) -> bool {
        self.0.mods.registry.find_file(project, sha256).is_some()
    }
}

/// Safe mode's view of horizon-mods.txt.
struct Switches;

impl vx_health::safe_mode::HorizonSwitches for Switches {
    fn read_enabled(&self, game_dir: &std::path::Path) -> std::collections::BTreeSet<String> {
        vx_horizon::store::read_enabled(game_dir)
    }
    fn set_many(
        &self,
        game_dir: &std::path::Path,
        wanted: &std::collections::BTreeMap<String, bool>,
    ) -> vx_core::VxResult<()> {
        vx_horizon::store::set_many(game_dir, wanted)
    }
}

/// vx-health's view of the Horizon fixes.
struct HorizonFixes(vx_horizon::bridge::FixHook);

impl vx_health::fixes::HorizonFixes for HorizonFixes {
    fn off(&self, id: &str, files: &[String]) -> vx_core::VxResult<()> {
        self.0.off(id, files)
    }
    fn remove(&self, id: &str, files: &[String]) -> vx_core::VxResult<Vec<serde_json::Value>> {
        self.0.remove(id, files)
    }
    fn update(
        &self,
        id: &str,
        files: &[String],
        task: &vx_core::tasks::Task,
    ) -> vx_core::VxResult<serde_json::Value> {
        self.0.update(id, files, task)
    }
    fn install(
        &self,
        id: &str,
        projects: &[String],
        task: &vx_core::tasks::Task,
    ) -> vx_core::VxResult<serde_json::Value> {
        self.0.install(id, projects, task)
    }
}

/// Python's `AppServices.apply_config` tray half: the icon follows the `launcher.tray` setting at once.
pub fn apply_tray(tray: &Arc<dyn Tray>, win: &Arc<WindowController>, want: bool) {
    if want && !tray.active() {
        let (a, b, c) = (win.clone(), win.clone(), win.clone());
        if !tray.start(
            Arc::new(move || a.tray_items()),
            Arc::new(move || b.show()),
            Arc::new(move |k| c.tray_select(k)),
        ) {
            tracing::warn!("The tray icon is not available");
        }
    } else if !want && tray.active() {
        tray.stop();
    }
}
