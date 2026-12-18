use super::model;
use super::route::RouteDispatch;
use super::tour;
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instances::{self as inst, Filter, Sort};
use vx_ui_slint::{AppWindow, BrokenRow, InstanceRow, InstancesState};

thread_local! {
    static MODEL: RefCell<inst::Model> = RefCell::new(inst::Model::default());
}

/// Rebuilds the visible rows from the stored model and the toolbar state.
fn show(ui: &AppWindow) {
    let s = ui.global::<InstancesState>();
    let filter = match s.get_filter_key().to_ascii_lowercase().as_str() {
        "modded" => Filter::Modded,
        "vanilla" => Filter::Vanilla,
        "horizon" => Filter::Horizon,
        _ => Filter::All,
    };
    let sort = match s.get_sort_key().as_str() {
        "name" => Sort::Name,
        "played" => Sort::MostPlayed,
        _ => Sort::RecentlyPlayed,
    };
    MODEL.with(|m| {
        let m = m.borrow();
        let rows: Vec<InstanceRow> = m
            .visible(s.get_query().as_str(), filter, sort)
            .iter()
            .map(|i| InstanceRow {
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

fn reload(ui: &AppWindow, bridge: &Bridge) {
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
    let w = ui.as_weak();
    s.on_changed(move |_, _| {
        if let Some(ui) = w.upgrade() {
            show(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_launch(move |id| {
        inst::launch(&b, id.as_str(), w.clone(), |ui, result| {
            if let Err(e) = result {
                ui.global::<InstancesState>()
                    .set_error_message(e.message.into());
            }
        });
    });
    let b = bridge.clone();
    s.on_stop(move |id| {
        b.spawn(
            "stop_instance",
            vec![serde_json::json!(id.as_str())],
            |_| {},
        );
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
