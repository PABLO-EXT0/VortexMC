use super::model;
use super::play_flow::{self, Base};
use super::route::RouteDispatch;
use super::tour;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, SharedString};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instances as inst;
use vx_ui_slint::{AppWindow, HomeState, InstanceRow, InstancesState};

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
/// The chosen instance's row is refreshed too, since the bar along the bottom shows its action.
pub(crate) fn refresh_play(ui: &AppWindow) {
    let s = ui.global::<InstancesState>();
    let rows = s.get_instances();
    let selected = s.get_selected_id();
    let mut moved = false;
    MODEL.with(|m| {
        let mut m = m.borrow_mut();
        for idx in 0..rows.row_count() {
            let Some(mut row) = rows.row_data(idx) else {
                continue;
            };
            if let Some(i) = m.instances.iter_mut().find(|i| i.id == row.id.as_str()) {
                // The "Running" words come from the loaded list, so game events update it too.
                if let Some(running) = play_flow::live_running(&i.id) {
                    moved |= i.running != running;
                    i.running = running;
                    i.installing = false;
                }
                row.running = i.running;
                row.installing = i.installing;
                let (kind, label) = play_flow::cached_fields(row.id.as_str());
                row.play_label = play_flow::with_clock(&i.id, &kind, label).into();
                row.play_kind = kind.into();
                if row.id == selected {
                    s.set_chosen(row.clone());
                }
                rows.set_row_data(idx, row);
            }
        }
    });
    // The Running filter is about who is listed, not only the words on them.
    if moved && s.get_filter_key() == "running" {
        show(ui);
    }
}

/// A Play or Stop error from this list shows as a line above the cards. It is not the load error.
fn play_notice(ui: &AppWindow, message: String) {
    ui.global::<InstancesState>().set_play_error(message.into());
}

/// A broken folder as an island: it has no numbers, and its action is Repair.
fn broken_row(b: inst::BrokenRow) -> InstanceRow {
    InstanceRow {
        id: b.id.into(),
        name: b.name.into(),
        broken: true,
        play_kind: "broken".into(),
        play_label: "Repair needed".into(),
        ..Default::default()
    }
}

/// One instance as an island, with its Play button state.
fn row(i: &inst::Instance) -> InstanceRow {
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
        play_label: play_flow::with_clock(&i.id, &play_kind, play_label).into(),
        play_kind: play_kind.into(),
        worlds: i.world_count as i32,
        screenshots: i.screenshot_count as i32,
    }
}

/// The player's order: the sidebar's, which Home holds.
fn own_order(ui: &AppWindow) -> Vec<String> {
    let rows = ui.global::<HomeState>().get_instances();
    rows.iter().map(|r| r.id.to_string()).collect()
}

/// Puts the islands on screen in `order`, in place: they are not made again, so nothing fades in anew.
/// Broken folders stay last.
fn arrange_rows(ui: &AppWindow, order: &[String]) {
    let rows = ui.global::<InstancesState>().get_instances();
    let mut sorted: Vec<InstanceRow> = rows.iter().collect();
    inst::in_order(&mut sorted, order, |r| r.id.as_str());
    sorted.sort_by_key(|r| r.broken);
    for (i, row) in sorted.into_iter().enumerate() {
        if rows.row_data(i).is_some_and(|old| old.id != row.id) {
            rows.set_row_data(i, row);
        }
    }
}

/// The sidebar's order changed: "My order" follows it.
pub(crate) fn order_changed(ui: &AppWindow) {
    if ui.global::<InstancesState>().get_sort_key() == "custom" {
        arrange_rows(ui, &own_order(ui));
    }
}

/// An island was dragged to another's place. What the list shows becomes "My order", which the sidebar and Home
/// share.
fn reorder(ui: &AppWindow, bridge: &Bridge, id: &str, target: &str) {
    // Without Home's list there is no sidebar order to change, and saving now would drop the hidden marks.
    if own_order(ui).is_empty() {
        return;
    }
    let s = ui.global::<InstancesState>();
    let sort = inst::sort_from_key(&s.get_sort_key());
    // All of them, not only the ones a filter or a search shows.
    let mut all = MODEL.with(|m| m.borrow().visible("", inst::Filter::All, sort));
    if sort == inst::Sort::Custom {
        inst::in_order(&mut all, &own_order(ui), |i| &i.id);
    }
    let mut order: Vec<String> = all.into_iter().map(|i| i.id).collect();
    if !inst::moved(&mut order, id, target) {
        return;
    }
    arrange_rows(ui, &order);
    s.set_sort_key("custom".into());
    inst::save_toolbar(bridge, "sort", "custom");
    super::home::set_order(ui, bridge, &order);
}

