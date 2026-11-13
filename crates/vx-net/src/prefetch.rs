//! Prefetch (services/prefetch.py): warm the caches for what the person is about to open. Metadata only. At most two
//! at once, at most 40 a minute, nothing while a site asked us to slow down, off with `launcher.prefetch` false or
//! Lite. What a job actually warms is plugged in by the content (phase 6) and instance (phase 5) services.

use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use vx_core::{VxError, VxResult};

pub const MAX_CONCURRENT: usize = 2;
pub const BUDGET: usize = 40;
pub const KINDS: &[&str] = &["discover", "instance"];
/// services/content_types.py (the content crate owns these from phase 6)
pub const CONTENT_KINDS: &[&str] = &["mod", "modpack", "resourcepack", "shader", "datapack"];
pub const SOURCES: &[&str] = &["modrinth", "curseforge"];
static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{1,64}\z").unwrap());
static SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9_-]{0,63}\z").unwrap());

pub fn check_kind(v: &Value) -> VxResult<String> {
    match v.as_str() {
        Some(s) if CONTENT_KINDS.contains(&s) => Ok(s.into()),
        _ => Err(VxError::validation(format!(
            "Unknown content type: {}",
            vx_core::config::rules::py_str(v)
        ))),
    }
}

pub fn check_ref(v: Option<&Value>, what: &str) -> VxResult<String> {
    match v.and_then(Value::as_str) {
        Some(s) if REF.is_match(s) => Ok(s.into()),
        _ => Err(VxError::validation(format!("Bad {what}"))),
    }
}

/// `x == "" or SLUG.match(x) or x.replace(".", "").replace("-", "").isalnum()`
fn version_ok(x: &str) -> bool {
    let rest: String = x.replace(['.', '-'], "");
    x.is_empty()
        || SLUG.is_match(x)
        || (!rest.is_empty() && rest.chars().all(char::is_alphanumeric))
}

/// (key, kind, cleaned ref, cancelled flag)
type Job = (String, String, Map<String, Value>, Arc<AtomicBool>);

pub type Runner = Arc<dyn Fn(&str, &Map<String, Value>) -> VxResult<()> + Send + Sync>;
pub type Settings = Arc<dyn Fn() -> Value + Send + Sync>;
pub type BackingOff = Arc<dyn Fn() -> bool + Send + Sync>;

struct State {
    jobs: HashMap<String, Arc<AtomicBool>>,
    times: VecDeque<Instant>,
    stats: Map<String, Value>,
}

pub struct Prefetcher {
    settings: Settings,
    /// The work for a kind ("discover" / "instance"); None until the owning service exists.
    pub runner: Mutex<Option<Runner>>,
    pub backing_off: Mutex<Option<BackingOff>>,
    st: Arc<Mutex<State>>,
    tx: Mutex<mpsc::Sender<Job>>,
}

impl Prefetcher {
    pub fn new(settings: Settings) -> Arc<Self> {
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        let st = Arc::new(Mutex::new(State {
            jobs: HashMap::new(),
            times: VecDeque::new(),
            stats: json!({"started": 0, "cancelled": 0, "skipped": 0, "done": 0})
                .as_object()
                .unwrap()
                .clone(),
        }));
        let me = Arc::new(Self {
            settings,
            runner: Mutex::new(None),
            backing_off: Mutex::new(None),
            st,
            tx: Mutex::new(tx),
        });
        for _ in 0..MAX_CONCURRENT {
            let (rx, weak) = (rx.clone(), Arc::downgrade(&me));
            std::thread::Builder::new()
                .name("prefetch".into())
                .spawn(move || loop {
                    let job = rx.lock().unwrap().recv();
                    let Ok((key, kind, r, cancelled)) = job else {
                        return;
                    };
                    let Some(me) = weak.upgrade() else { return };
                    me.run(&key, &kind, &r, &cancelled);
                })
                .expect("prefetch worker");
        }
        me
    }

    fn bump(&self, stat: &str) {
        let mut s = self.st.lock().unwrap();
        let n = s.stats[stat].as_i64().unwrap_or(0) + 1;
        s.stats.insert(stat.into(), json!(n));
    }

    pub fn stats(&self) -> Value {
        Value::Object(self.st.lock().unwrap().stats.clone())
    }

    fn key(kind: &str, r: &Map<String, Value>) -> String {
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
        if kind == "discover" {
            format!(
                "discover:{}:{}:{}:{}:{}",
                s("source"),
                s("project_id"),
                s("kind"),
                s("mc_version"),
                s("loader")
            )
        } else {
            format!("instance:{}", s("id"))
        }
    }

