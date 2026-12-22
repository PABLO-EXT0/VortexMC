//! Horizon runtime (horizon.py): signed builds, resources prepared from the player's Minecraft, launch plans.
//!
//! Follows Horizon's Launch API: each build is asked what it takes and only listed options are passed. Game files go
//! through the normal Mojang pipeline into the shared cache. The version JSON is the exact one the build pins.

use crate::release::{
    read_backup_releases, read_mirror, read_release, Release, BACKUP_RELEASES_URL, MIRROR_URL,
    RELEASE_KEYS, RELEASE_URL,
};
use crate::{list_dir, name_of, now, run_capture, Span, EXE};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, Weak};
use std::time::Duration;
use vx_core::fsutil::{read_json, write_bytes, write_json};
use vx_core::{VxError, VxResult};
use vx_game::launch::java::{host_arch, JavaManager};
use vx_game::launch::mojang::Mojang;
use vx_net::downloader::{is_valid, Downloader, Item};

pub const API_LINE: &str = "0.1.";
/// A build id becomes a path, so reject separators and dot names (the regex alone allows "..").
fn plain_build_id(id: &str) -> VxResult<()> {
    if id == "." || id == ".." || !BUILD_ID.is_match(id) {
        return Err(VxError::validation("Bad Horizon build id"));
    }
    Ok(())
}

static BUILD_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._-]{1,64}$").unwrap());
static PIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{40}$").unwrap());
pub const BUILD_FILE: &str = "vortexmc-build.json";
pub const RESOURCES_MARK: &str = "horizon-resources.json";
pub const PROGRAMS: &[&str] = &[
    "horizon-client",
    "horizon-prepare",
    "horizon-server",
    "horizon-ctl",
];
pub const CLIENT_NEEDS: &[&str] = &["--resources", "--game-dir", "--home"];
pub const PREPARE_NEEDS: &[&str] = &[
    "--prepare",
    "--server-jar",
    "--output",
    "--complete",
    "--progress",
    "--java-home",
    "--check",
];
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(60);
pub const PINNED_JSON: &str = "https://piston-meta.mojang.com/v1/packages/{sha1}/{version}.json";

/// `HorizonSetup`: something the player has to do on the Horizon page before this works.
pub fn setup_err(message: impl Into<String>) -> VxError {
    VxError::new("horizon_setup", message)
}

/// What a Horizon launch runs.
#[derive(Debug, Clone)]
pub struct HorizonPlan {
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub stdin: Option<Vec<u8>>,
    pub build: Value,
    /// added to the game's environment: an offline skin for the player's name
    pub env: Option<HashMap<String, String>>,
}

/// Horizon draws an offline player's skin and cape from these. A build that predates them ignores them.
pub fn offline_skin_env(look: &Value) -> HashMap<String, String> {
    let mut env = HashMap::new();
    if vx_core::bridge::truthy(&look["skin"]) {
        env.insert("HORIZON_OFFLINE_SKIN".into(), crate::pystr(&look["skin"]));
        let model = if look["model"] == "slim" {
            "slim"
        } else {
            "classic"
        };
        env.insert("HORIZON_OFFLINE_SKIN_MODEL".into(), model.into());
    }
    if vx_core::bridge::truthy(&look["cape"]) {
        env.insert("HORIZON_OFFLINE_CAPE".into(), crate::pystr(&look["cape"]));
    }
    env
}

/// What each Launch API exit code asks a launcher to show.
pub fn exit_hint(code: i32) -> Option<String> {
    match code {
        2 => Some(
            "Horizon refused the launch options. This is a VortexMC bug, please report it.".into(),
        ),
        1 | 101 => Some(
            "Horizon stopped on an error. The crash report's path is on the last line above."
                .into(),
        ),
        _ => None,
    }
}

pub fn lists(reply: &Value, option: &str) -> bool {
    reply["options"]
        .as_array()
        .is_some_and(|o| o.iter().any(|o| o.is_object() && o["name"] == option))
}

pub fn missing(reply: &Value, options: &[&str]) -> Vec<String> {
    options
        .iter()
        .filter(|o| !lists(reply, o))
        .map(|o| o.to_string())
        .collect()
}

fn installed_of(b: &Value) -> f64 {
    match &b["installed"] {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.parse().unwrap_or(0.0),
        Value::Bool(t) => *t as i64 as f64,
        _ => 0.0,
    }
}

type Latest = Box<dyn Fn() -> VxResult<Release> + Send + Sync>;
type SetupHook = Box<dyn Fn(&Span) -> VxResult<Value> + Send + Sync>;
type GameInstall = Box<dyn Fn(&Value, &Path) -> VxResult<()> + Send + Sync>;
type JavaFind = Box<dyn Fn(i64) -> Option<Value> + Send + Sync>;
type Fetch = Box<dyn Fn(&str) -> VxResult<Vec<u8>> + Send + Sync>;
type CheckHook = Box<dyn Fn(&Value) -> VxResult<Option<String>> + Send + Sync>;

