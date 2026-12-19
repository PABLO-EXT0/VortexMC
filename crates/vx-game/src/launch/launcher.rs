//! Prepare and start a game (services/launch.py `Launcher`): files, Java, sign-in, command line, process.
//!
//! Ported: vanilla Java Edition instances (any version), every account type, custom Java/JVM args/memory/size, quick
//! play with an already resolved target, console, stop, export, play statistics. Not yet: loader instances (phase 5
//! prepares their merged metadata), Horizon instances (phase 9), the pre-launch health gate and safe mode (phase 7),
//! authlib-injector for Ely.by and the offline skin server.

use super::command::{build_command, redact, redact_with, LaunchPlan};
use super::gameproc::GameSession;
use super::instances::Instances;
use super::java::{probe, JavaManager};
use super::mojang::Mojang;
use crate::accounts::sessions::AccountSessions;
use crate::accounts::store::Accounts;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::audit::AuditLog;
use vx_core::config::owner_gate_enabled;
use vx_core::events::EventBus;
use vx_core::tasks::{Task, TaskManager};
use vx_core::{VxError, VxResult};

pub const ACTIVE: &[&str] = &["preparing", "running"];
pub const STOP_ALL_WAIT: Duration = Duration::from_secs(9);

/// The version's own launch description lists the quick play options when the game has them (quickplay.py).
pub fn quick_play_supported(meta: &Value) -> bool {
    vx_core::pyjson::dumps(
        meta.get("arguments").unwrap_or(&json!({})),
        vx_core::pyjson::Style::Default,
    )
    .contains("quickPlayPath")
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// Safe mode (vx-health): every mod off for one run, put back afterwards.
pub trait SafeRun: Send + Sync {
    /// what the launch uses instead of the instance's own values
    fn settings(&self, instance: &Value) -> Value;
    fn begin(&self, id: &str) -> VxResult<Value>;
    fn restore(&self, id: &str) -> usize;
}

/// account -> the launcher skin an offline player shows
pub type LookFn = Box<dyn Fn(&Value) -> Value + Send + Sync>;
/// game dir -> the name of an enabled skin-loading mod
pub type SkinModFn = Box<dyn Fn(&std::path::Path) -> Option<String> + Send + Sync>;

/// (instance id, started, exit code, crashed, console) -> the crash history
pub type ExitRecorder =
    Box<dyn Fn(&str, f64, i32, bool, Vec<String>) -> Option<Value> + Send + Sync>;

/// What a Horizon launch runs (vx-horizon's `HorizonPlan`).
pub struct HorizonLaunchPlan {
    pub command: Vec<String>,
    pub cwd: std::path::PathBuf,
    pub stdin: Option<Vec<u8>>,
    pub env: Vec<(String, String)>,
    /// the build's title, for the console
    pub title: String,
}

/// Horizon instances (vx-horizon, phase 9): channel and resource checks, auto-update, the launch plan.
pub trait HorizonLaunch: Send + Sync {
    fn require_prepared(&self, instance: &Value, plain: bool) -> VxResult<()>;
    fn before_launch(&self, instance: &Value, task: &Task, note: &dyn Fn(&str));
    fn plan(
        &self,
        instance: &Value,
        account: &Value,
        game_dir: &Path,
        session: Option<&Value>,
        look: &Value,
    ) -> VxResult<HorizonLaunchPlan>;
    fn exit_hint(&self, code: i32) -> Option<String>;
}

/// (instance id, confirmed) -> health summary, or `launch_blocked`
pub type Gate = Box<dyn Fn(&str, bool) -> VxResult<Value> + Send + Sync>;

pub struct Launcher {
    pub bus: EventBus,
    pub tasks: TaskManager,
    pub instances: Arc<Instances>,
    pub accounts: Arc<Accounts>,
    pub mojang: Arc<Mojang>,
    pub java: Arc<JavaManager>,
    pub sessions: Arc<AccountSessions>,
    pub audit: Option<Arc<AuditLog>>,
    /// set once at start-up (phase 5): loader instances need it to launch
    pub loaders: std::sync::OnceLock<Arc<crate::loaders::Loaders>>,
    /// the compatibility check (vx-health), run before every launch: (instance id, confirmed) -> summary
    pub gate: std::sync::OnceLock<Gate>,
    pub safe: std::sync::OnceLock<Arc<dyn SafeRun>>,
    pub recorder: std::sync::OnceLock<Arc<ExitRecorder>>,
    pub offline_skins: super::skinserver::OfflineSkinServer,
    pub injector: std::sync::OnceLock<super::authlib::AuthlibInjector>,
    /// account -> `{skin, model, cape?}` for an offline player (the skin router's `look`)
    pub look: std::sync::OnceLock<LookFn>,
    /// game dir -> name of an enabled skin-loading mod (vx-content reads the jars)
    pub skin_mod: std::sync::OnceLock<SkinModFn>,
    /// Horizon instances (set once at start-up)
    pub horizon: std::sync::OnceLock<Arc<dyn HorizonLaunch>>,
    games: Mutex<HashMap<String, Arc<GameSession>>>,
}

impl Launcher {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bus: EventBus,
        tasks: TaskManager,
        instances: Arc<Instances>,
        accounts: Arc<Accounts>,
        mojang: Arc<Mojang>,
        java: Arc<JavaManager>,
        sessions: Arc<AccountSessions>,
        audit: Option<Arc<AuditLog>>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|weak: &std::sync::Weak<Self>| {
            let weak = weak.clone();
            let _ = java.in_use.set(Box::new(move |runtime: &Path| {
                weak.upgrade().is_some_and(|l| l.java_in_use(runtime))
            }));
            Self {
                bus,
                tasks,
                instances,
                accounts,
                mojang,
                java,
                sessions,
                audit,
                loaders: Default::default(),
                gate: Default::default(),
                safe: Default::default(),
                recorder: Default::default(),
                offline_skins: Default::default(),
                injector: Default::default(),
                look: Default::default(),
                skin_mod: Default::default(),
                horizon: Default::default(),
                games: Mutex::default(),
            }
        })
    }

    /// True while a game that is preparing or running uses a Java inside this runtime folder.
    pub fn java_in_use(&self, runtime: &Path) -> bool {
        let runtime = vx_core::security::resolve(runtime);
        self.games
            .lock()
            .unwrap()
            .values()
            .filter(|s| ACTIVE.contains(&s.state()))
            .filter_map(|s| s.java())
            .any(|j| vx_core::security::resolve(&j).starts_with(&runtime))
    }

    pub fn state(&self, id: &str) -> &'static str {
        self.games
            .lock()
            .unwrap()
            .get(id)
            .map(|s| s.state())
            .unwrap_or("idle")
    }

    pub fn is_active(&self, id: &str) -> bool {
        ACTIVE.contains(&self.state(id))
    }

    /// Refuses while an install, download or update task holds this instance (its files are not whole yet, and a
    /// launch would stop that work). The same busy lock every instance operation takes.
    pub fn check_not_downloading(tasks: &TaskManager, id: &str, name: &str) -> VxResult<()> {
        tasks.guard_instance(id, name, None, || Ok(()))
    }

    pub fn any_active(&self) -> bool {
        self.games
            .lock()
            .unwrap()
            .values()
            .any(|s| ACTIVE.contains(&s.state()))
    }

    /// True while a Minecraft game this launcher started is running (not just preparing).
    pub fn any_running(&self) -> bool {
        self.games
            .lock()
            .unwrap()
            .values()
            .any(|s| s.state() == "running")
    }

    pub fn launch(
        self: &Arc<Self>,
        id: &str,
        confirmed: bool,
        quick: Option<Map<String, Value>>,
    ) -> VxResult<Value> {
        self.launch_with(id, confirmed, quick, false)
    }

    /// `safe`: start with every mod off and the launcher's own JVM defaults (Python's `launch(.., safe=True)`).
    pub fn launch_with(
        self: &Arc<Self>,
        id: &str,
        confirmed: bool,
        quick: Option<Map<String, Value>>,
        safe: bool,
    ) -> VxResult<Value> {
        let mut instance = self.instances.get(id)?;
        Self::check_not_downloading(&self.tasks, id, instance["name"].as_str().unwrap_or(""))?;
        let horizon = instance["type"] == "horizon";
        if quick.is_some() && horizon {
            return Err(VxError::validation(
                "Horizon starts from its own menu: quick play is for Java Edition instances",
            ));
        }
        let Some(account) = self.accounts.active() else {
            return Err(VxError::new(
                "no_account",
                "Add a player profile on the Accounts page first",
            ));
        };
        if horizon {
            self.sessions.require_owner()?;
            if self.horizon.get().is_none() {
                return Err(VxError::error(
                    "Horizon instances cannot be started by this build yet.",
                ));
            }
        } else if vx_core::bridge::truthy(&account["needs_login"])
            && account["type"] == "microsoft"
            && owner_gate_enabled()
        {
            return Err(VxError::new(
                "sign_in_expired",
                format!(
                    "The sign-in for {} has expired. Sign in again on the Accounts page.",
                    account["name"].as_str().unwrap_or("")
                ),
            ));
        }
        if vx_core::bridge::truthy(&instance["loader"]) && self.loaders.get().is_none() {
            return Err(VxError::error(
                "Instances with a mod loader cannot be started by this build yet.",
            ));
        }
        let mut health = Value::Null;
        if let (Some(gate), false) = (self.gate.get(), safe) {
            // safe mode has no mods to check
            match gate(id, confirmed) {
                Ok(h) => health = h,
                Err(e) if e.code == "launch_blocked" => return Err(e),
                Err(e) => tracing::error!(
                    "Compatibility check failed; launching anyway: {}",
                    e.message
                ), // a broken checker must never stop someone from playing
            }
        }
        if let (true, Some(h)) = (horizon, self.horizon.get()) {
            // after the check, so a stale build reads as a finding with its fix
            h.require_prepared(&instance, safe)?;
        }
        let inst = self.instances.clone();
        let iid = id.to_string();
        let session = GameSession::new(
            id,
            self.bus.clone(),
            Box::new(move |s| inst.record_play(&iid, s)),
        );
        if let Some(rec) = self.recorder.get() {
            let (rec, iid2, started) = (rec.clone(), id.to_string(), session.started());
            *session.on_finish.lock().unwrap() = Some(Box::new(move |code, crashed, lines| {
                rec(&iid2, started, code, crashed, lines)
            }));
        }
        // Under the busy lock: a task that starts on this instance after the check below sees the game as running, and
        // a task that started first makes the launch refuse here.
        let instance_name = instance["name"].as_str().unwrap_or("").to_string();
        self.tasks.guard_instance(id, &instance_name, None, || {
            let mut games = self.games.lock().unwrap();
            if games.get(id).is_some_and(|s| ACTIVE.contains(&s.state())) {
                return Err(VxError::validation(format!(
                    "{} is already running",
                    instance_name
                )));
            }
            games.insert(id.into(), session.clone());
            Ok(())
        })?;
        let safe_run = if safe { self.safe.get().cloned() } else { None };
        if let Some(sr) = &safe_run {
            let (sr2, iid) = (sr.clone(), id.to_string());
            *session.on_end.lock().unwrap() = Some(Box::new(move || {
                sr2.restore(&iid);
            })); // whatever way the run ends
            let patch = sr.settings(&instance);
            for (k, v) in patch.as_object().into_iter().flatten() {
                instance[k] = v.clone()
            }
        }
        if let Some(a) = &self.audit {
            a.record(
                "launch",
                &[
                    ("instance", json!(id)),
                    ("label", instance.get("name").cloned().unwrap_or(json!(""))),
                    ("safe", json!(safe)),
                    ("quick", json!(quick.is_some())),
                ],
            );
        }
        let (me, s2) = (self.clone(), session.clone());
        let name = format!("Launching {}", instance["name"].as_str().unwrap_or(""));
        let task = self.tasks.start(&name, true, move |t| {
            let run = || -> VxResult<()> {
                if let Some(sr) = &safe_run {
                    s2.note(
                        "Safe mode: mods are turned off for this run and come back afterwards",
                        "INFO",
                    );
                    sr.begin(instance["id"].as_str().unwrap_or(""))?;
                }
                me.prepare_and_start(t, &s2, &instance, &account, quick.as_ref())
            };
            // A panic must still end the session: otherwise it stays "preparing" and blocks every later launch.
            let r =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| {
                    Err(VxError::error(
                        "Unexpected error while starting the game. Check the log for details.",
                    ))
                });
            match &r {
                Err(e) if e.code == "cancelled" => s2.abort(),
                Err(e) => s2.fail(&e.message),
                Ok(()) => {}
            }
            r.map(|_| Value::Null)
        });
        session.set_task(&task.id);
        self.bus.emit("game", session.to_value());
        let mut out = session.to_value();
        out["health"] = health;
        Ok(out)
    }

    fn start_horizon(
        &self,
        task: &Task,
        session: &Arc<GameSession>,
        instance: &Value,
        account: &Value,
    ) -> VxResult<()> {
        let h = self.horizon.get().expect("checked in launch");
        let id = instance["id"].as_str().unwrap_or("").to_string();
        let game_dir = self.instances.folder(&id)?;
        h.before_launch(instance, task, &|t| session.note(t, "INFO"));
        let instance = self.instances.get(&id)?;
        session.note("Checking Horizon's resources", "INFO");
        task.update(Some(0.2), Some("Checking resources"), Some("files"));
        let gate = self.sessions.owner_launch(account["id"].as_str())?;
        // the selected account's own, or none: an offline name plays behind the owner
        let secret = gate.session;
        if !gate.offline.is_empty() {
            session.note(&gate.offline, "WARN");
        }
        if let Some(sec) = &secret {
            session
                .secrets
                .lock()
                .unwrap()
                .push(sec["access_token"].as_str().unwrap_or("").to_string());
        }
        // only offline and Ely.by names have one; a session brings its own
        let mut look = self.look.get().map(|f| f(account)).unwrap_or(json!({}));
        if vx_core::bridge::truthy(&look) {
            if let Some(m) = self.skin_mod.get().and_then(|f| f(&game_dir)) {
                look = json!({}); // the mod's skin wins over the launcher's
                session.note(
                    &format!("{m} is installed: its skin is used instead of the launcher's"),
                    "INFO",
                );
            }
        }
        let plan = h.plan(&instance, account, &game_dir, secret.as_ref(), &look)?;
        if vx_core::bridge::truthy(&look) {
            let cape = if vx_core::bridge::truthy(&look["cape"]) {
                " and cape"
            } else {
                ""
            };
            session.note(
                &format!(
                    "Offline skin{cape} handed to Horizon (builds that predate them ignore them)"
                ),
                "INFO",
            );
        }
        task.check_cancelled()?;
        let online = plan.stdin.is_some();
        let tail = if online {
            ""
        } else {
            " (offline: online-mode servers will refuse this player)"
        };
        session.note(
            &format!(
                "Starting {} as {}{tail}",
                plan.title,
                account["name"].as_str().unwrap_or("")
            ),
            "INFO",
        );
        tracing::info!("Launching {id}: {}", redact(&plan.command));
        let hint = self.horizon.get().unwrap().clone();
        *session.exit_hint.lock().unwrap() = Some(Box::new(move |c| hint.exit_hint(c)));
        task.check_cancelled()?;
        task.update(Some(1.0), Some("Starting"), Some("start"));
        session.attach(&plan.command, &plan.cwd, plan.stdin, &plan.env)
    }

    fn prepare_and_start(
        &self,
        task: &Task,
        session: &Arc<GameSession>,
        instance: &Value,
        account: &Value,
        quick: Option<&Map<String, Value>>,
    ) -> VxResult<()> {
        if instance["type"] == "horizon" {
            return self.start_horizon(task, session, instance, account);
        }
        let version = instance["mc_version"].as_str().unwrap_or("").to_string();
        let id = instance["id"].as_str().unwrap_or("");
        let game_dir = self.instances.folder(id)?;
        session.note(&format!("Preparing Minecraft {version}"), "INFO");
        task.update(Some(0.0), Some("Reading version data"), Some("files"));
        let meta = self.mojang.meta(&version)?;
        if quick.is_some() && !quick_play_supported(&meta) {
            return Err(VxError::validation(
                "Quick play needs Minecraft 1.20 or newer. Start this instance normally instead.",
            ));
        }
        let loader = instance["loader"].as_str().unwrap_or("");
        let mut java = String::new();
        let mut meta = meta;
        if !loader.is_empty() {
            java = self.java_for(instance, &meta, task, (0.0, 0.1), Some(session))?;
            session.note(
                &format!(
                    "Preparing {} {}",
                    capitalize(loader),
                    instance["loader_version"].as_str().unwrap_or("")
                ),
                "INFO",
            );
            let loaders = self.loaders.get().expect("checked in launch");
            meta = loaders.prepare(instance, &meta, &java, task, (0.1, 0.4))?;
        }
        task.update(None, None, Some("files"));
        // A loader's own steps use 0..0.4 of the bar, so its files take the rest of it; vanilla files use 0..0.8.
        let files_span = if loader.is_empty() {
            (0.0, 0.8)
        } else {
            (0.4, 0.95)
        };
        let (libs, log_item, log_arg) =
            self.mojang
                .install_in(&meta, &game_dir, Some(task), false, files_span)?;
        task.check_cancelled()?;
        if loader.is_empty() {
            java = self.java_for(instance, &meta, task, (0.8, 1.0), Some(session))?;
        }
        task.check_cancelled()?;
        task.update(Some(1.0), Some("Checking your sign-in"), Some("command"));
        let identity = self.sessions.game_auth(account)?;
        let token = identity["token"].as_str().unwrap_or("").to_string();
        let online = vx_core::bridge::truthy(&identity["online"]);
        if online {
            session.secrets.lock().unwrap().push(token.clone());
        } else if account["type"] == "microsoft" || account["type"] == "elyby" {
            session.note("Could not renew the sign-in, starting without it: online-mode servers will refuse this player", "WARN");
        }
        let mut agents: Vec<String> = vec![];
        if vx_core::bridge::truthy(&identity["injector"]) && online {
            task.update(
                Some(1.0),
                Some("Preparing Ely.by sign-in support"),
                Some("command"),
            );
            let inj = self.injector.get().ok_or_else(|| {
                VxError::error("Ely.by sign-in support is not available in this build")
            })?;
            agents.push(super::authlib::AuthlibInjector::agent_arg(
                &inj.ensure(Some(task), (1.0, 1.0))?,
                super::authlib::API_ROOT,
            )?);
            session.note(
                "Signed in with Ely.by: skins and servers use your Ely.by account",
                "INFO",
            );
        } else if !online && account["type"] == "offline" {
            // The launcher's skin for an offline player; a skin-loading mod in the instance takes priority.
            let look = self
                .look
                .get()
                .map(|f| f(account))
                .filter(vx_core::bridge::truthy)
                .filter(|_| self.injector.get().is_some());
            if let Some(look) = look {
                if let Some(m) = self.skin_mod.get().and_then(|f| f(&game_dir)) {
                    session.note(
                        &format!("{m} is installed: its skin is used instead of the launcher's"),
                        "INFO",
                    );
                } else {
                    let r = (|| -> VxResult<String> {
                        let jar = self
                            .injector
                            .get()
                            .unwrap()
                            .ensure(Some(task), (1.0, 1.0))?;
                        let s = |k: &str| look[k].as_str().unwrap_or("").to_string();
                        let root = self
                            .offline_skins
                            .register(
                                account["uuid"].as_str().unwrap_or(""),
                                account["name"].as_str().unwrap_or(""),
                                &s("skin"),
                                &s("model"),
                                &s("cape"),
                            )
                            .map_err(|e| VxError::error(e.to_string()))?;
                        super::authlib::AuthlibInjector::agent_arg(&jar, &root)
                    })();
                    match r {
                        Ok(a) => {
                            agents.push(a);
                            session.note(
                                if look["cape"].as_str().is_some_and(|c| !c.is_empty()) {
                                    "Launcher skin and cape applied to this offline player"
                                } else {
                                    "Launcher skin applied to this offline player"
                                },
                                "INFO",
                            );
                        }
                        Err(e) => session.note(
                            &format!("Could not apply the launcher skin: {}", e.message),
                            "WARN",
                        ),
                    }
                }
            }
        }
        let n = |k: &str, d: i64| instance.get(k).and_then(Value::as_i64).unwrap_or(d);
        let plan = LaunchPlan {
            meta: meta.clone(),
            java: java.clone(),
            account: identity,
            game_dir: game_dir.clone(),
            natives_dir: self.mojang.natives_dir(&version)?,
            classpath: libs.classpath,
            client_jar: self.mojang.client_jar(&version)?,
            assets_root: self.mojang.assets_dir.clone(),
            log_arg,
            log_config: log_item.map(|i| i.dest),
            memory_mb: n("memory_mb", 4096),
            width: n("width", 0),
            height: n("height", 0),
            jvm_args: instance
                .get("jvm_args")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            libraries_dir: Some(self.mojang.libraries_dir.clone()),
            quick: quick.cloned(),
            agents,
        };
        let command = build_command(&plan, &self.mojang.os)?;
        session.set_java(&java);
        session.note(
            &format!(
                "Starting as {} with {java}",
                account["name"].as_str().unwrap_or("")
            ),
            "INFO",
        );
        tracing::info!("Launching {id}: {}", redact_with(&command, &[token]));
        // Stop pressed during the sign-in or the Ely.by setup must not start the game.
        task.check_cancelled()?;
        task.update(Some(1.0), Some("Starting"), Some("start"));
        session.attach(&command, &game_dir, None, &[])
    }

    pub fn java_for(
        &self,
        instance: &Value,
        meta: &Value,
        task: &Task,
        span: (f64, f64),
        session: Option<&Arc<GameSession>>,
    ) -> VxResult<String> {
        let major = meta["javaVersion"]["majorVersion"]
            .as_i64()
            .filter(|m| *m != 0)
            .unwrap_or(8);
        task.update(None, None, Some("java"));
        if let Some(over) = instance
            .get("java_path")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            let Some(info) = probe(Path::new(over)) else {
                return Err(VxError::error(format!(
                    "The Java set for this instance does not run: {over}"
                )));
            };
            if info["major"] != major {
                let w = format!(
                    "This version expects Java {major}, the instance uses Java {}",
                    info["major"]
                );
                match session {
                    Some(s) => s.note(&w, "WARN"),
                    None => tracing::warn!("{w}"),
                }
            }
            return Ok(over.to_string());
        }
        Ok(self.java.ensure(major, meta, Some(task), span)?["path"]
            .as_str()
            .unwrap_or("")
            .to_string())
    }

    pub fn stop(&self, id: &str) {
        let Some(s) = self.games.lock().unwrap().get(id).cloned() else {
            return;
        };
        match s.state() {
            "preparing" => {
                if let Some(t) = s.task_id() {
                    let _ = self.tasks.cancel(&t, "");
                }
            }
            "running" => s.stop(),
            _ => {}
        }
    }

    /// Test hook: register a session started elsewhere (a fake game), as `launch` does.
    #[doc(hidden)]
    pub fn adopt_session(&self, id: &str, s: Arc<GameSession>) {
        self.games.lock().unwrap().insert(id.to_string(), s);
    }

    /// The launcher is closing. Cancels the launches still preparing. When `keep_running` is false, also stops
    /// every running game and waits for its exit hooks. When true, running games are left alone: they outlive
    /// the launcher (their own process group, see vx_core::proc::spawn_flags).
    pub fn shutdown(&self, keep_running: bool) {
        let all: Vec<Arc<GameSession>> = self
            .games
            .lock()
            .unwrap()
            .values()
            .filter(|s| ACTIVE.contains(&s.state()))
            .cloned()
            .collect();
        let running: Vec<Arc<GameSession>> = if keep_running {
            let kept = all.iter().filter(|s| s.state() == "running").count();
            if kept > 0 {
                tracing::info!("{kept} game(s) keep running after the launcher closes");
            }
            all.iter()
                .filter(|s| s.state() != "running")
                .cloned()
                .collect()
        } else {
            all
        };
        for s in &running {
            self.stop(&s.instance_id);
        }
        let deadline = std::time::Instant::now() + STOP_ALL_WAIT;
        for s in &running {
            if !s.wait_ended(deadline.saturating_duration_since(std::time::Instant::now())) {
                tracing::warn!("{} did not stop in time", s.instance_id);
            }
        }
    }

    pub fn console(&self, id: &str, after: u64) -> Vec<Value> {
        self.games
            .lock()
            .unwrap()
            .get(id)
            .map(|s| s.lines(after))
            .unwrap_or_default()
    }

    pub fn export_console(&self, id: &str) -> VxResult<String> {
        let Some(s) = self.games.lock().unwrap().get(id).cloned() else {
            return Err(VxError::not_found(
                "There is no console output to export yet",
            ));
        };
        let folder = self.instances.folder(id)?.join("logs");
        let now = std::time::SystemTime::now();
        let stamp = {
            let d = vx_core_time(now);
            format!(
                "{:04}{:02}{:02}-{:02}{:02}{:02}",
                d.0, d.1, d.2, d.3, d.4, d.5
            )
        };
        let path = folder.join(format!("vortexmc-console-{stamp}.log"));
        let names: Vec<String> = self.accounts.list()["accounts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["name"].as_str().map(String::from))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let text = vx_core::security::redact_text(&s.texts().join("\n"), &refs);
        std::fs::create_dir_all(&folder)
            .and_then(|_| std::fs::write(&path, text + "\n"))
            .map_err(|e| VxError::fs(format!("Could not save the log: {e}")))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

/// Local time parts (y, m, d, H, M, S) for file names, like time.strftime.
fn vx_core_time(_t: std::time::SystemTime) -> (i32, u8, u8, u8, u8, u8) {
    let d = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    (
        d.year(),
        u8::from(d.month()),
        d.day(),
        d.hour(),
        d.minute(),
        d.second(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use vx_core::events::EventBus;

    #[test]
    fn launch_is_refused_while_the_instance_is_downloading() {
        let tasks = TaskManager::new(EventBus::new());
        let (tx, rx) = mpsc::channel::<()>();
        let task = tasks
            .try_start_instance(
                "abc".into(),
                "Demo",
                "Updating mods in Demo",
                true,
                None,
                move |_| {
                    let _ = rx.recv();
                    Ok(Value::Null)
                },
            )
            .unwrap();
        let err = Launcher::check_not_downloading(&tasks, "abc", "Demo").unwrap_err();
        assert_eq!(err.code, "instance_busy");
        assert_eq!(
            err.message,
            "Demo is already running for this instance: Updating mods in Demo. Wait for it to finish."
        );
        // another instance is not held up
        assert!(Launcher::check_not_downloading(&tasks, "other", "Other").is_ok());
        // once the work ends the instance can start again
        tx.send(()).unwrap();
        for _ in 0..500 {
            if task.finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(Launcher::check_not_downloading(&tasks, "abc", "Demo").is_ok());
    }
}
