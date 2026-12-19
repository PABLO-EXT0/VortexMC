//! Saves-tab helpers that are not plain bridge calls: opening one screenshot, and following a backend task that an
//! action started (the list reloads, and the result shows, once the task ends).
use serde_json::{json, Value};
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_core::events::SubscriptionGuard;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_slint::{AppWindow, InstanceMoreState};

/// Opens one screenshot in the system image viewer.
pub fn open_screenshot(
    bridge: &Bridge,
    id: &str,
    shot_id: &str,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("open_screenshot", vec![json!(id), json!(shot_id)], done);
}

/// What the notice line says while a task runs, what it says when the task is done, and which list reloads then.
#[derive(Clone, Copy)]
pub struct Steps {
    pub busy: &'static str,
    pub done: &'static str,
    /// The section to reload once the task is done ("" for none).
    pub reload: &'static str,
}

type Then = Box<dyn FnOnce(&AppWindow, &Bridge, &Value)>;

struct Following {
    id: String,
    // Dropping the guard unsubscribes, which stops the updates for this task.
    _sub: SubscriptionGuard,
    bridge: Bridge,
    then: Then,
}

thread_local! {
    static FOLLOWING: RefCell<Vec<Following>> = const { RefCell::new(Vec::new()) };
}

/// Follows `task` (a task value with an `id`). `then` runs on the UI thread once the task has ended.
pub fn follow(
    ui: &AppWindow,
    bridge: &Bridge,
    task: &Value,
    then: impl FnOnce(&AppWindow, &Bridge, &Value) + 'static,
) {
    let Some(id) = task["id"].as_str().map(str::to_owned) else {
        return;
    };
    let (w, watched) = (ui.as_weak(), id.clone());
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() == Some(watched.as_str()) {
            let (w, event) = (w.clone(), event.clone());
            vx_ui_core::upgrade_in_event_loop(w, move |ui| ended(&ui, &event));
        }
    });
    let following = Following {
        id: id.clone(),
        _sub: sub.guard(),
        bridge: bridge.clone(),
        then: Box::new(then),
    };
    FOLLOWING.with(|f| f.borrow_mut().push(following));
    // The task may have ended before the subscription existed; its final state is then in the task list.
    let (w, task_id) = (ui.as_weak(), id);
    crate::list_tasks(bridge, move |result| {
        let Some(task) = result
            .ok()
            .and_then(|list| crate::task_from_list(&list, &task_id))
            .filter(crate::task_ended)
        else {
            return;
        };
        vx_ui_core::upgrade_in_event_loop(w, move |ui| ended(&ui, &task));
    });
}

/// One update of a followed task. Only the first end of each task runs its `then`.
fn ended(ui: &AppWindow, event: &Value) {
    if !crate::task_ended(event) {
        return;
    }
    let Some(id) = event["id"].as_str() else {
        return;
    };
    let Some(f) = FOLLOWING.with(|f| {
        let mut f = f.borrow_mut();
        let at = f.iter().position(|x| x.id == id)?;
        Some(f.remove(at))
    }) else {
        return;
    };
    (f.then)(ui, &f.bridge, event);
}

/// Sets the notice line on the instance page.
pub fn set_notice(ui: &AppWindow, text: &str) {
    ui.global::<InstanceMoreState>().set_notice(text.into());
}
