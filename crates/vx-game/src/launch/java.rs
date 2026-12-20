//! Java (services/java_detect.py, java.py): find installs by asking each one, pick the major a version asks for, or
//! install Temurin from Adoptium (hash-checked, unpacked with the archive safety rules).

use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};
use vx_core::fsutil::{read_json, write_json};
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item, RunOpts};

pub const EXE: &str = if cfg!(windows) { "java.exe" } else { "java" };
pub const ADOPTIUM: &str = "https://api.adoptium.net/v3";
pub const MARKER: &str = "vortexmc-runtime.json";
static PROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*([\w.]+) = (.*)$").unwrap());

/// 1.8.0_392 -> 8, 21.0.5 -> 21.
pub fn major_of(version: &str) -> Option<i64> {
    let c = Regex::new(r"^(\d+)(?:\.(\d+))?")
        .unwrap()
        .captures(version)?;
    let first: i64 = c[1].parse().ok()?;
    Some(if first == 1 {
        c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0)
    } else {
        first
    })
}

pub fn normal_arch(arch: &str) -> String {
    match arch {
        "amd64" | "x86_64" => "x64".into(),
        "aarch64" | "arm64" => "aarch64".into(),
        a => a.into(),
    }
}

/// How long one `java -version` probe may run before its process tree is killed.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs a command and returns (success, stdout + stderr), or None if it could not start or ran past `limit`.
fn run_limited(mut cmd: std::process::Command, limit: Duration) -> Option<(bool, String)> {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::mpsc;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;
    // Read both pipes on their own threads so a chatty process cannot block on a full pipe.
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    if let Some(mut out) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            let _ = tx.send(buf);
        });
    }
    if let Some(mut err) = child.stderr.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
            let _ = tx.send(buf);
        });
    }
    drop(tx);
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                vx_core::proc::kill_tree(&mut child);
                let _ = child.wait();
                return None;
            }
        }
    };
    // A grandchild may keep a pipe open after the probe exits; do not wait on it for more than 2 s.
    let mut text = String::new();
    let pipes_end = Instant::now() + Duration::from_secs(2);
    while let Ok(buf) = rx.recv_timeout(pipes_end.saturating_duration_since(Instant::now())) {
        text += &String::from_utf8_lossy(&buf);
    }
    Some((status.success(), text))
}

/// {path, major, version, arch, vendor}, or None if this is not a working Java.
pub fn probe(java: &Path) -> Option<Value> {
    probe_with_limit(java, PROBE_TIMEOUT)
}

fn probe_with_limit(java: &Path, limit: Duration) -> Option<Value> {
    let mut cmd = std::process::Command::new(java);
    cmd.args(["-XshowSettings:properties", "-version"])
        .env_clear()
        .envs(vx_core::proc::child_env());
    vx_core::proc::spawn_flags(&mut cmd);
    let (ok, text) = run_limited(cmd, limit)?;
    if !ok {
        return None;
    }
    let props: std::collections::HashMap<String, String> = PROP
        .captures_iter(&text)
        .map(|c| (c[1].to_string(), c[2].trim_end_matches('\r').to_string()))
        .collect();
    let version = props.get("java.version").cloned().unwrap_or_default();
    let major = major_of(&version)?;
    Some(
        json!({"path": java.to_string_lossy(), "major": major, "version": version,
                "arch": normal_arch(props.get("os.arch").map(String::as_str).unwrap_or("")), "vendor": props.get("java.vendor").cloned().unwrap_or_default()}),
    )
}

fn glob_bin(base: &Path, depth_pattern: &[&str]) -> Vec<PathBuf> {
    // shortcut: the patterns used here are "<base>/*/<rest>": list base, then join rest
    let Ok(entries) = std::fs::read_dir(base) else {
        return vec![];
    };
    let mut v: Vec<PathBuf> = entries
        .flatten()
        .map(|e| depth_pattern.iter().fold(e.path(), |p, s| p.join(s)))
        .collect();
    v.sort();
    v
}

