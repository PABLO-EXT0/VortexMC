//! How build tools run (horizon_buildenv.py): scrubbed environment, no admin, caps on time and disk, and the whole
//! tree stopped on cancel. This limits accidents and casual theft. It is not a sandbox: build scripts and the compiled
//! game are code that runs as the player (docs/SECURITY.md says so plainly).

use crate::toolchain::Toolchain;
use crate::Span;
use regex::Regex;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use vx_core::security::redact_text;
use vx_core::{VxError, VxResult};

pub const MAX_STEP_SECONDS: u64 = 2 * 60 * 60;
pub const MAX_BUILD_BYTES: u64 = 40 * 1024 * 1024 * 1024;
pub const DISK_CHECK: Duration = Duration::from_secs(15);
pub const STOP_WAIT: Duration = Duration::from_secs(5);
pub const READ_CHUNK: usize = 4096;
pub const TAIL_LINES: usize = 12;
pub const BELOW_NORMAL: u32 = 0x0000_4000;
const KEEP_ALWAYS: &[&str] = &[
    "SYSTEMROOT",
    "WINDIR",
    "PROCESSOR_ARCHITECTURE",
    "NUMBER_OF_PROCESSORS",
    "PKG_CONFIG_PATH",
    "CARGO_BUILD_JOBS",
];
const KEEP_FOR_NETWORK: &[&str] = &[
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "NO_PROXY",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "CARGO_HTTP_CAINFO",
];
static LINE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\r\n]+").unwrap());
static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]").unwrap());
static ERROR_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(error(\[E\d+\])?:|\s*--> )").unwrap());
static COMPILING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*Compiling (\S+) v?(\S+)").unwrap());
static BUILDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Building \[[^\]]*\]\s*(\d+)/(\d+)").unwrap());

pub fn build_refused(message: impl Into<String>) -> VxError {
    VxError::new("build_refused", message)
}

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
}

pub fn is_admin() -> bool {
    #[cfg(windows)]
    {
        unsafe { IsUserAnAdmin() != 0 }
    }
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(any(windows, unix)))]
    {
        false
    }
}

fn has_credentials(value: &str) -> bool {
    match url::Url::parse(value) {
        Ok(u) => !u.username().is_empty() || u.password().is_some(),
        // urlsplit reads a bare "host:port" as having no credentials either
        Err(url::ParseError::RelativeUrlWithoutBase) => value.contains('@'),
        Err(_) => true,
    }
}

fn system_path(environ: &HashMap<String, String>) -> Vec<String> {
    let root = environ
        .get("SYSTEMROOT")
        .cloned()
        .unwrap_or("C:\\Windows".into());
    match crate::platform() {
        "win32" => vec![
            format!("{root}\\System32"),
            root.clone(),
            format!("{root}\\System32\\Wbem"),
        ],
        "darwin" => [
            "/usr/bin",
            "/bin",
            "/usr/sbin",
            "/sbin",
            "/opt/homebrew/bin",
            "/usr/local/bin",
        ]
        .map(String::from)
        .to_vec(),
        _ => [
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/run/current-system/sw/bin",
        ]
        .map(String::from)
        .to_vec(),
    }
}