pub struct Horizon {
    pub root: PathBuf,
    pub tmp: PathBuf,
    pub dl: Arc<Downloader>,
    pub mojang: Arc<Mojang>,
    pub java: Arc<JavaManager>,
    pub release_url: Mutex<String>,
    pub mirror_url: Mutex<String>,
    pub backup_url: Mutex<String>,
    pub pinned_json: Mutex<String>,
    pub asset: Mutex<Option<String>>,
    /// Horizon's release keys (tests sign with their own)
    pub keys: Mutex<Vec<String>>,
    busy: Mutex<()>,
    /// which program an instance with native mods plays
    pub native: OnceLock<Weak<crate::native::HorizonNative>>,
    /// whether this instance may play this build at all
    pub channels: OnceLock<Weak<crate::channels::HorizonChannels>>,
    #[doc(hidden)]
    pub check_hook: Mutex<Option<CheckHook>>,
    #[doc(hidden)]
    pub fetch: Mutex<Option<Fetch>>,
    /// tests stand in for Mojang's installer (Python replaces `mojang.install`)
    #[doc(hidden)]
    pub install_game: Mutex<Option<GameInstall>>,
    /// tests stand in for the Java lookup (Python replaces `java.find`)
    #[doc(hidden)]
    pub find_java: Mutex<Option<JavaFind>>,
    /// tests answer `latest` themselves (Python replaces it on the instance)
    #[doc(hidden)]
    pub latest_hook: Mutex<Option<Latest>>,
    /// tests answer `setup` themselves
    #[doc(hidden)]
    pub setup_hook: Mutex<Option<SetupHook>>,
    /// backs up an instance's worlds before its build changes (set by the bridge, which owns the backups)
    pub world_backup: OnceLock<WorldBackup>,
}

/// Backs up one instance's worlds; an error stops the build change it guards.
pub type WorldBackup = Arc<dyn Fn(&str) -> VxResult<()> + Send + Sync>;

impl Horizon {
    pub fn new(
        paths: &vx_core::paths::Paths,
        dl: Arc<Downloader>,
        mojang: Arc<Mojang>,
        java: Arc<JavaManager>,
    ) -> Arc<Self> {
        Arc::new(Self {
            root: paths.root.join("horizon"),
            tmp: paths.tmp_dir(),
            dl,
            mojang,
            java,
            release_url: Mutex::new(RELEASE_URL.into()),
            mirror_url: Mutex::new(MIRROR_URL.into()),
            backup_url: Mutex::new(BACKUP_RELEASES_URL.into()),
            pinned_json: Mutex::new(PINNED_JSON.into()),
            asset: Mutex::new(crate::release::host_asset().map(String::from)),
            keys: Mutex::new(RELEASE_KEYS.iter().map(|k| k.to_string()).collect()),
            busy: Mutex::new(()),
            native: OnceLock::new(),
            channels: OnceLock::new(),
            check_hook: Mutex::new(None),
            fetch: Mutex::new(None),
            install_game: Mutex::new(None),
            find_java: Mutex::new(None),
            latest_hook: Mutex::new(None),
            setup_hook: Mutex::new(None),
            world_backup: OnceLock::new(),
        })
    }

    fn native(&self) -> Option<Arc<crate::native::HorizonNative>> {
        self.native.get().and_then(Weak::upgrade)
    }

    fn channels(&self) -> Option<Arc<crate::channels::HorizonChannels>> {
        self.channels.get().and_then(Weak::upgrade)
    }

    // --- layout ---
    pub fn build_dir(&self, build_id: &str) -> VxResult<PathBuf> {
        plain_build_id(build_id)?;
        Ok(self.root.join("builds").join(build_id))
    }

    pub fn prepared_dir(&self, build_id: &str) -> VxResult<PathBuf> {
        self.build_dir(build_id)?;
        Ok(self.root.join("prepared").join(build_id))
    }

    pub fn server_jar(&self, version: &str) -> VxResult<PathBuf> {
        let name = name_of(&self.mojang.version_dir(version)?);
        Ok(self.root.join("server-jars").join(format!("{name}.jar")))
    }

