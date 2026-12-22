//! Native mods for one Horizon instance, start to finish (horizon_native.py, horizon_buildcache.py): what is installed,
//! what state its build is in, the trust gate in front of every build, and which program a launch should run. Reading
//! a mod never runs it; only `start` compiles, and only with a fresh token from `trust`.

use crate::build::{
    cache_key, estimate, foreign_mods, groups, mismatch_details, read_record, record_matches,
    resolve_commit, resolve_mixins, version_name, Plan, VERSION,
};
use crate::buildenv::{build_refused, free_bytes, is_admin, LogSink};
use crate::bundle::{hooks_needed, Native};
use crate::pipeline::{Builder, HORIZON_REPO, MIXINS_REPO};
use crate::profiles::{clean_profile, Options, DEFAULT_PROFILE, PROFILES};
use crate::registry::Registry;
use crate::runtime::{setup_err, Horizon};
use crate::store::ModStore;
use crate::toolchain::{ToolchainManager, VERSION as RUST};
use crate::trust::{fingerprint, TrustGate};
use crate::{list_dir, name_of, now, Span, EXE};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::audit::AuditLog;
use vx_core::fsutil::{read_json, write_bytes, write_json};
use vx_core::tasks::{Task, TaskManager};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const STATE: &str = ".vortex/horizon-native.json";
pub const COMMITS: &str = "commits.json";
pub const COMMIT_API: &str = "https://api.github.com/repos/{repo}/commits/{ref}";
pub const TRUST_SENTENCE: &str = "This compiles and runs code from these mods on your computer.";
pub const STRONG_WARNING: &str = "Some of these mods are unsigned and did not come from Horizon's registry. Nobody has reviewed them. Only continue if you trust their author and have read the source.";
pub const REVIEWED_NOTE: &str = "A listing is not an endorsement: the registry reviews a project once, and later releases are only machine-checked.";
pub const LOG_LINES: usize = 200;
pub const LOOKUP_TRIES: usize = 3;
pub const LOOKUP_PAUSE: Duration = Duration::from_secs(1);
pub const TRY_WARNING: &str = "These mods were made for other Horizon versions and will be built on a different one. Nobody has tested this combination: it may not build, or the game may crash. Mods that stop the build are left out when that option is on.";

pub fn channel_mismatch(message: &str) -> VxError {
    VxError::new("channel_mismatch", message)
}

pub type IsActive = Arc<dyn Fn(&str) -> bool + Send + Sync>;
type CommitOf = Box<dyn Fn(&str, &str) -> VxResult<Value> + Send + Sync>;
type OnChanged = Box<dyn Fn(&str) + Send + Sync>;
type KeepSets = Box<dyn Fn(&str) -> Vec<BTreeSet<String>> + Send + Sync>;

pub struct HorizonNative {
    pub root: PathBuf,
    pub horizon: Arc<Horizon>,
    pub instances: Arc<Instances>,
    pub audit: Arc<AuditLog>,
    pub is_active: IsActive,
    pub registry: Arc<Registry>,
    pub toolchains: Arc<ToolchainManager>,
    pub builder: Arc<Builder>,
    pub gate: TrustGate,
    pub admin: Mutex<Box<dyn Fn() -> bool + Send + Sync>>,
    pub commit_of: Mutex<CommitOf>,
    pub lookup_pause: Mutex<Duration>,
    building: AtomicBool,
    sinks: Mutex<HashMap<String, Arc<LogSink>>>,
    prereq_ok: AtomicBool,
    /// (instance_id): a build ended, so the instance's health may have changed
    pub on_changed: Mutex<Option<OnChanged>>,
    /// set ids of an instance's saved mod sets, from `Sets`
    pub keep_sets: Mutex<Option<KeepSets>>,
}

/// `(n.id, sha)` of native files.
fn pairs(found: &[crate::store::NativeFile]) -> Vec<(String, String)> {
    found
        .iter()
        .map(|(_, n, sha)| (n.id.clone(), sha.clone()))
        .collect()
}

fn natives(found: &[crate::store::NativeFile]) -> Vec<Native> {
    found.iter().map(|(_, n, _)| n.clone()).collect()
}

/// The legacy source rebuild cannot compile an SDK package. Never send one through it.
fn unsupported_sdk(found: &[crate::store::NativeFile]) -> Option<String> {
    found.iter().find(|(_, native, _)| native.flat).map(|(_, native, _)| {
        format!(
            "{} uses the Horizon SDK native format. This VortexMC build cannot compile that format yet. Turn it off to prepare the game.",
            native.id
        )
    })
}

