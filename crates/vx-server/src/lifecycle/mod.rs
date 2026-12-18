//! Running hosted servers: start, stop, kill, the console and the player list. A server runs as its own process
//! (`java -jar server.jar nogui` in its folder). Servers run under one supervisor; `Supervisor::shared()` is the one the
//! app uses, and `is_running` (what delete and settings changes ask) reads it.

mod console;
mod logs;
mod net;
mod session;

pub use console::Entry;
pub use net::{join_address, port_free};

use crate::eula;
use crate::manifest::ServerManifest;
use crate::store::{ServerStore, JAR};
use serde_json::{json, Value};
use session::Session;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use vx_core::{VxError, VxResult};

/// How long a server gets to save and stop after "stop" before it is killed.
pub const STOP_GRACE: Duration = Duration::from_secs(30);
/// How long a kill is given to take effect before the call returns anyway.
const KILL_WAIT: Duration = Duration::from_secs(5);
/// The starting heap is this big at most (a larger -Xms only slows the first start).
const XMS_CAP_MB: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Stopped => "stopped",
            State::Starting => "starting",
            State::Running => "running",
            State::Stopping => "stopping",
            State::Crashed => "crashed",
        }
    }

    /// A process exists for these states.
    pub fn is_live(self) -> bool {
        matches!(self, State::Starting | State::Running | State::Stopping)
    }
}

/// What to run: a program, its arguments, and the folder it runs in.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
}

/// The command a hosted server runs: Java with the heap from the manifest, the jar in the server's folder.
pub fn java_plan(java: &Path, dir: &Path, m: &ServerManifest) -> Plan {
    Plan {
        program: java.to_path_buf(),
        args: vec![
            format!("-Xms{}M", m.ram_mb.min(XMS_CAP_MB)),
            format!("-Xmx{}M", m.ram_mb),
            "-jar".into(),
            JAR.into(),
            "nogui".into(),
        ],
        dir: dir.to_path_buf(),
    }
}

/// A snapshot of one server's process.
#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: State,
    pub pid: Option<u32>,
    /// Unix seconds when the process started (only while it is live).
    pub started: Option<f64>,
    pub players: Vec<String>,
    pub exit_code: Option<i32>,
}

impl Status {
    pub fn stopped() -> Self {
        Self {
            state: State::Stopped,
            pid: None,
            started: None,
            players: vec![],
            exit_code: None,
        }
    }

    /// The JSON the UI gets: state, uptime in whole seconds (null when not running), players and the port.
    pub fn to_json(&self, server_id: &str, port: u16) -> Value {
        let uptime = self
            .started
            .map(|t| (vx_core::now() - t).max(0.0).round() as i64);
        json!({
            "server_id": server_id,
            "state": self.state.as_str(),
            "uptime": uptime,
            "players": self.players,
            "port": port,
            "pid": self.pid,
            "exit_code": self.exit_code,
        })
    }
}

/// Is the server's process running (or starting, or stopping)? Delete and settings changes refuse while it is.
pub fn is_running(server_id: &str) -> bool {
    Supervisor::shared().is_running(server_id)
}

#[derive(Clone, Default)]
pub struct Supervisor {
    sessions: Arc<Mutex<HashMap<String, Arc<Session>>>>,
}

static SHARED: OnceLock<Supervisor> = OnceLock::new();

impl Supervisor {
    /// The supervisor of the running app. Every handle to it sees the same servers.
    pub fn shared() -> Self {
        SHARED.get_or_init(Self::default).clone()
    }

    fn session(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
    }

    pub fn is_running(&self, id: &str) -> bool {
        self.session(id).is_some_and(|s| s.is_live())
    }

    /// Is any server of this launcher running, starting or stopping?
    pub fn any_running(&self) -> bool {
        self.sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .any(|s| s.is_live())
    }

    /// Checks that the server can start: it exists, is not running, has its jar, accepts the EULA, and its port is
    /// free. Returns the manifest. Nothing is started.
    pub fn check_start(&self, store: &ServerStore, id: &str) -> VxResult<ServerManifest> {
        let m = store.get(id)?;
        if self.is_running(id) {
            return Err(VxError::error("The server is already running"));
        }
        let dir = store.dir(id)?;
        if !dir.join(JAR).is_file() {
            return Err(VxError::error(format!(
                "The server jar for {} is missing. Create the server again.",
                m.name
            )));
        }
        let eula_text = std::fs::read_to_string(dir.join(eula::FILE)).unwrap_or_default();
        if !eula::is_accepted(&eula_text) {
            return Err(VxError::validation(
                "The Minecraft EULA (https://aka.ms/MinecraftEULA) is not accepted for this server, so it cannot start",
            ));
        }
        if !port_free(m.port) {
            return Err(VxError::error(format!(
                "Port {} is already in use. Change the server's port, or close what uses it.",
                m.port
            )));
        }
        Ok(m)
    }