    fn clean(kind: &str, r: &Value) -> VxResult<Map<String, Value>> {
        let Some(m) = r.as_object().filter(|_| KINDS.contains(&kind)) else {
            return Err(VxError::validation("Nothing to prefetch"));
        };
        if kind == "instance" {
            return Ok(json!({"id": check_ref(m.get("id"), "instance id")?})
                .as_object()
                .unwrap()
                .clone());
        }
        let source = m
            .get("source")
            .and_then(Value::as_str)
            .filter(|s| SOURCES.contains(s))
            .ok_or_else(|| VxError::validation("Unknown source"))?;
        let pick = |k: &str| {
            m.get(k)
                .filter(|v| vx_core::bridge::truthy(v))
                .cloned()
                .unwrap_or(json!(""))
        };
        let (mc, loader) = (pick("mc_version"), pick("loader"));
        let (Some(mc), Some(loader)) = (mc.as_str(), loader.as_str()) else {
            return Err(VxError::validation("Bad version or loader"));
        };
        if !version_ok(mc) || !version_ok(loader) {
            return Err(VxError::validation("Bad version or loader"));
        }
        let kind_v = m.get("kind").cloned().unwrap_or(json!("mod"));
        Ok(json!({"source": source, "project_id": check_ref(m.get("project_id"), "project id")?, "kind": check_kind(&kind_v)?,
                  "mc_version": mc.chars().take(32).collect::<String>(), "loader": loader.chars().take(16).collect::<String>()})
        .as_object()
        .unwrap()
        .clone())
    }

    fn allowed(&self, st: &mut State) -> Option<&'static str> {
        let cfg = (self.settings)();
        if !vx_core::bridge::truthy(cfg.get("prefetch").unwrap_or(&json!(true))) {
            return Some("off");
        }
        if vx_core::bridge::truthy(cfg.get("lite").unwrap_or(&json!(false))) {
            return Some("lite");
        }
        let now = Instant::now();
        while st
            .times
            .front()
            .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
        {
            st.times.pop_front();
        }
        (st.times.len() >= BUDGET).then_some("budget")
    }

    /// {state: queued | pending | skipped(reason)}
    pub fn request(&self, kind: &str, r: &Value) -> VxResult<Value> {
        let r = Self::clean(kind, r)?;
        let key = Self::key(kind, &r);
        let job = {
            let mut st = self.st.lock().unwrap();
            let mut reason = self.allowed(&mut st);
            if reason.is_none() && st.jobs.contains_key(&key) {
                return Ok(json!({"state": "pending"}));
            }
            if reason.is_none()
                && self
                    .backing_off
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|f| f())
            {
                reason = Some("backoff");
            }
            if let Some(why) = reason {
                let n = st.stats["skipped"].as_i64().unwrap_or(0) + 1;
                st.stats.insert("skipped".into(), json!(n));
                return Ok(json!({"state": "skipped", "reason": why}));
            }
            let job = Arc::new(AtomicBool::new(false));
            st.jobs.insert(key.clone(), job.clone());
            st.times.push_back(Instant::now());
            job
        };
        let _ = self
            .tx
            .lock()
            .unwrap()
            .send((key, kind.to_string(), r, job));
        Ok(json!({"state": "queued"}))
    }

    pub fn cancel(&self, kind: &str, r: &Value) -> bool {
        let Ok(r) = Self::clean(kind, r) else {
            return false;
        };
        let key = Self::key(kind, &r);
        let mut st = self.st.lock().unwrap();
        match st.jobs.get(&key) {
            Some(j) if !j.load(Ordering::SeqCst) => {
                j.store(true, Ordering::SeqCst);
                let n = st.stats["cancelled"].as_i64().unwrap_or(0) + 1;
                st.stats.insert("cancelled".into(), json!(n));
                true
            }
            _ => false,
        }
    }

    fn run(&self, key: &str, kind: &str, r: &Map<String, Value>, cancelled: &AtomicBool) {
        if !cancelled.load(Ordering::SeqCst) {
            self.bump("started");
            let runner = self.runner.lock().unwrap().clone();
            match runner.map(|f| f(kind, r)).unwrap_or(Ok(())) {
                Ok(()) => self.bump("done"),
                Err(e) => tracing::debug!("Prefetch {key}: {}", e.message),
            }
        }
        self.st.lock().unwrap().jobs.remove(key);
    }
}