/// An allow list, built from nothing. Tokens, keyring and session sockets, SSH agents, display and D-Bus addresses,
/// and every Rust or compiler setting of the player's stay out, because nothing not named here gets in.
pub fn scrubbed_env(
    home: &Path,
    tmp: &Path,
    cargo_home: &Path,
    chain: &Toolchain,
    network: bool,
    environ: Option<&HashMap<String, String>>,
    extra: &[(&str, String)],
) -> HashMap<String, String> {
    let own: HashMap<String, String>;
    let source = match environ {
        Some(e) => e,
        None => {
            own = std::env::vars().collect();
            &own
        }
    };
    let mut tools = vec![chain.bin().to_string_lossy().into_owned()];
    if chain.mingw_bin().is_dir() {
        tools.push(chain.mingw_bin().to_string_lossy().into_owned());
    }
    tools.extend(system_path(source));
    let sep = if cfg!(windows) { ";" } else { ":" };
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let mut env: HashMap<String, String> = [
        ("PATH", tools.join(sep)),
        ("HOME", s(home)),
        ("USERPROFILE", s(home)),
        ("CARGO_HOME", s(cargo_home)),
        ("RUSTC", s(&chain.rustc())),
        ("TMPDIR", s(tmp)),
        ("TMP", s(tmp)),
        ("TEMP", s(tmp)),
        ("LANG", "C.UTF-8".into()),
        ("LC_ALL", "C.UTF-8".into()),
        ("CARGO_TERM_COLOR", "never".into()),
        ("CARGO_TERM_PROGRESS_WHEN", "always".into()),
        ("CARGO_TERM_PROGRESS_WIDTH", "100".into()),
        (
            "CARGO_NET_OFFLINE",
            if network { "false" } else { "true" }.into(),
        ),
        ("NO_COLOR", "1".into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    for name in KEEP_ALWAYS {
        if let Some(v) = source.get(*name).filter(|v| !v.is_empty()) {
            env.insert(name.to_string(), v.clone());
        }
    }
    if network {
        for name in KEEP_FOR_NETWORK {
            if let Some(v) = source
                .get(*name)
                .filter(|v| !v.is_empty() && !has_credentials(v))
            {
                env.insert(name.to_string(), v.clone());
            }
        }
    }
    for (k, v) in extra {
        env.insert(k.to_string(), v.clone());
    }
    env
}

pub fn tree_bytes(path: &Path) -> u64 {
    let mut total = 0;
    for p in crate::list_dir(path) {
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.is_dir() => total += tree_bytes(&p),
            Ok(m) => total += m.len(),
            Err(_) => {}
        }
    }
    total
}

pub fn free_bytes(path: &Path) -> u64 {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => break,
        }
    }
    vx_content::free_bytes(&probe)
}

/// Below the player's own programs, so a game in play stays smooth.
pub fn low_priority(command: &[String]) -> Vec<String> {
    if cfg!(windows) {
        return command.to_vec();
    }
    match crate::which("nice") {
        Some(nice) => [
            nice.to_string_lossy().into_owned(),
            "-n".into(),
            "19".into(),
        ]
        .into_iter()
        .chain(command.iter().cloned())
        .collect(),
        None => command.to_vec(),
    }
}

pub fn clean_line(text: &str) -> String {
    ANSI.replace_all(text, "").trim_end().to_string()
}

/// Cargo's own output: which crate, and how many of how many.
/// (the crate being compiled, (done, total)): one or the other per line
pub type Progress = (Option<String>, Option<(u64, u64)>);

pub fn parse_progress(line: &str) -> Option<Progress> {
    if let Some(c) = BUILDING.captures(line) {
        return Some((None, Some((c[1].parse().ok()?, c[2].parse().ok()?))));
    }
    COMPILING
        .captures(line)
        .map(|c| (Some(c[1].to_string()), None))
}

/// The build log: redacted, one file per attempt, and a tail the UI can poll.
pub struct LogSink {
    pub path: PathBuf,
    file: Mutex<Option<std::fs::File>>,
    pub tail: Mutex<VecDeque<String>>,
    keep: usize,
}

impl LogSink {
    pub fn new(path: &Path) -> VxResult<Arc<Self>> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        let f = std::fs::File::create(path).map_err(|e| crate::fs_err(&e, path))?;
        Ok(Arc::new(Self {
            path: path.into(),
            file: Mutex::new(Some(f)),
            tail: Mutex::default(),
            keep: 400,
        }))
    }

    pub fn write(&self, line: &str) {
        let clean = redact_text(&clean_line(line), &[]);
        let mut tail = self.tail.lock().unwrap();
        if tail.len() == self.keep {
            tail.pop_front();
        }
        tail.push_back(clean.clone());
        if let Some(f) = self.file.lock().unwrap().as_mut() {
            let _ = f.write_all(format!("{clean}\n").as_bytes());
            let _ = f.flush();
        }
    }

    pub fn lines(&self) -> Vec<String> {
        self.tail.lock().unwrap().iter().cloned().collect()
    }

    pub fn close(&self) {
        self.file.lock().unwrap().take();
    }
}

pub struct ToolRun<'a> {
    pub what: &'a str,
    pub env: &'a HashMap<String, String>,
    pub cwd: &'a Path,
    pub sink: &'a LogSink,
    pub watch: &'a Path,
    pub on_line: Option<&'a (dyn Fn(&str) + Sync)>,
    pub max_seconds: u64,
    pub max_bytes: u64,
}

