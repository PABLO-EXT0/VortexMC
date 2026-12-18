//! One server process: spawning it, reading its output into the console, watching for its exit, and the state the UI
//! reads. Spawning follows vx-game's gameproc: one pipe for stdout and stderr, its own process group, and no console
//! window on Windows (vx_core::proc::spawn_flags).

use super::console::{Console, Entry};
use super::logs::{self, Event};
use super::{Plan, State, Status};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, PipeReader, Write};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use vx_core::{VxError, VxResult};
use vx_game::launch::logparse::LogParser;

const WATCH_EVERY: Duration = Duration::from_millis(100);

struct Inner {
    state: State,
    started: f64,
    pid: u32,
    players: BTreeSet<String>,
    console: Console,
    stop_requested: bool,
    exit_code: Option<i32>,
}

pub struct Session {
    inner: Mutex<Inner>,
    changed: Condvar,
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
}

fn start_err(e: std::io::Error) -> VxError {
    VxError::error(format!("Could not start the server: {e}"))
}

fn not_accepting() -> VxError {
    VxError::error("The server is not accepting commands")
}

impl Session {
    /// Starts the process and its two threads (output reader, exit watcher). Returns at once, in the Starting state.
    pub fn spawn(plan: &Plan) -> VxResult<Arc<Self>> {
        let (reader, writer) = std::io::pipe().map_err(start_err)?;
        let writer2 = writer.try_clone().map_err(start_err)?;
        let mut cmd = Command::new(&plan.program);
        cmd.args(&plan.args)
            .current_dir(&plan.dir)
            .stdin(Stdio::piped())
            .stdout(writer)
            .stderr(writer2)
            .env_clear()
            .envs(vx_core::proc::child_env());
        vx_core::proc::spawn_flags(&mut cmd);
        let spawned = cmd.spawn();
        drop(cmd); // closes our copies of the pipe's write end, so the reader sees the end when the server exits
        let mut child = spawned.map_err(start_err)?;
        let stdin = child.stdin.take();
        let session = Arc::new(Self {
            inner: Mutex::new(Inner {
                state: State::Starting,
                started: vx_core::now(),
                pid: child.id(),
                players: BTreeSet::new(),
                console: Console::default(),
                stop_requested: false,
                exit_code: None,
            }),
            changed: Condvar::new(),
            child: Mutex::new(Some(child)),
            stdin: Mutex::new(stdin),
        });
        session.note("Starting the server", "INFO");
        let me = session.clone();
        std::thread::spawn(move || me.read_output(reader));
        let me = session.clone();
        std::thread::spawn(move || me.watch_exit());
        Ok(session)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn read_output(self: Arc<Self>, reader: PipeReader) {
        let mut parser = LogParser::default();
        let mut reader = BufReader::new(reader);
        let mut buf = Vec::new();
        while reader
            .read_until(b'\n', &mut buf)
            .map(|n| n > 0)
            .unwrap_or(false)
        {
            for line in parser.feed(&String::from_utf8_lossy(&buf)) {
                self.accept(&line.level, &line.text);
            }
            buf.clear();
        }
    }

    /// One line of output: into the console, and into the state when it is an event the launcher tracks.
    fn accept(&self, level: &str, text: &str) {
        let mut inner = self.lock();
        inner.console.push(level, text);
        match logs::parse(text) {
            Some(Event::Ready) if inner.state == State::Starting => {
                inner.state = State::Running;
                self.changed.notify_all();
            }
            Some(Event::Joined(name)) => {
                inner.players.insert(name);
            }
            Some(Event::Left(name)) => {
                inner.players.remove(&name);
            }
            _ => {}
        }
    }

    fn watch_exit(self: Arc<Self>) {
        let code = loop {
            let status: Option<ExitStatus> = {
                let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
                child.as_mut().and_then(|c| c.try_wait().ok().flatten())
            };
            if let Some(status) = status {
                break exit_code(status);
            }
            std::thread::sleep(WATCH_EVERY);
        };
        {
            let mut inner = self.lock();
            // a stop we asked for is a clean stop; so is a clean exit after the server was up. Anything else is a crash.
            let crashed = !inner.stop_requested && (code != 0 || inner.state == State::Starting);
            inner.exit_code = Some(code);
            inner.players.clear();
            inner.state = if crashed {
                State::Crashed
            } else {
                State::Stopped
            };
            inner.console.push(
                if crashed { "ERROR" } else { "INFO" },
                &format!("[VortexMC] The server exited with code {code}"),
            );
        }
        *self.stdin.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.changed.notify_all();
    }

    /// A launcher message in the console.
    pub fn note(&self, text: &str, level: &str) {
        self.lock()
            .console
            .push(level, &format!("[VortexMC] {text}"));
    }

    pub fn is_live(&self) -> bool {
        self.lock().state.is_live()
    }

    pub fn status(&self) -> Status {
        let inner = self.lock();
        let live = inner.state.is_live();
        Status {
            state: inner.state,
            pid: live.then_some(inner.pid),
            started: live.then_some(inner.started),
            players: inner.players.iter().cloned().collect(),
            exit_code: inner.exit_code,
        }
    }

    /// Console lines after `after`, and the sequence number of the newest line.
    pub fn console(&self, after: u64) -> (Vec<Entry>, u64) {
        let inner = self.lock();
        (inner.console.since(after), inner.console.last_seq())
    }

    fn write_line(&self, line: &str) -> VxResult<()> {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        let pipe = stdin.as_mut().ok_or_else(not_accepting)?;
        writeln!(pipe, "{line}")
            .and_then(|()| pipe.flush())
            .map_err(|_| not_accepting())
    }

    /// Asks the server to stop: "stop" on its console. Returns false when it is not running.
    pub fn request_stop(&self) -> bool {
        let first = {
            let mut inner = self.lock();
            if !inner.state.is_live() {
                return false;
            }
            let first = !inner.stop_requested;
            inner.stop_requested = true;
            inner.state = State::Stopping;
            if first {
                inner.console.push("INFO", "[VortexMC] Stopping the server");
            }
            first
        };
        if first {
            // a server that already died cannot take the command; the exit watcher settles the state either way
            let _ = self.write_line("stop");
        }
        true
    }

    /// Kills the process and its group now. The exit watcher then settles the state.
    pub fn kill(&self) {
        {
            let mut inner = self.lock();
            inner.stop_requested = true;
            if inner.state.is_live() {
                inner.state = State::Stopping;
            }
        }
        let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = child.as_mut() {
            // checked under the lock the exit watcher reaps under, so the pid cannot belong to someone else
            if matches!(c.try_wait(), Ok(None)) {
                vx_core::proc::kill_tree(c);
            }
        }
    }

    /// A command line for the server's console. "stop" is the same as asking the server to stop.
    pub fn command(&self, line: &str) -> VxResult<()> {
        if !self.is_live() {
            return Err(not_accepting());
        }
        if line.trim().eq_ignore_ascii_case("stop") {
            self.request_stop();
            return Ok(());
        }
        self.write_line(line)
    }

    /// Waits until the server is stopped or crashed. False when `timeout` passed first.
    pub fn wait_ended(&self, timeout: Duration) -> bool {
        let inner = self.lock();
        let (inner, _) = self
            .changed
            .wait_timeout_while(inner, timeout, |i| i.state.is_live())
            .unwrap_or_else(|e| e.into_inner());
        !inner.state.is_live()
    }
}

/// The exit code, as Python's Popen gives it: a signal is the negative signal number.
fn exit_code(s: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = s.signal() {
            return -sig;
        }
    }
    s.code().unwrap_or(-1)
}
