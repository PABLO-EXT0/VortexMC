//! Build channels (horizon_channels.py): every Horizon instance is Nightly or Native, for life.
//!
//! Nightly plays official builds, updates in place and takes no mods. Native plays a build compiled from its own mods,
//! is pinned, and never moves unless the player asks. The only way across is `convert`, which makes a new instance and
//! leaves the old one alone. Everything here is enforced in the backend: the UI only explains it.

use crate::build::VERSION;
use crate::native::{channel_mismatch, read_state, HorizonNative, IsActive};
use crate::registry::FAILURE_TTL;
use crate::release::Release;
use crate::runtime::{chosen, Horizon};
use crate::{list_dir, name_of, Span};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use vx_core::audit::AuditLog;
use vx_core::{VxError, VxResult};
use vx_game::instances::{horizon_has_mods, CreateSpec, Instances};

fn build_size(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                total = total.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
            }
        }
    }
    total
}

pub const LATEST_TTL: Duration = Duration::from_secs(900);
pub const CHECK_FAILED: &str = "Could not check for a new build. You can try again later.";
pub const NOT_COPIED: &[&str] = &[
    "horizon-native-mods",
    "horizon-mods",
    "horizon-mods.txt",
    "horizon-packs",
    ".vortex",
    "mod-browser.json",
    "logs",
    "crash-reports",
];
static NIGHTLY_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^nightly-(\d{4}-\d{2}-\d{2})-").unwrap());
static TITLE_COMMIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"·\s*([0-9a-f]{7,40})\s*$").unwrap());

pub fn commit_of(build: &Value) -> String {
    let title = if vx_core::bridge::truthy(&build["title"]) {
        crate::pystr(&build["title"])
    } else {
        String::new()
    };
    TITLE_COMMIT
        .captures(&title)
        .map(|c| crate::cut(&c[1], 7))
        .unwrap_or_default()
}

/// Nightly ids start with their date. A build older than the installed one is never an update.
pub fn newer(latest_id: &str, current_id: &str) -> bool {
    if latest_id == current_id {
        return false;
    }
    match (
        NIGHTLY_DATE.captures(latest_id),
        NIGHTLY_DATE.captures(current_id),
    ) {
        (Some(a), Some(b)) => a[1] >= b[1],
        _ => true,
    }
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase())
        .unwrap_or_default()
}

/// Mod files themselves: a leftover build record is not a mod.
pub fn horizon_has_mods_only(game_dir: &Path) -> bool {
    if !game_dir
        .join(".vortex")
        .join("horizon-native.json")
        .is_file()
    {
        return horizon_has_mods(game_dir);
    }
    for (folder, suf) in [("horizon-native-mods", ".hnmod"), ("horizon-mods", ".hmod")] {
        if list_dir(&game_dir.join(folder)).iter().any(|p| {
            crate::bundle::suffix(&name_of(p)) == suf || p.join("horizon-mod.toml").is_file()
        }) {
            return true;
        }
    }
    false
}

pub struct HorizonChannels {
    pub horizon: Arc<Horizon>,
    pub native: Arc<HorizonNative>,
    pub instances: Arc<Instances>,
    pub audit: Arc<AuditLog>,
    pub is_active: Mutex<IsActive>,
    latest: Mutex<Latest>,
}

/// The last build check: a good answer, and the last failure with when it happened.
#[derive(Default)]
struct Latest {
    ok: Option<(Instant, Release)>,
    failed: Option<(Instant, VxError)>,
}

impl HorizonChannels {
    pub fn new(
        horizon: Arc<Horizon>,
        native: Arc<HorizonNative>,
        instances: Arc<Instances>,
        audit: Arc<AuditLog>,
        is_active: IsActive,
    ) -> Arc<Self> {
        let me = Arc::new(Self {
            horizon: horizon.clone(),
            native,
            instances,
            audit,
            is_active: Mutex::new(is_active),
            latest: Mutex::new(Latest::default()),
        });
        let _ = horizon.channels.set(Arc::downgrade(&me));
        me
    }