    // --- builds ---
    /// Installed builds, newest first.
    pub fn builds(&self) -> Vec<Value> {
        let mut found: Vec<Value> = Vec::new();
        for d in list_dir(&self.root.join("builds")) {
            let name = name_of(&d);
            if let Some(mut data) =
                read_json(&d.join(BUILD_FILE)).filter(|v| v.is_object() && v["id"] == name.as_str())
            {
                let prepared = self
                    .prepared_dir(&name)
                    .map(|p| p.join(RESOURCES_MARK).is_file())
                    .unwrap_or(false);
                data["prepared"] = json!(prepared);
                found.push(data);
            }
        }
        // a stable sort on -installed; equal times keep directory order
        found.sort_by(|a, b| {
            installed_of(b)
                .partial_cmp(&installed_of(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        found
    }

    /// Empty means the newest build; anything else must be a plain name of an installed build.
    pub fn check_build_id(&self, build_id: &str) -> VxResult<()> {
        if build_id.is_empty() {
            return Ok(());
        }
        plain_build_id(build_id)?;
        if self.builds().iter().any(|b| b["id"] == build_id) {
            return Ok(());
        }
        Err(VxError::validation("That Horizon build is not installed"))
    }

    pub fn build(&self, build_id: &str) -> VxResult<Value> {
        let builds = self.builds();
        if builds.is_empty() {
            return Err(setup_err("Install Horizon on the Horizon page first"));
        }
        if build_id.is_empty() {
            return Ok(builds[0].clone());
        }
        builds
            .into_iter()
            .find(|b| b["id"] == build_id)
            .ok_or_else(|| {
                setup_err(format!(
                "Horizon build {build_id} is not installed. Pick another in the instance settings."
            ))
            })
    }

    pub fn program(&self, build_id: &str, name: &str) -> VxResult<PathBuf> {
        Ok(self.build_dir(build_id)?.join(format!("{name}{EXE}")))
    }

    fn fetch_bytes(&self, url: &str) -> VxResult<Vec<u8>> {
        if let Some(f) = self.fetch.lock().unwrap().as_ref() {
            return f(url);
        }
        vx_net::net::fetch_bytes(url, 2, vx_net::net::MAX_BYTES)
    }

    fn fetch_backup_bytes(&self, url: &str) -> VxResult<Vec<u8>> {
        if let Some(f) = self.fetch.lock().unwrap().as_ref() {
            return f(url);
        }
        let configured = self.backup_url.lock().unwrap().clone();
        let token = crate::backup_auth::env_token();
        let token = crate::backup_auth::token_for(url, &configured, token.as_deref());
        vx_net::net::fetch_bytes_with_bearer(url, 2, vx_net::net::MAX_BYTES, token)
    }

    pub fn latest(&self) -> VxResult<Release> {
        if let Some(f) = self.latest_hook.lock().unwrap().as_ref() {
            return f();
        }
        let Some(asset) = self.asset.lock().unwrap().clone() else {
            return Err(VxError::error(
                "Horizon publishes no build for this computer",
            ));
        };
        // asked every time, so GitHub (horizon-rust/horizon) takes over again by itself once it answers
        self.github_release(&asset)
            .or_else(|first| self.fallback_release(&asset, first))
    }

    fn fallback_release(&self, asset: &str, first: VxError) -> VxResult<Release> {
        // an unreachable or outdated mirror/backup says nothing new; a refused signature does
        match self.mirror_release(asset) {
            Ok(r) if !self.outdated(&r) => return Ok(r),
            Err(e) if !e.is_network() => return Err(e),
            _ => {}
        }
        match self.backup_release(asset) {
            Ok(r) if !self.outdated(&r) => Ok(r),
            Err(e) if !e.is_network() => Err(e),
            _ => Err(first),
        }
    }

    fn github_release(&self, asset: &str) -> VxResult<Release> {
        let url = self.release_url.lock().unwrap().clone();
        let data: Value = serde_json::from_slice(&self.fetch_bytes(&url)?).map_err(|_| {
            VxError::network(format!("{} sent invalid data", host_label(&url)))
                .with_details(json!({"url": url}))
        })?;
        let keys = self.keys.lock().unwrap().clone();
        read_release(&data, asset, &|u| self.fetch_bytes(u), &keys)
    }

    fn mirror_release(&self, asset: &str) -> VxResult<Release> {
        let base = self.mirror_url.lock().unwrap().clone();
        let keys = self.keys.lock().unwrap().clone();
        read_mirror(&base, asset, &|u| self.fetch_bytes(u), &keys)
    }

    fn backup_release(&self, asset: &str) -> VxResult<Release> {
        let url = self.backup_url.lock().unwrap().clone();
        let data: Value =
            serde_json::from_slice(&self.fetch_backup_bytes(&url)?).map_err(|_| {
                VxError::network(format!("{} sent invalid data", host_label(&url)))
                    .with_details(json!({"url": url}))
            })?;
        let keys = self.keys.lock().unwrap().clone();
        read_backup_releases(&data, asset, &|u| self.fetch_backup_bytes(u), &keys)
    }

    /// The mirror can lag behind GitHub: it must not put a build older than an installed one in front of it.
    fn outdated(&self, release: &Release) -> bool {
        self.builds().iter().any(|b| {
            let id = crate::pystr(&b["id"]);
            id != release.id && !crate::channels::newer(&release.id, &id)
        })
    }

    /// The Launch API handshake. Runs nothing else, so it is safe on a fresh build.
    fn ask(&self, program: &Path) -> VxResult<Value> {
        let name = name_of(program);
        let cwd = program.parent().unwrap_or(Path::new("."));
        let ran = run_capture(
            &[
                program.to_string_lossy().into_owned(),
                "--launch-api".into(),
            ],
            cwd,
            CHECK_TIMEOUT,
            None,
        )
        .map_err(|e| VxError::error(format!("{name} does not run on this computer: {e}")))?;
        let reply: Value = serde_json::from_slice(&ran.stdout)
            .map_err(|e| VxError::error(format!("{name} does not run on this computer: {e}")))?;
        if ran.code != 0 || !reply.is_object() {
            let text = String::from_utf8_lossy(&ran.stderr).trim().to_string();
            let why = if text.is_empty() {
                ran.code.to_string()
            } else {
                text
            };
            return Err(VxError::error(format!(
                "{name} does not run on this computer: {why}"
            )));
        }
        let api = match &reply["launch_api"] {
            Value::Null => String::new(),
            v => crate::pystr(v),
        };
        if !api.starts_with(API_LINE) {
            return Err(VxError::error(format!(
                "This Horizon build speaks Launch API {}; VortexMC supports {API_LINE}x. Update VortexMC.",
                crate::pystr(&reply["launch_api"])
            )));
        }
        Ok(reply)
    }

    /// The one-button path: the current build, its Minecraft and Java, and its resources.
    pub fn setup(&self, task: &Span) -> VxResult<Value> {
        if let Some(f) = self.setup_hook.lock().unwrap().as_ref() {
            return f(task);
        }
        let _g = self.exclusive()?;
        let build = self.install(&task.sub(0.0, 0.2))?;
        if build["prepared"] == true && self.check(&build)?.is_none() {
            return Ok(build);
        }
        self.prepare_build(&build, &task.sub(0.2, 1.0))
    }

    pub fn prepare(&self, task: &Span, build_id: &str) -> VxResult<Value> {
        let _g = self.exclusive()?;
        let build = self.build(build_id)?;
        self.prepare_build(&build, task)
    }

    fn exclusive(&self) -> VxResult<std::sync::MutexGuard<'_, ()>> {
        self.busy
            .try_lock()
            .map_err(|_| VxError::validation("Horizon is still installing or preparing a build. Wait for it to finish, then try again."))
    }

    pub fn install(&self, task: &Span) -> VxResult<Value> {
        task.update(Some(0.0), Some("Reading the current build"));
        let release = self.latest()?;
        task.check_cancelled()?;
        let dest = self.build_dir(&release.id)?;
        if dest.join(BUILD_FILE).is_file() {
            return self.build(&release.id);
        }
        let work = self.tmp.join(format!("horizon-{}", release.id));
        crate::rmtree(&work);
        let r = (|| {
            let archive = work.join(&release.asset);
            let item = Item {
                size: (release.size > 0).then_some(release.size),
                sha256: Some(release.sha256.clone()),
                ..Item::new(&release.url, &archive)
            };
            let configured = self.backup_url.lock().unwrap().clone();
            let token = crate::backup_auth::env_token();
            match crate::backup_auth::token_for(&release.url, &configured, token.as_deref()) {
                Some(bearer) => crate::backup_auth::download(&item, bearer)?,
                None => {
                    self.dl.run(
                        &[item],
                        Some(task.task),
                        task.run_opts("Horizon", 0.0, 0.9, true),
                    )?;
                }
            }
            task.check_cancelled()?;
            task.update(Some(0.9), Some("Unpacking"));
            self.unpack(&archive, &work.join("unpacked"), &dest, &release)
        })();
        crate::rmtree(&work);
        r?;
        self.build(&release.id)
    }

    fn unpack(
        &self,
        archive: &Path,
        unpacked: &Path,
        dest: &Path,
        release: &Release,
    ) -> VxResult<()> {
        std::fs::create_dir_all(unpacked).map_err(|e| crate::fs_err(&e, unpacked))?;
        vx_core::security::safe_extract(archive, unpacked)?;
        let entries = list_dir(unpacked);
        let top = if entries.len() == 1 && entries[0].is_dir() {
            entries[0].clone()
        } else {
            unpacked.to_path_buf()
        };
        if !top.join(format!("horizon-client{EXE}")).is_file()
            || !top.join(format!("horizon-prepare{EXE}")).is_file()
        {
            return Err(VxError::error(
                "The Horizon download is missing its programs",
            ));
        }
        #[cfg(unix)]
        for name in PROGRAMS {
            // zip archives lose the executable bit
            use std::os::unix::fs::PermissionsExt;
            let path = top.join(format!("{name}{EXE}"));
            if let Ok(m) = std::fs::metadata(&path) {
                if m.is_file() {
                    let mut p = m.permissions();
                    p.set_mode(p.mode() | 0o111);
                    let _ = std::fs::set_permissions(&path, p);
                }
            }
        }
        let client = self.ask(&top.join(format!("horizon-client{EXE}")))?;
        let prep = self.ask(&top.join(format!("horizon-prepare{EXE}")))?;
        for (reply, needed) in [(&client, CLIENT_NEEDS), (&prep, PREPARE_NEEDS)] {
            let gaps = missing(reply, needed);
            if !gaps.is_empty() {
                return Err(VxError::error(format!(
                    "This Horizon build lacks options VortexMC needs: {}",
                    gaps.join(", ")
                )));
            }
        }
        if !prep["minecraft"].is_string()
            || prep["java_major"].as_i64().is_none()
            || prep["java_major"].is_boolean()
        {
            return Err(VxError::error(
                "This Horizon build does not say which Minecraft it needs",
            ));
        }
        let horizon = match &client["horizon"] {
            Value::Null => String::new(),
            v => crate::pystr(v),
        };
        let record = json!({
            "id": release.id, "title": release.title, "installed": now(), "sha256": release.sha256,
            "horizon": horizon, "launch_api": crate::pystr(&client["launch_api"]),
            "minecraft": prep["minecraft"], "java_major": prep["java_major"],
            "client": client, "prepare": prep,
        });
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        crate::rmtree(dest);
        place_build(&top, dest, &record)
    }

    /// Removes a build and its prepared resources. Refuses an unknown id and a build in use (the caller checks
    /// `removal_blockers` first). The build's record goes first, so a failure part-way leaves it unlisted: a retry
    /// or a reinstall cleans up what is left.
    pub fn remove(&self, build_id: &str) -> VxResult<()> {
        let _g = self.exclusive()?;
        if build_id.is_empty() || !self.builds().iter().any(|b| b["id"] == build_id) {
            return Err(VxError::validation("That Horizon build is not installed"));
        }
        let dir = self.build_dir(build_id)?;
        let record = dir.join(BUILD_FILE);
        if record.exists() {
            std::fs::remove_file(&record).map_err(|e| {
                VxError::fs(format!(
                    "Could not remove the build. Is it running? ({})",
                    crate::os_text(&e, &record.to_string_lossy())
                ))
            })?;
        }
        for path in [self.prepared_dir(build_id)?, dir] {
            if path.exists() {
                std::fs::remove_dir_all(&path).map_err(|e| {
                    VxError::fs(format!(
                        "Could not remove the build. Is it running? ({})",
                        crate::os_text(&e, &path.to_string_lossy())
                    ))
                })?;
            }
        }
        Ok(())
    }

    /// Takes the world backup that must exist before an instance's build changes. Refuses the change when it fails.
    pub fn before_build_change(&self, instance_id: &str) -> VxResult<()> {
        match self.world_backup.get() {
            Some(backup) => backup(instance_id),
            None => Ok(()),
        }
    }

    // --- game files and resources ---
    /// The version JSON this build pins, and where it is saved.
    fn pinned_meta(&self, build: &Value) -> VxResult<(Value, PathBuf)> {
        let version = crate::pystr(&build["minecraft"]);
        let lock = read_json(
            &self
                .build_dir(build["id"].as_str().unwrap_or(""))?
                .join("research-lock.json"),
        );
        let pin = lock
            .as_ref()
            .and_then(|l| l.get("minecraft"))
            .filter(|m| vx_core::bridge::truthy(m))
            .and_then(|m| m.get("manifest_sha1"))
            .and_then(Value::as_str)
            .filter(|p| PIN.is_match(p))
            .map(String::from)
            .ok_or_else(|| {
                VxError::error("This Horizon build does not say which Minecraft files it needs")
            })?;
        let path = self.root.join("minecraft").join(format!(
            "{}-{pin}.json",
            name_of(&self.mojang.version_dir(&version)?)
        ));
        let item = Item {
            sha1: Some(pin.clone()),
            ..Item::new("", &path)
        };
        if !is_valid(&item, true) {
            let url = self
                .pinned_json
                .lock()
                .unwrap()
                .replace("{sha1}", &pin)
                .replace("{version}", &version);
            let (_, raw) = vx_net::net::fetch_json(&url, Some(&pin))?;
            write_bytes(&path, &raw)?;
        }
        match read_json(&path) {
            Some(meta) if meta.is_object() => Ok((meta, path)),
            _ => Err(VxError::error(format!(
                "Could not read the Minecraft {version} version file"
            ))),
        }
    }

    /// Client, libraries, assets and server jar; what the shared cache already holds is not fetched.
    fn game_files(&self, build: &Value, task: &Span) -> VxResult<Vec<String>> {
        let version = crate::pystr(&build["minecraft"]);
        task.update(Some(0.0), Some(&format!("Getting Minecraft {version}")));
        let (meta, path) = self.pinned_meta(build)?;
        // shortcut: Mojang's installer reports progress on the whole task, not on this stage of it
        match self.install_game.lock().unwrap().as_ref() {
            Some(f) => f(&meta, &self.root.join("minecraft"))?,
            None => {
                self.mojang
                    .install(&meta, &self.root.join("minecraft"), Some(task.task), false)?;
            }
        }
        let spec = &meta["downloads"]["server"];
        if !spec.is_object() || !vx_core::bridge::truthy(&spec["url"]) {
            return Err(VxError::error(format!(
                "Minecraft {version} lists no server jar"
            )));
        }
        let jar = self.server_jar(&version)?;
        let item = Item {
            size: spec["size"].as_u64(),
            sha1: spec["sha1"].as_str().map(String::from),
            ..Item::new(crate::pystr(&spec["url"]), &jar)
        };
        self.dl.run(
            &[item],
            Some(task.task),
            task.run_opts("Server jar", 0.9, 1.0, false),
        )?;
        let s = |p: &Path| p.to_string_lossy().into_owned();
        Ok(vec![
            "--version-json".into(),
            s(&path),
            "--client-jar".into(),
            s(&self.mojang.client_jar(&version)?),
            "--libraries-dir".into(),
            s(&self.mojang.libraries_dir),
            "--assets-dir".into(),
            s(&self.mojang.assets_dir),
            "--server-jar".into(),
            s(&jar),
        ])
    }

    fn prepare_build(&self, build: &Value, task: &Span) -> VxResult<Value> {
        let id = build["id"].as_str().unwrap_or("").to_string();
        let files = self.game_files(build, &task.sub(0.0, 0.5))?;
        task.check_cancelled()?;
        let major = build["java_major"].as_i64().unwrap_or(0);
        let found = match self.find_java.lock().unwrap().as_ref() {
            Some(f) => f(major),
            None => self.java.find(major, &host_arch()),
        };
        let java = match found {
            Some(j) => j,
            None => {
                let s = task.sub(0.5, 0.6);
                self.java
                    .install(major, Some(task.task), Some(&host_arch()), (s.lo, s.hi))?
            }
        };
        let output = self.prepared_dir(&id)?;
        std::fs::create_dir_all(&output).map_err(|e| crate::fs_err(&e, &output))?;
        task.update(Some(0.6), Some("Preparing resources"));
        let java_home = Path::new(java["path"].as_str().unwrap_or(""))
            .parent()
            .and_then(Path::parent)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut command = vec![
            self.program(&id, "horizon-prepare")?
                .to_string_lossy()
                .into_owned(),
            "--prepare".into(),
        ];
        command.extend(files);
        command.extend([
            "--output".into(),
            output.to_string_lossy().into_owned(),
            "--complete".into(),
            "--progress".into(),
            "json".into(),
            "--java-home".into(),
            java_home,
        ]);
        crate::prepare::run_preparer(&command, &self.build_dir(&id)?, task, (0.6, 1.0))?;
        self.build(&id)
    }

    /// None when ready, else what is missing.
    pub fn check(&self, build: &Value) -> VxResult<Option<String>> {
        if let Some(h) = self.check_hook.lock().unwrap().as_ref() {
            return h(build);
        }
        let id = build["id"].as_str().unwrap_or("");
        let ran = run_capture(
            &[
                self.program(id, "horizon-prepare")?
                    .to_string_lossy()
                    .into_owned(),
                "--check".into(),
                "--output".into(),
                self.prepared_dir(id)?.to_string_lossy().into_owned(),
            ],
            &self.build_dir(id)?,
            CHECK_TIMEOUT,
            None,
        )
        .map_err(|e| VxError::error(format!("Could not check Horizon's resources: {e}")))?;
        if ran.code == 0 {
            return Ok(None);
        }
        let raw = if ran.stdout.is_empty() {
            ran.stderr
        } else {
            ran.stdout
        };
        let text = String::from_utf8_lossy(&raw).trim().to_string();
        Ok(Some(match text.lines().next() {
            Some(l) if !text.is_empty() => l.to_string(),
            _ => format!("code {}", ran.code),
        }))
    }

    // --- launching ---
    /// Quick and before a game session exists, so an unfinished setup is not reported as a crash.
    pub fn require_prepared(&self, instance: &Value, plain: bool) -> VxResult<()> {
        if let Some(c) = self.channels() {
            c.check(instance)?;
        }
        // Safe mode plays the base: a stale mod build is no obstacle
        let base = if plain {
            self.pinned(instance)?
        } else {
            self.modded(instance)?.1
        };
        let chosen = if base.is_empty() {
            chosen(instance)
        } else {
            base
        };
        let build = self.build(&chosen)?;
        if build["prepared"] != true {
            return Err(setup_err(
                "Horizon is not ready yet. Finish setting it up on the Horizon page.",
            ));
        }
        Ok(())
    }

    /// The modded program and the base it was built from: a build keeps reading its own base's resources.
    fn modded(&self, instance: &Value) -> VxResult<(Option<PathBuf>, String)> {
        if let Some(n) = self.native() {
            if let Some((p, base)) = n.client_for(instance)? {
                return Ok((Some(p), base));
            }
        }
        Ok((None, self.pinned(instance)?))
    }

    /// The official build under a Native instance. It plays this with its mods off, so its worlds never jump ahead.
    fn pinned(&self, instance: &Value) -> VxResult<String> {
        match self.native() {
            Some(n) if instance["horizon_channel"] == "native" => Ok(crate::pystr(
                &n.base_of(instance["id"].as_str().unwrap_or(""))?["id"],
            )),
            _ => Ok(String::new()),
        }
    }

    pub fn plan(
        &self,
        instance: &Value,
        account: &Value,
        game_dir: &Path,
        session: Option<&Value>,
        look: &Value,
    ) -> VxResult<HorizonPlan> {
        if let Some(c) = self.channels() {
            c.check(instance)?;
        }
        let (modded, base) = self.modded(instance)?;
        let pick = if base.is_empty() {
            chosen(instance)
        } else {
            base
        };
        let build = self.build(&pick)?;
        if let Some(gap) = self.check(&build)? {
            return Err(setup_err(format!(
                "Horizon's resources need preparing ({gap}). Open the Horizon page."
            )));
        }
        let id = build["id"].as_str().unwrap_or("").to_string();
        let reply = &build["client"];
        let program = match modded {
            Some(p) => p,
            None => self.program(&id, "horizon-client")?,
        };
        let gd = game_dir.to_string_lossy().into_owned();
        let mut command = vec![
            program.to_string_lossy().into_owned(),
            "--resources".into(),
            self.prepared_dir(&id)?.to_string_lossy().into_owned(),
            "--game-dir".into(),
            gd.clone(),
            "--home".into(),
            gd,
        ];
        let (w, h) = (&instance["width"], &instance["height"]);
        if vx_core::bridge::truthy(w)
            && vx_core::bridge::truthy(h)
            && lists(reply, "--width")
            && lists(reply, "--height")
        {
            command.extend([
                "--width".into(),
                crate::pystr(w),
                "--height".into(),
                crate::pystr(h),
            ]);
        }
        let mut stdin = None;
        match session {
            Some(s) if vx_core::bridge::truthy(s) && lists(reply, "--session-stdin") => {
                command.push("--session-stdin".into());
                // never on the command line
                stdin =
                    Some(vx_core::pyjson::dumps(s, vx_core::pyjson::Style::Default).into_bytes());
            }
            _ => {
                // An offline name has no Launch API option; this is the file the game keeps it in.
                let path = game_dir.join("horizon-player.txt");
                crate::store::write_text(
                    &path,
                    &format!("name:{}\n", crate::pystr(&account["name"])),
                )
                .map_err(|e| crate::fs_err(&e, &path))?;
            }
        }
        let env = if stdin.is_none() {
            Some(offline_skin_env(look))
        } else {
            None
        };
        Ok(HorizonPlan {
            command,
            cwd: game_dir.to_path_buf(),
            stdin,
            build,
            env,
        })
    }

    pub fn mods(&self, game_dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = list_dir(&game_dir.join("horizon-mods"))
            .into_iter()
            .filter(|p| {
                crate::bundle::suffix(&name_of(p)) == ".hmod"
                    || p.join("horizon-mod.toml").is_file()
            })
            .map(|p| name_of(&p))
            .collect();
        out.sort();
        out
    }

    pub fn status(&self) -> Value {
        let builds = self.builds();
        let newest = builds.first();
        let step = match newest {
            None => "install",
            Some(b) if b["prepared"] == true => "ready",
            Some(_) => "prepare",
        };
        let keys = [
            "id",
            "title",
            "horizon",
            "minecraft",
            "launch_api",
            "prepared",
        ];
        json!({
            "supported": self.asset.lock().unwrap().is_some(),
            "step": step,
            "minecraft": newest.map(|b| b["minecraft"].clone()).unwrap_or(Value::Null),
            "builds": builds.iter().map(|b| {
                Value::Object(keys.iter().map(|k| (k.to_string(), b.get(*k).cloned().unwrap_or(Value::Null))).collect())
            }).collect::<Vec<_>>(),
        })
    }
}

/// Something that depends on a build: an instance (`id` set) or the dedicated server (`id` empty).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildUse {
    pub id: String,
    pub label: String,
    /// the build it plays or runs, as an id
    pub build: String,
    /// a Native instance pinned to its base build: it is never moved silently
    pub pinned: bool,
    pub running: bool,
    /// The instance's present modded game was built on this build, but its next build will use another base.
    pub until_rebuild: bool,
}

/// Why a build cannot be removed now. Empty means it can. A running user of the build blocks; so does a pin.
pub fn removal_blockers(build_id: &str, uses: &[BuildUse]) -> Vec<String> {
    uses.iter()
        .filter(|u| !build_id.is_empty() && u.build == build_id)
        .filter_map(|u| {
            if u.running {
                Some(format!("{} is running on it. Stop it first.", u.label))
            } else if u.until_rebuild {
                Some(format!(
                    "{} still plays a game built on it. Build its mods again first.",
                    u.label
                ))
            } else if u.pinned {
                Some(format!(
                    "{} is pinned to it. Move it to another build first.",
                    u.label
                ))
            } else {
                None
            }
        })
        .collect()
}

/// The official build of an instance: a Native instance's own build name is not one.
pub fn chosen(instance: &Value) -> String {
    let c = match &instance["horizon_build"] {
        v if vx_core::bridge::truthy(v) => crate::pystr(v),
        _ => String::new(),
    };
    if c.starts_with("native-") {
        String::new()
    } else {
        c
    }
}

fn host_label(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str().map(|h| match u.port() {
                Some(p) => format!("{h}:{p}"),
                None => h.to_string(),
            })
        })
        .unwrap_or_default()
}

