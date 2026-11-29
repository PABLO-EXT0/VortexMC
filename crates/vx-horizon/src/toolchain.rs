//! The Rust toolchain native mods build with: VortexMC's own, never the player's (horizon_toolchain.py).
//!
//! Pins are Horizon's (Rust 1.99.1): the official rustc, cargo and rust-std archives, each checked by SHA-256 and
//! unpacked under the data folder. No rustup, nothing on the system, nothing added to PATH. Nothing here runs sudo.

use crate::{list_dir, Span, EXE};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use vx_core::security::{safe_extract, safe_join};
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item};

pub const VERSION: &str = "1.99.1";
pub const DIST: &str = "https://static.rust-lang.org/dist/2026-10-15";
pub const COMPLETE: &str = ".installed";
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(20);
pub const MINGW_URL: &str = "https://github.com/brechtsanders/winlibs_mingw/releases/download/16.2.0posix-23.1.3-14.0.0-msvcrt-r3/winlibs-x86_64-posix-seh-gcc-16.2.0-mingw-w64msvcrt-14.0.0-r3.zip";
pub const MINGW_SHA256: &str = "62af32ea58acdea1318ea5dd8eb7017eaee694dd40b269d52a59c769dcfefb82";
/// (target, [(component, sha256)]) in Python's order
pub const HOSTS: &[(&str, &[(&str, &str)])] = &[
    (
        "aarch64-apple-darwin",
        &[
            (
                "rustc",
                "cc998c1dc8df006106472357aa87838b2da3f7b25446b98a94cfd58796cb0610",
            ),
            (
                "cargo",
                "b5cc7634f919949c3e5e131123f813416dc47f6b809a5371d12f1f593595ae13",
            ),
            (
                "rust-std",
                "c124006d63885ba1029aca49efd59e93be6b2b171c379318ff94a00ef5eba664",
            ),
        ],
    ),
    (
        "x86_64-unknown-linux-gnu",
        &[
            (
                "rustc",
                "85e7c0e6f21636f714e2a42966011364a6cc56b6548126d32144d6ba90904966",
            ),
            (
                "cargo",
                "47babc028247e26577f8a1bf390b11f447ad9b7ab93f5c9a0dda078935fc149b",
            ),
            (
                "rust-std",
                "d1290c05994a59c029e562cb75be1bddc6fb11a4c501e1b7b0f61d119c6cbb12",
            ),
        ],
    ),
    (
        "x86_64-pc-windows-gnu",
        &[
            (
                "rustc",
                "43b17e9a9134ea72562bfbb23728a830f671ea9be1db6a72597a8d240e986b35",
            ),
            (
                "cargo",
                "57e54617be4420dbb967ca8293f5ace7168104ac12efa9dc7c5c3bda112f8b36",
            ),
            (
                "rust-std",
                "6546651238a3ac092b763511be524ca6eda6103e5d47342416923be1b3ce837c",
            ),
            (
                "rust-mingw",
                "30263d7bb4fd0bf63a153afe36d7fc102f929a7d42781651c6b3a03a414ba428",
            ),
        ],
    ),
];
const INSTALL_COMMANDS: &[(&[&str], &str)] = &[
    (
        &["debian", "ubuntu", "linuxmint", "pop"],
        "sudo apt install build-essential pkg-config libasound2-dev libudev-dev",
    ),
    (
        &["fedora", "rhel", "centos"],
        "sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel systemd-devel",
    ),
    (
        &["arch", "manjaro", "endeavouros"],
        "sudo pacman -S --needed base-devel alsa-lib systemd-libs",
    ),
    (
        &["opensuse", "suse"],
        "sudo zypper install gcc pkg-config alsa-devel libudev-devel",
    ),
];

/// The toolchain for this computer. Intel Macs and Windows ARM have none upstream.
pub fn host_target(system: &str, machine: &str) -> Option<&'static str> {
    let m = machine.to_lowercase();
    if system == "darwin" && m == "arm64" {
        return Some("aarch64-apple-darwin");
    }
    if system.starts_with("linux") && matches!(m.as_str(), "x86_64" | "amd64") {
        return Some("x86_64-unknown-linux-gnu");
    }
    if system == "win32" && matches!(m.as_str(), "x86_64" | "amd64") {
        return Some("x86_64-pc-windows-gnu");
    }
    None
}

pub fn linux_command(os_release: &str) -> &'static str {
    let re = Regex::new(r#"(?m)^(?:ID|ID_LIKE)="?([^"\n]*)"#).unwrap();
    let joined = re
        .captures_iter(os_release)
        .map(|c| c[1].to_string())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let ids: Vec<&str> = joined.split_whitespace().collect();
    for (names, command) in INSTALL_COMMANDS {
        if names.iter().any(|n| ids.contains(n)) {
            return command;
        }
    }
    ""
}