/// Runs one tool to the end. Cancel, the time cap and the disk cap all stop the whole process tree.
pub fn run_tool(command: &[String], task: &Span, r: ToolRun) -> VxResult<()> {
    let argv = low_priority(command);
    r.sink.write(&format!("$ {}", r.what));
    let (mut reader, writer) =
        std::io::pipe().map_err(|e| VxError::error(format!("{} could not start: {e}", r.what)))?;
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..])
        .current_dir(r.cwd)
        .env_clear()
        .envs(r.env)
        .stdin(Stdio::null())
        .stdout(
            writer
                .try_clone()
                .map_err(|e| VxError::error(format!("{} could not start: {e}", r.what)))?,
        )
        .stderr(writer);
    vx_core::proc::spawn_flags(&mut cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000 | 0x0000_0200 | BELOW_NORMAL);
    }
    let child = cmd.spawn().map_err(|e| {
        VxError::error(format!(
            "{} could not start: {}",
            r.what,
            crate::os_text(&e, &argv[0])
        ))
    })?;
    drop(cmd); // the parent's copies of the pipe's write end, so reading ends when the tool does
    let child = Arc::new(Mutex::new(child));
    let why: Mutex<Vec<String>> = Mutex::default();
    let (mut errors, mut recent) = (VecDeque::new(), VecDeque::new());
    let code = std::thread::scope(|s| {
        let (c2, why2) = (child.clone(), &why);
        s.spawn(move || {
            let started = Instant::now();
            let mut next_disk = started;
            loop {
                let mut c = c2.lock().unwrap();
                if !matches!(c.try_wait(), Ok(None)) {
                    return;
                }
                let now = Instant::now();
                let mut w = why2.lock().unwrap();
                if task.cancelled() {
                    w.push("cancel".into());
                } else if now.duration_since(started).as_secs() > r.max_seconds {
                    w.push(format!(
                        "{} ran longer than the {} minute limit, so it was stopped.",
                        r.what,
                        r.max_seconds / 60
                    ));
                } else if now >= next_disk {
                    next_disk = now + DISK_CHECK;
                    if tree_bytes(r.watch) > r.max_bytes {
                        w.push(format!(
                            "The build used more than {} GB of disk, so it was stopped.",
                            r.max_bytes / (1024 * 1024 * 1024)
                        ));
                    }
                }
                if !w.is_empty() {
                    vx_core::proc::stop_tree(&mut c, STOP_WAIT);
                    return;
                }
                drop(w);
                drop(c);
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let mut take = |text: &str| {
            let line = clean_line(text);
            if line.trim().is_empty() {
                return;
            }
            if !line.contains("Building [") {
                r.sink.write(&line);
                push(&mut recent, line.clone());
                if ERROR_LINE.is_match(&line) {
                    push(&mut errors, line.clone());
                }
            }
            if let Some(f) = r.on_line {
                f(&line);
            }
        };
        let mut pending = String::new();
        let mut buf = vec![0u8; READ_CHUNK];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                    let parts: Vec<String> = LINE_END.split(&pending).map(String::from).collect();
                    let (last, lines) = parts.split_last().unwrap();
                    for l in lines {
                        take(l);
                    }
                    pending = last.clone();
                }
            }
        }
        take(&pending);
        loop {
            if let Ok(Some(st)) = child.lock().unwrap().try_wait() {
                break st.code().unwrap_or(-1);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let why = why.into_inner().unwrap();
    if why.iter().any(|w| w == "cancel") || task.cancelled() {
        return Err(VxError::cancelled("Cancelled"));
    }
    if let Some(first) = why.first() {
        r.sink.write(first);
        return Err(build_refused(first.clone()));
    }
    if code != 0 {
        let lines: Vec<String> = if errors.is_empty() {
            recent.iter().rev().take(3).rev().cloned().collect()
        } else {
            errors.iter().take(4).cloned().collect()
        };
        let detail = crate::cut(&redact_text(&lines.join(" | "), &[]), 600);
        return Err(VxError::error(
            format!("{} failed. {detail}", r.what).trim().to_string(),
        ));
    }
    Ok(())
}

fn push(q: &mut VecDeque<String>, v: String) {
    if q.len() == TAIL_LINES {
        q.pop_front();
    }
    q.push_back(v);
}

pub fn require_room(path: &Path, need: u64) -> VxResult<()> {
    let free = free_bytes(path);
    if free < need {
        let gb = |n: u64| n as f64 / (1024.0 * 1024.0 * 1024.0);
        return Err(VxError::fs(format!(
            "This build needs about {:.1} GB of free disk, and there is {:.1} GB.",
            gb(need),
            gb(free)
        )));
    }
    Ok(())
}
