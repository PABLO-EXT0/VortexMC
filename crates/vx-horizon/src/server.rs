//! A Horizon dedicated server, driven through `horizon-server` (horizon_server.py, a stable upstream API). Its
//! supervisor keeps the server up on its own, so it outlives the launcher.
//!
//! The launcher keeps its own view of the server. `ServerState` follows upstream's phase, and the operation the
//! launcher is running (`Pending`) decides what an upstream "stopped" means while a start or a stop is in flight.

use crate::runtime::{setup_err, Horizon};
use crate::server_net;
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;
use vx_core::fsutil::{read_json, write_json};
use vx_core::{VxError, VxResult};

static WORLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9 _-]{1,48}$").unwrap());
pub const QUICK: Duration = Duration::from_secs(30);
/// `start` waits for the game; upstream's own update timeout is 300 s
pub const START: Duration = Duration::from_secs(330);
/// The launcher's record of the server's settings, written by `setup`. The offline warning reads it.
pub const RECORD: &str = "vortexmc-server.json";
pub const BUSY: &str = "The Horizon server is busy. Wait for the current step to finish.";

/// What the Horizon page shows for the dedicated server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerState {
    Stopped,
    Starting,
    Running,
    Stopping,
    /// It was up or starting, and stopped without the launcher asking.
    Crashed,
}

impl ServerState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Crashed => "crashed",
        }
    }
}

/// An operation the launcher is running on the server right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    Starting,
    Stopping,
}

/// Maps upstream's phase to the launcher's state. `prev` is the state last shown and `pending` the operation the
/// launcher is running. An upstream "stopped" that nobody asked for, after the server was up or starting, is a crash.
pub fn map_state(prev: ServerState, upstream: &str, pending: Option<Pending>) -> ServerState {
    match upstream.trim().to_ascii_lowercase().as_str() {
        "running" | "online" => ServerState::Running,
        "starting" => ServerState::Starting,
        "stopping" => ServerState::Stopping,
        _ => match pending {
            Some(Pending::Starting) => ServerState::Starting,
            Some(Pending::Stopping) => ServerState::Stopping,
            None => match prev {
                ServerState::Running | ServerState::Starting | ServerState::Crashed => {
                    ServerState::Crashed
                }
                ServerState::Stopping | ServerState::Stopped => ServerState::Stopped,
            },
        },
    }
}

/// A configured server keeps its world: `init` would create a new one, so a different name is refused.
fn world_changed(configured: bool, recorded: Option<&str>, world: &str) -> bool {
    configured && recorded.is_some_and(|r| r != world)
}

/// Whether a server in `state`, with `pending` running, counts as up for the page and for close.
fn is_up(state: ServerState, pending: Option<Pending>) -> bool {
    pending.is_some()
        || matches!(
            state,
            ServerState::Running | ServerState::Starting | ServerState::Stopping
        )
}

pub struct HorizonServer {
    pub folder: PathBuf,
    pub horizon: Arc<Horizon>,
    /// the state last shown; `status` and each operation move it
    state: Mutex<ServerState>,
    pending: Mutex<Option<Pending>>,
    /// one operation at a time: setup, start, stop and console commands
    ops: Mutex<()>,
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl HorizonServer {
    pub fn new(folder: PathBuf, horizon: Arc<Horizon>) -> Self {
        Self {
            folder,
            horizon,
            state: Mutex::new(ServerState::Stopped),
            pending: Mutex::new(None),
            ops: Mutex::new(()),
        }
    }

    /// Whether the server was up the last time the launcher looked, without asking upstream (never spawns a process).
    pub fn last_known_running(&self) -> bool {
        let pending = *self.pending.lock().unwrap();
        let shown = *self.state.lock().unwrap();
        is_up(shown, pending)
    }

    fn operation(&self) -> VxResult<MutexGuard<'_, ()>> {
        self.ops.try_lock().map_err(|_| VxError::validation(BUSY))
    }

