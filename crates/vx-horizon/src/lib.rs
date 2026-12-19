//! VortexMC Horizon (phase 9): builds, resources, channels, the registry, mods, sets, packs, config files, the server
//! and native mods behind the trust gate. Python sources: services/horizon*.py, pack_horizon.py, api_horizon*.py.

pub mod backup_auth;
pub mod bridge;
pub mod browser;
pub mod build;
pub mod buildenv;
pub mod bundle;
pub mod catalog;
pub mod channels;
pub mod compat;
pub mod config;
pub mod history;
pub mod minisign;
pub mod mods;
pub mod native;
pub mod packs;
pub mod pipeline;
pub mod prepare;
pub mod profiles;
pub mod registry;
pub mod release;
pub mod resource_packs;
pub mod runtime;
pub mod server;
pub mod server_net;
pub mod sets;
pub mod store;
pub mod toolchain;
pub mod trust;

use serde_json::Value;
use vx_core::VxError;

/// `.exe` on Windows (Python's `EXE`).
pub const EXE: &str = if cfg!(windows) { ".exe" } else { "" };

/// Python's `str(value)`.
pub fn pystr(v: &Value) -> String {
    vx_content::pystr(v)
}

/// `sys.platform`
pub fn platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

/// `except ValidationError`: the plain kind and its subclasses (BadBundle, BadSignature).
pub fn is_validation(e: &VxError) -> bool {
    matches!(e.code, "validation" | "bad_mod_file" | "bad_signature")
}

/// `time.time()`
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// `value[:n]` for text (characters, as Python slices).
pub fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `str(x)[:n]`
pub fn cutv(v: &Value, n: usize) -> String {
    cut(&pystr(v), n)
}

/// An OS error as Python's `FileSystemError` would word it.
pub fn fs_err(e: &std::io::Error, path: &std::path::Path) -> VxError {
    VxError::fs(vx_core::fsutil::os_error(e, path))
}

/// `shutil.rmtree(path, ignore_errors=True)`
pub fn rmtree(path: &std::path::Path) {
    let _ = std::fs::remove_dir_all(path);
}

/// Is `p` a link (without following it)?
pub fn is_link(p: &std::path::Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// Sorted entries of a folder (empty when it is missing).
pub fn list_dir(p: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(p)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// File name as text.
pub fn name_of(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A stage of a task (Python's `SubTask`, which nests): maps its own 0..1 into (lo, hi) of the task.
#[derive(Clone, Copy)]
pub struct Span<'a> {
    pub task: &'a vx_core::tasks::Task,
    pub lo: f64,
    pub hi: f64,
}

impl<'a> Span<'a> {
    pub fn whole(task: &'a vx_core::tasks::Task) -> Self {
        Self {
            task,
            lo: 0.0,
            hi: 1.0,
        }
    }
    /// `SubTask(self, a, b)`
    pub fn sub(&self, a: f64, b: f64) -> Span<'a> {
        Span {
            task: self.task,
            lo: self.at(a),
            hi: self.at(b),
        }
    }
    pub fn at(&self, p: f64) -> f64 {
        self.lo + (self.hi - self.lo) * p
    }
    pub fn update(&self, progress: Option<f64>, message: Option<&str>) {
        self.task
            .update(progress.map(|p| self.at(p)), message, None)
    }
    pub fn step(&self, progress: Option<f64>, message: Option<&str>, step: &str) {
        self.task
            .update(progress.map(|p| self.at(p)), message, Some(step))
    }
    pub fn check_cancelled(&self) -> vx_core::VxResult<()> {
        self.task.check_cancelled()
    }
    pub fn cancelled(&self) -> bool {
        self.task.cancelled()
    }
    /// Downloader options for the part (a, b) of this stage.
    pub fn run_opts<'b>(
        &self,
        label: &'b str,
        a: f64,
        b: f64,
        thorough: bool,
    ) -> vx_net::downloader::RunOpts<'b> {
        vx_net::downloader::RunOpts {
            label,
            span: (self.at(a), self.at(b)),
            thorough,
            owner: "",
        }
    }
}

/// What `subprocess.run(..., capture_output=True, timeout=...)` gives back.
pub struct Ran {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs `argv` to the end with the child environment, its own process group and no stdin. `Err` is the text Python's
/// OSError or TimeoutExpired would show; on a timeout the whole tree is stopped.
pub fn run_capture(
    argv: &[String],
    cwd: &std::path::Path,
    timeout: std::time::Duration,
    env: Option<&std::collections::HashMap<String, String>>,
) -> Result<Ran, String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match env {
        Some(e) => {
            cmd.env_clear().envs(e);
        }
        None => {
            vx_core::proc::with_child_env(&mut cmd);
        }
    }
    vx_core::proc::spawn_flags(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| os_text(&e, &argv[0]))?;
    let (so, se) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let (out_buf, out_done) = capture_pipe(so);
    let (err_buf, err_done) = capture_pipe(se);
    let end = std::time::Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if std::time::Instant::now() >= end => {
                vx_core::proc::kill_tree(&mut child);
                let _ = child.wait();
                return Err(format!(
                    "Command '{argv:?}' timed out after {} seconds",
                    timeout.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(e) => return Err(os_text(&e, &argv[0])),
        }
    };
    // A helper that daemonized may still hold the pipes. Wait briefly for them, then return what was read.
    let grace = std::time::Instant::now() + READER_GRACE;
    while !(out_done.load(std::sync::atomic::Ordering::SeqCst)
        && err_done.load(std::sync::atomic::Ordering::SeqCst))
        && std::time::Instant::now() < grace
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let snapshot =
        |buf: &std::sync::Mutex<Vec<u8>>| buf.lock().map(|v| v.clone()).unwrap_or_default();
    Ok(Ran {
        code,
        stdout: snapshot(&out_buf),
        stderr: snapshot(&err_buf),
    })
}

/// Most output kept from one helper process; the rest is read and dropped so the child never blocks on a full pipe.
const CAPTURE_CAP: usize = 4 << 20;
/// How long a finished child's output is awaited when a grandchild keeps the pipe open.
const READER_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// Reads a pipe on its own thread into a shared buffer; `done` turns true at end of stream.
fn capture_pipe<R: std::io::Read + Send + 'static>(
    mut pipe: R,
) -> (
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (b, d) = (buf.clone(), done.clone());
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if let Ok(mut v) = b.lock() {
                        let room = CAPTURE_CAP.saturating_sub(v.len());
                        v.extend_from_slice(&chunk[..n.min(room)]);
                    }
                }
            }
        }
        d.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    (buf, done)
}

/// An OSError as Python prints it: `[Errno 2] No such file or directory: 'x'`.
pub fn os_text(e: &std::io::Error, what: &str) -> String {
    match e.raw_os_error() {
        Some(n) => format!("[Errno {n}] {}: '{what}'", strip_os(e)),
        None => e.to_string(),
    }
}

fn strip_os(e: &std::io::Error) -> String {
    let t = e.to_string();
    t.split(" (os error").next().unwrap_or(&t).to_string()
}

/// `shutil.which(name)`
pub fn which(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or(".EXE;.BAT;.CMD".into())
            .split(';')
            .map(|e| e.to_lowercase())
            .chain([String::new()])
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() && executable(&p) {
                return Some(p);
            }
        }
    }
    None
}

fn executable(p: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        true
    }
}
