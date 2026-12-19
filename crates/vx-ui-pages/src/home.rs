use super::model;
use super::play_flow::{self, Base};
use super::route::RouteDispatch;
use serde_json::Value;
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_home::{HomeImages, HomeViewModel, InstanceViewModel};
use vx_ui_slint::{AppWindow, Chrome, HomeInstance, HomeState, Tokens};

/// The rail's paging state: the played instances in last-played order, and how far the rail has paged.
#[derive(Default)]
struct Rail {
    order: Vec<String>,
    offset: usize,
}

thread_local! {
    static RAIL: RefCell<Rail> = RefCell::new(Rail::default());
}

/// The rail shows the selected card first, then the other cards in last-played order, rotated by
/// `offset` so that paging brings new cards in. Cards missing from `order` go last, in their own order.
fn arrange(
    rows: Vec<HomeInstance>,
    selected: &str,
    order: &[String],
    offset: usize,
) -> Vec<HomeInstance> {
    let (pinned, mut others): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .partition(|r| !selected.is_empty() && r.id.as_str() == selected);
    others.sort_by_key(|r| {
        order
            .iter()
            .position(|id| id.as_str() == r.id.as_str())
            .unwrap_or(usize::MAX)
    });
    let count = others.len();
    if count > 0 {
        others.rotate_left(offset % count);
    }
    pinned.into_iter().chain(others).collect()
}

/// Every rail change bumps the serial, so the cards can replay their entrance.
fn bump_serial(state: &HomeState) {
    state.set_rail_serial(state.get_rail_serial() + 1);
}

/// A launch, stop or picture error shows as a line above the rail. The rail itself stays up.
fn play_notice(ui: &AppWindow, message: String) {
    ui.global::<HomeState>().set_notice_text(message.into());
}

/// The Play button's kind and label for a card, from the card's own data.
fn play_base(vm: &InstanceViewModel) -> Base {
    Base::new(
        &vm.state,
        vm.downloading,
        vm.busy_task.as_deref(),
        vm.state == "broken",
    )
}

/// Refresh the Play buttons on the rail and the picker in place, so the cards keep their place.
pub(crate) fn refresh_play(ui: &AppWindow) {
    let state = ui.global::<HomeState>();
    for rows in [state.get_recent(), state.get_instances()] {
        for i in 0..rows.row_count() {
            if let Some(mut row) = rows.row_data(i) {
                let (kind, label) = play_flow::cached_fields(row.id.as_str());
                row.play_kind = kind.into();
                row.play_label = label.into();
                rows.set_row_data(i, row);
            }
        }
    }
    // A crash of the selected instance shows its reason next to the Play button.
    let selected = state.get_selected_id();
    if let Some(crash) = play_flow::crash_line_for(selected.as_str()) {
        state.set_notice_text(crash.into());
    }
}

/// The designed placeholder's palette for a card without a picture: a stable index (0-5) from the name,
/// so the same instance always gets the same colours.
fn palette_for(name: &str) -> i32 {
    let sum: u32 = name.chars().map(u32::from).sum();
    i32::try_from(sum % 6).unwrap_or(0)
}

/// The pictures were decoded on a worker (`vx_ui_home::decode_images`); this only wraps them for Slint.
/// A card with no real cover shows the designed placeholder instead of a photo.
fn row(vm: &InstanceViewModel, images: &HomeImages) -> HomeInstance {
    let (play_kind, play_label) = play_flow::play_fields(&vm.id, &play_base(vm));
    let cover = images
        .covers
        .get(&vm.id)
        .cloned()
        .and_then(vx_ui_skin::cover::Picture::into_image);
    let has_cover = cover.is_some();
    let icon = images
        .icons
        .get(&vm.id)
        .cloned()
        .and_then(vx_ui_skin::cover::Picture::into_image);
    HomeInstance {
        id: vm.id.clone().into(),
        name: vm.name.clone().into(),
        loader: vm.loader.clone().into(),
        version: vm.version.clone().into(),
        played: vm.played_label.clone().into(),
        has_cover,
        cover: cover.unwrap_or_default(),
        cover_custom: vm.cover_custom,
        palette: palette_for(&vm.name),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        state: vm.state.clone().into(),
        downloading: vm.downloading,
        play_kind: play_kind.into(),
        play_label: play_label.into(),
    }
}