/// What a Linux build lacks. `ok(argv)` runs a probe. None when everything is there.
pub fn linux_gaps(ok: &dyn Fn(&[&str]) -> bool, os_release: &str) -> Option<Value> {
    let cc = ok(&["cc", "--version"]);
    let pkg = ok(&["pkg-config", "--version"]);
    let has = |name: &str| pkg && ok(&["pkg-config", "--exists", name]);
    let checks = [
        (cc, "a C compiler (cc)"),
        (
            !cc || ok(&[
                "cc",
                "-fsyntax-only",
                "-x",
                "c",
                "-include",
                "stdint.h",
                "/dev/null",
            ]),
            "the C library's headers",
        ),
        (pkg, "pkg-config"),
        (has("alsa"), "ALSA's development files"),
        (has("libudev"), "libudev's development files"),
    ];
    let missing: Vec<&str> = checks.iter().filter(|(f, _)| !f).map(|(_, t)| *t).collect();
    if missing.is_empty() {
        return None;
    }
    let command = linux_command(os_release);
    let tail = if command.is_empty() {
        " Install them with your system's package manager, then try again.".to_string()
    } else {
        format!(" Run this in a terminal, then try again: {command}")
    };
    Some(json!({"missing": missing, "command": command,
                "message": format!("Native mods need {} to build the game.{tail}", missing.join(", "))}))
}

/// The same missing tools inside the Flatpak, where system packages never reach the sandbox: `--devel` starts the app
/// on the SDK, which has them. The SDK branch matches the manifest's `runtime-version`.
pub fn flatpak_gaps(mut gaps: Value) -> Value {
    gaps["command"] = json!("flatpak run --devel space.vortexmc.VortexMC");
    gaps["message"] = json!("Native mods need a C compiler, which the Flatpak runtime does not include. Install the SDK (flatpak install flathub org.freedesktop.Sdk//26.08), quit VortexMC, then start it with: flatpak run --devel space.vortexmc.VortexMC");
    gaps
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toolchain {
    pub dir: PathBuf,
}

impl Toolchain {
    pub fn bin(&self) -> PathBuf {
        self.dir.join("bin")
    }
    pub fn cargo(&self) -> PathBuf {
        self.bin().join(format!("cargo{EXE}"))
    }
    pub fn rustc(&self) -> PathBuf {
        self.bin().join(format!("rustc{EXE}"))
    }
    pub fn mingw_bin(&self) -> PathBuf {
        self.dir.join("mingw64").join("bin")
    }
}

type Prereq = Box<dyn Fn() -> Option<Value> + Send + Sync>;

pub struct ToolchainManager {
    pub root: PathBuf,
    pub dl: std::sync::Arc<Downloader>,
    pub dist: String,
    pub mingw_url: String,
    pub target: Mutex<Option<String>>,
    pub mingw_sha256: String,
    /// (target, [(component, sha256)]): HOSTS, or what a test pins instead
    pub hosts: Vec<(String, Vec<(String, String)>)>,
    /// tests replace the probes of the machine (Python sets `prerequisites` on the instance)
    #[doc(hidden)]
    pub prereq_hook: Mutex<Option<Prereq>>,
}

impl ToolchainManager {
    pub fn new(root: PathBuf, dl: std::sync::Arc<Downloader>) -> Self {
        Self {
            root,
            dl,
            dist: DIST.into(),
            mingw_url: MINGW_URL.into(),
            target: Mutex::new(
                host_target(crate::platform(), crate::release::machine()).map(String::from),
            ),
            mingw_sha256: MINGW_SHA256.into(),
            hosts: HOSTS
                .iter()
                .map(|(t, p)| {
                    (
                        t.to_string(),
                        p.iter()
                            .map(|(n, h)| (n.to_string(), h.to_string()))
                            .collect(),
                    )
                })
                .collect(),
            prereq_hook: Mutex::new(None),
        }
    }

    pub fn target(&self) -> String {
        self.target
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| "None".into())
    }

    fn parts(&self) -> Option<Vec<(String, String)>> {
        let t = self.target.lock().unwrap().clone()?;
        self.hosts
            .iter()
            .find(|(h, _)| *h == t)
            .map(|(_, p)| p.clone())
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(format!("{VERSION}-{}", self.target()))
    }

    pub fn installed(&self) -> Option<Toolchain> {
        let t = self.target.lock().unwrap().clone()?;
        if !self.dir().join(COMPLETE).is_file() {
            return None;
        }
        let chain = Toolchain { dir: self.dir() };
        (!t.contains("windows") || chain.mingw_bin().join("gcc.exe").is_file()).then_some(chain)
    }

    pub fn supported(&self) -> bool {
        self.parts().is_some()
    }

    /// Checked before anything downloads, so a build cannot fail minutes in on a missing package.
    pub fn prerequisites(&self) -> Option<Value> {
        if let Some(h) = self.prereq_hook.lock().unwrap().as_ref() {
            return h();
        }
        if !self.supported() {
            return Some(
                json!({"missing": ["a Rust toolchain for this computer"], "command": "",
                "message": format!("Horizon ships no native-mod compiler for {} {}.", crate::platform(), crate::release::machine())}),
            );
        }
        if crate::platform() == "darwin" && !probe(&["xcode-select", "-p"]) {
            return Some(
                json!({"missing": ["Apple's Command Line Tools"], "command": "xcode-select --install",
                "message": "Native mods need Apple's Command Line Tools to link the game. Run this in Terminal, then try again: xcode-select --install"}),
            );
        }
        if crate::platform() == "linux" {
            let os_release = std::fs::read("/etc/os-release")
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let gaps = linux_gaps(&probe, &os_release);
            return if vx_core::osutil::in_flatpak() {
                gaps.map(flatpak_gaps)
            } else {
                gaps
            };
        }
        None
    }

    /// Once. Downloads resume through the shared downloader; a half-unpacked toolchain never counts as installed.
    pub fn install(&self, task: &Span) -> VxResult<Toolchain> {
        if let Some(done) = self.installed() {
            return Ok(done);
        }
        let Some(parts) = self.parts() else {
            return Err(VxError::error(format!(
                "Horizon ships no native-mod compiler for {} {}.",
                crate::platform(),
                crate::release::machine()
            )));
        };
        let target = self.target();
        let partial = self.root.join(format!(".{VERSION}-{target}.partial"));
        crate::rmtree(&partial);
        std::fs::create_dir_all(&partial).map_err(|e| crate::fs_err(&e, &partial))?;
        let windows = target.contains("windows");
        let count = (parts.len() + windows as usize) as f64;
        for (i, (name, sha256)) in parts.iter().enumerate() {
            let (name, sha256) = (name.as_str(), sha256.as_str());
            let file = format!("{name}-{VERSION}-{target}.tar.gz");
            let archive = self.root.join("downloads").join(&file);
            let span = (i as f64 / count, (i as f64 + 0.8) / count);
            let item = Item {
                sha256: Some(sha256.to_string()),
                ..Item::new(format!("{}/{file}", self.dist), &archive)
            };
            self.dl.run(
                &[item],
                Some(task.task),
                task.run_opts(&format!("Rust {name}"), span.0, span.1, true),
            )?;
            task.check_cancelled()?;
            task.update(Some(span.1), Some(&format!("Unpacking {name}")));
            unpack_component(&archive, &partial)?;
            let _ = std::fs::remove_file(&archive);
        }
        if windows {
            let archive = self.root.join("downloads").join("mingw.zip");
            let item = Item {
                sha256: Some(self.mingw_sha256.clone()),
                ..Item::new(&self.mingw_url, &archive)
            };
            self.dl.run(
                &[item],
                Some(task.task),
                task.run_opts("MinGW-w64", (count - 1.0) / count, 0.95, true),
            )?;
            task.check_cancelled()?;
            safe_extract(&archive, &partial)?;
            let _ = std::fs::remove_file(&archive);
        }
        vx_core::fsutil::write_bytes(&partial.join(COMPLETE), VERSION.as_bytes())?;
        crate::rmtree(&self.dir());
        std::fs::rename(&partial, self.dir()).map_err(|e| crate::fs_err(&e, &partial))?;
        task.update(Some(1.0), Some("Rust is ready"));
        Ok(Toolchain { dir: self.dir() })
    }
}

