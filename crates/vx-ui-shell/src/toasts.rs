//! Toast notifications: at most three cards at the bottom right, mirrored into the Slint `Toasts` global
//! (ui/widgets/toast.slint). The queue is plain Rust and unit-tested here. The cards animate and time out in Slint,
//! and their `dismiss` callback frees the slot for the next waiting toast.
//! Backend notifications (downloads, updates, crashes) arrive on the bridge's `notifications` event. The screenshot
//! tour's `toasts` state shows three sample cards drawn in Slint (ToastStack `demo`).

use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Mutex;
use vx_ui_panels::{notification_intent, NotificationIntent};
use vx_ui_slint::{AppWindow, ToastItem, Toasts};

/// Cards visible at once; the rest wait in order.
pub const MAX_VISIBLE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Success,
    Warning,
    Error,
}

impl Kind {
    /// `info`, `success`, `warning`, `error`. The backend's `danger` tone is an error; anything else is info.
    pub fn parse(name: &str) -> Self {
        match name {
            "success" => Self::Success,
            "warning" => Self::Warning,
            "error" | "danger" => Self::Error,
            _ => Self::Info,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub id: i32,
    pub kind: Kind,
    /// The instance or source the toast is about; empty for none.
    pub source: String,
    pub title: String,
    pub body: String,
    pub action: String,
    pub sticky: bool,
}

/// One change to the stack's model. Rows run newest first: row 0 is the bottom card, so a new toast is always
/// inserted at row 0 and pushes the others up.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Insert(Toast),
    Remove(usize),
}

#[derive(Default)]
pub struct ToastQueue {
    visible: Vec<Toast>,
    waiting: VecDeque<Toast>,
    last_id: i32,
}

impl ToastQueue {
    /// Adds a toast: shown at once when a slot is free, otherwise it waits. Returns its id and the row changes.
    pub fn push(
        &mut self,
        kind: Kind,
        source: &str,
        title: &str,
        body: &str,
        action: &str,
        sticky: bool,
    ) -> (i32, Vec<Change>) {
        self.last_id = if self.last_id == i32::MAX {
            1
        } else {
            self.last_id + 1
        };
        let toast = Toast {
            id: self.last_id,
            kind,
            source: source.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            action: action.to_owned(),
            sticky,
        };
        let id = toast.id;
        if self.visible.len() < MAX_VISIBLE {
            (id, vec![self.show(toast)])
        } else {
            self.waiting.push_back(toast);
            (id, Vec::new())
        }
    }

    /// Removes a toast once its exit has played (or it was never shown): frees its row and shows the next one
    /// waiting. An unknown id changes nothing.
    pub fn dismiss(&mut self, id: i32) -> Vec<Change> {
        if let Some(row) = self.visible.iter().position(|t| t.id == id) {
            self.visible.remove(row);
            let mut changes = vec![Change::Remove(row)];
            if let Some(next) = self.waiting.pop_front() {
                changes.push(self.show(next));
            }
            return changes;
        }
        self.waiting.retain(|t| t.id != id);
        Vec::new()
    }

    fn show(&mut self, toast: Toast) -> Change {
        self.visible.insert(0, toast.clone());
        Change::Insert(toast)
    }
}

/// A notification the intake found new: kind, source, title, body, and its action (`Null` when it has none).
pub type Fresh = (Kind, String, String, String, Value);

/// Turns the notification store's view (`{"items": [...]}`, newest first) into toasts. An item toasts once, and
/// only when it was added after the window started; older items are recorded as seen without a toast.
pub struct Intake {
    since: f64,
    seen: HashSet<String>,
}

impl Intake {
    pub fn new(since: f64) -> Self {
        Self {
            since,
            seen: HashSet::new(),
        }
    }