fn apply(ui: &AppWindow, vm: HomeViewModel, images: &HomeImages) {
    let state = ui.global::<HomeState>();
    state.set_account_name(vm.account_name.clone().into());
    state.set_account_type(vm.account_type.clone().into());
    state.set_selected_id(vm.selected_id.clone().into());
    state.set_launch_state(vm.launch_state.clone().into());
    // Last-played order (newest first) is what paging walks through; the selected card is pinned apart.
    let mut by_played: Vec<&InstanceViewModel> = vm.recent.iter().collect();
    by_played.sort_by(|a, b| b.last_played.total_cmp(&a.last_played));
    RAIL.with(|r| {
        let mut r = r.borrow_mut();
        r.order = by_played.iter().map(|v| v.id.clone()).collect();
        r.offset = 0;
    });
    state.set_can_page(vm.recent.len() > 5);
    state.set_recent(model(vm.recent.iter().map(|v| row(v, images)).collect()));
    state.set_instances(model(vm.instances.iter().map(|v| row(v, images)).collect()));
    state.set_loading(false);
    state.set_error_text(vm.error.clone().unwrap_or_default().into());
    let chrome = ui.global::<Chrome>();
    chrome.set_signed_in(!vm.account_id.is_empty());
    chrome.set_account_name(if vm.account_id.is_empty() {
        "Sign in".into()
    } else {
        vm.account_name.clone().into()
    });
}

fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// The screenshot tour sets a named Home state; it then gets the fixture and the bridge is not asked.
fn tour_fixture(ui: &AppWindow) -> Option<HomeViewModel> {
    let state = ui.get_screenshot_state();
    // The panel shots sit over the bookshelf Home, as in mockups 05 and 06. The picker shots
    // (04 and the CI dropdown-open) open the real picker over the same fixture.
    let name = match state.as_str() {
        "04-home-choose-instance" | "dropdown-open" | "05-downloads" | "06-notifications" => {
            "01-home-bookshelf"
        }
        other => other,
    };
    vx_ui_home::screenshot_states()
        .contains(&name)
        .then(|| vx_ui_home::fixture(name, now()))
}

pub(crate) fn reload(ui: &AppWindow, bridge: &Bridge) {
    if let Some(vm) = tour_fixture(ui) {
        let loading = vm.loading;
        let images = vx_ui_home::decode_images(&vm);
        apply(ui, vm, &images);
        let state = ui.global::<HomeState>();
        state.set_loading(loading);
        // Mockup 04 opens the instance picker over the bookshelf Home.
        let picker = matches!(
            ui.get_screenshot_state().as_str(),
            "04-home-choose-instance" | "dropdown-open"
        );
        state.set_picker_open(picker);
        // The hero figure comes from the bundled tour skin; the bridge is not asked in the tour.
        let c = ui.global::<Tokens>().get_accent().to_argb_u8();
        let accent = format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue);
        if let Some(figure) = super::tour::hero_figure(&accent) {
            state.set_player(figure);
        }
        return;
    }
    ui.global::<HomeState>().set_loading(true);
    let player_bridge = bridge.clone();
    vx_ui_home::load(
        bridge.clone(),
        ui.as_weak(),
        now(),
        move |ui, result, images| match result {
            Ok(vm) => {
                let account_id = vm.account_id.clone();
                apply(&ui, vm, &images);
                let c = ui.global::<Tokens>().get_accent().to_argb_u8();
                let accent = format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue);
                let dpr = f64::from(ui.window().scale_factor());
                if account_id.is_empty() {
                    // Signed out: no account skin to fetch, so the hero shows the default figure.
                    ui.global::<HomeState>()
                        .set_player(vx_ui_home::default_player(&accent, dpr));
                } else {
                    vx_ui_home::load_player(
                        player_bridge,
                        account_id,
                        accent,
                        dpr,
                        ui.as_weak(),
                        |ui, img| {
                            if let Ok(Some(img)) = img {
                                ui.global::<HomeState>().set_player(img);
                            }
                        },
                    );
                }
            }
            Err(e) => {
                let state = ui.global::<HomeState>();
                state.set_loading(false);
                state.set_error_text(e.message.into());
            }
        },
    );
}