impl HorizonNative {
    pub fn new(
        paths: &vx_core::paths::Paths,
        horizon: Arc<Horizon>,
        instances: Arc<Instances>,
        dl: Arc<vx_net::downloader::Downloader>,
        audit: Arc<AuditLog>,
        is_active: IsActive,
    ) -> Arc<Self> {
        let _ = paths;
        let root = horizon.root.join("native");
        let registry = Arc::new(Registry::new(&horizon.root.join("registry"), dl.clone()));
        let toolchains = Arc::new(ToolchainManager::new(root.join("rust"), dl.clone()));
        let builder = Arc::new(Builder::new(root.clone(), dl, toolchains.clone()));
        let me = Arc::new(Self {
            root,
            horizon: horizon.clone(),
            instances,
            audit,
            is_active,
            registry,
            toolchains,
            builder,
            gate: TrustGate::default(),
            admin: Mutex::new(Box::new(is_admin)),
            commit_of: Mutex::new(Box::new(|repo, r| {
                let url = COMMIT_API.replace("{repo}", repo).replace("{ref}", r);
                Ok(vx_net::net::fetch_json(&url, None)?.0)
            })),
            lookup_pause: Mutex::new(LOOKUP_PAUSE),
            building: AtomicBool::new(false),
            sinks: Mutex::default(),
            prereq_ok: AtomicBool::new(false),
            on_changed: Mutex::new(None),
            keep_sets: Mutex::new(None),
        });
        let _ = horizon.native.set(Arc::downgrade(&me));
        me
    }

    // --- helpers ---
    pub fn instance(&self, instance_id: &str) -> VxResult<(Value, ModStore)> {
        let instance = self.instances.get(instance_id)?;
        if instance["type"] != "horizon" {
            return Err(VxError::validation("Native mods are for Horizon instances"));
        }
        Ok((instance, ModStore::new(self.instances.folder(instance_id)?)))
    }

    pub fn store(&self, instance_id: &str) -> VxResult<ModStore> {
        Ok(self.instance(instance_id)?.1)
    }

    /// For anything that adds a mod or builds one. Nightly plays unmodified, so it stops here.
    pub fn mod_store(&self, instance_id: &str) -> VxResult<ModStore> {
        let (instance, store) = self.instance(instance_id)?;
        if instance["horizon_channel"] != "native" {
            return Err(channel_mismatch("Nightly instances play unmodified Horizon, so mods cannot be added. Use Convert to Native to get a modded copy."));
        }
        Ok(store)
    }

    pub fn base_of(&self, instance_id: &str) -> VxResult<Value> {
        let (instance, store) = self.instance(instance_id)?;
        self.base(&instance, &store)
    }

    /// The official build a Native instance sits on: pinned once built, moved only by `set_base`.
    fn base(&self, _instance: &Value, store: &ModStore) -> VxResult<Value> {
        if let Some(pinned) = read_state(store).get("base").and_then(Value::as_str) {
            if self.horizon.builds().iter().any(|b| b["id"] == pinned) {
                return self.horizon.build(pinned);
            }
        }
        self.horizon.build("")
    }

    pub fn set_base(&self, instance_id: &str, build_id: &str) -> VxResult<()> {
        let store = self.mod_store(instance_id)?;
        let mut state = read_state(&store);
        state.insert("base".into(), json!(build_id));
        write_state(&store, state)
    }

    fn version_dir(&self, name: &Value) -> Option<PathBuf> {
        name.as_str()
            .filter(|n| VERSION.is_match(n))
            .map(|n| self.builder.at.versions().join(n))
    }

    /// The base build of the modded game a Native instance plays now. Reads only: no mod is toggled, nothing runs.
    pub fn playing_base(&self, instance_id: &str) -> Option<String> {
        let instance = self.instances.get(instance_id).ok()?;
        let store = ModStore::new(self.instances.game_dir(instance_id).ok()?);
        let chosen = if vx_core::bridge::truthy(&instance["horizon_build"]) {
            instance["horizon_build"].clone()
        } else {
            read_state(&store)
                .get("version")
                .cloned()
                .unwrap_or(Value::Null)
        };
        let dir = self.version_dir(&chosen)?;
        let record = read_record(&dir)?;
        record["base"]
            .as_str()
            .filter(|b| !b.is_empty())
            .map(str::to_string)
    }