/// Rebuilds the visible islands, the chosen one and the filter chips from the stored model and the toolbar state.
/// A chip key that no longer has a chip (its instances were removed) falls back to All. Issues are the broken
/// folders and the instances whose last launch failed; broken folders also show with All.
fn show(ui: &AppWindow) {
    let s = ui.global::<InstancesState>();
    MODEL.with(|m| {
        let m = m.borrow();
        let chips = m.filter_chips();
        let mut key = s.get_filter_key().to_string();
        if !chips.iter().any(|(k, _)| *k == key) {
            key = "all".into();
            s.set_filter_key("all".into());
        }
        let index = chips.iter().position(|(k, _)| *k == key).unwrap_or(0);
        s.set_filter_index(index as i32);
        s.set_filter_keys(model(
            chips
                .iter()
                .map(|(k, _)| SharedString::from(k.as_str()))
                .collect(),
        ));
        s.set_filter_labels(model(
            chips
                .iter()
                .map(|(_, l)| SharedString::from(l.as_str()))
                .collect(),
        ));
        let issues = key == "issues";
        let filter = if issues {
            inst::Filter::All
        } else {
            inst::filter_from_key(&key)
        };
        let sort = inst::sort_from_key(&s.get_sort_key());
        let query = s.get_query();
        let mut rows: Vec<InstanceRow> = m
            .visible(query.as_str(), filter, sort)
            .iter()
            .map(row)
            .filter(|r| !issues || r.broken || r.play_kind == "failed")
            .collect();
        if sort == inst::Sort::Custom {
            inst::in_order(&mut rows, &own_order(ui), |r| r.id.as_str());
        }
        if key == "all" || issues {
            let needle = query.trim().to_lowercase();
            rows.extend(
                m.broken_rows()
                    .into_iter()
                    .filter(|b| needle.is_empty() || b.name.to_lowercase().contains(&needle))
                    .map(broken_row),
            );
        }
        // The chosen island stays chosen while it is shown. Otherwise the last played one is, or the first.
        let shown = |id: &str| rows.iter().any(|r| r.id.as_str() == id);
        let selected = s.get_selected_id().to_string();
        let pick = if shown(&selected) {
            selected
        } else {
            m.hero()
                .map(|h| h.id.clone())
                .filter(|id| shown(id))
                .or_else(|| rows.first().map(|r| r.id.to_string()))
                .unwrap_or_default()
        };
        let chosen = rows
            .iter()
            .find(|r| r.id.as_str() == pick)
            .cloned()
            .unwrap_or_default();
        s.set_selected_id(pick.into());
        s.set_chosen(chosen);
        s.set_instances(model(rows));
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

/// A call that changes an instance or a folder, then reloads the list. A failure shows in the page's line.
fn change_call(ui: &AppWindow, bridge: &Bridge, method: &'static str, args: Vec<Value>) {
    ui.global::<InstancesState>().set_play_error("".into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    bridge.spawn(method, args, move |result| {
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
    s.on_reorder(move |id, target| {
        if let Some(ui) = w.upgrade() {
            reorder(&ui, &b, id.as_str(), target.as_str());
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
            change_call(
                &ui,
                &b,
                "repair_broken_instance",
                vec![json!(folder.as_str())],
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_remove_broken(move |folder| {
        if let Some(ui) = w.upgrade() {
            change_call(
                &ui,
                &b,
                "remove_broken_instance",
                vec![json!(folder.as_str())],
            );
        }
    });
    // Removing an instance moves it to the trash, the same as its settings page does.
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_trash(move |id| {
        if let Some(ui) = w.upgrade() {
            change_call(
                &ui,
                &b,
                "delete_instance",
                vec![json!(id.as_str()), json!("trash")],
            );
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_folder(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<InstancesState>().set_play_error("".into());
            let weak = w.clone();
            b.spawn(
                "open_instance_folder",
                vec![json!(id.as_str())],
                move |result| {
                    if let Err(e) = result {
                        vx_ui_core::upgrade_in_event_loop(weak, move |ui| {
                            play_notice(&ui, e.message)
                        });
                    }
                },
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, WindowAdapter};
    use std::rc::Rc;

    struct Headless(Rc<MinimalSoftwareWindow>);

    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }

    /// The list was loaded while the game ran; its "Running" words must go when the game closes.
    #[test]
    fn a_closed_game_stops_saying_running() {
        let adapter = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Headless(adapter))).expect("one per thread");
        let ui = AppWindow::new().expect("window");
        for (before, after) in [("running", "stopped"), ("preparing", "crashed")] {
            let rows = json!({"instances": [{"id": "a", "name": "World", "state": before}]});
            MODEL.with(|m| *m.borrow_mut() = inst::Model::from_response(&rows, 100));
            show(&ui);
            play_flow::on_game(&ui, &json!({"instance_id": "a", "state": after}));
            // Also after the list is drawn again (typing in the search box does that).
            for redraw in [false, true] {
                if redraw {
                    show(&ui);
                }
                let s = ui.global::<InstancesState>();
                let row = s.get_instances().row_data(0).expect("row");
                for row in [row, s.get_chosen()] {
                    assert!(!row.running && !row.installing, "{before} then {after}");
                }
            }
        }
    }
}