    /// Starts a server. `resolve` gives the command once the checks pass (the Java path is found there, so a missing
    /// runtime is not installed for a server that cannot start anyway).
    pub fn start_with(
        &self,
        store: &ServerStore,
        id: &str,
        resolve: impl FnOnce(&ServerManifest) -> VxResult<Plan>,
    ) -> VxResult<Status> {
        let m = self.check_start(store, id)?;
        let plan = resolve(&m)?;
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        if sessions.get(id).is_some_and(|s| s.is_live()) {
            return Err(VxError::error("The server is already running"));
        }
        let session = Session::spawn(&plan)?;
        let status = session.status();
        sessions.insert(id.to_string(), session);
        Ok(status)
    }

    /// Asks the server to stop ("stop" on its console), waits up to `grace`, then kills it. A server that is not
    /// running is simply stopped.
    pub fn stop(&self, id: &str, grace: Duration) -> Status {
        let Some(s) = self.session(id) else {
            return Status::stopped();
        };
        if s.request_stop() && !s.wait_ended(grace) {
            s.kill();
            s.wait_ended(KILL_WAIT);
        }
        s.status()
    }

    /// Kills the server's process now.
    pub fn kill(&self, id: &str) -> Status {
        let Some(s) = self.session(id) else {
            return Status::stopped();
        };
        if s.is_live() {
            s.kill();
            s.wait_ended(KILL_WAIT);
        }
        s.status()
    }

    /// Stops every running server, for the app closing: all are asked at once, and each gets the same grace.
    pub fn stop_all(&self, grace: Duration) {
        let live: Vec<Arc<Session>> = self
            .sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .filter(|s| s.is_live())
            .cloned()
            .collect();
        for s in &live {
            s.request_stop();
        }
        let deadline = Instant::now() + grace;
        for s in &live {
            if !s.wait_ended(deadline.saturating_duration_since(Instant::now())) {
                s.kill();
            }
        }
        for s in &live {
            s.wait_ended(KILL_WAIT);
        }
    }

    pub fn status(&self, id: &str) -> Status {
        self.session(id)
            .map(|s| s.status())
            .unwrap_or_else(Status::stopped)
    }

    /// Console lines after `after`, and the newest sequence number. A server that never ran has no console.
    pub fn console(&self, id: &str, after: u64) -> (Vec<Entry>, u64) {
        match self.session(id) {
            Some(s) => s.console(after),
            None => (vec![], 0),
        }
    }

    /// Writes one line to the server's console.
    pub fn command(&self, id: &str, line: &str) -> VxResult<()> {
        match self.session(id) {
            Some(s) => s.command(line),
            None => Err(VxError::error("The server is not running")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_java_command_uses_the_manifest_heap() {
        let m = ServerManifest {
            id: "a".into(),
            name: "A".into(),
            kind: crate::kind::ServerKind::Vanilla,
            mc_version: "1.21.4".into(),
            build: String::new(),
            port: 25565,
            ram_mb: 4096,
            offline: false,
            created: 1.0,
            java_major: 21,
        };
        let p = java_plan(Path::new("/jdk/bin/java"), Path::new("/servers/a"), &m);
        assert_eq!(
            p.args,
            ["-Xms1024M", "-Xmx4096M", "-jar", "server.jar", "nogui"]
        );
        let small = ServerManifest { ram_mb: 512, ..m };
        assert_eq!(
            java_plan(Path::new("j"), Path::new("d"), &small).args[0],
            "-Xms512M"
        );
    }

    #[test]
    fn a_stopped_status_has_no_uptime() {
        let v = Status::stopped().to_json("a", 25565);
        assert_eq!(v["state"], "stopped");
        assert!(v["uptime"].is_null());
        assert_eq!(v["port"], 25565);
    }

    #[test]
    fn only_live_states_count_as_running() {
        assert!(State::Starting.is_live());
        assert!(State::Running.is_live());
        assert!(State::Stopping.is_live());
        assert!(!State::Stopped.is_live());
        assert!(!State::Crashed.is_live());
    }
}
