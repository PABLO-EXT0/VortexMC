//! Follows one backend task (an import or a world transfer) and reports each update on the UI thread.
//! Only one task is followed at a time: following a new one, or `forget`, drops the old subscription.
use serde_json::Value;
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_core::events::Subscription;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, TransferState};

thread_local! {
    /// The followed task's subscription; dropping it stops the updates.
    static FOLLOWED: RefCell<Option<Subscription>> = const { RefCell::new(None) };
}

/// Stops following the current task (its updates no longer reach the dialog).
pub(crate) fn forget() {
    FOLLOWED.with(|f| f.borrow_mut().take());
}

/// Follows `task` (a bridge task value with an `id`). `update` runs on the UI thread for every update,
/// with `ended` true once (for the final state: "done", "error" or "cancelled").
pub(crate) fn follow(
    ui: &AppWindow,
    bridge: &Bridge,
    task: &Value,
    update: impl Fn(&AppWindow, &Value, bool) + Clone + Send + Sync + 'static,
) {
    let id = task["id"].as_str().unwrap_or("").to_owned();
    let w = ui.as_weak();
    let (watched, on_event) = (id.clone(), update.clone());
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() == Some(watched.as_str()) {
            let (event, f) = (event.clone(), on_event.clone());
            vx_ui_core::upgrade_in_event_loop(w.clone(), move |ui| deliver(&ui, &event, f));
        }
    });
    FOLLOWED.with(|f| *f.borrow_mut() = Some(sub));
    // The task may have ended before the subscription existed: its final state is then in the task list.
    let w = ui.as_weak();
    vx_ui_instance_more::list_tasks(bridge, move |result| {
        let Some(ended) = result
            .ok()
            .and_then(|list| vx_ui_instance_more::task_from_list(&list, &id))
            .filter(vx_ui_instance_more::task_ended)
        else {
            return;
        };
        vx_ui_core::upgrade_in_event_loop(w, move |ui| deliver(&ui, &ended, update));
    });
}

/// Hands one update to `f`. The first end wins; later copies of the same end are dropped.
fn deliver(ui: &AppWindow, event: &Value, f: impl Fn(&AppWindow, &Value, bool)) {
    let ended = vx_ui_instance_more::task_ended(event);
    if FOLLOWED.with(|s| s.borrow().is_none()) {
        return;
    }
    if ended {
        forget();
    } else if let Some(p) = event["progress"].as_f64() {
        ui.global::<TransferState>().set_progress(p as f32);
    }
    f(ui, event, ended);
}