    /// The server's binary and build for `build_id`. Empty means the newest build (used by setup only).
    fn program_for(&self, build_id: &str) -> VxResult<(PathBuf, Value)> {
        let build = if build_id.is_empty() {
            self.horizon.build("")?
        } else {
            self.horizon.build(build_id).map_err(|_| {
                setup_err("This server's Horizon build was removed. Set the server up again.")
            })?
        };
        let program = self
            .horizon
            .program(build["id"].as_str().unwrap_or(""), "horizon-server")?;
        if !program.is_file() {
            return Err(setup_err("This Horizon build has no dedicated server"));
        }
        Ok((program, build))
    }

    /// The build the server was set up with. Servers set up before the record held a build use the newest build.
    pub fn recorded_build(&self) -> Option<String> {
        self.record()["build"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(String::from)
    }

    /// The build every operation except setup runs: the one recorded at setup.
    fn program(&self) -> VxResult<(PathBuf, Value)> {
        self.program_for(&self.recorded_build().unwrap_or_default())
    }

    fn run(&self, args: &[&str], timeout: Duration) -> VxResult<Out> {
        let (program, _) = self.program()?;
        self.run_with(&program, args, timeout)
    }

    fn run_with(&self, program: &Path, args: &[&str], timeout: Duration) -> VxResult<Out> {
        std::fs::create_dir_all(&self.folder).map_err(|e| crate::fs_err(&e, &self.folder))?;
        let mut argv = vec![
            program.to_string_lossy().into_owned(),
            "--dir".into(),
            self.folder.to_string_lossy().into_owned(),
        ];
        argv.extend(args.iter().map(|a| a.to_string()));
        let ran =
            crate::run_capture(&argv, std::path::Path::new("."), timeout, None).map_err(|e| {
                if e.contains("timed out") {
                    VxError::error(format!("horizon-server {} did not finish in time", args[0]))
                } else {
                    VxError::error(format!("Could not run horizon-server: {e}"))
                }
            })?;
        Ok(Out {
            code: ran.code,
            stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&ran.stderr).into_owned(),
        })
    }

    fn must(&self, args: &[&str], timeout: Duration) -> VxResult<String> {
        let (program, _) = self.program()?;
        self.must_with(&program, args, timeout)
    }

    fn must_with(&self, program: &Path, args: &[&str], timeout: Duration) -> VxResult<String> {
        let res = self.run_with(program, args, timeout)?;
        if res.code != 0 {
            let text = if res.stderr.is_empty() {
                &res.stdout
            } else {
                &res.stderr
            };
            let last = text.trim().lines().last().map(String::from);
            return Err(VxError::error(
                last.unwrap_or_else(|| format!("horizon-server {} failed", args[0])),
            ));
        }
        Ok(res.stdout)
    }

    /// Runs one start or stop. The pending operation is visible to `status` while it runs, and the state settles when
    /// it ends: a start that failed is stopped, a stop that finished is stopped.
    fn operate(&self, pending: Pending, args: &[&str], timeout: Duration) -> VxResult<()> {
        let _op = self.operation()?;
        *self.pending.lock().unwrap() = Some(pending);
        let result = self.must(args, timeout);
        *self.pending.lock().unwrap() = None;
        let settled = match (pending, &result) {
            (Pending::Starting, Ok(_)) => ServerState::Starting,
            (Pending::Starting, Err(_)) => ServerState::Stopped,
            (Pending::Stopping, Ok(_)) => ServerState::Stopped,
            // a failed stop leaves the state as it was: the server may still be up
            (Pending::Stopping, Err(_)) => *self.state.lock().unwrap(),
        };
        *self.state.lock().unwrap() = settled;
        result.map(|_| ())
    }

    pub fn configured(&self) -> bool {
        self.folder.join("server.toml").is_file()
    }

