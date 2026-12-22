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
    /// Delete every entry in the trash for good.
    Empty,
}

#[derive(Default)]
struct Page {
    /// The kind chip shown: its label as Slint shows it ("Everything" shows all).
    kind: String,
    /// The search text, matched against the name and the detail.
    query: String,
    /// The entry the bar shows; the first visible one when it is not in the list.
    selected: Option<String>,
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

fn view(r: &Row) -> TrashRow {
    TrashRow {
        id: r.id.clone().into(),
        title: r.title.clone().into(),
        subtitle: r.subtitle.clone().into(),
        size_text: r.size_text.clone().into(),
        left_text: r.left_text.clone().into(),
        can_restore: r.can_restore,
        kind: r.kind.into(),
        kind_text: r.kind_text.clone().into(),
        island: r.island.clone().into(),
        days: r.days as i32,
    }
}

/// The kind chips, in the order Slint shows them, with the kind each one keeps.
const CHIPS: [(&str, &str); 6] = [
    ("Everything", ""),
    ("Instances", "instance"),
    ("Worlds", "world"),
    ("Mods", "mod"),
    ("Resource packs", "pack"),
    ("Servers", "server"),
];

/// Whether a row passes the chip and the search text.
fn shown(row: &Row, kind: &str, query: &str) -> bool {
    let chip = CHIPS
        .iter()
        .find(|(label, _)| *label == kind)
        .map_or("", |(_, k)| *k);
    let query = query.trim().to_lowercase();
    (chip.is_empty() || row.kind == chip)
        && (query.is_empty()
            || format!("{} {}", row.title, row.subtitle)
                .to_lowercase()
                .contains(&query))
}

/// Shows both lists, the current tab's summary and the loaded flag.
fn show(ui: &AppWindow) {
    let s = ui.global::<TrashState>();
    let (rows, selected, summary, ready, counts, keep_days) = with(|p| {
        let all: Vec<&Row> = p
            .loaded
            .items
            .iter()
            .chain(p.loaded.worlds.iter())
            .collect();
        let count = |kind: &str| {
            all.iter()
                .filter(|r| kind.is_empty() || r.kind == kind)
                .count() as i32
        };
        let counts = CHIPS.map(|(_, kind)| count(kind));
        let visible: Vec<&Row> = all
            .iter()
            .copied()
            .filter(|r| shown(r, &p.kind, &p.query))
            .collect();
        let chosen = p
            .selected
            .as_ref()
            .and_then(|id| visible.iter().find(|r| &r.id == id).copied())
            .or(visible.first().copied());
        p.selected = chosen.map(|r| r.id.clone());
        let summary = if p.kind == "Worlds" {
            p.loaded.world_summary.clone()
        } else if p.kind.is_empty() || p.kind == "Everything" {
            p.loaded.all_summary.clone()
        } else {
            p.loaded.item_summary.clone()
        };
        let rows: Vec<TrashRow> = visible.iter().map(|r| view(r)).collect();
        (
            rows,
            chosen.map(view),
            summary,
            p.ready,
            counts,
            p.loaded.keep_days,
        )
    });
    s.set_items(ModelRc::new(VecModel::from(rows)));
    if let Some(row) = selected {
        s.set_selected(row);
    }
    s.set_count_all(counts[0]);
    s.set_count_instances(counts[1]);
    s.set_count_worlds(counts[2]);
    s.set_count_mods(counts[3]);
    s.set_count_packs(counts[4]);
    s.set_count_servers(counts[5]);
    s.set_summary(summary.into());
    s.set_keep_days(keep_days as i32);
    s.set_loaded(ready);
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
                keep_days: items["stats"]["keep_days"].as_i64().unwrap_or(30),
                all_summary: model::summary(
                    &model::both(&items["stats"], &worlds["stats"]),
                    "item",
                    "items",
                ),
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

/// Empties the items, then the worlds: one confirm clears the whole trash.
fn empty_all(ui: &AppWindow, bridge: &Bridge) {
    call(
        ui,
        bridge,
        "empty_trash",
        vec![],
        move |ui, bridge, result| match result {
            Ok(_) => call(
                ui,
                bridge,
                "empty_world_trash",
                vec![],
                move |ui, bridge, result| {
                    match result {
                        Ok(_) => notice(ui, "Emptied the trash."),
                        Err(e) => notice(ui, e.message),
                    }
                    reload(ui, bridge);
                },
            ),
            Err(e) => {
                notice(ui, e.message);
                reload(ui, bridge);
            }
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
        if let Some(row) = p.loaded.worlds.iter().find(|r| r.id == id) {
            return Some((row.clone(), true));
        }
        p.loaded
            .items
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.clone(), false))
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
        Pending::Empty => empty_all(ui, bridge),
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
        open_confirm(
            &ui,
            Pending::Empty,
            "Empty the trash?",
            "Every item and world in the trash is deleted for good. This cannot be undone.",
            "Empty trash",
        );
    });
    let w = ui.as_weak();
    s.on_filter_selected(move |kind| {
        let Some(ui) = w.upgrade() else { return };
        with(|p| p.kind = kind.to_string());
        notice(&ui, "");
        show(&ui);
    });
    let w = ui.as_weak();
    s.on_query_changed(move |query| {
        let Some(ui) = w.upgrade() else { return };
        with(|p| p.query = query.to_string());
        show(&ui);
    });
    let w = ui.as_weak();
    s.on_select(move |id| {
        let Some(ui) = w.upgrade() else { return };
        with(|p| p.selected = Some(id.to_string()));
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