pub fn system_candidates() -> Vec<PathBuf> {
    let mut paths = vec![];
    if let Ok(h) = std::env::var("JAVA_HOME") {
        if !h.is_empty() {
            paths.push(PathBuf::from(h).join("bin").join(EXE));
        }
    }
    if let Some(p) = std::env::var_os("PATH").and_then(|p| {
        std::env::split_paths(&p)
            .map(|d| d.join(EXE))
            .find(|f| f.is_file())
    }) {
        paths.push(p);
    }
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    if cfg!(windows) {
        for k in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            let Ok(b) = std::env::var(k) else { continue };
            for v in [
                "Java",
                "Eclipse Adoptium",
                "Microsoft",
                "Zulu",
                "BellSoft",
                "Amazon Corretto",
                "Programs/Eclipse Adoptium",
            ] {
                paths.extend(glob_bin(&PathBuf::from(&b).join(v), &["bin", EXE]));
            }
        }
    } else if cfg!(target_os = "macos") {
        paths.extend(glob_bin(
            Path::new("/Library/Java/JavaVirtualMachines"),
            &["Contents", "Home", "bin", EXE],
        ));
        paths.extend(glob_bin(
            &home.join("Library/Java/JavaVirtualMachines"),
            &["Contents", "Home", "bin", EXE],
        ));
    } else {
        for b in ["/usr/lib/jvm", "/usr/java", "/opt"] {
            paths.extend(glob_bin(Path::new(b), &["bin", EXE]));
        }
        paths.extend(glob_bin(
            &home.join(".sdkman/candidates/java"),
            &["bin", EXE],
        ));
    }
    let mut found: Vec<PathBuf> = vec![];
    for p in paths {
        if p.is_file() {
            let r = vx_core::security::resolve(&p);
            if !found.contains(&r) {
                found.push(r);
            }
        }
    }
    found
}

pub fn adoptium_os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

pub fn host_arch() -> String {
    let a = normal_arch(&std::env::consts::ARCH.to_lowercase());
    match a.as_str() {
        "i386" | "i686" | "x86" => "x86".into(),
        "armv7l" | "arm" => "arm".into(),
        _ => a,
    }
}

/// Arm Windows and Macs run versions without arm natives through x64 emulation.
pub fn needs_x64(meta: &Value) -> bool {
    if host_arch() != "aarch64" || !(cfg!(windows) || cfg!(target_os = "macos")) {
        return false;
    }
    !meta["libraries"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|l| l["name"].as_str().unwrap_or("").contains("arm64"))
}

pub fn find_java(root: &Path) -> Option<PathBuf> {
    fn walk(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.file_name().is_some_and(|n| n == EXE) {
                out.push(p);
            }
        }
    }
    let mut hits = vec![];
    walk(root, &mut hits);
    hits.sort_by_key(|p| p.components().count());
    hits.into_iter().find(|p| {
        p.parent()
            .and_then(|x| x.file_name())
            .is_some_and(|n| n == "bin")
    })
}

/// Unique per install: process id plus a counter, so concurrent installs never share scratch names.
fn unique_tag() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

/// One lock per runtime folder, shared by every install of that runtime in this process.
fn runtime_lock(target: &Path) -> Arc<Mutex<()>> {
    static LOCKS: LazyLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let mut map = LOCKS.lock().unwrap_or_else(PoisonError::into_inner);
    map.entry(target.to_path_buf()).or_default().clone()
}