    /// A commit's full id and date. Kept, so a rebuild needs no network.
    pub fn commit_fact(&self, repo: &str, r: &str) -> VxResult<Value> {
        let path = self.root.join(COMMITS);
        let mut known = match read_json(&path) {
            Some(Value::Object(m)) => m,
            _ => Default::default(),
        };
        let key = format!("{repo}@{r}");
        if let Some(v) = known.get(&key).filter(|v| v.is_object()) {
            return Ok(v.clone());
        }
        let reply = self.ask_github(repo, r)?;
        let sha = reply["sha"].as_str().filter(|s| s.chars().count() == 40);
        let Some(sha) = sha else {
            return Err(VxError::error(format!(
                "GitHub does not know commit {}",
                crate::cut(r, 12)
            )));
        };
        let date = reply["commit"]["committer"]["date"].as_str().unwrap_or("");
        known.insert(key.clone(), json!({"sha": sha, "date": date}));
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
        }
        write_json(&path, &Value::Object(known.clone()), false)?;
        Ok(known[&key].clone())
    }

    /// GitHub's API answers 5xx now and then, and unauthenticated calls are rationed. Try three times.
    fn ask_github(&self, repo: &str, r: &str) -> VxResult<Value> {
        for attempt in 0..LOOKUP_TRIES {
            match (self.commit_of.lock().unwrap())(repo, r) {
                Ok(v) => return Ok(v),
                Err(e) if attempt == LOOKUP_TRIES - 1 => {
                    return Err(VxError::error(format!("GitHub is busy or not reachable right now ({}). Try again in a minute, or build on one of the mods' own commits.", e.message))
                        .with_details(json!({"retry": true})))
                }
                Err(_) => std::thread::sleep(*self.lookup_pause.lock().unwrap() * (attempt as u32 + 1)),
            }
        }
        Err(VxError::error("GitHub could not be asked"))
    }

    fn base_commit(&self, build: &Value) -> VxResult<String> {
        let id = crate::pystr(&build["id"]);
        let mut short = id.rsplit('-').next().unwrap_or("").to_string();
        if !id.starts_with("nightly-") || !short.chars().all(|c| "0123456789abcdef".contains(c)) {
            short = id.clone();
        }
        Ok(crate::pystr(
            &self.commit_fact(HORIZON_REPO, &short)?["sha"],
        ))
    }

    // --- plan ---
    /// (the build these mods need, the base it starts from). No plan when no native mod is on.
    pub fn plan(
        &self,
        instance: &Value,
        store: &ModStore,
        options: Option<&Options>,
    ) -> VxResult<(Option<Plan>, Value)> {
        let found = store.enabled_native()?;
        if let Some(message) = unsupported_sdk(&found) {
            return Err(VxError::validation(message));
        }
        let base = self.base(instance, store)?;
        let options = options
            .cloned()
            .unwrap_or_default()
            .with_profile(read_state(store).get("profile").unwrap_or(&Value::Null));
        if found.is_empty() {
            return Ok((None, base));
        }
        let ns = natives(&found);
        let date = |c: &str| -> VxResult<String> {
            Ok(crate::pystr(&self.commit_fact(HORIZON_REPO, c)?["date"]))
        };
        let commit = resolve_commit(
            &ns,
            &|| self.base_commit(&base),
            &options.strategy,
            Some(&date),
            &options.commit,
        )?;
        let mixins = resolve_mixins(&ns, &|r| {
            Ok(crate::pystr(&self.commit_fact(MIXINS_REPO, r)?["date"]))
        })?;
        let pairs = pairs(&found);
        let key = cache_key(&commit, &mixins, RUST, &options.profile, &pairs);
        let name = version_name(&commit, &key);
        let done = record_matches(
            read_record(&self.builder.at.versions().join(&name)).as_ref(),
            &pairs,
        );
        let folder = if options.profile == "release" {
            "release"
        } else {
            "fast"
        };
        let case = if done {
            "up_to_date"
        } else if self.builder.at.target().join(folder).is_dir() {
            "rebuild"
        } else {
            "first"
        };
        let mut plan = Plan {
            commit: commit.clone(),
            mixins,
            mods: found.iter().map(|(p, n, sha)| json!({"id": n.id, "version": n.version, "sha256": sha, "path": p.to_string_lossy()})).collect(),
            key,
            version: name,
            case: case.into(),
            hooks: hooks_needed(&ns),
            crates: ns.iter().any(|n| n.crates),
            estimate: Value::Null,
            profile: options.profile.clone(),
            strategy: options.strategy.clone(),
            isolate: options.isolate,
            foreign: foreign_mods(&ns, &commit),
        };
        plan.estimate = estimate(
            case,
            self.toolchains.target().contains("windows"),
            self.toolchains.installed().is_some(),
            self.builder.at.target().join("release").is_dir(),
            free_bytes(&self.root),
        );
        Ok((Some(plan), base))
    }

    // --- state ---
    pub fn status(&self, store: &ModStore, on: &[crate::store::NativeFile]) -> Value {
        let state = read_state(store);
        if on.is_empty() {
            return json!({"state": "plain"});
        }
        if let Some(message) = unsupported_sdk(on) {
            return json!({"state": "failed", "error": message});
        }
        let wanted = match clean_profile(state.get("profile").unwrap_or(&Value::Null)) {
            p if p.is_empty() => DEFAULT_PROFILE.to_string(),
            p => p,
        };
        let pairs = pairs(on);
        let record = self
            .version_dir(state.get("version").unwrap_or(&Value::Null))
            .and_then(|d| read_record(&d));
        if record_matches(record.as_ref(), &pairs) {
            let record = record.unwrap();
            let built = match clean_profile(&record["profile"]) {
                p if p.is_empty() => DEFAULT_PROFILE.to_string(),
                p => p,
            };
            if built != wanted {
                return json!({"state": "needs_rebuild", "why": "profile", "built_profile": built});
            }
            let base = state.get("base").cloned().unwrap_or(Value::Null);
            if !base.is_null() && base != record["base"] {
                return json!({"state": "needs_rebuild", "why": "base"});
            }
            let objects = |k: &str| {
                record[k]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|m| m.is_object())
            };
            let left_out: Vec<Value> = objects("left_out")
                .take(32)
                .map(|m| {
                    let reason = if m["reason"] == "other_version" || m["reason"] == "stopped" {
                        m["reason"].clone()
                    } else {
                        json!("stopped")
                    };
                    json!({"id": crate::cutv(&m["id"], 64), "reason": reason})
                })
                .collect();
            let foreign: Vec<Value> = objects("foreign").take(32).map(|m| json!({"id": crate::cutv(&m["id"], 64), "commit": crate::cutv(&m["commit"], 7)})).collect();
            let base_label = if vx_core::bridge::truthy(&record["base_title"]) {
                record["base_title"].clone()
            } else {
                record["base"].clone()
            };
            return json!({
                "state": "up_to_date", "version": state["version"], "base": base_label, "commit": crate::cutv(&record["horizon"], 7),
                "profile": built, "seconds": if record["seconds"].is_i64() { record["seconds"].clone() } else { Value::Null },
                "first": record["first"] == true,
                "strategy": if record["strategy"] == "newest" || record["strategy"] == "base" { record["strategy"].clone() } else { json!("") },
                "left_out": left_out, "foreign": foreign,
            });
        }
        let found = groups(&natives(on));
        if found.len() > 1 {
            return json!({"state": "mismatch", "groups": mismatch_details(&found)});
        }
        if state.get("error").is_some_and(vx_core::bridge::truthy) {
            return json!({"state": "failed", "error": crate::cutv(&state["error"], 600)});
        }
        let built = state.get("version").is_some_and(vx_core::bridge::truthy);
        json!({"state": if built { "needs_rebuild" } else { "not_built" }})
    }

    pub fn view(&self, instance_id: &str) -> VxResult<Value> {
        let (instance, store) = self.instance(instance_id)?;
        let mut rows = store.rows();
        for row in rows.iter_mut() {
            let (id, sha) = (crate::pystr(&row["id"]), crate::pystr(&row["sha256"]));
            let path = store.game_dir.join(crate::pystr(&row["file"]));
            let has = !sha.is_empty();
            row["signature"] = json!(if has {
                self.registry.signature_status(&id, &sha, &path)
            } else {
                "unsigned"
            });
            row["revoked"] = if has {
                json!(self.registry.revoked(&id, &sha, false))
            } else {
                Value::Null
            };
        }
        let status = match store.enabled_native() {
            Ok(on) => self.status(&store, &on),
            Err(e) if crate::is_validation(&e) => json!({"state": "failed", "error": e.message}),
            Err(e) => return Err(e),
        };
        // A Nightly instance shows the build it is pinned to, not the newest one.
        let picked = if instance["horizon_channel"] == "nightly" {
            self.horizon.build(&crate::runtime::chosen(&instance))
        } else {
            self.base(&instance, &store)
        };
        let base_title = match picked {
            Ok(b) => b.get("title").cloned().unwrap_or(json!("")),
            Err(_) => json!(""),
        };
        let mut prereq = Value::Null;
        if !self.prereq_ok.load(Ordering::SeqCst) {
            let p = self.toolchains.prerequisites();
            self.prereq_ok.store(p.is_none(), Ordering::SeqCst);
            prereq = p.unwrap_or(Value::Null);
        }
        let profile = match clean_profile(read_state(&store).get("profile").unwrap_or(&Value::Null))
        {
            p if p.is_empty() => DEFAULT_PROFILE.to_string(),
            p => p,
        };
        Ok(json!({
            "mods": rows, "status": status, "prerequisites": prereq, "rust_ready": self.toolchains.installed().is_some(),
            "channel": instance["horizon_channel"], "java_mods": store.java_mods(), "building": self.building.load(Ordering::SeqCst),
            "estimate": self.rough_estimate(), "profile": profile, "base_title": base_title,
        }))
    }

    /// For the panel, with no network: the review works out the real one.
    fn rough_estimate(&self) -> Value {
        let rebuild = self.builder.at.target().join("fast").is_dir();
        estimate(
            if rebuild { "rebuild" } else { "first" },
            self.toolchains.target().contains("windows"),
            self.toolchains.installed().is_some(),
            false,
            free_bytes(&self.root),
        )
    }

    pub fn log_tail(&self, instance_id: &str) -> VxResult<Value> {
        self.instance(instance_id)?;
        if let Some(sink) = self.sinks.lock().unwrap().get(instance_id) {
            let lines = sink.lines();
            let start = lines.len().saturating_sub(LOG_LINES);
            return Ok(json!({"lines": lines[start..], "live": true}));
        }
        let text = std::fs::read(self.builder.at.log())
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(LOG_LINES);
        Ok(json!({"lines": lines[start..], "live": false}))
    }

    // --- trust gate ---
    fn rows_for_trust(&self, plan: &Plan, store: &ModStore) -> VxResult<Vec<Value>> {
        let sources = store.sources();
        let mut rows = Vec::new();
        for m in &plan.mods {
            let (id, sha) = (crate::pystr(&m["id"]), crate::pystr(&m["sha256"]));
            let path = PathBuf::from(crate::pystr(&m["path"]));
            if let Some(reason) = self.registry.revoked(&id, &sha, false) {
                return Err(VxError::validation(format!(
                    "{id} was taken down: {reason}"
                )));
            }
            let signature = self.registry.signature_status(&id, &sha, &path);
            let note = sources.get(&format!("horizon-native-mods/{}", name_of(&path)));
            // The note in the instance says where a file came from; only the index can make that "registry".
            let source = if signature != "unsigned" {
                "registry"
            } else if note.is_none_or(|n| !n.is_object() || n["source"] != "registry") {
                "local"
            } else {
                "unverified"
            };
            rows.push(json!({"id": id, "version": m["version"], "sha256": sha, "signature": signature, "source": source}));
        }
        Ok(rows)
    }

    pub fn review(&self, instance_id: &str, options: &Value) -> VxResult<Value> {
        let (instance, store) = self.instance(instance_id)?;
        self.mod_store(instance_id)?;
        if let Err(e) = self.registry.index(true) {
            // a fresh look at signatures and takedowns; the saved copy serves when offline
            tracing::info!("No registry index for this review: {}", e.message);
        }
        let opts = Options::read(options)?;
        let (plan, base) = self.plan(&instance, &store, Some(&opts))?;
        let Some(plan) = plan else {
            return Err(VxError::validation("Turn on a native mod first"));
        };
        let rows = self.rows_for_trust(&plan, &store)?;
        let print = fingerprint(&rows, &plan.commit, &plan.mixins, RUST, &plan.tag());
        let unsigned = rows.iter().any(|r| r["signature"] == "unsigned");
        let reviewed = rows.iter().any(|r| r["source"] == "registry");
        Ok(json!({
            "review_id": self.gate.review(instance_id, &print), "fingerprint": print, "mods": rows, "sentence": TRUST_SENTENCE,
            "commit": crate::cut(&plan.commit, 7), "case": plan.case, "estimate": plan.estimate,
            "base": base.get("title").cloned().unwrap_or(base["id"].clone()),
            "profile": plan.profile, "strategy": plan.strategy, "isolate": plan.isolate, "foreign": plan.foreign,
            "try_warning": if plan.foreign.is_empty() { "" } else { TRY_WARNING },
            "warning": if unsigned { STRONG_WARNING } else { "" },
            "note": if reviewed { REVIEWED_NOTE } else { "" },
        }))
    }

    pub fn confirm(&self, review_id: &str, shown: &str, accepted: &Value) -> VxResult<String> {
        let token = self.gate.confirm(review_id, shown, accepted)?;
        self.audit.record(
            "native_build_confirmed",
            &[("fingerprint", json!(crate::cut(shown, 16)))],
        );
        Ok(token)
    }

    /// Everything is read again from disk here. A token only opens the door for exactly what it was issued for.
    pub fn start(
        self: &Arc<Self>,
        instance_id: &str,
        token: &Value,
        tasks: &TaskManager,
        options: &Value,
    ) -> VxResult<Value> {
        let (instance, store) = self.instance(instance_id)?;
        self.mod_store(instance_id)?;
        let opts = Options::read(options)?;
        let (plan, base) = self.plan(&instance, &store, Some(&opts))?;
        let print = match &plan {
            Some(p) => fingerprint(
                &self.rows_for_trust(p, &store)?,
                &p.commit,
                &p.mixins,
                RUST,
                &p.tag(),
            ),
            None => String::new(),
        };
        self.gate.consume(token, instance_id, &print)?;
        if (self.admin.lock().unwrap())() {
            return Err(build_refused(
                "VortexMC will not compile mods as an administrator. Start it as your normal user.",
            ));
        }
        if (self.is_active)(instance_id) {
            return Err(VxError::validation("Stop the game before building"));
        }
        if let Some(gaps) = self.toolchains.prerequisites() {
            return Err(build_refused(crate::pystr(&gaps["message"])).with_details(gaps));
        }
        self.prereq_ok.store(true, Ordering::SeqCst);
        if self.building.swap(true, Ordering::SeqCst) {
            return Err(VxError::validation("A build is already running"));
        }
        let Some(plan) = plan else {
            // consume() refuses an empty fingerprint for any token a review gave out, so this is unreachable
            self.building.store(false, Ordering::SeqCst);
            return Err(VxError::validation("Turn on a native mod first"));
        };
        let (me, iid) = (self.clone(), instance_id.to_string());
        let name = crate::pystr(&instance["name"]);
        let guard = BuildingGuard(Some(self.clone()));
        let task = tasks.try_start_instance(
            instance_id.to_string(),
            instance_id,
            "Preparing the modded game",
            true,
            None,
            move |t| {
                t.set_public(json!({"instance_id": iid, "instance_name": name}));
                me.run(&iid, &store, &plan, base, t, guard)
            },
        )?;
        Ok(task.to_value())
    }

    /// After a build, finished or not: the "modded game needs preparing" alert must clear (or stay).
    fn announce_change(&self, instance_id: &str) {
        if let Some(f) = self.on_changed.lock().unwrap().as_ref() {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(instance_id))).is_err() {
                tracing::error!("Could not re-check {instance_id} after the build");
            }
        }
    }

    fn run(
        &self,
        instance_id: &str,
        store: &ModStore,
        plan: &Plan,
        base: Value,
        task: &Task,
        guard: BuildingGuard,
    ) -> VxResult<Value> {
        let sink = match LogSink::new(&self.builder.at.log()) {
            Ok(s) => s,
            Err(e) => {
                guard.finish();
                self.announce_change(instance_id);
                return Err(e);
            }
        };
        self.sinks
            .lock()
            .unwrap()
            .insert(instance_id.into(), sink.clone());
        let kept = read_state(store);
        let mut state = serde_json::Map::new();
        state.insert(
            "version".into(),
            kept.get("version").cloned().unwrap_or(Value::Null),
        );
        state.insert("error".into(), Value::Null);
        state.insert("finished".into(), Value::Null);
        state.insert("base".into(), base["id"].clone());
        state.insert("profile".into(), json!(plan.profile));
        let span = Span::whole(task);
        let r = (|| -> VxResult<Value> {
            self.audit.record(
                "native_build_started",
                &[
                    ("instance", json!(instance_id)),
                    (
                        "mods",
                        json!(plan
                            .mods
                            .iter()
                            .map(|m| format!(
                                "{}@{}",
                                crate::pystr(&m["id"]),
                                crate::cutv(&m["sha256"], 12)
                            ))
                            .collect::<Vec<_>>()),
                    ),
                    ("commit", json!(crate::cut(&plan.commit, 7))),
                    ("profile", json!(plan.profile)),
                    (
                        "strategy",
                        json!(if plan.strategy.is_empty() {
                            "none"
                        } else {
                            &plan.strategy
                        }),
                    ),
                    ("isolate", json!(plan.isolate)),
                ],
            );
            span.step(Some(0.0), Some("Preparing the base game"), "base");
            let mut base = base.clone();
            let gap = if base["prepared"] == true {
                self.horizon.check(&base)?
            } else {
                Some("not prepared".into())
            };
            if gap.is_some() {
                base = self
                    .horizon
                    .prepare(&span.sub(0.0, 0.08), &crate::pystr(&base["id"]))?;
            }
            span.check_cancelled()?;
            let fin = self.builder.at.versions().join(&plan.version);
            let pairs: Vec<(String, String)> = plan
                .mods
                .iter()
                .map(|m| (crate::pystr(&m["id"]), crate::pystr(&m["sha256"])))
                .collect();
            if !record_matches(read_record(&fin).as_ref(), &pairs) {
                let base_dir = self.horizon.build_dir(&crate::pystr(&base["id"]))?;
                self.builder.build(plan, &base_dir, &base, &span, &sink)?;
            } else {
                write_bytes(&fin.join(".installed"), b"")?;
            }
            Ok(json!(plan.version))
        })();
        let out = match r {
            Ok(_) => {
                state.insert("version".into(), json!(plan.version));
                let mut done = state.clone();
                done.insert("finished".into(), json!(now()));
                let w = write_state(store, done);
                self.builder.prune(&self.played());
                self.audit.record(
                    "native_build_done",
                    &[
                        ("instance", json!(instance_id)),
                        ("version", json!(plan.version)),
                    ],
                );
                w.map(|_| json!({"version": plan.version}))
            }
            Err(e) if e.code == "cancelled" => {
                let _ = write_state(store, state);
                sink.write("Cancelled.");
                Err(e)
            }
            Err(e) => {
                sink.write(&format!("Build failed: {}", e.message));
                let mut failed = state;
                failed.insert("error".into(), json!(crate::cut(&e.message, 600)));
                let _ = write_state(store, failed);
                self.audit
                    .record("native_build_failed", &[("instance", json!(instance_id))]);
                Err(e)
            }
        };
        crate::rmtree(&self.builder.at.fresh());
        self.sinks.lock().unwrap().remove(instance_id);
        sink.close();
        guard.finish();
        self.announce_change(instance_id);
        out
    }

    // --- launching ---
    /// (the modded program, the base build id), or None to play plain Horizon. Never runs a build for a different set
    /// of mods than the ones turned on: a mod the player turned off must stop running. Refuses instead of guessing.
    pub fn client_for(&self, instance: &Value) -> VxResult<Option<(PathBuf, String)>> {
        let store = ModStore::new(
            self.instances
                .game_dir(instance["id"].as_str().unwrap_or(""))?,
        );
        let on = match store.enabled_native() {
            Ok(on) => on,
            Err(e) if crate::is_validation(&e) => {
                return Err(setup_err(format!(
                    "A native mod cannot be read: {}",
                    e.message
                )))
            }
            Err(e) => return Err(e),
        };
        let mut kept = Vec::new();
        for (path, native, sha) in &on {
            if let Some(reason) = self.registry.revoked(&native.id, sha, false) {
                // the saved index: a launch never waits on the network
                store.toggle(&format!("horizon-native-mods/{}", name_of(path)), false)?;
                tracing::warn!("Turned off {}: {reason}", native.id);
                return Err(setup_err(format!(
                    "{} was taken down and is now off: {reason} Prepare the modded game again.",
                    native.id
                )));
            }
            kept.push((native.id.clone(), sha.clone()));
        }
        if kept.is_empty() {
            return Ok(None);
        }
        let chosen = &instance["horizon_build"];
        let name = if vx_core::bridge::truthy(chosen) {
            chosen.clone()
        } else {
            read_state(&store)
                .get("version")
                .cloned()
                .unwrap_or(Value::Null)
        };
        let directory = self.version_dir(&name);
        let record = directory.as_ref().and_then(|d| read_record(d));
        if !record_matches(record.as_ref(), &kept) {
            return Err(setup_err("Your native mods changed since the last build. Open the instance's Mods tab and prepare the modded game, or turn them off."));
        }
        let program = directory.unwrap().join(format!("horizon-client{EXE}"));
        if !program.is_file() {
            return Err(setup_err(
                "The modded game is missing. Prepare it again on the Mods tab.",
            ));
        }
        let base = record.unwrap()["base"].clone();
        Ok(Some((
            program,
            if vx_core::bridge::truthy(&base) {
                crate::pystr(&base)
            } else {
                String::new()
            },
        )))
    }

    // --- build cache (horizon_buildcache.py) ---
    /// Built games that hold exactly this instance's mods, newest first. No other build can play here.
    pub fn versions_for(&self, instance_id: &str) -> VxResult<Vec<Value>> {
        let (_, store) = self.instance(instance_id)?;
        let pairs = match store.enabled_native() {
            Ok(on) => pairs(&on),
            Err(e) if crate::is_validation(&e) => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let mut found: Vec<(f64, String, Value)> = Vec::new();
        for path in list_dir(&self.builder.at.versions()) {
            let name = name_of(&path);
            let record = if VERSION.is_match(&name) {
                read_record(&path)
            } else {
                None
            };
            if !pairs.is_empty() && record_matches(record.as_ref(), &pairs) {
                found.push((mtime(&path.join(".installed")), name, record.unwrap()));
            }
        }
        found.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.cmp(&a.1))
        });
        Ok(found
            .into_iter()
            .map(|(built, name, r)| {
                let base = if vx_core::bridge::truthy(&r["base_title"]) { crate::pystr(&r["base_title"]) } else { crate::pystr(&r["base"]) };
                let profile = match clean_profile(&r["profile"]) {
                    p if p.is_empty() => DEFAULT_PROFILE.to_string(),
                    p => p,
                };
                json!({"value": name, "label": format!("Built on {base}"), "base_title": base, "built": built as i64, "version": name, "commit": crate::cutv(&r["horizon"], 7), "prepared": true, "profile": profile})
            })
            .collect())
    }

    /// Which build profile the next build uses. Nothing runs. If a game for these mods was already built that way, it
    /// plays now.
    pub fn set_profile(&self, instance_id: &str, profile: &Value) -> VxResult<Value> {
        let store = self.mod_store(instance_id)?;
        let Some(profile) = profile.as_str().filter(|p| PROFILES.contains(p)) else {
            return Err(VxError::validation(format!(
                "Unknown build profile. Use one of: {}",
                PROFILES.join(", ")
            )));
        };
        let mut state = read_state(&store);
        state.insert("profile".into(), json!(profile));
        let found = self
            .versions_for(instance_id)?
            .into_iter()
            .find(|v| v["profile"] == profile);
        if let Some(m) = &found {
            state.insert("version".into(), m["value"].clone());
            state.insert("error".into(), Value::Null);
        }
        write_state(&store, state)?;
        Ok(json!({"profile": profile, "ready": found.is_some()}))
    }

    /// Is a build for exactly these mods, as they are now, already on disk? Empty = plain Horizon, always ready.
    pub fn build_ready(&self, store: &ModStore, mods: &[String]) -> bool {
        let wanted: HashSet<&String> = mods.iter().collect();
        let pairs: Vec<(String, String)> = store
            .all_native()
            .into_iter()
            .filter(|(_, n, _)| wanted.contains(&n.id))
            .map(|(_, n, s)| (n.id, s))
            .collect();
        pairs.is_empty()
            || list_dir(&self.builder.at.versions()).iter().any(|p| {
                VERSION.is_match(&name_of(p)) && record_matches(read_record(p).as_ref(), &pairs)
            })
    }

    /// After the mods on changed: point at a finished build for them if one exists. Never compiles. True = ready.
    pub fn adopt_build(&self, instance_id: &str) -> VxResult<bool> {
        let (instance, store) = self.instance(instance_id)?;
        let found = self.versions_for(instance_id)?;
        if vx_core::bridge::truthy(&instance["horizon_build"]) {
            let mut patch = serde_json::Map::new();
            patch.insert("horizon_build".into(), json!(""));
            self.instances.update(instance_id, &patch)?;
        }
        if let Some(f) = found.first() {
            let mut state = read_state(&store);
            state.insert("version".into(), f["value"].clone());
            state.insert("error".into(), Value::Null);
            write_state(&store, state)?;
            return Ok(true);
        }
        Ok(store
            .enabled_native()
            .map(|on| on.is_empty())
            .unwrap_or(false))
    }

    pub fn played(&self) -> HashSet<String> {
        let mut keep = HashSet::new();
        for instance in self.instances.list().0 {
            if instance["type"] != "horizon" {
                continue;
            }
            let id = crate::pystr(&instance["id"]);
            let Ok(game) = self.instances.game_dir(&id) else {
                continue;
            };
            if let Some(Value::String(name)) = read_state(&ModStore::new(&game)).get("version") {
                keep.insert(name.clone());
            }
            if let Some(pinned) = pinned_build(&instance) {
                keep.insert(pinned);
            }
            let sets = match self.keep_sets.lock().unwrap().as_ref() {
                Some(f) => f(&id),
                None => vec![],
            };
            if sets.is_empty() {
                continue;
            }
            for path in list_dir(&self.builder.at.versions()) {
                if !VERSION.is_match(&name_of(&path)) {
                    continue;
                }
                let ids: BTreeSet<String> = read_record(&path)
                    .map(|r| r["mods"].as_array().cloned().unwrap_or_default())
                    .unwrap_or_default()
                    .iter()
                    .filter(|m| m.is_object())
                    .map(|m| crate::pystr(&m["id"]))
                    .collect();
                if !ids.is_empty() && sets.contains(&ids) {
                    keep.insert(name_of(&path));
                }
            }
        }
        keep
    }
}

