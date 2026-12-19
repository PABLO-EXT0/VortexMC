//! The Trash page's controller. Loads run on a worker thread (the general trash, the worlds and the instance names);
//! each row action runs one bridge call, then reloads. A restore that hits a name clash asks before it retries under a
//! new name. The confirm's pending action lives in a thread-local, read only on the UI thread.

use crate::model::{self, Loaded, Row};
use crate::ROUTE_ID;
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::route::RouteDispatch;
use vx_ui_slint::{AppWindow, TrashRow, TrashState};

/// What the open confirm does when the user accepts it.
#[derive(Clone)]
enum Pending {
    /// A restore hit a name clash: retry under a new name.
    RestoreCopy {
        id: String,
        title: String,
        world: bool,
    },
    /// Delete one entry for good.
    Purge {
        id: String,
        title: String,
        world: bool,
    },
    /// Delete every entry of one tab for good.
    Empty { world: bool },
}

#[derive(Default)]
struct Page {
    world_tab: bool,
    loaded: Loaded,
    /// Set once a load has finished, so "Loading" is not replaced by the empty text too early.
    ready: bool,
    pending: Option<Pending>,
    load_seq: u64,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page::default());
}

/// Runs `f` on the page state. Never call UI code inside `f`: the state is borrowed while it runs.
fn with<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with(|p| f(&mut p.borrow_mut()))
}

fn row_model(rows: &[Row]) -> ModelRc<TrashRow> {
    let views: Vec<TrashRow> = rows
        .iter()
        .map(|r| TrashRow {
            id: r.id.clone().into(),
            title: r.title.clone().into(),
            subtitle: r.subtitle.clone().into(),
            size_text: r.size_text.clone().into(),
            left_text: r.left_text.clone().into(),
            can_restore: r.can_restore,
        })
        .collect();
    ModelRc::new(VecModel::from(views))
}

/// Shows both lists, the current tab's summary and the loaded flag.
fn show(ui: &AppWindow) {
    let s = ui.global::<TrashState>();
    let (items, worlds, summary, ready, world_tab) = with(|p| {
        let summary = if p.world_tab {
            p.loaded.world_summary.clone()
        } else {
            p.loaded.item_summary.clone()
        };
        (
            row_model(&p.loaded.items),
            row_model(&p.loaded.worlds),
            summary,
            p.ready,
            p.world_tab,
        )
    });
    s.set_items(items);
    s.set_worlds(worlds);
    s.set_summary(summary.into());
    s.set_loaded(ready);
    s.set_tab(if world_tab { "worlds" } else { "items" }.into());
}

fn notice(ui: &AppWindow, text: impl Into<slint::SharedString>) {
    ui.global::<TrashState>().set_notice(text.into());
}

/// Reloads both lists on a worker thread. Only the newest load is shown.
pub(crate) fn reload(ui: &AppWindow, bridge: &Bridge) {
    let seq = with(|p| {
        p.load_seq += 1;
        p.load_seq
    });
    let worker = bridge.clone();
    let weak = ui.as_weak();
    bridge.spawn("list_trash", vec![], move |items| {
        let worlds = worker.call("list_world_trash", vec![]);
        let names = worker
            .call("list_instances", vec![])
            .map(|v| model::instance_names(&v))
            .unwrap_or_default();
        let now = vx_core::now();
        let loaded = match (items, worlds) {
            (Ok(items), Ok(worlds)) => Ok(Loaded {
                items: model::item_rows(&items, &names, now),
                worlds: model::world_rows(&worlds),
                item_summary: model::summary(&items["stats"], "item", "items"),
                world_summary: model::summary(&worlds["stats"], "world", "worlds"),
            }),
            (Err(e), _) | (_, Err(e)) => Err(e),
        };
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
            if with(|p| p.load_seq != seq) {
                return;
            }
            match loaded {
                Ok(loaded) => {
                    with(|p| {
                        p.loaded = loaded;
                        p.ready = true;
                    });
                    show(&ui);
                }
                Err(e) => notice(&ui, e.message),
            }
        });
    });
}

/// One bridge call started from the page. `done` runs on the UI thread with the reply, after the busy flag clears.
fn call(
    ui: &AppWindow,
    bridge: &Bridge,
    method: &str,
    args: Vec<Value>,
    done: impl FnOnce(&AppWindow, &Bridge, Result<Value, ApiError>) + Send + 'static,
) {
    ui.global::<TrashState>().set_busy(true);
    let (weak, worker) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
            ui.global::<TrashState>().set_busy(false);
            done(&ui, &worker, result);
        });
    });
}

fn is_conflict(code: &str) -> bool {
    code == "trash_conflict" || code == "world_conflict"
}

