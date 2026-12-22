//! services/notifications.py: the notification center's store: what finished, what needs a look, kept in
//! `notifications.json`, newest first, at most 50. Text can come from untrusted sources, so everything is
//! length-capped when added and when read; actions come from a fixed list.

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vx_core::events::EventBus;
use vx_core::fsutil::{read_json, write_json};

pub const MAX_ITEMS: usize = 50;
pub const KINDS: [&str; 7] = [
    "download",
    "update",
    "crash",
    "repair",
    "trash",
    "duplicate",
    "build",
];
pub const TONES: [&str; 4] = ["info", "success", "warning", "danger"];
pub const ACTIONS: [&str; 6] = [
    "analyze",
    "repair",
    "view_update",
    "open_instance",
    "open_world_trash",
    "keep_newest",
];
pub const NEEDS_INSTANCE: [&str; 4] = ["analyze", "repair", "open_instance", "keep_newest"];
const TITLE_MAX: usize = 120;
const BODY_MAX: usize = 280;
pub const SOURCE_MAX: usize = 60;
/// Turns an instance id into its name (set by the services). `None` when the instance is gone.
pub type NameLookup = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
const KEY_MAX: usize = 96;
const ID_MAX: usize = 64;

fn text(v: &Value, limit: usize) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        _ => return String::new(),
    };
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect()
}

fn action(v: &Value) -> Value {
    let Some(t) = v["type"].as_str().filter(|t| ACTIONS.contains(t)) else {
        return Value::Null;
    };
    let mut out = json!({"type": t});
    if NEEDS_INSTANCE.contains(&t) {
        let iid = text(&v["instance_id"], ID_MAX);
        if iid.is_empty() {
            return Value::Null;
        }
        out["instance_id"] = json!(iid);
    }
    out
}

fn clean(raw: &Value) -> Option<Value> {
    let kind = raw["kind"].as_str().filter(|k| KINDS.contains(k))?;
    let (title, id) = (text(&raw["title"], TITLE_MAX), text(&raw["id"], ID_MAX));
    if title.is_empty() || id.is_empty() {
        return None;
    }
    let when = if raw["time"].is_number() {
        raw["time"].as_f64().unwrap_or(0.0)
    } else {
        0.0
    };
    Some(
        json!({"id": id, "kind": kind, "title": title, "body": text(&raw["body"], BODY_MAX),
        "source": text(&raw["source"], SOURCE_MAX), "time": when,
        "read": raw["read"] == true, "tone": raw["tone"].as_str().filter(|t| TONES.contains(t)).unwrap_or("info"),
        "key": text(&raw["key"], KEY_MAX), "action": action(&raw["action"])}),
    )
}

/// Task names the centre reports: the word they start with, the word for success and for failure. The rest of
/// the name (its object, such as "Java 21") is kept as it is.
const VERBS: [(&str, &str, &str); 7] = [
    ("Installing", "Installed", "Could not install"),
    ("Adding", "Added", "Could not add"),
    ("Downloading", "Downloaded", "Could not download"),
    ("Setting up", "Set up", "Could not set up"),
    (
        "Changing version",
        "Changed version",
        "Could not change version",
    ),
    ("Reinstalling", "Reinstalled", "Could not reinstall"),
    ("Updating", "Updated", "Could not update"),
];

/// The (done, failed) titles for a task, or None for a task the centre does not report. The launcher's own update
/// (`Updating VortexMC`) is announced by the update check instead.
fn outcome_titles(name: &str) -> Option<(String, String)> {
    if name.starts_with("Preparing Horizon") {
        return Some((
            "Horizon is ready".into(),
            "Could not prepare Horizon".into(),
        ));
    }
    VERBS.iter().find_map(|(from, done, failed)| {
        let rest = name.strip_prefix(from)?;
        // "Adding" must not match "Addingx": the verb ends at a space or at the dots of "Changing version..."
        if !(rest.is_empty() || rest.starts_with([' ', '.'])) {
            return None;
        }
        if *from == "Updating" && rest.trim_start().starts_with("VortexMC") {
            return None;
        }
        Some((format!("{done}{rest}"), format!("{failed}{rest}")))
    })
}

/// "Took 42 s", "Took 3 min 5 s" or "Took 3 min". Empty when the task has no start and end time.
fn took(task: &Value) -> String {
    let (Some(start), Some(end)) = (task["started"].as_f64(), task["finished"].as_f64()) else {
        return String::new();
    };
    let secs = (end - start).max(0.0).round() as u64;
    match (secs / 60, secs % 60) {
        (0, s) => format!("Took {s} s"),
        (m, 0) => format!("Took {m} min"),
        (m, s) => format!("Took {m} min {s} s"),
    }
}

