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
        json!({"id": id, "kind": kind, "title": title, "body": text(&raw["body"], BODY_MAX), "time": when,
        "read": raw["read"] == true, "tone": raw["tone"].as_str().filter(|t| TONES.contains(t)).unwrap_or("info"),
        "key": text(&raw["key"], KEY_MAX), "action": action(&raw["action"])}),
    )
}

fn downloads(name: &str) -> bool {
    [
        "Installing",
        "Adding",
        "Downloading",
        "Setting up",
        "Changing version",
        "Preparing Horizon",
        "Reinstalling",
    ]
    .iter()
    .any(|p| name.starts_with(p))
        || name
            .strip_prefix("Updating ")
            .is_some_and(|rest| !rest.starts_with("VortexMC"))
}

pub struct Notifications {
    path: PathBuf,
    bus: EventBus,
    clock: Box<dyn Fn() -> f64 + Send + Sync>,
    items: Mutex<Option<Vec<Value>>>,
    finished: Mutex<VecDeque<String>>,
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

    /// With a key, an unread item with the same key blocks it (once: any item with the key does).
    pub fn add(&self, kind: &str, title: &str, body: &str, o: Add) -> Option<Value> {
        let item = clean(
            &json!({"id": &uuid::Uuid::new_v4().simple().to_string()[..12], "kind": kind, "title": title, "body": body,
            "time": (self.clock)(), "read": false, "tone": o.tone, "key": o.key, "action": o.action}),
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
        if !downloads(&name) {
            return;
        }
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
        if state == "done" {
            self.add(
                "download",
                "Download finished",
                &name,
                Add {
                    tone: "success",
                    ..Default::default()
                },
            );
        } else {
            let err = text(&task["error"], 160);
            let err = if err.is_empty() {
                "unknown error".to_string()
            } else {
                err
            };
            self.add(
                "download",
                "Download failed",
                &format!("{name}: {err}"),
                Add {
                    tone: "danger",
                    ..Default::default()
                },
            );
        }
    }

    fn on_update(&self, status: &Value) {
        if status["state"] == "available" && vx_core::bridge::truthy(&status["latest"]) {
            let latest = text(&status["latest"], 40);
            let notes = status["notes"].as_str().unwrap_or("");
            let first = notes.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            let key = format!("update:{latest}");
            self.add(
                "update",
                &format!("VortexMC {latest} is available"),
                first,
                Add {
                    action: json!({"type": "view_update"}),
                    key: &key,
                    once: true,
                    ..Default::default()
                },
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
        let title = text(&json!(name), 60);
        let key = format!("crash:{instance_id}");
        self.add(
            "crash",
            &format!(
                "{} crashed",
                if title.is_empty() { "The game" } else { &title }
            ),
            &body,
            Add {
                tone: "danger",
                action: json!({"type": "analyze", "instance_id": instance_id}),
                key: &key,
                ..Default::default()
            },
        );
    }

    pub fn repair_suggested(&self, instance_id: &str, name: &str, finding: &Value) {
        let key = format!("repair:{instance_id}");
        self.add(
            "repair",
            &format!("Repair suggested for {}", text(&json!(name), 60)),
            &text(&finding["title"], 160),
            Add {
                tone: "warning",
                action: json!({"type": "repair", "instance_id": instance_id}),
                key: &key,
                ..Default::default()
            },
        );
    }
}