    /// The launcher's record of the server, if `setup` wrote one.
    fn record(&self) -> Value {
        read_json(&self.folder.join(RECORD)).unwrap_or(Value::Null)
    }

    /// The server's state for the page. Upstream is asked; when it cannot answer, the last state stays.
    pub fn status(&self) -> VxResult<Value> {
        let record = self.record();
        let mut out = json!({
            "available": false, "configured": self.configured(), "phase": "stopped", "tps": null,
            "state": ServerState::Stopped.as_str(), "running": false,
            "offline": record["offline"] == true, "port": record["port"], "world": record["world"],
            "join": Value::Null,
        });
        if let Some(port) = record["port"].as_u64().and_then(|p| u16::try_from(p).ok()) {
            out["join"] = server_net::join_address(port);
        }
        match self.program() {
            Err(e) if e.code == "horizon_setup" => return Ok(out),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        out["available"] = json!(true);
        if out["configured"] != true {
            return Ok(out);
        }
        let pending = *self.pending.lock().unwrap();
        let mut phase = "stopped".to_string();
        let mut tps = Value::Null;
        let res = self.run(&["status", "--json"], QUICK);
        let answered = matches!(&res, Ok(r) if r.code == 0);
        if let Ok(res) = &res {
            let data: Value = if res.code == 0 {
                serde_json::from_str(&res.stdout).unwrap_or(json!({}))
            } else {
                json!({})
            };
            if data.is_object() {
                if vx_core::bridge::truthy(&data["phase"]) {
                    phase = crate::pystr(&data["phase"]);
                }
                if data["game"].is_object() {
                    tps = data["game"].get("tps").cloned().unwrap_or(Value::Null);
                }
            }
        }
        let state = {
            let mut shown = self.state.lock().unwrap();
            if answered {
                *shown = map_state(*shown, &phase, pending);
            }
            *shown
        };
        out["phase"] = json!(phase);
        out["tps"] = tps;
        out["state"] = json!(state.as_str());
        out["running"] = json!(matches!(
            state,
            ServerState::Running | ServerState::Starting | ServerState::Stopping
        ));
        Ok(out)
    }

    pub fn setup(&self, eula: bool, world: &str, port: i64, offline: bool) -> VxResult<Value> {
        if !eula {
            return Err(VxError::validation("Agree to the Minecraft EULA first"));
        }
        if !WORLD.is_match(world) {
            return Err(VxError::validation(
                "World names are letters, digits, spaces, _ or -",
            ));
        }
        let _op = self.operation()?;
        if self.status()?["running"] == true {
            return Err(VxError::validation(
                "Stop the Horizon server before changing it",
            ));
        }
        let (program, build) = self.program_for("")?;
        if build["prepared"] != true {
            return Err(setup_err("Prepare Horizon's resources first"));
        }
        let port_u16 = u16::try_from(port)
            .map_err(|_| VxError::validation("The port must be between 1 and 65535"))?;
        if !server_net::port_free(port_u16) {
            return Err(VxError::validation(format!(
                "Port {port} is already in use by another program"
            )));
        }
        let configured = self.configured();
        let recorded = self.record()["world"].as_str().map(String::from);
        if world_changed(configured, recorded.as_deref(), world) {
            return Err(VxError::validation(
                "The world of a configured server cannot be changed here",
            ));
        }
        if configured {
            // `init --yes` would rewrite server.toml, so a configured server only gets its port and offline setting set
            let port_set = format!("server.port={port}");
            self.must_with(&program, &["config", "set", &port_set], QUICK)?;
            let offline_set = format!("server.offline={offline}");
            self.must_with(&program, &["config", "set", &offline_set], QUICK)?;
        } else {
            let port_text = port.to_string();
            let mut args = vec![
                "init", "--eula", "--yes", "--world", world, "--port", &port_text,
            ];
            if offline {
                args.push("--offline");
            }
            self.must_with(&program, &args, QUICK)?;
        }
        let res = format!(
            "engine.resources={}",
            self.horizon
                .prepared_dir(build["id"].as_str().unwrap_or(""))?
                .to_string_lossy()
        );
        self.must_with(&program, &["config", "set", &res], QUICK)?;
        let record =
            json!({"offline": offline, "port": port, "world": world, "build": build["id"]});
        write_json(&self.folder.join(RECORD), &record, false)?;
        drop(_op);
        self.status()
    }

    pub fn start(&self) -> VxResult<()> {
        let (_, build) = self.program()?;
        if build["prepared"] != true {
            return Err(setup_err("Prepare Horizon's resources first"));
        }
        self.operate(Pending::Starting, &["start"], START)
    }

    pub fn stop(&self) -> VxResult<()> {
        self.operate(Pending::Stopping, &["stop"], START)
    }

    pub fn logs(&self) -> VxResult<Vec<String>> {
        Ok(vx_content::textconfig::splitlines(
            &self.run(&["logs", "-n", "200"], QUICK)?.stdout,
            false,
        ))
    }

    pub fn command(&self, text: &str) -> VxResult<String> {
        let body = text.trim().trim_start_matches('/').trim();
        if body.is_empty() {
            return Err(VxError::validation("Type a command"));
        }
        let _op = self.operation()?;
        self.must(&["cmd", "--", body], QUICK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_phases_map_to_the_page_states() {
        use ServerState::*;
        assert_eq!(map_state(Stopped, "running", None), Running);
        assert_eq!(map_state(Stopped, " Starting ", None), Starting);
        assert_eq!(map_state(Running, "stopping", None), Stopping);
        assert_eq!(map_state(Running, "online", None), Running);
    }

    #[test]
    fn a_start_or_stop_in_flight_shows_as_such_while_upstream_is_still_stopped() {
        use ServerState::*;
        assert_eq!(
            map_state(Stopped, "stopped", Some(Pending::Starting)),
            Starting
        );
        assert_eq!(map_state(Stopped, "", Some(Pending::Stopping)), Stopping);
        assert_eq!(
            map_state(Running, "stopped", Some(Pending::Stopping)),
            Stopping
        );
    }

    #[test]
    fn a_stop_nobody_asked_for_is_a_crash_and_a_clean_stop_is_not() {
        use ServerState::*;
        assert_eq!(map_state(Running, "stopped", None), Crashed);
        assert_eq!(map_state(Starting, "stopped", None), Crashed);
        assert_eq!(map_state(Crashed, "stopped", None), Crashed);
        assert_eq!(map_state(Stopping, "stopped", None), Stopped);
        assert_eq!(map_state(Stopped, "stopped", None), Stopped);
    }

    #[test]
    fn a_server_counts_as_up_only_while_running_starting_stopping_or_pending() {
        use ServerState::*;
        assert!(is_up(Running, None));
        assert!(is_up(Starting, None));
        assert!(is_up(Stopping, None));
        assert!(is_up(Stopped, Some(Pending::Starting)));
        assert!(is_up(Stopped, Some(Pending::Stopping)));
        assert!(!is_up(Stopped, None));
        assert!(!is_up(Crashed, None));
    }

    #[test]
    fn a_crash_clears_when_the_server_runs_again() {
        assert_eq!(
            map_state(ServerState::Crashed, "running", None),
            ServerState::Running
        );
    }

    #[test]
    fn a_configured_server_keeps_its_world() {
        assert!(!world_changed(false, Some("old"), "new"));
        assert!(!world_changed(true, None, "new"));
        assert!(!world_changed(true, Some("same"), "same"));
        assert!(world_changed(true, Some("old"), "new"));
    }

    #[test]
    fn world_names_are_plain_text() {
        assert!(WORLD.is_match("My World_2"));
        assert!(!WORLD.is_match("../world"));
        assert!(!WORLD.is_match(""));
    }
}
