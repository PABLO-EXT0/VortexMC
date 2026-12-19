//! A running game (services/gameproc.py): the process, its console buffer, and `console` / `game` events.

use super::logparse::{Line, LogParser};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use vx_core::events::EventBus;
use vx_core::{VxError, VxResult};

pub const KEEP_LINES: usize = 5000;
pub const MAX_LINE: usize = 8000;
pub const FLUSH_EVERY: Duration = Duration::from_millis(150);
pub const STOP_WAIT: Duration = Duration::from_secs(6);

type Hook = Box<dyn FnOnce() + Send>;
/// (exit code, crashed, console) -> the crash's plain-language reason, when there is one
type Finish = Box<dyn FnOnce(i32, bool, Vec<String>) -> Option<Value> + Send>;
type ExitFn = Box<dyn FnOnce(f64) + Send>;
/// exit code -> a readable reason (Horizon sets one)
pub type ExitHint = Box<dyn Fn(i32) -> Option<String> + Send>;

/// One console line. Kept as plain fields; it becomes JSON only where it is sent to the UI or read back.
#[derive(Clone)]
struct ConsoleLine {
    seq: u64,
    level: String,
    text: String,
}

impl ConsoleLine {
    fn to_json(&self) -> Value {
        json!({"seq": self.seq, "level": self.level, "text": self.text})
    }
}

struct St {
    state: &'static str,
    exit_code: Option<i32>,
    /// `{line, kind, fix?}` for a crash the rules recognise
    reason: Option<Value>,
    task_id: Option<String>,
    started: f64,
    pid: Option<u32>,
    lines: VecDeque<ConsoleLine>,
    pending: Vec<ConsoleLine>,
    seq: u64,
    stop_requested: bool,
}

pub struct GameSession {
    pub instance_id: String,
    bus: EventBus,
    st: Mutex<St>,
    child: Mutex<Option<Child>>,
    ended: (Mutex<bool>, Condvar),
    pub secrets: Mutex<Vec<String>>,
    on_exit: Mutex<Option<ExitFn>>,
    pub on_finish: Mutex<Option<Finish>>,
    pub on_end: Mutex<Option<Hook>>,
    pub exit_hint: Mutex<Option<ExitHint>>,
    /// The Java this game runs on, once known: a runtime folder that holds it cannot be removed or reinstalled.
    java: Mutex<Option<PathBuf>>,
}

impl GameSession {
    pub fn new(instance_id: &str, bus: EventBus, on_exit: ExitFn) -> Arc<Self> {
        Arc::new(Self {
            instance_id: instance_id.into(),
            bus,
            st: Mutex::new(St {
                state: "preparing",
                exit_code: None,
                reason: None,
                task_id: None,
                started: vx_core::now(),
                pid: None,
                lines: VecDeque::new(),
                pending: vec![],
                seq: 0,
                stop_requested: false,
            }),
            child: Mutex::new(None),
            ended: (Mutex::new(false), Condvar::new()),
            secrets: Mutex::default(),
            on_exit: Mutex::new(Some(on_exit)),
            on_finish: Mutex::default(),
            on_end: Mutex::default(),
            exit_hint: Mutex::default(),
            java: Mutex::default(),
        })
    }