    pub fn fresh(&mut self, view: &Value) -> Vec<Fresh> {
        let mut out = Vec::new();
        let mut now_seen = HashSet::new();
        for item in view["items"].as_array().into_iter().flatten() {
            let Some(id) = item["id"].as_str() else {
                continue;
            };
            now_seen.insert(id.to_owned());
            if self.seen.contains(id) || item["time"].as_f64().unwrap_or(0.0) < self.since {
                continue;
            }
            out.push((
                Kind::parse(item["tone"].as_str().unwrap_or("info")),
                item["source"].as_str().unwrap_or_default().to_owned(),
                item["title"].as_str().unwrap_or_default().to_owned(),
                item["body"].as_str().unwrap_or_default().to_owned(),
                item["action"].clone(),
            ));
        }
        // Only ids still in the store are remembered, so the set stays as large as the store.
        self.seen = now_seen;
        out
    }
}

#[derive(Default)]
struct Stack {
    queue: ToastQueue,
    model: Option<Rc<VecModel<ToastItem>>>,
    /// The notification action behind each toast's button, by toast id, so the button runs what the panel's row runs.
    routes: HashMap<i32, Value>,
}

thread_local! {
    // Only the UI thread touches the stack (the bridge's events are forwarded with upgrade_in_event_loop).
    static STACK: RefCell<Stack> = RefCell::new(Stack::default());
}

/// The model behind `Toasts.items`, created and set on the window the first time.
fn model_for(ui: &AppWindow) -> Rc<VecModel<ToastItem>> {
    STACK.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(model) = &s.model {
            return model.clone();
        }
        let model = Rc::new(VecModel::<ToastItem>::default());
        ui.global::<Toasts>().set_items(ModelRc::new(model.clone()));
        s.model = Some(model.clone());
        model
    })
}

fn item(t: &Toast) -> ToastItem {
    ToastItem {
        id: t.id,
        kind: t.kind.name().into(),
        source: t.source.as_str().into(),
        title: t.title.as_str().into(),
        body: t.body.as_str().into(),
        action: t.action.as_str().into(),
        sticky: t.sticky,
    }
}

fn apply(changes: Vec<Change>) {
    let Some(model) = STACK.with(|s| s.borrow().model.clone()) else {
        return;
    };
    for change in changes {
        match change {
            Change::Insert(t) => model.insert(0, item(&t)),
            Change::Remove(row) => {
                model.remove(row);
            }
        }
    }
}

fn push(ui: &AppWindow, kind: Kind, source: &str, title: &str, body: &str, action: &str) -> i32 {
    model_for(ui);
    let (id, changes) = STACK.with(|s| {
        s.borrow_mut()
            .queue
            .push(kind, source, title, body, action, false)
    });
    apply(changes);
    id
}

fn dismiss(id: i32) {
    let changes = STACK.with(|s| {
        let mut s = s.borrow_mut();
        s.routes.remove(&id);
        s.queue.dismiss(id)
    });
    apply(changes);
}

/// The button label for a notification's action on its toast. Keep newest has no toast button: its call needs the
/// panel's controller, so the toast stays as it was and the bell panel keeps that action.
pub fn toast_button_label(action: &Value) -> &'static str {
    match notification_intent(action) {
        Some(NotificationIntent::KeepNewest(_)) | None => "",
        Some(_) => "Open",
    }
}

/// A toast for a notification. Its button, when it has one, runs the same route as the bell panel's row.
fn toast_for(ui: &AppWindow, fresh: &Fresh) {
    let (kind, source, title, body, action) = fresh;
    let label = toast_button_label(action);
    let id = push(ui, *kind, source, title, body, label);
    if !label.is_empty() {
        STACK.with(|s| s.borrow_mut().routes.insert(id, action.clone()));
    }
}

fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Wires the stack to the window, once, on the UI thread. `subscribe` registers a handler for a bridge event and
/// returns its subscription, which must live as long as the window.
pub fn install(
    ui: &AppWindow,
    subscribe: impl FnOnce(&str, Box<dyn Fn(&Value) + Send + Sync>) -> Box<dyn Any>,
) -> Box<dyn Any> {
    model_for(ui);
    ui.global::<Toasts>().on_dismiss(dismiss);
    let weak = ui.as_weak();
    // The card closes itself when its button is pressed (Slint), then `dismiss` frees its slot. Here the route runs.
    let action_weak = weak.clone();
    ui.global::<Toasts>().on_action(move |id| {
        let route = STACK.with(|s| s.borrow_mut().routes.remove(&id));
        if let (Some(ui), Some(route)) = (action_weak.upgrade(), route) {
            vx_ui_panels::page::open_notification(&ui, &route);
        }
    });
    let intake = Mutex::new(Intake::new(now_secs()));
    subscribe(
        "notifications",
        Box::new(move |view| {
            let fresh = intake.lock().unwrap_or_else(|e| e.into_inner()).fresh(view);
            if fresh.is_empty() {
                return;
            }
            vx_ui_core::upgrade_in_event_loop(weak.clone(), move |ui| {
                for item in &fresh {
                    toast_for(&ui, item);
                }
            });
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn push_plain(q: &mut ToastQueue, title: &str) -> (i32, Vec<Change>) {
        q.push(Kind::Info, "", title, "", "", false)
    }

    /// The row order the model would show, as titles (row 0 first).
    fn rows(q: &ToastQueue) -> Vec<String> {
        q.visible.iter().map(|t| t.title.clone()).collect()
    }

    #[test]
    fn three_toasts_show_and_newest_goes_to_row_zero() {
        let mut q = ToastQueue::default();
        for t in ["a", "b", "c"] {
            let (_, changes) = push_plain(&mut q, t);
            assert_eq!(changes.len(), 1);
            assert!(matches!(changes[0], Change::Insert(_)));
        }
        assert_eq!(rows(&q), ["c", "b", "a"]);
    }

    #[test]
    fn fourth_toast_waits_until_a_slot_frees() {
        let mut q = ToastQueue::default();
        let (a, _) = push_plain(&mut q, "a");
        push_plain(&mut q, "b");
        push_plain(&mut q, "c");
        let (d, changes) = push_plain(&mut q, "d");
        assert!(changes.is_empty(), "a waiting toast changes no rows");
        assert_eq!(rows(&q), ["c", "b", "a"]);
        assert_eq!(q.waiting.len(), 1);

        // The oldest visible one (row 2) leaves: its row goes, and the waiting one enters at row 0.
        let changes = q.dismiss(a);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0], Change::Remove(2));
        assert!(matches!(&changes[1], Change::Insert(t) if t.id == d && t.title == "d"));
        assert_eq!(rows(&q), ["d", "c", "b"]);
        assert!(q.waiting.is_empty());
    }

    #[test]
    fn ids_are_unique_and_increase() {
        let mut q = ToastQueue::default();
        let (a, _) = push_plain(&mut q, "a");
        let (b, _) = push_plain(&mut q, "b");
        let (c, _) = push_plain(&mut q, "c");
        let (d, _) = push_plain(&mut q, "d");
        assert!(a < b && b < c && c < d);
    }

    #[test]
    fn dismissing_a_waiting_toast_only_forgets_it() {
        let mut q = ToastQueue::default();
        push_plain(&mut q, "a");
        push_plain(&mut q, "b");
        push_plain(&mut q, "c");
        let (d, _) = push_plain(&mut q, "d");
        assert!(q.dismiss(d).is_empty());
        assert!(q.waiting.is_empty());
        assert_eq!(rows(&q), ["c", "b", "a"]);
    }

    #[test]
    fn unknown_id_changes_nothing() {
        let mut q = ToastQueue::default();
        push_plain(&mut q, "a");
        assert!(q.dismiss(999).is_empty());
        assert_eq!(rows(&q), ["a"]);
    }

    /// Applying the changes to a mirror of the model must give the queue's own rows.
    #[test]
    fn mirror_of_the_changes_matches_the_queue() {
        let mut q = ToastQueue::default();
        let mut mirror: Vec<Toast> = Vec::new();
        let apply = |changes: Vec<Change>, mirror: &mut Vec<Toast>| {
            for c in changes {
                match c {
                    Change::Insert(t) => mirror.insert(0, t),
                    Change::Remove(row) => {
                        mirror.remove(row);
                    }
                }
            }
        };
        let mut ids = Vec::new();
        for t in ["a", "b", "c", "d", "e"] {
            let (id, changes) = push_plain(&mut q, t);
            ids.push(id);
            apply(changes, &mut mirror);
        }
        apply(q.dismiss(ids[1]), &mut mirror);
        apply(q.dismiss(ids[3]), &mut mirror);
        assert_eq!(mirror, q.visible);
        assert_eq!(rows(&q), ["e", "c", "a"]);
    }

    #[test]
    fn a_toast_keeps_its_source_for_the_line_above_its_title() {
        let mut q = ToastQueue::default();
        let (id, changes) = q.push(
            Kind::Success,
            "Northstar",
            "Installed Fabric",
            "",
            "",
            false,
        );
        assert!(matches!(&changes[0], Change::Insert(t) if t.id == id && t.source == "Northstar"));
        let (_, changes) = push_plain(&mut q, "plain");
        assert!(matches!(&changes[0], Change::Insert(t) if t.source.is_empty()));
    }

    #[test]
    fn kinds_parse_from_names_and_backend_tones() {
        assert_eq!(Kind::parse("success"), Kind::Success);
        assert_eq!(Kind::parse("warning"), Kind::Warning);
        assert_eq!(Kind::parse("error"), Kind::Error);
        assert_eq!(Kind::parse("danger"), Kind::Error);
        assert_eq!(Kind::parse("info"), Kind::Info);
        assert_eq!(Kind::parse("nonsense"), Kind::Info);
        assert_eq!(Kind::Warning.name(), "warning");
    }

    #[test]
    fn intake_toasts_only_new_items_added_after_start() {
        let mut intake = Intake::new(1000.0);
        let view = json!({"items": [
            {"id": "new1", "tone": "success", "source": "Northstar", "title": "Installed Fabric", "body": "Took 42 s", "time": 1500.0},
            {"id": "old1", "tone": "danger", "title": "Old", "body": "", "time": 900.0},
        ], "unread": 2});
        let fresh = intake.fresh(&view);
        assert_eq!(
            fresh,
            vec![(
                Kind::Success,
                "Northstar".to_owned(),
                "Installed Fabric".to_owned(),
                "Took 42 s".to_owned(),
                Value::Null
            )]
        );
        // The same view again toasts nothing.
        assert!(intake.fresh(&view).is_empty());
    }

    #[test]
    fn intake_forgets_removed_ids_and_handles_bad_payloads() {
        let mut intake = Intake::new(0.0);
        intake.fresh(&json!({"items": [{"id": "x", "time": 5.0, "title": "t"}]}));
        assert!(intake.fresh(&json!({"items": []})).is_empty());
        assert!(intake.seen.is_empty());
        assert!(intake.fresh(&json!({})).is_empty());
        assert!(intake
            .fresh(&json!({"items": [{"title": "no id"}]}))
            .is_empty());
    }

    #[test]
    fn a_toast_carries_its_notification_action_to_its_button() {
        let mut intake = Intake::new(0.0);
        let view = json!({"items": [{
            "id": "n1", "tone": "danger", "title": "Crashed", "body": "", "time": 5.0,
            "action": {"type": "open_instance", "instance_id": "abc"}
        }]});
        let fresh = intake.fresh(&view);
        assert_eq!(
            fresh[0].4,
            json!({"type": "open_instance", "instance_id": "abc"})
        );
        assert_eq!(toast_button_label(&fresh[0].4), "Open");
        // Keep newest needs the panel's own call, so its toast gets no button.
        let keep = json!({"type": "keep_newest", "instance_id": "abc"});
        assert_eq!(toast_button_label(&keep), "");
        assert_eq!(toast_button_label(&Value::Null), "");
    }
}
