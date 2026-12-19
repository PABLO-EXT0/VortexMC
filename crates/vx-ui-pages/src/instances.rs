use super::model;
use super::play_flow::{self, Base};
use super::route::RouteDispatch;
use super::tour;
use serde_json::json;
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instances as inst;
use vx_ui_slint::{AppWindow, BrokenRow, InstanceRow, InstancesState};

thread_local! {
    static MODEL: RefCell<inst::Model> = RefCell::new(inst::Model::default());
}

/// The Play button's data for one row: its state, downloading, busy task and broken flags.
fn play_base(i: &inst::Instance) -> Base {
    let state = if i.running {
        "running"
    } else if i.installing {
        "preparing"
    } else {
        ""
    };
    Base::new(state, i.downloading, i.busy_task.as_deref(), i.broken)
}

/// Re-draw the Play buttons of the rows on screen, in place, so the list keeps its scroll and focus.
pub(crate) fn refresh_play(ui: &AppWindow) {
    let rows = ui.global::<InstancesState>().get_instances();
    MODEL.with(|m| {
        let m = m.borrow();
        for idx in 0..rows.row_count() {
            let Some(mut row) = rows.row_data(idx) else {
                continue;
            };
            if m.instances.iter().any(|i| i.id == row.id.as_str()) {
                let (kind, label) = play_flow::cached_fields(row.id.as_str());
                row.play_kind = kind.into();
                row.play_label = label.into();
                rows.set_row_data(idx, row);
            }
        }
    });
}

/// A Play or Stop error from this list shows as a line above the cards. It is not the load error.
fn play_notice(ui: &AppWindow, message: String) {
    ui.global::<InstancesState>().set_play_error(message.into());
}

/// Rebuilds the visible rows from the stored model and the toolbar state.
fn show(ui: &AppWindow) {
    let s = ui.global::<InstancesState>();
    let filter = inst::filter_from_key(&s.get_filter_key());
    let sort = inst::sort_from_key(&s.get_sort_key());
    MODEL.with(|m| {
        let m = m.borrow();
        let rows: Vec<InstanceRow> = m
            .visible(s.get_query().as_str(), filter, sort)
            .iter()
            .map(|i| {
                let (play_kind, play_label) = play_flow::play_fields(&i.id, &play_base(i));
                InstanceRow {
                    id: i.id.clone().into(),
                    name: i.name.clone().into(),
                    loader: i.loader.clone().into(),
                    version: i.version.clone().into(),
                    playtime: i.playtime.clone().into(),
                    last_played: i.last_played.clone().into(),
                    cover: i
                        .cover_image(vx_ui_skin::cover::INSTANCE_CARD_COVER)
                        .unwrap_or_default(),
                    running: i.running,
                    installing: i.installing,
                    downloading: i.downloading,
                    broken: i.broken,
                    play_kind: play_kind.into(),
                    play_label: play_label.into(),
                }
            })
            .collect();
        s.set_instances(model(rows));
        s.set_broken_instances(model(
            m.broken_rows()
                .into_iter()
                .map(|b| BrokenRow {
                    id: b.id.into(),
                    name: b.name.into(),
                    actionable: b.actionable,
                })
                .collect(),
        ));
        s.set_error_message(m.error.clone().unwrap_or_default().into());
        s.set_loading(m.loading);
    });
}

/// Screenshot tour only: a named Instances state stands in for the bridge; 18 is the list view, 19 has the sort menu open.
fn tour_show(ui: &AppWindow, state: &str) {
    MODEL.with(|m| *m.borrow_mut() = inst::screenshot_fixture(state));
    let s = ui.global::<InstancesState>();
    s.set_compact(matches!(
        state,
        "18-instances-compact" | "19-instances-sort"
    ));
    s.set_sort_open(state == "19-instances-sort");
    show(ui);
}

/// Repair or remove a broken folder. A failure shows in the page's banner; a success reloads the list.
fn broken_call(ui: &AppWindow, bridge: &Bridge, method: &'static str, folder: String) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, vec![json!(folder)], move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(_) => reload(&ui, &b),
            Err(e) => play_notice(&ui, e.message),
        });
    });
}

pub(crate) fn reload(ui: &AppWindow, bridge: &Bridge) {
    MODEL.with(|m| m.borrow_mut().loading = true);
    show(ui);
    inst::load(bridge, ui.as_weak(), |ui, result| {
        MODEL.with(|m| {
            *m.borrow_mut() = match result {
                Ok(model) => model,
                Err(e) => inst::Model {
                    error: Some(e.message),
                    ..Default::default()
                },
            }
        });
        show(&ui);
    });
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let s = ui.global::<InstancesState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_changed(move |kind, value| {
        inst::save_toolbar(&b, kind.as_str(), value.as_str());
        if let Some(ui) = w.upgrade() {
            show(&ui);
        }
    });
    if !tour::enabled() {
        inst::load_saved_toolbar(bridge, ui.as_weak(), |ui, (compact, sort, filter)| {
            ui.global::<InstancesState>().set_compact(compact);
            ui.global::<InstancesState>().set_sort_key(sort.into());
            ui.global::<InstancesState>().set_filter_key(filter.into());
            show(&ui);
        });
    }
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_launch(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<InstancesState>().set_play_error("".into());
            play_flow::play(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_stop(move |id| {
        if let Some(ui) = w.upgrade() {
            play_flow::stop(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_repair_broken(move |folder| {
        if let Some(ui) = w.upgrade() {
            ui.global::<InstancesState>().set_play_error("".into());
            broken_call(&ui, &b, "repair_broken_instance", folder.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_remove_broken(move |folder| {
        if let Some(ui) = w.upgrade() {
            ui.global::<InstancesState>().set_play_error("".into());
            broken_call(&ui, &b, "remove_broken_instance", folder.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        if route == "instances" {
            if let Some(ui) = w.upgrade() {
                match tour::state_for(&ui, route) {
                    Some(state) => tour_show(&ui, &state),
                    None => reload(&ui, &b),
                }
            }
        }
    });
    reload(ui, bridge);
}