    pub fn state(&self) -> &'static str {
        self.st.lock().unwrap().state
    }

    pub fn set_java(&self, path: &str) {
        *self.java.lock().unwrap() = Some(PathBuf::from(path));
    }

    pub fn java(&self) -> Option<PathBuf> {
        self.java.lock().unwrap().clone()
    }

    pub fn set_task(&self, id: &str) {
        self.st.lock().unwrap().task_id = Some(id.into());
    }

    pub fn task_id(&self) -> Option<String> {
        self.st.lock().unwrap().task_id.clone()
    }

    pub fn started(&self) -> f64 {
        self.st.lock().unwrap().started
    }

    /// A launcher message in the console.
    pub fn note(&self, text: &str, level: &str) {
        self.add(Line {
            level: level.into(),
            text: format!("[VortexMC] {text}"),
        });
        self.flush();
    }

    fn add(&self, line: Line) {
        let mut text = line.text;
        for s in self
            .secrets
            .lock()
            .unwrap()
            .iter()
            .filter(|s| !s.is_empty())
        {
            text = text.replace(s.as_str(), "***");
        }
        let mut st = self.st.lock().unwrap();
        st.seq += 1;
        let entry = ConsoleLine {
            seq: st.seq,
            level: line.level,
            text: text.chars().take(MAX_LINE).collect(),
        };
        if st.lines.len() == KEEP_LINES {
            st.lines.pop_front();
        }
        st.lines.push_back(entry.clone());
        st.pending.push(entry);
    }

    fn flush(&self) {
        let batch = std::mem::take(&mut self.st.lock().unwrap().pending);
        if !batch.is_empty() {
            let batch: Vec<Value> = batch.iter().map(ConsoleLine::to_json).collect();
            self.bus.emit(
                "console",
                json!({"instance_id": self.instance_id, "lines": batch}),
            );
        }
    }

    fn set_state(&self, state: &'static str) {
        self.st.lock().unwrap().state = state;
        let done = state == "stopped" || state == "crashed";
        if done {
            if let Some(end) = self.on_end.lock().unwrap().take() {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(end)).is_err() {
                    tracing::error!("End-of-session hook failed");
                }
            }
        }
        self.bus.emit("game", self.to_value());
        if done {
            *self.ended.0.lock().unwrap() = true;
            self.ended.1.notify_all();
        }
    }

    pub fn to_value(&self) -> Value {
        let st = self.st.lock().unwrap();
        json!({"instance_id": self.instance_id, "state": st.state, "exit_code": st.exit_code, "reason": st.reason.clone().unwrap_or(Value::Null), "task_id": st.task_id, "pid": st.pid, "started": st.started})
    }

    /// Console lines after `after` (by sequence number), as the JSON the UI receives.
    pub fn lines(&self, after: u64) -> Vec<Value> {
        self.with_lines(|lines| {
            lines
                .filter(|e| e.seq > after)
                .map(ConsoleLine::to_json)
                .collect()
        })
    }

    /// Only the text of every kept line, read under the lock without copying the buffer.
    pub fn texts(&self) -> Vec<String> {
        self.with_lines(|lines| lines.map(|e| e.text.clone()).collect())
    }

    fn with_lines<R>(
        &self,
        f: impl FnOnce(std::collections::vec_deque::Iter<'_, ConsoleLine>) -> R,
    ) -> R {
        let st = self.st.lock().unwrap();
        f(st.lines.iter())
    }

    /// Start the process. `stdin`, when given, is written once and closed (how a secret avoids the command line).
    pub fn attach(
        self: &Arc<Self>,
        command: &[String],
        cwd: &Path,
        stdin: Option<Vec<u8>>,
        env: &[(String, String)],
    ) -> VxResult<()> {
        // stdout and stderr into one pipe, in order (Python's stderr=STDOUT)
        let (reader, writer) = std::io::pipe()
            .map_err(|e| VxError::error(format!("Could not start the game: {e}")))?;
        let writer2 = writer
            .try_clone()
            .map_err(|e| VxError::error(format!("Could not start the game: {e}")))?;
        self.set_java(&command[0]);
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..])
            .current_dir(cwd)
            .stdout(writer)
            .stderr(writer2)
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .env_clear()
            .envs(vx_core::proc::child_env())
            .envs(env.iter().cloned());
        vx_core::proc::spawn_flags(&mut cmd);
        let spawned = cmd.spawn();
        drop(cmd); // closes our copies of the pipe's write end, so the reader sees the end when the game exits
        let mut child =
            spawned.map_err(|e| VxError::error(format!("Could not start the game: {e}")))?;
        if let (Some(data), Some(mut pipe)) = (stdin, child.stdin.take()) {
            if let Err(e) = pipe.write_all(&data) {
                tracing::error!("Could not write the session to the game's stdin: {e}");
                self.note(
                    "Could not send the session to the game; online play may be refused",
                    "WARN",
                );
            }
        }
        {
            let mut st = self.st.lock().unwrap();
            st.started = vx_core::now();
            st.pid = Some(child.id());
        }
        *self.child.lock().unwrap() = Some(child);
        self.set_state("running");
        let reading = Arc::new((Mutex::new(1u8), Condvar::new()));
        {
            let (me, reading) = (self.clone(), reading.clone());
            std::thread::spawn(move || {
                let mut parser = LogParser::default();
                let mut r = BufReader::new(reader);
                let mut buf = Vec::new();
                while r
                    .read_until(b'\n', &mut buf)
                    .map(|n| n > 0)
                    .unwrap_or(false)
                {
                    for l in parser.feed(&String::from_utf8_lossy(&buf)) {
                        me.add(l);
                    }
                    buf.clear();
                }
                for l in parser.flush() {
                    me.add(l);
                }
                *reading.0.lock().unwrap() -= 1;
                reading.1.notify_all();
            });
        }
        let (me, r2) = (self.clone(), reading.clone());
        std::thread::spawn(move || loop {
            let left = *r2.0.lock().unwrap();
            me.flush();
            if left == 0 {
                return;
            }
            let g = r2.0.lock().unwrap();
            let _ = r2.1.wait_timeout(g, FLUSH_EVERY);
        });
        let me = self.clone();
        std::thread::spawn(move || me.wait_exit(reading));
        Ok(())
    }

    fn wait_exit(self: Arc<Self>, reading: Arc<(Mutex<u8>, Condvar)>) {
        let code = loop {
            if let Some(c) = self.child.lock().unwrap().as_mut() {
                if let Ok(Some(s)) = c.try_wait() {
                    break exit_code(s);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        {
            // children holding the pipe open must not hold up the exit state
            let g = reading.0.lock().unwrap();
            let _ = reading
                .1
                .wait_timeout_while(g, Duration::from_secs(2), |n| *n > 0);
        }
        let crashed = {
            let mut st = self.st.lock().unwrap();
            st.exit_code = Some(code);
            code != 0 && !st.stop_requested
        };
        self.note(
            &format!("Game exited with code {code}"),
            if crashed { "ERROR" } else { "INFO" },
        );
        if crashed {
            let hint = self
                .exit_hint
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|h| h(code));
            if let Some(h) = hint {
                self.note(&h, "ERROR");
            }
        }
        self.flush();
        let played = vx_core::now() - self.started();
        let mut reason = None;
        let hooks = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(f) = self.on_exit.lock().unwrap().take() {
                f(played);
            }
            if let Some(f) = self.on_finish.lock().unwrap().take() {
                reason = f(code, crashed, self.texts());
            }
        }));
        if hooks.is_err() {
            tracing::error!("Exit hooks failed");
        }
        if let Some(line) = reason.as_ref().and_then(|r| r["line"].as_str()) {
            self.note(line, "ERROR");
        }
        self.st.lock().unwrap().reason = reason;
        self.set_state(if crashed { "crashed" } else { "stopped" });
    }

    /// Preparation failed before a process existed.
    pub fn fail(&self, message: &str) {
        self.note(message, "ERROR");
        // The message is the reason the play screen shows on its crash line, not only the console's.
        self.st.lock().unwrap().reason = Some(json!({"line": message, "kind": "launch"}));
        self.set_state("crashed");
    }

    pub fn abort(&self) {
        self.note("Launch cancelled", "INFO");
        self.set_state("stopped");
    }

    pub fn stop(self: &Arc<Self>) {
        let running = self
            .child
            .lock()
            .unwrap()
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !running {
            return;
        }
        self.st.lock().unwrap().stop_requested = true;
        self.note("Stopping the game", "INFO");
        let me = self.clone();
        std::thread::spawn(move || {
            // ask, then force after STOP_WAIT; the exit thread reaps it
            #[cfg(unix)]
            if signal_game(&me.child, libc::SIGTERM) {
                std::thread::sleep(STOP_WAIT);
                signal_game(&me.child, libc::SIGKILL);
            }
            #[cfg(windows)]
            let pid = me.st.lock().unwrap().pid;
            #[cfg(windows)]
            if let Some(pid) = pid {
                taskkill(&["/T", "/PID", &pid.to_string()]);
                std::thread::sleep(STOP_WAIT);
                if me.state() == "running" {
                    taskkill(&["/T", "/F", "/PID", &pid.to_string()]);
                }
            }
        });
    }

    /// true once the session reached stopped or crashed (its exit hooks have run).
    pub fn wait_ended(&self, timeout: Duration) -> bool {
        let g = self.ended.0.lock().unwrap();
        *self
            .ended
            .1
            .wait_timeout_while(g, timeout, |e| !*e)
            .unwrap()
            .0
    }
}