/// After a picture change: a cancelled picker (null) does nothing, a saved change reloads Home,
/// and a failure shows on the rail's error panel.
fn cover_done(
    w: slint::Weak<AppWindow>,
    bridge: Bridge,
) -> impl FnOnce(Result<Value, ApiError>) + Send + 'static {
    move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(Value::Null) => {}
            Ok(_) => reload(&ui, &bridge),
            Err(e) => play_notice(&ui, e.message),
        });
    }
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let state = ui.global::<HomeState>();
    // An account switch changes the hero figure and greeting: reload Home when the account list is published.
    let (b, w) = (bridge.clone(), ui.as_weak());
    let last = std::sync::Mutex::new(None::<String>);
    let _ = bridge.on("accounts", move |data| {
        // Token refreshes publish too; only a change of the active account needs a reload.
        let active = data["active"].as_str().map(str::to_owned);
        let mut seen = last.lock().unwrap_or_else(|e| e.into_inner());
        if *seen == active {
            return;
        }
        *seen = active;
        drop(seen);
        let b = b.clone();
        let _ = w.upgrade_in_event_loop(move |ui| reload(&ui, &b));
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_select_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            let state = ui.global::<HomeState>();
            state.set_selected_id(id.clone());
            state.set_notice_text("".into());
            // The selected card always takes the 540 px slot at the front of the rail, as on first load.
            // An instance that is not in the rail (never played) comes from the picker's full list.
            // The others stay in last-played order (UI-HOME-09), so the paging offset starts again.
            let mut rows: Vec<HomeInstance> = slint::Model::iter(&state.get_recent()).collect();
            let known = rows.iter().any(|r| r.id.as_str() == id.as_str());
            let extra = if known {
                None
            } else {
                slint::Model::iter(&state.get_instances()).find(|r| r.id.as_str() == id.as_str())
            };
            if known || extra.is_some() {
                rows.extend(extra);
                let order = RAIL.with(|r| {
                    let mut r = r.borrow_mut();
                    r.offset = 0;
                    r.order.clone()
                });
                let mut rows = arrange(rows, id.as_str(), &order, 0);
                rows.truncate(vx_ui_home::RECENT_MAX);
                state.set_recent(model(rows));
                state.set_can_page(state.get_recent().row_count() > 5);
                bump_serial(&state);
            }
            // Re-apply the crash reason of the newly selected card (the notice was just cleared).
            refresh_play(&ui);
        }
        vx_ui_home::persist_selection(&b, id.as_str(), |_| {});
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_launch_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<HomeState>().set_notice_text("".into());
            play_flow::play(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_stop_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            play_flow::stop(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_pick_cover(move |id| {
        vx_ui_home::pick_cover(&b, id.as_str(), cover_done(w.clone(), b.clone()));
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_reset_cover(move |id| {
        vx_ui_home::clear_cover(&b, id.as_str(), cover_done(w.clone(), b.clone()));
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_next_wallpaper(move || {
        let w = w.clone();
        b.spawn("next_wallpaper", vec![], move |result| {
            if let Err(e) = result {
                vx_ui_core::upgrade_in_event_loop(w, move |ui| play_notice(&ui, e.message));
            }
        });
    });
    let w = ui.as_weak();
    state.on_page_recent(move |delta| {
        if let Some(ui) = w.upgrade() {
            let state = ui.global::<HomeState>();
            let selected = state.get_selected_id().to_string();
            let rows: Vec<HomeInstance> = slint::Model::iter(&state.get_recent()).collect();
            // The selected card stays pinned in its front slot; paging only moves the others, four at a time.
            let pinned = usize::from(
                rows.iter()
                    .any(|r| !selected.is_empty() && r.id.as_str() == selected),
            );
            if rows.len() <= 5 {
                return;
            }
            let others = (rows.len() - pinned) as isize;
            let offset = RAIL.with(|r| {
                let mut r = r.borrow_mut();
                let step = delta.signum() as isize * 4;
                r.offset = (r.offset as isize + step).rem_euclid(others) as usize;
                r.offset
            });
            let order = RAIL.with(|r| r.borrow().order.clone());
            state.set_recent(model(arrange(rows, &selected, &order, offset)));
            bump_serial(&state);
        }
    });
    // Reload whenever the user comes back to Home so launches and new instances show up.
    let (b, w) = (bridge.clone(), ui.as_weak());
    routes.add(move |route| {
        if route == "home" {
            if let Some(ui) = w.upgrade() {
                reload(&ui, &b);
            }
        }
    });
    reload(ui, bridge);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str) -> HomeInstance {
        HomeInstance {
            id: id.into(),
            ..HomeInstance::default()
        }
    }

    fn ids(rows: &[HomeInstance]) -> Vec<String> {
        rows.iter().map(|r| r.id.to_string()).collect()
    }

    #[test]
    fn arrange_pins_selected_then_last_played_order() {
        let order: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        let rows = vec![card("c"), card("e"), card("a"), card("d"), card("b")];
        let out = arrange(rows, "e", &order, 0);
        assert_eq!(ids(&out), ["e", "a", "b", "c", "d"]);
    }

    #[test]
    fn arrange_rotates_others_by_offset() {
        let order: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        let rows = vec![card("a"), card("b"), card("c"), card("d"), card("e")];
        let out = arrange(rows.clone(), "a", &order, 2);
        assert_eq!(ids(&out), ["a", "d", "e", "b", "c"]);
        // An offset past the end wraps around.
        let wrapped = arrange(rows, "a", &order, 6);
        assert_eq!(ids(&wrapped), ["a", "c", "d", "e", "b"]);
    }

    #[test]
    fn arrange_puts_unknown_ids_last_and_handles_no_selection() {
        let order: Vec<String> = ["a", "b"].map(String::from).to_vec();
        let rows = vec![card("x"), card("b"), card("a"), card("y")];
        let out = arrange(rows, "", &order, 0);
        assert_eq!(ids(&out), ["a", "b", "x", "y"]);
    }
}