/// Put `new` at `target` by renames: move any old `target` to `old`, rename `new` in, then remove `old`
/// best-effort. If the second rename fails, the old runtime is moved back.
fn swap_into_place(new: &Path, target: &Path, old: &Path) -> std::io::Result<()> {
    let had_old = target.exists();
    if had_old {
        std::fs::rename(target, old)?;
    }
    if let Err(e) = std::fs::rename(new, target) {
        if had_old {
            let _ = std::fs::rename(old, target);
        }
        return Err(e);
    }
    if had_old {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(())
}

/// Says whether a game runs on a Java inside the given runtime folder.
pub type InUseFn = Box<dyn Fn(&Path) -> bool + Send + Sync>;

pub struct JavaManager {
    pub paths: Paths,
    pub dl: Arc<Downloader>,
    pub adoptium: String,
    /// Test hook (Python's `system_candidates` monkeypatch): the Javas found on this machine; `None` looks for real.
    #[doc(hidden)]
    pub candidates: Option<Vec<PathBuf>>,
    /// Set by the launcher (it knows its running games): true when a game runs on a Java inside this runtime folder.
    pub in_use: std::sync::OnceLock<InUseFn>,
}

impl JavaManager {
    pub fn new(paths: Paths, dl: Arc<Downloader>) -> Self {
        Self {
            paths,
            dl,
            adoptium: ADOPTIUM.into(),
            candidates: None,
            in_use: Default::default(),
        }
    }

    fn busy(&self, runtime: &Path) -> bool {
        self.in_use.get().is_some_and(|f| f(runtime))
    }

    /// Removes the scratch folders a crash or a failed delete left in `runtimes/` (`.old-*`, `.unpack-*`). Call it at
    /// start-up, before any install runs.
    pub fn sweep_scratch(&self) {
        // A folder changed in the last 10 minutes may belong to an install that is starting right now.
        self.sweep_scratch_older_than(Duration::from_secs(600));
    }

    /// Removes scratch folders whose modified time is at least `min_age` old. Folders with no readable time are kept.
    fn sweep_scratch_older_than(&self, min_age: Duration) {
        let Ok(entries) = std::fs::read_dir(self.paths.runtimes_dir()) else {
            return;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !(name.starts_with(".old-") || name.starts_with(".unpack-")) {
                continue;
            }
            let old_enough = e
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| t.elapsed().unwrap_or_default() >= min_age)
                .unwrap_or(false);
            if old_enough {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    pub fn managed(&self) -> Vec<Value> {
        // Dot folders are install scratch (`.unpack-*`) or a replaced runtime (`.old-*`), never a runtime.
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(self.paths.runtimes_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                !p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            })
            .collect();
        dirs.sort();
        dirs.into_iter()
            .filter_map(|d| {
                let mut m = read_json(&d.join(MARKER)).filter(|m| {
                    m.get("path")
                        .and_then(Value::as_str)
                        .is_some_and(|p| Path::new(p).is_file())
                })?;
                m["id"] = json!(d.file_name()?.to_string_lossy());
                m["managed"] = json!(true);
                Some(m)
            })
            .collect()
    }

    pub fn list(&self) -> Vec<Value> {
        let managed = self.managed();
        let known: Vec<PathBuf> = managed
            .iter()
            .filter_map(|j| Some(vx_core::security::resolve(Path::new(j["path"].as_str()?))))
            .collect();
        let mut all = managed;
        for p in system_candidates()
            .into_iter()
            .filter(|p| !known.contains(p))
        {
            if let Some(mut j) = probe(&p) {
                j["id"] = j["path"].clone();
                j["managed"] = json!(false);
                all.push(j);
            }
        }
        all.sort_by_key(|j| {
            (
                -j["major"].as_i64().unwrap_or(0),
                !j["managed"].as_bool().unwrap_or(false),
            )
        });
        all
    }

    /// Managed first, then system. Exact major only.
    pub fn find(&self, major: i64, arch: &str) -> Option<Value> {
        if let Some(j) = self
            .managed()
            .into_iter()
            .find(|j| j["major"] == major && j["arch"] == arch)
        {
            return Some(j);
        }
        self.candidates
            .clone()
            .unwrap_or_else(system_candidates)
            .into_iter()
            .filter_map(|p| probe(&p))
            .find(|j| j["major"] == major && j["arch"] == arch)
    }

    pub fn ensure(
        &self,
        major: i64,
        meta: &Value,
        task: Option<&Task>,
        span: (f64, f64),
    ) -> VxResult<Value> {
        let arch = if needs_x64(meta) {
            "x64".to_string()
        } else {
            host_arch()
        };
        if let Some(j) = self.find(major, &arch) {
            return Ok(j);
        }
        if let Some(t) = task {
            t.update(
                Some(span.0),
                Some(&format!("Installing Java {major}")),
                None,
            );
        }
        self.install_with(major, task, Some(&arch), span, true)
    }

    fn release(&self, major: i64, arch: &str) -> VxResult<Option<Value>> {
        for image in ["jre", "jdk"] {
            let q = format!(
                "architecture={arch}&image_type={image}&os={}&vendor=eclipse",
                adoptium_os()
            );
            match vx_net::net::fetch_json(
                &format!("{}/assets/latest/{major}/hotspot?{q}", self.adoptium),
                None,
            ) {
                Ok((Value::Array(a), _)) if !a.is_empty() => return Ok(Some(a[0].clone())),
                Ok(_) => {}
                Err(e) if e.is_network() && e.message.contains("replied 404") => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    /// Installs Java `major` even when a copy exists (the explicit "Install Java" button).
    pub fn install(
        &self,
        major: i64,
        task: Option<&Task>,
        arch: Option<&str>,
        span: (f64, f64),
    ) -> VxResult<Value> {
        self.install_with(major, task, arch, span, false)
    }

    /// `reuse` true is the launch path: a request that waited for the lock takes the runtime an earlier request just
    /// installed, instead of downloading it again over a runtime a game may be using.
    fn install_with(
        &self,
        major: i64,
        task: Option<&Task>,
        arch: Option<&str>,
        span: (f64, f64),
        reuse: bool,
    ) -> VxResult<Value> {
        let mut arch = arch.map(String::from).unwrap_or_else(host_arch);
        let mut release = self.release(major, &arch)?;
        if release.is_none() && arch == "aarch64" && (cfg!(windows) || cfg!(target_os = "macos")) {
            arch = "x64".into();
            release = self.release(major, &arch)?;
        }
        let Some(release) = release else {
            return Err(VxError::error(format!("Temurin has no Java {major} build for this system. Install it yourself and set its path in the instance settings.")));
        };
        let p = &release["binary"]["package"];
        let (Some(url), Some(name), Some(sha256)) = (
            p["link"].as_str(),
            p["name"].as_str(),
            p["checksum"].as_str(),
        ) else {
            return Err(VxError::network("Adoptium sent an unexpected response"));
        };
        if name.contains('/') || name.contains('\\') {
            return Err(VxError::network("Adoptium sent an unexpected file name"));
        }
        let target = self
            .paths
            .runtimes_dir()
            .join(format!("temurin-{major}-{arch}"));
        // One install per runtime at a time. A second request waits here, then reuses the first result.
        let lock = runtime_lock(&target);
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if reuse {
            if let Some(found) = self.find(major, &arch) {
                return Ok(found);
            }
        }
        if self.busy(&target) {
            return Err(VxError::validation(
                "Close the game that uses this Java first.",
            ));
        }
        let tag = unique_tag();
        let archive = self.paths.tmp_dir().join(format!("{tag}-{name}"));
        let item = Item {
            url: url.into(),
            dest: archive.clone(),
            size: p["size"].as_u64(),
            sha256: Some(sha256.into()),
            ..Default::default()
        };
        let label = format!("Java {major}");
        self.dl.run_urgent(
            &[item],
            task,
            RunOpts {
                label: &label,
                span: (span.0, span.0 + (span.1 - span.0) * 0.85),
                thorough: true,
                owner: "",
            },
        )?;
        if let Some(t) = task {
            t.update(None, Some(&format!("Unpacking Java {major}")), None);
            t.check_cancelled()?;
        }
        // Unpack next to the target (same filesystem, so the swap is a rename), under a unique name.
        let work = self.paths.runtimes_dir().join(format!(".unpack-{tag}"));
        let old = self.paths.runtimes_dir().join(format!(".old-{tag}"));
        let result = (|| -> VxResult<()> {
            std::fs::create_dir_all(&work)
                .map_err(|e| VxError::fs(format!("Could not install Java {major}: {e}")))?;
            vx_core::security::safe_extract(&archive, &work)?;
            if self.busy(&target) {
                return Err(VxError::validation(
                    "Close the game that uses this Java first.",
                ));
            }
            swap_into_place(&work, &target, &old)
                .map_err(|e| VxError::fs(format!("Could not install Java {major}: {e}")))
        })();
        let _ = std::fs::remove_dir_all(&work);
        let _ = std::fs::remove_file(&archive);
        result?;
        let Some(mut info) = find_java(&target).and_then(|j| probe(&j)) else {
            let _ = std::fs::remove_dir_all(&target);
            return Err(VxError::error(format!(
                "The downloaded Java {major} does not run on this system"
            )));
        };
        info["release"] = json!(release
            .get("release_name")
            .map(vx_core::config::rules::py_str)
            .unwrap_or_default());
        write_json(&target.join(MARKER), &info, false)?;
        info["id"] = json!(target.file_name().unwrap().to_string_lossy());
        info["managed"] = json!(true);
        Ok(info)
    }

    pub fn remove(&self, runtime_id: &str) -> VxResult<()> {
        if runtime_id.contains('/') || runtime_id.contains('\\') || runtime_id.starts_with('.') {
            return Err(VxError::validation(
                "Only runtimes installed by VortexMC can be removed",
            ));
        }
        let path = self.paths.runtimes_dir().join(runtime_id);
        if !path.join(MARKER).is_file() {
            return Err(VxError::not_found("That runtime is not installed"));
        }
        if self.busy(&path) {
            return Err(VxError::validation(
                "Close the game that uses this Java first.",
            ));
        }
        // Rename first: the runtime stops being listed at once, and a delete that fails part-way leaves a dot folder
        // that the start-up sweep clears, never a half-deleted runtime that still lists.
        let old = self
            .paths
            .runtimes_dir()
            .join(format!(".old-{}", unique_tag()));
        std::fs::rename(&path, &old).map_err(|e| {
            VxError::fs(format!(
                "Could not remove {runtime_id}. Is a game using it? ({e})"
            ))
        })?;
        if let Err(e) = std::fs::remove_dir_all(&old) {
            tracing::warn!(
                "Removed {runtime_id}, but part of it is left behind until the next start: {e}"
            );
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn swap_replaces_an_existing_runtime_and_clears_the_old_one() {
        let d = tempfile::tempdir().unwrap();
        let (new, target, old) = (
            d.path().join("new"),
            d.path().join("t"),
            d.path().join("old"),
        );
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("v"), "old").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("v"), "new").unwrap();
        swap_into_place(&new, &target, &old).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("v")).unwrap(), "new");
        assert!(!new.exists() && !old.exists());
    }

    #[test]
    fn remove_refuses_a_runtime_in_use_and_the_sweep_clears_scratch() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::new(d.path().join("home"));
        paths.ensure().unwrap();
        let dl = Arc::new(Downloader::new(Arc::new(|| 4), None, None));
        let rt = paths.runtimes_dir().join("temurin-21-x64");
        std::fs::create_dir_all(rt.join("bin")).unwrap();
        std::fs::write(rt.join(MARKER), "{}").unwrap();
        std::fs::write(rt.join("bin").join(EXE), "").unwrap();

        let busy = JavaManager::new(paths.clone(), dl.clone());
        let _ = busy
            .in_use
            .set(Box::new(|p: &Path| p.ends_with("temurin-21-x64")));
        let err = busy.remove("temurin-21-x64").unwrap_err();
        assert_eq!(err.message, "Close the game that uses this Java first.");
        assert!(rt.join(MARKER).is_file());

        let free = JavaManager::new(paths.clone(), dl);
        free.remove("temurin-21-x64").unwrap();
        assert!(!rt.exists());

        let keep = paths.runtimes_dir().join("temurin-17-x64");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::create_dir_all(paths.runtimes_dir().join(".old-1-0")).unwrap();
        std::fs::create_dir_all(paths.runtimes_dir().join(".unpack-2-0")).unwrap();
        free.sweep_scratch_older_than(Duration::ZERO);
        assert!(keep.is_dir());
        assert!(!paths.runtimes_dir().join(".old-1-0").exists());
        assert!(!paths.runtimes_dir().join(".unpack-2-0").exists());
    }

    #[test]
    fn probe_gives_up_on_a_java_that_hangs() {
        let d = tempfile::tempdir().unwrap();
        let fake = d.path().join("java");
        std::fs::write(&fake, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let started = Instant::now();
        assert!(probe_with_limit(&fake, Duration::from_millis(500)).is_none());
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