/// The build an instance is pinned to, if any: prune must never remove it.
pub fn pinned_build(instance: &Value) -> Option<String> {
    let chosen = &instance["horizon_build"];
    vx_core::bridge::truthy(chosen).then(|| crate::pystr(chosen))
}

/// Clears `building` when dropped, so a panic cannot leave builds refused until restart.
struct BuildingGuard(Option<Arc<HorizonNative>>);

impl BuildingGuard {
    /// Clears the flag now and disarms Drop, so a later build's flag is never cleared twice.
    fn finish(mut self) {
        if let Some(n) = self.0.take() {
            n.building.store(false, Ordering::SeqCst);
        }
    }
}

impl Drop for BuildingGuard {
    fn drop(&mut self) {
        if let Some(n) = self.0.take() {
            n.building.store(false, Ordering::SeqCst);
        }
    }
}

fn mtime(p: &Path) -> f64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .map(|t| {
            t.duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0)
        })
        .unwrap_or(0.0)
}

pub fn read_state(store: &ModStore) -> serde_json::Map<String, Value> {
    match read_json(&store.game_dir.join(STATE)) {
        Some(Value::Object(m)) => m,
        _ => Default::default(),
    }
}

pub fn write_state(store: &ModStore, data: serde_json::Map<String, Value>) -> VxResult<()> {
    let path = store.game_dir.join(STATE);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| crate::fs_err(&e, p))?;
    }
    write_json(&path, &Value::Object(data), false)
}
