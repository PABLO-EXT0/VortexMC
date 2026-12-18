//! Java (services/java_detect.py, java.py): find installs by asking each one, pick the major a version asks for, or
//! install Temurin from Adoptium (hash-checked, unpacked with the archive safety rules).

use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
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

/// {path, major, version, arch, vendor}, or None if this is not a working Java.
pub fn probe(java: &Path) -> Option<Value> {
    let mut cmd = std::process::Command::new(java);
    cmd.args(["-XshowSettings:properties", "-version"])
        .env_clear()
        .envs(vx_core::proc::child_env())
        .stdin(std::process::Stdio::null());
    vx_core::proc::spawn_flags(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text =
        String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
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

pub struct JavaManager {
    pub paths: Paths,
    pub dl: Arc<Downloader>,
    pub adoptium: String,
    /// Test hook (Python's `system_candidates` monkeypatch): the Javas found on this machine; `None` looks for real.
    #[doc(hidden)]
    pub candidates: Option<Vec<PathBuf>>,
}

impl JavaManager {
    pub fn new(paths: Paths, dl: Arc<Downloader>) -> Self {
        Self {
            paths,
            dl,
            adoptium: ADOPTIUM.into(),
            candidates: None,
        }
    }

    pub fn managed(&self) -> Vec<Value> {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(self.paths.runtimes_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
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
        self.install(major, task, Some(&arch), span)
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

    pub fn install(
        &self,
        major: i64,
        task: Option<&Task>,
        arch: Option<&str>,
        span: (f64, f64),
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
        let archive = self.paths.tmp_dir().join(name);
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
        let target = self
            .paths
            .runtimes_dir()
            .join(format!("temurin-{major}-{arch}"));
        let work = self.paths.runtimes_dir().join(format!(
            ".unpack-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        ));
        let result = (|| -> VxResult<()> {
            std::fs::create_dir_all(&work)
                .map_err(|e| VxError::fs(format!("Could not install Java {major}: {e}")))?;
            vx_core::security::safe_extract(&archive, &work)?;
            if target.exists() {
                std::fs::remove_dir_all(&target)
                    .map_err(|e| VxError::fs(format!("Could not install Java {major}: {e}")))?;
            }
            std::fs::rename(&work, &target)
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
        std::fs::remove_dir_all(&path).map_err(|e| {
            VxError::fs(format!(
                "Could not remove {runtime_id}. Is a game using it? ({e})"
            ))
        })
    }
}