pub struct Notifications {
    path: PathBuf,
    bus: EventBus,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
    items: Mutex<Option<Vec<Value>>>,
    finished: Mutex<VecDeque<String>>,
    /// The source line's instance name. Read without holding `items`, and the lookup must not call back in here.
    pub instance_name: Mutex<Option<NameLookup>>,
}

pub struct Add<'a> {
    pub tone: &'a str,
    pub action: Value,
    pub key: &'a str,
    pub once: bool,
}

impl Default for Add<'_> {
    fn default() -> Self {
        Self {
            tone: "info",
            action: Value::Null,
            key: "",
            once: false,
        }
    }
}

impl Notifications {
    pub fn new(path: impl Into<PathBuf>, bus: EventBus) -> Arc<Self> {
        Self::with_clock(path, bus, Box::new(vx_core::now))
    }

    pub fn with_clock(
        path: impl Into<PathBuf>,
        bus: EventBus,
        clock: Box<dyn Fn() -> f64 + Send + Sync>,
    ) -> Arc<Self> {
        Arc::new(Self {
            path: path.into(),
            bus,
            clock,
            items: Mutex::new(None),
            finished: Mutex::new(VecDeque::new()),
            instance_name: Mutex::new(None),
        })
    }

    fn load<'a>(&self, g: &'a mut Option<Vec<Value>>) -> &'a mut Vec<Value> {
        g.get_or_insert_with(|| {
            let data = read_json(&self.path);
            let mut cleaned: Vec<Value> = data
                .as_ref()
                .and_then(|d| d["items"].as_array())
                .map(|rows| rows.iter().filter_map(clean).collect())
                .unwrap_or_default();
            cleaned.sort_by(|a, b| b["time"].as_f64().partial_cmp(&a["time"].as_f64()).unwrap());
            cleaned.truncate(MAX_ITEMS);
            cleaned
        })
    }

    fn changed(&self, items: &[Value]) {
        if let Err(e) = write_json(&self.path, &json!({"version": 1, "items": items}), false) {
            tracing::warn!("Could not save notifications: {}", e.message);
        }
        self.bus.emit("notifications", Self::view_of(items));
    }

    fn view_of(items: &[Value]) -> Value {
        json!({"items": items, "unread": items.iter().filter(|i| i["read"] != true).count()})
    }

    pub fn view(&self) -> Value {
        let mut g = self.items.lock().unwrap();
        Self::view_of(self.load(&mut g))
    }

    /// With a key, an unread item with the same key blocks it (once: any item with the key does). The source
    /// line names the action's instance, when the lookup knows it.
    pub fn add(&self, kind: &str, title: &str, body: &str, o: Add) -> Option<Value> {
        let source = self.source_for(&o.action);
        self.insert(kind, title, body, o, &source)
    }

    /// The name of an instance by id, through the lookup. Empty ids and unknown instances give None.
    fn name_for(&self, iid: &str) -> Option<String> {
        if iid.is_empty() {
            return None;
        }
        let lookup = self.instance_name.lock().unwrap().as_ref().cloned()?;
        let name = text(&json!(lookup(iid)?), SOURCE_MAX);
        (!name.is_empty()).then_some(name)
    }

    fn source_for(&self, action: &Value) -> String {
        self.name_for(action["instance_id"].as_str().unwrap_or(""))
            .unwrap_or_default()
    }

    /// A name from the caller, or the lookup's when the caller has none.
    fn named(&self, name: &str, iid: &str) -> String {
        let name = text(&json!(name), SOURCE_MAX);
        if name.is_empty() {
            self.name_for(iid).unwrap_or_default()
        } else {
            name
        }
    }

    fn insert(&self, kind: &str, title: &str, body: &str, o: Add, source: &str) -> Option<Value> {
        let item = clean(
            &json!({"id": &uuid::Uuid::new_v4().simple().to_string()[..12], "kind": kind, "title": title, "body": body,
            "source": source, "time": (self.clock)(), "read": false, "tone": o.tone, "key": o.key, "action": o.action}),
        )?;
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        if !item["key"].as_str().unwrap().is_empty()
            && items
                .iter()
                .any(|i| i["key"] == item["key"] && (o.once || i["read"] != true))
        {
            return None;
        }
        items.insert(0, item.clone());
        items.truncate(MAX_ITEMS);
        self.changed(items);
        Some(item)
    }

    pub fn mark_read(&self, id: &str) -> bool {
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        match items.iter_mut().find(|i| i["id"] == id) {
            Some(i) if i["read"] != true => {
                i["read"] = json!(true);
                self.changed(items);
                true
            }
            _ => false,
        }
    }

    pub fn mark_all_read(&self) -> usize {
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        let mut n = 0;
        for i in items.iter_mut().filter(|i| i["read"] != true) {
            i["read"] = json!(true);
            n += 1;
        }
        if n > 0 {
            self.changed(items)
        }
        n
    }

    pub fn dismiss(&self, id: &str) -> bool {
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        let before = items.len();
        items.retain(|i| i["id"] != id);
        if items.len() == before {
            return false;
        }
        self.changed(items);
        true
    }

    /// Removes the read items and keeps the unread ones. Returns how many were removed.
    pub fn clear_read(&self) -> usize {
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        let before = items.len();
        items.retain(|i| i["read"] != true);
        let n = before - items.len();
        if n > 0 {
            self.changed(items)
        }
        n
    }

    pub fn clear(&self) -> usize {
        let mut g = self.items.lock().unwrap();
        let items = self.load(&mut g);
        let n = items.len();
        if n > 0 {
            items.clear();
            self.changed(items)
        }
        n
    }

    /// Subscribe to the task and update events.
    pub fn attach(self: &Arc<Self>) {
        let me = self.clone();
        self.bus.subscribe(move |_, t| me.on_task(t), Some("task"));
        let me = self.clone();
        self.bus
            .subscribe(move |_, s| me.on_update(s), Some("update"));
    }

    fn on_task(&self, task: &Value) {
        let state = task["state"].as_str().unwrap_or("");
        if !task.is_object() || (state != "done" && state != "error") {
            return;
        }
        let name = text(&task["name"], 100);
        let id = match &task["id"] {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        let Some((done, failed)) = outcome_titles(&name) else {
            return;
        };
        {
            let mut f = self.finished.lock().unwrap();
            if f.contains(&id) {
                return;
            }
            f.push_back(id);
            if f.len() > 200 {
                f.pop_front();
            }
        }
        // Tasks that carry their instance get its name, and a button that opens it.
        let iid = text(&task["instance_id"], ID_MAX);
        let (source, action) = match self.name_for(&iid) {
            Some(name) => (name, json!({"type": "open_instance", "instance_id": iid})),
            None => (String::new(), Value::Null),
        };
        if state == "done" {
            self.insert(
                "download",
                &done,
                &took(task),
                Add {
                    tone: "success",
                    action,
                    ..Default::default()
                },
                &source,
            );
        } else {
            let err = text(&task["error"], BODY_MAX);
            let body = if err.is_empty() {
                "No reason was given. The launcher log may say more.".to_string()
            } else {
                err
            };
            self.insert(
                "download",
                &failed,
                &body,
                Add {
                    tone: "danger",
                    action,
                    ..Default::default()
                },
                &source,
            );
        }
    }

    fn on_update(&self, status: &Value) {
        if status["state"] == "available" && vx_core::bridge::truthy(&status["latest"]) {
            let latest = text(&status["latest"], 40);
            let notes = status["notes"].as_str().unwrap_or("");
            let first = notes.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            let key = format!("update:{latest}");
            self.insert(
                "update",
                &format!("VortexMC {latest} is available"),
                first,
                Add {
                    action: json!({"type": "view_update"}),
                    key: &key,
                    once: true,
                    ..Default::default()
                },
                "VortexMC",
            );
        }
    }

    /// Called by the crash recorder; `parsed` is its summary/culprits/hint, already cleaned.
    pub fn crash(&self, instance_id: &str, name: &str, parsed: &Value) {
        let culprits: Vec<&str> = parsed["culprits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .take(3)
            .collect();
        let reason = text(&parsed["reason"]["line"], BODY_MAX);
        let mut body = text(&parsed["summary"], 160);
        if !reason.is_empty() {
            // the plain-language reason already names the mod when it can
            body = reason;
        } else if !culprits.is_empty() {
            body = if body.is_empty() {
                format!("Likely: {}.", culprits.join(", "))
            } else {
                format!("{body} Likely: {}.", culprits.join(", "))
            };
        }
        let source = self.named(name, instance_id);
        let key = format!("crash:{instance_id}");
        self.insert(
            "crash",
            &format!(
                "{} crashed",
                if source.is_empty() {
                    "The game"
                } else {
                    &source
                }
            ),
            &body,
            Add {
                tone: "danger",
                action: json!({"type": "analyze", "instance_id": instance_id}),
                key: &key,
                ..Default::default()
            },
            &source,
        );
    }

    pub fn repair_suggested(&self, instance_id: &str, name: &str, finding: &Value) {
        let key = format!("repair:{instance_id}");
        let source = self.named(name, instance_id);
        self.insert(
            "repair",
            &if source.is_empty() {
                "Repair suggested".to_string()
            } else {
                format!("Repair suggested for {source}")
            },
            &text(&finding["title"], 160),
            Add {
                tone: "warning",
                action: json!({"type": "repair", "instance_id": instance_id}),
                key: &key,
                ..Default::default()
            },
            &source,
        );
    }
}