    // --- rules ---
    /// Refuses a launch whose channel disagrees with its build or its mods.
    pub fn check(&self, instance: &Value) -> VxResult<()> {
        let chosen = if vx_core::bridge::truthy(&instance["horizon_build"]) {
            crate::pystr(&instance["horizon_build"])
        } else {
            String::new()
        };
        let has_mods = horizon_has_mods_only(
            &self
                .instances
                .game_dir(instance["id"].as_str().unwrap_or(""))?,
        );
        match instance["horizon_channel"].as_str() {
            Some("nightly") => {
                if VERSION.is_match(&chosen) {
                    return Err(channel_mismatch("This is a Nightly instance, but it is set to a Native build. Pick a Nightly build in its settings."));
                }
                if has_mods {
                    return Err(channel_mismatch("This Nightly instance has Horizon mods in it, and Nightly plays unmodified. Remove them, or use Convert to Native."));
                }
            }
            Some("native") => {
                if !chosen.is_empty() && !VERSION.is_match(&chosen) {
                    return Err(channel_mismatch("This is a Native instance, but it is set to a Nightly build. Pick its own build in its settings."));
                }
                if !has_mods {
                    return Err(channel_mismatch("This Native instance has no mods. Add a mod on its Mods tab, or use Convert to Nightly to play unmodified."));
                }
            }
            _ => {
                return Err(channel_mismatch(
                    "This instance has no build channel. Restart VortexMC.",
                ))
            }
        }
        Ok(())
    }