/// Moves a build into place and writes its record last: a build is listed only once it is whole.
pub fn place_build(top: &Path, dest: &Path, record: &Value) -> VxResult<()> {
    let r = move_dir(top, dest).and_then(|_| write_json(&dest.join(BUILD_FILE), record, false));
    if r.is_err() {
        crate::rmtree(dest);
    }
    r
}

/// `shutil.move` for a folder: a rename, or a copy and delete across file systems.
pub fn move_dir(src: &Path, dst: &Path) -> VxResult<()> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // a missing source must fail here: copy_tree would quietly copy nothing
    std::fs::read_dir(src).map_err(|e| crate::fs_err(&e, src))?;
    copy_tree(src, dst, true)?;
    crate::rmtree(src);
    Ok(())
}

/// `shutil.copytree` (links kept as links when `links`, else skipped).
#[cfg_attr(not(unix), allow(clippy::only_used_in_recursion))] // links exist only on Unix
pub fn copy_tree(src: &Path, dst: &Path, links: bool) -> VxResult<()> {
    std::fs::create_dir_all(dst).map_err(|e| crate::fs_err(&e, dst))?;
    for p in list_dir(src) {
        let t = dst.join(name_of(&p));
        let meta = std::fs::symlink_metadata(&p).map_err(|e| crate::fs_err(&e, &p))?;
        if meta.file_type().is_symlink() {
            #[cfg(unix)]
            if links {
                if let Ok(target) = std::fs::read_link(&p) {
                    let _ = std::os::unix::fs::symlink(target, &t);
                }
            }
            continue;
        }
        if meta.is_dir() {
            copy_tree(&p, &t, links)?;
        } else {
            std::fs::copy(&p, &t).map_err(|e| crate::fs_err(&e, &p))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_build_id_rejects_paths() {
        assert!(plain_build_id("nightly-2026.12").is_ok());
        for bad in ["..", ".", "a/b", "a\\b", "../x", ""] {
            assert!(plain_build_id(bad).is_err(), "{bad}");
        }
    }
    use base64::Engine;
    use ed25519_dalek::{Signer, SigningKey};

    fn signed_fixture(
        key: &SigningKey,
        asset: &str,
        sha: &str,
        sums_url: &str,
        sig_url: &str,
    ) -> (Value, Vec<u8>, Vec<u8>) {
        let sums = format!("{sha}  {asset}\n").into_bytes();
        let mut msg = crate::release::NIGHTLY_MESSAGE.to_vec();
        msg.extend_from_slice(&sums);
        let sig = base64::engine::general_purpose::STANDARD
            .encode(key.sign(&msg).to_bytes())
            .into_bytes();
        let rel = json!({
            "name": "Nightly 2026-12-15 · abc1234",
            "tag_name": "nightly-2026-12-15-abc1234",
            "draft": false,
            "assets": [
                {"name": asset, "size": 123, "browser_download_url": "https://example.invalid/asset"},
                {"name": crate::release::SUMS, "size": sums.len(), "browser_download_url": sums_url},
                {"name": crate::release::SIGNATURE, "size": sig.len(), "browser_download_url": sig_url},
            ]
        });
        (rel, sums, sig)
    }

    fn test_horizon(dir: &Path, key: &SigningKey) -> Arc<Horizon> {
        let paths = vx_core::paths::Paths::new(dir.to_path_buf());
        let dl = Arc::new(Downloader::new(Arc::new(|| 1), None, None));
        let mojang = Arc::new(Mojang::new(paths.clone(), dl.clone(), None));
        let java = Arc::new(JavaManager::new(paths.clone(), dl.clone()));
        let h = Horizon::new(&paths, dl, mojang, java);
        let pub_b64 =
            base64::engine::general_purpose::STANDARD.encode(key.verifying_key().to_bytes());
        *h.keys.lock().unwrap() = vec![pub_b64];
        *h.asset.lock().unwrap() = Some("horizon-linux-x86_64.tar.gz".into());
        h
    }

    #[test]
    fn a_build_is_listed_only_with_its_record_written_last() {
        let dir = tempfile::tempdir().unwrap();
        let (top, dest) = (dir.path().join("top"), dir.path().join("builds/b1"));
        std::fs::create_dir_all(&top).unwrap();
        std::fs::write(top.join("horizon-client"), b"x").unwrap();
        assert!(!top.join(BUILD_FILE).exists());
        place_build(&top, &dest, &json!({"id": "b1"})).unwrap();
        assert_eq!(read_json(&dest.join(BUILD_FILE)).unwrap()["id"], "b1");
        assert!(dest.join("horizon-client").is_file());
        // a failed move leaves nothing behind to be listed
        let dest2 = dir.path().join("builds/b2");
        assert!(place_build(&dir.path().join("missing"), &dest2, &json!({"id": "b2"})).is_err());
        assert!(!dest2.join(BUILD_FILE).exists());
    }

    fn use_of(id: &str, build: &str, pinned: bool, running: bool) -> BuildUse {
        BuildUse {
            id: id.into(),
            label: format!("Instance {id}"),
            build: build.into(),
            pinned,
            running,
            until_rebuild: false,
        }
    }

    #[test]
    fn a_build_in_use_by_a_running_game_or_a_pin_is_refused() {
        let uses = [
            use_of("run", "nightly-1", false, true),
            use_of("pin", "nightly-1", true, false),
            use_of("idle", "nightly-1", false, false),
            use_of("other", "nightly-2", false, true),
        ];
        let blockers = removal_blockers("nightly-1", &uses);
        assert_eq!(blockers.len(), 2, "{blockers:?}");
        assert!(blockers[0].contains("Instance run") && blockers[0].contains("Stop it first"));
        assert!(blockers[1].contains("Instance pin") && blockers[1].contains("pinned"));
        assert!(removal_blockers("nightly-3", &uses).is_empty());
        assert!(removal_blockers("", &uses).is_empty());
    }

    #[test]
    fn a_game_still_built_on_a_build_blocks_its_removal_until_rebuilt() {
        let mut stale = use_of("native", "nightly-1", true, false);
        stale.until_rebuild = true;
        let uses = [stale, use_of("idle", "nightly-2", false, false)];
        let blockers = removal_blockers("nightly-1", &uses);
        assert_eq!(
            blockers,
            vec!["Instance native still plays a game built on it. Build its mods again first."]
        );
        assert!(removal_blockers("nightly-2", &uses).is_empty());
    }

    #[test]
    fn removing_a_build_drops_its_record_and_refuses_unknown_ids() {
        let dir = tempfile::tempdir().unwrap();
        let key = SigningKey::from_bytes(&[7; 32]);
        let h = test_horizon(dir.path(), &key);
        let build = h.root.join("builds/nightly-1");
        let prepared = h.root.join("prepared/nightly-1");
        std::fs::create_dir_all(&build).unwrap();
        std::fs::create_dir_all(&prepared).unwrap();
        write_json(&build.join(BUILD_FILE), &json!({"id": "nightly-1"}), false).unwrap();
        std::fs::write(prepared.join(RESOURCES_MARK), b"{}").unwrap();
        h.remove("nightly-1").unwrap();
        assert!(!build.exists() && !prepared.exists());
        assert!(h.remove("nightly-1").is_err(), "already gone");
        for bad in ["..", ".", "", "../builds"] {
            assert!(h.remove(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_build_change_waits_for_its_world_backup_and_stops_if_it_fails() {
        let dir = tempfile::tempdir().unwrap();
        let key = SigningKey::from_bytes(&[7; 32]);
        let h = test_horizon(dir.path(), &key);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        assert!(h
            .world_backup
            .set(Arc::new(move |id: &str| {
                log.lock().unwrap().push(id.to_string());
                Ok(())
            }))
            .is_ok());
        h.before_build_change("inst-1").unwrap();
        assert_eq!(*seen.lock().unwrap(), vec!["inst-1".to_string()]);

        let failing = test_horizon(dir.path(), &key);
        assert!(failing
            .world_backup
            .set(Arc::new(|_: &str| Err(VxError::error("disk full"))))
            .is_ok());
        let err = failing.before_build_change("inst-1").unwrap_err();
        assert!(err.message.contains("disk full"));
    }

    #[test]
    fn latest_prefers_primary_then_falls_back_to_backup_repo() {
        let dir = tempfile::tempdir().unwrap();
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let asset = "horizon-linux-x86_64.tar.gz";
        let main_sha = "1".repeat(64);
        let backup_sha = "2".repeat(64);
        let (main_rel, main_sums, main_sig) = signed_fixture(
            &key,
            asset,
            &main_sha,
            "https://main.invalid/SHA256SUMS",
            "https://main.invalid/SHA256SUMS.sig",
        );
        let (backup_rel, backup_sums, backup_sig) = signed_fixture(
            &key,
            asset,
            &backup_sha,
            "https://backup.invalid/SHA256SUMS",
            "https://backup.invalid/SHA256SUMS.sig",
        );

        // 1. Primary (horizon-rust/horizon) succeeds -> used directly.
        let h = test_horizon(dir.path(), &key);
        let m_rel = main_rel.clone();
        let m_sums = main_sums.clone();
        let m_sig = main_sig.clone();
        let b_rel = backup_rel.clone();
        let b_sums = backup_sums.clone();
        let b_sig = backup_sig.clone();
        *h.fetch.lock().unwrap() = Some(Box::new(move |url| match url {
            u if u == RELEASE_URL => Ok(serde_json::to_vec(&m_rel).unwrap()),
            "https://main.invalid/SHA256SUMS" => Ok(m_sums.clone()),
            "https://main.invalid/SHA256SUMS.sig" => Ok(m_sig.clone()),
            u if u == BACKUP_RELEASES_URL => Ok(serde_json::to_vec(&json!([b_rel])).unwrap()),
            "https://backup.invalid/SHA256SUMS" => Ok(b_sums.clone()),
            "https://backup.invalid/SHA256SUMS.sig" => Ok(b_sig.clone()),
            other => Err(VxError::network(format!("down: {other}"))),
        }));
        let primary = h.latest().unwrap();
        assert_eq!(primary.sha256, main_sha);

        // 2. Primary + mirror unreachable -> backup repo (PABLO-EXT0/horizon-backup) serves nightly-*.
        let b_rel = backup_rel;
        let b_sums = backup_sums;
        let b_sig = backup_sig;
        *h.fetch.lock().unwrap() = Some(Box::new(move |url| match url {
            u if u == BACKUP_RELEASES_URL => Ok(serde_json::to_vec(&json!([
                {"tag_name": "source-horizon-2026-12-horizon-rust", "draft": false, "assets": []},
                b_rel
            ]))
            .unwrap()),
            "https://backup.invalid/SHA256SUMS" => Ok(b_sums.clone()),
            "https://backup.invalid/SHA256SUMS.sig" => Ok(b_sig.clone()),
            other => Err(VxError::network(format!("unreachable: {other}"))),
        }));
        let fallback = h.latest().unwrap();
        assert_eq!(fallback.sha256, backup_sha);
    }
}