/// Signal the game and its children, but only while the game has not been reaped: until then its pid cannot belong to
/// anyone else. The lock is the one the exit thread reaps under, so it cannot happen between the check and the signal.
#[cfg(unix)]
fn signal_game(child: &Mutex<Option<Child>>, sig: i32) -> bool {
    let mut held = child.lock().unwrap();
    let Some(c) = held.as_mut() else { return false };
    matches!(c.try_wait(), Ok(None)) && vx_core::proc::signal_group(c.id(), sig)
}

/// Run `taskkill` without a console window (the launcher is a GUI-subsystem program, so a console would flash).
#[cfg(windows)]
fn taskkill(args: &[&str]) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = Command::new("taskkill")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

fn exit_code(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = s.signal() {
            return -sig; // Python's Popen.returncode for a signal
        }
    }
    s.code().unwrap_or(-1)
}

#[cfg(all(test, unix))]
mod stop_guard {
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    #[test]
    fn only_a_live_unreaped_game_is_signalled() {
        // signal 0 delivers nothing, so a missing guard cannot hurt the test run
        for bad in [0, 1, u32::MAX] {
            assert!(!vx_core::proc::signal_group(bad, 0), "{bad}");
        }
        assert!(!signal_game(&Mutex::new(None), 0));
        let mut gone = Command::new("true").process_group(0).spawn().unwrap();
        gone.wait().unwrap();
        assert!(
            !signal_game(&Mutex::new(Some(gone)), 0),
            "its pid may be someone else's now"
        );
        let live = Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap();
        let live = Mutex::new(Some(live));
        assert!(signal_game(&live, libc::SIGTERM));
        let status = live.lock().unwrap().take().unwrap().wait().unwrap();
        assert_eq!(status.signal(), Some(libc::SIGTERM));
    }
}