    /// What the build picker may store.
    pub fn check_build(&self, instance_id: &str, value: &Value) -> VxResult<()> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] != "horizon" {
            return Err(VxError::validation("Only Horizon instances have a build"));
        }
        if *value == "" {
            return Ok(());
        }
        let options = self.builds(instance_id)?["options"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !options.iter().any(|o| o["value"] == *value) {
            return Err(channel_mismatch(&format!(
                "That build is not valid for this {} instance.",
                title_case(&crate::pystr(&instance["horizon_channel"]))
            )));
        }
        Ok(())
    }

    // --- what the UI shows ---
    /// Only this instance's channel. "" is the newest build within it.
    pub fn builds(&self, instance_id: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        let channel = instance["horizon_channel"].clone();
        let options: Vec<Value> = if channel == "nightly" {
            self.horizon
                .builds()
                .iter()
                .map(|b| {
                    let label = if vx_core::bridge::truthy(&b["title"]) { b["title"].clone() } else { b["id"].clone() };
                    let version = if vx_core::bridge::truthy(&b["horizon"]) { b["horizon"].clone() } else { json!("") };
                    json!({"value": b["id"], "label": label, "version": version, "commit": commit_of(b), "prepared": vx_core::bridge::truthy(&b["prepared"])})
                })
                .collect()
        } else {
            self.native.versions_for(instance_id)?
        };
        let options: Vec<Value> = options
            .into_iter()
            .map(|mut row| {
                let id = row["value"].as_str().unwrap_or("");
                let path = if channel == "nightly" {
                    self.horizon.build_dir(id)?
                } else {
                    self.native.builder.at.versions().join(id)
                };
                row["size"] = json!(build_size(&path));
                Ok(row)
            })
            .collect::<VxResult<_>>()?;
        let newest = options
            .first()
            .map(|o| o["label"].clone())
            .unwrap_or(json!(""));
        let value = if vx_core::bridge::truthy(&instance["horizon_build"]) {
            crate::pystr(&instance["horizon_build"])
        } else {
            String::new()
        };
        let mut view =
            json!({"channel": channel, "value": value, "newest": newest, "options": options});
        if channel == "native" {
            // The build the game is playing now, which the menu can show as the one in use.
            view["playing"] = json!(self
                .native
                .store(instance_id)
                .ok()
                .and_then(|store| read_state(&store)
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::to_owned))
                .unwrap_or_default());
        }
        Ok(view)
    }

    /// Which build this instance plays, in a few words, so two instances of one name can be told apart.
    pub fn subtitle(&self, instance: &Value) -> String {
        let Ok(view) = self.builds(instance["id"].as_str().unwrap_or("")) else {
            return String::new();
        };
        let chosen = view["options"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["value"] == view["value"])
            .map(|o| o["label"].clone());
        let label = chosen.unwrap_or(view["newest"].clone());
        if vx_core::bridge::truthy(&label) {
            crate::pystr(&label)
        } else {
            String::new()
        }
    }

    /// Within `LATEST_TTL` the good answer is reused; after a failure, nothing is asked again for `FAILURE_TTL`
    /// (a refresh asked by the user always asks). The network is asked with no lock held. When a check fails,
    /// the last good build is returned if there is one, otherwise the error.
    fn latest_release(&self, force: bool) -> VxResult<Release> {
        {
            let l = self.latest.lock().unwrap();
            if !force {
                if let Some((t, r)) = &l.ok {
                    if t.elapsed() <= LATEST_TTL {
                        return Ok(r.clone());
                    }
                }
                if let Some((t, e)) = &l.failed {
                    if t.elapsed() < FAILURE_TTL {
                        return match &l.ok {
                            Some((_, r)) => Ok(r.clone()),
                            None => Err(e.clone()),
                        };
                    }
                }
            }
        }
        let got = self.horizon.latest();
        let mut l = self.latest.lock().unwrap();
        match got {
            Ok(r) => {
                l.ok = Some((Instant::now(), r.clone()));
                l.failed = None;
                Ok(r)
            }
            Err(e) => {
                l.failed = Some((Instant::now(), e.clone()));
                match &l.ok {
                    Some((_, r)) => Ok(r.clone()),
                    None => Err(e),
                }
            }
        }
    }

    /// Nightly: is a newer build out. A failed check is a line of text, never a failed page.
    pub fn status(&self, instance_id: &str, force: bool) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        let mut out = json!({"channel": instance["horizon_channel"], "auto_update": vx_core::bridge::truthy(&instance["horizon_auto_update"]),
            "update_available": false, "latest": null, "current": null, "error": ""});
        if instance["horizon_channel"] != "nightly" {
            return Ok(out);
        }
        let builds = self.horizon.builds();
        let chosen = if vx_core::bridge::truthy(&instance["horizon_build"]) {
            crate::pystr(&instance["horizon_build"])
        } else {
            String::new()
        };
        let current = builds
            .iter()
            .find(|b| b["id"] == chosen.as_str())
            .or(builds.first())
            .cloned();
        out["current"] = match &current {
            Some(c) => {
                json!({"id": c["id"], "title": c.get("title").cloned().unwrap_or(Value::Null)})
            }
            None => Value::Null,
        };
        let release = match self.latest_release(force) {
            Ok(r) => r,
            Err(e) => {
                tracing::info!("No update check: {}", e.message);
                out["error"] = json!(CHECK_FAILED);
                return Ok(out);
            }
        };
        out["latest"] = json!({"id": release.id, "title": release.title});
        out["update_available"] =
            json!(current.is_some_and(|c| newer(&release.id, &crate::pystr(&c["id"]))));
        Ok(out)
    }

    // --- nightly updates ---
    /// Installs the newest Nightly. Worlds and settings live in the instance folder and are not touched.
    pub fn update(&self, instance_id: &str, task: &Span) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        if instance["horizon_channel"] != "nightly" {
            return Err(channel_mismatch(
                "Native instances are pinned. Use Check for new base version on the Mods tab.",
            ));
        }
        let before = self.effective_id(&instance);
        self.hold_followers(Some(instance_id))?;
        let build = self.horizon.setup(task)?;
        self.guard_change(instance_id, before.as_deref(), &crate::pystr(&build["id"]))?;
        let mut patch = Map::new();
        patch.insert("horizon_build".into(), json!(""));
        self.instances.update(instance_id, &patch)?;
        *self.latest.lock().unwrap() = Latest::default();
        self.audit.record(
            "horizon_update",
            &[
                ("instance", json!(instance_id)),
                ("build", build["id"].clone()),
            ],
        );
        Ok(json!({"id": build["id"], "title": build.get("title").cloned().unwrap_or(Value::Null)}))
    }

    /// Auto-update on launch. Being offline or a failed update never stops the game.
    pub fn before_launch(&self, instance: &Value, task: &Span, note: &dyn Fn(&str)) {
        if instance["horizon_channel"] != "nightly"
            || !vx_core::bridge::truthy(&instance["horizon_auto_update"])
        {
            return;
        }
        let id = crate::pystr(&instance["id"]);
        let r = (|| -> VxResult<()> {
            let status = self.status(&id, true)?;
            if status["update_available"] == true {
                note(&format!(
                    "Updating to {}",
                    crate::pystr(&status["latest"]["title"])
                ));
                self.update(&id, task)?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            note(&format!(
                "Could not update, playing the installed build: {}",
                e.message
            ));
        }
    }

    /// The build an instance plays now: its pinned one, or the newest when it follows the newest.
    fn effective_id(&self, instance: &Value) -> Option<String> {
        self.horizon
            .build(&chosen(instance))
            .ok()
            .map(|b| crate::pystr(&b["id"]))
    }

    /// Before a new build is installed, every other Nightly instance that follows the newest build is pinned to the
    /// build it plays now. They stay put until their player updates them, which backs up their worlds first.
    pub fn hold_followers(&self, except: Option<&str>) -> VxResult<()> {
        let (all, _) = self.instances.list();
        for instance in all {
            let id = crate::pystr(&instance["id"]);
            if instance["type"] != "horizon"
                || instance["horizon_channel"] != "nightly"
                || vx_core::bridge::truthy(&instance["horizon_build"])
                || except == Some(id.as_str())
            {
                continue;
            }
            let Some(build) = self.effective_id(&instance) else {
                continue;
            };
            let mut patch = Map::new();
            patch.insert("horizon_build".into(), json!(build));
            self.instances.update(&id, &patch)?;
            self.audit.record(
                "horizon_hold",
                &[("instance", json!(id)), ("build", json!(build))],
            );
        }
        Ok(())
    }

    /// Backs up the instance's worlds when its build is about to change. A change to the same build needs no backup.
    fn guard_change(&self, instance_id: &str, before: Option<&str>, after: &str) -> VxResult<()> {
        if before == Some(after) {
            return Ok(());
        }
        self.horizon.before_build_change(instance_id)
    }

    // --- native base ---
    /// User-initiated only: a Native instance never looks for updates by itself.
    pub fn base_status(&self, instance_id: &str) -> VxResult<Value> {
        let base = self.native.base_of(instance_id)?;
        let release = self.latest_release(true)?;
        Ok(
            json!({"base": {"id": base["id"], "title": base.get("title").cloned().unwrap_or(Value::Null)},
                  "latest": {"id": release.id, "title": release.title}, "newer": newer(&release.id, &crate::pystr(&base["id"]))}),
        )
    }

    pub fn move_base(&self, instance_id: &str, task: &Span) -> VxResult<Value> {
        let before = self
            .native
            .base_of(instance_id)
            .ok()
            .map(|b| crate::pystr(&b["id"]));
        self.hold_followers(Some(instance_id))?;
        let build = self.horizon.setup(task)?;
        self.guard_change(instance_id, before.as_deref(), &crate::pystr(&build["id"]))?;
        self.native
            .set_base(instance_id, &crate::pystr(&build["id"]))?;
        *self.latest.lock().unwrap() = Latest::default();
        self.audit.record(
            "horizon_native_base",
            &[
                ("instance", json!(instance_id)),
                ("build", build["id"].clone()),
            ],
        );
        Ok(json!({"id": build["id"], "title": build.get("title").cloned().unwrap_or(Value::Null)}))
    }

    /// Plays an installed build. Nightly: the instance is pinned to it. Native: its base moves to it. Only the pick
    /// changes here; a Native game built on another base keeps playing until its mods are built again (`rebuild`).
    pub fn use_build(&self, instance_id: &str, build_id: &str, task: &Span) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] != "horizon" {
            return Err(VxError::validation("Only Horizon instances have a build"));
        }
        if build_id.is_empty() {
            return Err(VxError::validation("Pick a build first"));
        }
        self.horizon.check_build_id(build_id)?;
        let channel = crate::pystr(&instance["horizon_channel"]);
        let before = match channel.as_str() {
            "native" => self
                .native
                .base_of(instance_id)
                .ok()
                .map(|b| crate::pystr(&b["id"])),
            "nightly" => self.effective_id(&instance),
            _ => {
                return Err(channel_mismatch(
                    "This instance has no build channel. Restart VortexMC.",
                ))
            }
        };
        let installed = self.horizon.build(build_id)?;
        if installed["prepared"] != true {
            self.horizon.prepare(task, build_id)?;
        }
        self.guard_change(instance_id, before.as_deref(), build_id)?;
        if channel == "nightly" {
            let mut patch = Map::new();
            patch.insert("horizon_build".into(), json!(build_id));
            self.instances.update(instance_id, &patch)?;
        } else {
            self.native.set_base(instance_id, build_id)?;
        }
        self.audit.record(
            "horizon_use_build",
            &[("instance", json!(instance_id)), ("build", json!(build_id))],
        );
        let rebuild = channel == "native"
            && self
                .native
                .playing_base(instance_id)
                .is_some_and(|p| p != build_id && self.horizon.build(&p).is_ok());
        Ok(json!({
            "id": build_id,
            "title": installed.get("title").cloned().unwrap_or(Value::Null),
            "channel": channel,
            "rebuild": rebuild,
        }))
    }

    // --- converting ---
    /// A new instance on the other channel with the worlds and settings. The source is only read. Mods stay behind.
    pub fn convert(&self, instance_id: &str, task: &Span) -> VxResult<Value> {
        let source = self.instances.get(instance_id)?;
        if source["type"] != "horizon" {
            return Err(VxError::validation("Only Horizon instances have a channel"));
        }
        if (self.is_active.lock().unwrap())(instance_id) {
            return Err(VxError::validation("Stop the game first"));
        }
        let channel = if source["horizon_channel"] == "nightly" {
            "native"
        } else {
            "nightly"
        };
        let name = format!(
            "{} ({})",
            crate::cutv(&source["name"], 50),
            title_case(channel)
        );
        let fresh = self.instances.create(CreateSpec {
            name: &json!(name),
            mc_version: source["mc_version"].as_str().unwrap_or(""),
            memory_mb: &json!(vx_game::instances::DEFAULT_MEMORY),
            kind: "horizon",
            loader: "",
            loader_version: "",
            channel,
            fast: false,
        })?;
        let fid = crate::pystr(&fresh["id"]);
        let r = (|| -> VxResult<()> {
            let mut patch = Map::new();
            let or0 = |v: &Value| {
                if vx_core::bridge::truthy(v) {
                    v.clone()
                } else {
                    json!(0)
                }
            };
            patch.insert("width".into(), or0(&source["width"]));
            patch.insert("height".into(), or0(&source["height"]));
            self.instances.update(&fid, &patch)?;
            copy_game(
                &self.instances.game_dir(instance_id)?,
                &self.instances.game_dir(&fid)?,
                task,
            )
        })();
        if let Err(e) = r {
            let _ = self.instances.delete(&fid);
            return Err(e);
        }
        self.audit.record(
            "horizon_convert",
            &[
                ("source", json!(instance_id)),
                ("instance", json!(fid)),
                ("channel", json!(channel)),
            ],
        );
        self.instances.get(&fid)
    }
}

fn copy_game(source: &Path, target: &Path, task: &Span) -> VxResult<()> {
    let items: Vec<_> = list_dir(source)
        .into_iter()
        .filter(|p| !NOT_COPIED.contains(&name_of(p).as_str()) && !crate::is_link(p))
        .collect();
    let n_all = items.len().max(1) as f64;
    for (n, item) in items.iter().enumerate() {
        task.check_cancelled()?;
        let name = name_of(item);
        task.update(Some(n as f64 / n_all), Some(&format!("Copying {name}")));
        let r = if item.is_dir() {
            crate::runtime::copy_tree(item, &target.join(&name), false)
        } else {
            std::fs::copy(item, target.join(&name))
                .map(|_| ())
                .map_err(|e| crate::fs_err(&e, item))
        };
        r.map_err(|e| VxError::error(format!("Could not copy {name}: {}", e.message)))?;
    }
    Ok(())
}