fn probe(argv: &[&str]) -> bool {
    if crate::which(argv[0]).is_none() {
        return false;
    }
    let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    crate::run_capture(&argv, Path::new("."), PROBE_TIMEOUT, None).is_ok_and(|r| r.code == 0)
}

/// An archive holds <top>/<component>/<files>; only the component's files go under `prefix`.
pub fn unpack_component(archive: &Path, prefix: &Path) -> VxResult<()> {
    let work = vx_core::longpath::long_path(&prefix.parent().unwrap_or(prefix).join(".u"));
    crate::rmtree(&work);
    std::fs::create_dir_all(&work).map_err(|e| crate::fs_err(&e, &work))?;
    let r = (|| {
        safe_extract(archive, &work)?;
        let mut files = Vec::new();
        collect(&work, &work, &mut files);
        files.sort();
        for (rel, path) in files {
            let parts: Vec<&str> = rel.split('/').collect();
            if parts.len() < 3 || parts[2..] == ["manifest.in"] {
                continue;
            }
            let target = safe_join(prefix, &parts[2..].join("/"))?;
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
            }
            std::fs::rename(&path, &target).map_err(|e| crate::fs_err(&e, &path))?;
        }
        Ok(())
    })();
    crate::rmtree(&work);
    r
}

/// Regular files under `root` as (posix path relative to `base`, path); links and folders skipped.
fn collect(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    for p in list_dir(dir) {
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.file_type().is_symlink() => {}
            Ok(m) if m.is_dir() => collect(base, &p, out),
            Ok(_) => {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, p));
            }
            Err(_) => {}
        }
    }
}