/// Restores one entry. `mode` is "ask" first; a name clash then asks before it retries with "copy" (items) or
/// "rename" (worlds).
fn restore_row(
    ui: &AppWindow,
    bridge: &Bridge,
    id: String,
    title: String,
    world: bool,
    mode: &'static str,
) {
    let (method, args) = if world {
        (
            "restore_world_trash",
            vec![json!(id), Value::Null, json!(mode)],
        )
    } else {
        ("restore_trash", vec![json!(id), json!(mode)])
    };
    let renamed = mode != "ask";
    call(
        ui,
        bridge,
        method,
        args,
        move |ui, bridge, result| match result {
            Ok(_) => {
                let text = if renamed {
                    format!("Restored {title} under a new name.")
                } else {
                    format!("Restored {title}.")
                };
                notice(ui, text);
                reload(ui, bridge);
            }
            Err(e) if !renamed && is_conflict(&e.code) => open_confirm(
                ui,
                Pending::RestoreCopy { id, title, world },
                "Restore under a new name?",
                &e.message,
                "Restore copy",
            ),
            Err(e) => notice(ui, e.message),
        },
    );
}

fn purge_row(ui: &AppWindow, bridge: &Bridge, id: String, title: String, world: bool) {
    let (method, args) = if world {
        ("purge_world_trash", vec![json!([id])])
    } else {
        ("purge_trash", vec![json!(id)])
    };
    call(
        ui,
        bridge,
        method,
        args,
        move |ui, bridge, result| match result {
            Ok(_) => {
                notice(ui, format!("Deleted {title} for good."));
                reload(ui, bridge);
            }
            Err(e) => notice(ui, e.message),
        },
    );
}

fn empty_tab(ui: &AppWindow, bridge: &Bridge, world: bool) {
    let method = if world {
        "empty_world_trash"
    } else {
        "empty_trash"
    };
    call(
        ui,
        bridge,
        method,
        vec![],
        move |ui, bridge, result| match result {
            Ok(_) => {
                notice(ui, "Emptied the trash.");
                reload(ui, bridge);
            }
            Err(e) => notice(ui, e.message),
        },
    );
}

/// Shows the confirm with its text and remembers what accepting it does.
fn open_confirm(ui: &AppWindow, pending: Pending, title: &str, message: &str, label: &str) {
    with(|p| p.pending = Some(pending));
    let s = ui.global::<TrashState>();
    s.set_confirm_title(title.into());
    s.set_confirm_message(message.into());
    s.set_confirm_label(label.into());
    s.set_confirm_open(true);
}

/// The row of the current tab with this id, and whether that tab is the worlds.
fn find_row(id: &str) -> Option<(Row, bool)> {
    with(|p| {
        let rows = if p.world_tab {
            &p.loaded.worlds
        } else {
            &p.loaded.items
        };
        rows.iter()
            .find(|r| r.id == id)
            .map(|r| (r.clone(), p.world_tab))
    })
}

/// Runs the action the confirm was opened for. The Slint side has already closed the confirm.
fn accept(ui: &AppWindow, bridge: &Bridge) {
    let Some(pending) = with(|p| p.pending.take()) else {
        return;
    };
    match pending {
        Pending::RestoreCopy { id, title, world } => {
            let mode = if world { "rename" } else { "copy" };
            restore_row(ui, bridge, id, title, world, mode);
        }
        Pending::Purge { id, title, world } => purge_row(ui, bridge, id, title, world),
        Pending::Empty { world } => empty_tab(ui, bridge, world),
    }
}

/// Closes the confirm and forgets its action (the user cancelled, or the page left).
fn close_confirm(ui: &AppWindow) {
    with(|p| p.pending = None);
    ui.global::<TrashState>().set_confirm_open(false);
}

/// Wires the page to `TrashState` and registers its route hook: the lists load each time the page is shown.
pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let s = ui.global::<TrashState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_restore(move |id| {
        let Some(ui) = w.upgrade() else { return };
        if let Some((row, world)) = find_row(&id) {
            restore_row(&ui, &b, row.id, row.title, world, "ask");
        }
    });
    let w = ui.as_weak();
    s.on_purge(move |id| {
        let Some(ui) = w.upgrade() else { return };
        if let Some((row, world)) = find_row(&id) {
            let text = format!("Delete {} for good?", row.title);
            let pending = Pending::Purge {
                id: row.id,
                title: row.title,
                world,
            };
            open_confirm(
                &ui,
                pending,
                &text,
                "This cannot be undone.",
                "Delete for good",
            );
        }
    });
    let w = ui.as_weak();
    s.on_empty(move || {
        let Some(ui) = w.upgrade() else { return };
        let world = with(|p| p.world_tab);
        let message = if world {
            "Every world in the trash is deleted for good. This cannot be undone."
        } else {
            "Every item in the trash is deleted for good. This cannot be undone."
        };
        open_confirm(
            &ui,
            Pending::Empty { world },
            "Empty the trash?",
            message,
            "Empty trash",
        );
    });
    let w = ui.as_weak();
    s.on_tab_selected(move |tab| {
        let Some(ui) = w.upgrade() else { return };
        with(|p| p.world_tab = tab == "worlds");
        notice(&ui, "");
        show(&ui);
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_confirm_accepted(move || {
        if let Some(ui) = w.upgrade() {
            accept(&ui, &b);
        }
    });
    let w = ui.as_weak();
    s.on_confirm_cancelled(move || {
        if let Some(ui) = w.upgrade() {
            close_confirm(&ui);
        }
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        let Some(ui) = w.upgrade() else { return };
        if route != ROUTE_ID {
            close_confirm(&ui);
            return;
        }
        ui.global::<TrashState>().set_notice("".into());
        reload(&ui, &b);
    });
}
