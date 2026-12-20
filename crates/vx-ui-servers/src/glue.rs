//! Bridge calls for the Servers page. Each one runs on a worker thread and hands its reply to `done` on Slint's event
//! loop, with the component the page owns. Blocking reads (`Bridge::call`) run only on those worker threads.

use crate::model::{kind_options, versions_from, KindOption, ServerRow};
use serde_json::{json, Value};
use slint::ComponentHandle;
use vx_core::events::SubscriptionGuard;
use vx_ui_bridge::{ApiError, Bridge};

/// Calls one bridge method and runs `done` on the UI thread (skipped when the component is gone).
pub fn call<T: ComponentHandle + 'static>(
    bridge: &Bridge,
    method: &str,
    args: Vec<Value>,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, result));
    });
}

/// Every hosted server with its status: `server_list`, then `server_status` for each one. A server whose status
/// cannot be read is listed as stopped rather than dropped.
pub fn load_list<T: ComponentHandle + 'static>(
    bridge: &Bridge,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Vec<ServerRow>, ApiError>) + Send + 'static,
) {
    let worker = bridge.clone();
    bridge.spawn("server_list", vec![], move |result| {
        let rows = result.map(|list| {
            let mut rows: Vec<ServerRow> = list
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| {
                    let status = m["id"]
                        .as_str()
                        .and_then(|id| worker.call("server_status", vec![json!(id)]).ok());
                    ServerRow::from_json(m, status.as_ref())
                })
                .collect();
            crate::model::sort_rows(&mut rows);
            rows
        });
        vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, rows));
    });
}

/// The kind picker's choices (`server_kinds`).
pub fn load_kinds<T: ComponentHandle + 'static>(
    bridge: &Bridge,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Vec<KindOption>, ApiError>) + Send + 'static,
) {
    bridge.spawn("server_kinds", vec![], move |result| {
        let kinds = result.map(|v| kind_options(&v));
        vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, kinds));
    });
}

/// The Minecraft versions a kind can be made for (`server_versions`). Each call goes to the network.
pub fn load_versions<T: ComponentHandle + 'static>(
    bridge: &Bridge,
    kind: &str,
    ui: slint::Weak<T>,
    done: impl FnOnce(T, Result<Vec<String>, ApiError>) + Send + 'static,
) {
    bridge.spawn("server_versions", vec![json!(kind)], move |result| {
        let versions = result.map(|v| versions_from(&v));
        vx_ui_core::upgrade_in_event_loop(ui, move |component| done(component, versions));
    });
}

/// Passes every update of one task (`task` events with this id) to `on_update`, on the UI thread. Keep the returned
/// guard alive while the page shows the task; dropping it unsubscribes, which stops the updates.
pub fn watch_task<T>(
    bridge: &Bridge,
    task_id: String,
    ui: slint::Weak<T>,
    on_update: impl Fn(T, Value) + Send + Sync + 'static,
) -> SubscriptionGuard
where
    T: ComponentHandle + 'static,
{
    use std::sync::atomic::{AtomicBool, Ordering};
    let on_update = std::sync::Arc::new(on_update);
    // The bus does not replay events, so a task that ended before this watcher subscribed is delivered from the
    // task list. Only one terminal update is delivered, whichever path gets there first (BE-UI-06).
    let finished = std::sync::Arc::new(AtomicBool::new(false));
    let (ui_list, on_list, fin_list, id_list) = (
        ui.clone(),
        on_update.clone(),
        finished.clone(),
        task_id.clone(),
    );
    let sub = bridge.on("task", move |event| {
        if event["id"].as_str() != Some(task_id.as_str()) {
            return;
        }
        if is_terminal(event) && finished.swap(true, Ordering::SeqCst) {
            return;
        }
        let (ui, on_update, event) = (ui.clone(), on_update.clone(), event.clone());
        vx_ui_core::upgrade_in_event_loop(ui, move |component| on_update(component, event));
    });
    bridge.spawn("list_tasks", vec![], move |result| {
        let Ok(list) = result else {
            return;
        };
        let task = list
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| t["id"].as_str() == Some(id_list.as_str()))
            .cloned();
        if let Some(task) = task.filter(is_terminal) {
            if !fin_list.swap(true, Ordering::SeqCst) {
                vx_ui_core::upgrade_in_event_loop(ui_list, move |component| {
                    on_list(component, task)
                });
            }
        }
    });
    sub.guard()
}

/// True once a task has stopped (done, error or cancelled).
fn is_terminal(task: &Value) -> bool {
    task["state"].as_str().is_some_and(|s| s != "running")
}
