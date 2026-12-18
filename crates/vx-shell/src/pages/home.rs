use super::model;
use super::route::RouteDispatch;
use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_home::{HomeViewModel, InstanceViewModel};
use vx_ui_slint::{AppWindow, Chrome, HomeInstance, HomeState, Tokens};

fn row(vm: &InstanceViewModel) -> HomeInstance {
    let cover = vm.cover.as_deref().and_then(vx_ui_home::image_from_cover);
    let icon = vm
        .icon_data
        .as_deref()
        .and_then(vx_ui_home::image_from_data_uri)
        .or_else(|| vm.icon.as_deref().and_then(vx_ui_home::image_from_path));
    HomeInstance {
        id: vm.id.clone().into(),
        name: vm.name.clone().into(),
        loader: vm.loader.clone().into(),
        version: vm.version.clone().into(),
        played: vm.played_label.clone().into(),
        has_cover: cover.is_some(),
        cover: cover.unwrap_or_default(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        state: vm.state.clone().into(),
    }
}

fn apply(ui: &AppWindow, vm: HomeViewModel) {
    let state = ui.global::<HomeState>();
    state.set_account_name(vm.account_name.clone().into());
    state.set_account_type(vm.account_type.clone().into());
    state.set_selected_id(vm.selected_id.clone().into());
    state.set_launch_state(vm.launch_state.clone().into());
    state.set_recent(model(vm.recent.iter().map(row).collect()));
    state.set_instances(model(vm.instances.iter().map(row).collect()));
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
    // The panel shots sit over the bookshelf Home, as in mockups 05 and 06.
    let name = match state.as_str() {
        "04-home-choose-instance" | "05-downloads" | "06-notifications" => "01-home-bookshelf",
        other => other,
    };
    vx_ui_home::screenshot_states()
        .contains(&name)
        .then(|| vx_ui_home::fixture(name, now()))
}

fn reload(ui: &AppWindow, bridge: &Bridge) {
    if let Some(vm) = tour_fixture(ui) {
        let loading = vm.loading;
        apply(ui, vm);
        let state = ui.global::<HomeState>();
        state.set_loading(loading);
        // Mockup 04 opens the instance picker over the bookshelf Home.
        state.set_picker_open(ui.get_screenshot_state() == "04-home-choose-instance");
        return;
    }
    ui.global::<HomeState>().set_loading(true);
    let player_bridge = bridge.clone();
    vx_ui_home::load(
        bridge.clone(),
        ui.as_weak(),
        now(),
        move |ui, result| match result {
            Ok(vm) => {
                let account_id = vm.account_id.clone();
                apply(&ui, vm);
                if !account_id.is_empty() {
                    let c = ui.global::<Tokens>().get_accent().to_argb_u8();
                    let accent = format!("#{:02X}{:02X}{:02X}", c.red, c.green, c.blue);
                    vx_ui_home::load_player(
                        player_bridge,
                        account_id,
                        accent,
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

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let state = ui.global::<HomeState>();
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_retry(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_select_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<HomeState>().set_selected_id(id.clone());
        }
        vx_ui_home::persist_selection(&b, id.as_str(), |_| {});
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_launch_instance(move |id| {
        let w = w.clone();
        vx_ui_home::launch(&b, id.as_str(), move |result| {
            if let Err(e) = result {
                vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                    ui.global::<HomeState>().set_error_text(e.message.into())
                });
            }
        });
    });
    let b = bridge.clone();
    state.on_stop_instance(move |id| vx_ui_home::stop(&b, id.as_str(), |_| {}));
    let w = ui.as_weak();
    state.on_page_recent(move |delta| {
        if let Some(ui) = w.upgrade() {
            let state = ui.global::<HomeState>();
            let mut rows: Vec<HomeInstance> = slint::Model::iter(&state.get_recent()).collect();
            if rows.is_empty() {
                return;
            }
            let by = (delta.unsigned_abs() as usize) % rows.len();
            if delta > 0 {
                rows.rotate_left(by);
            } else {
                rows.rotate_right(by);
            }
            state.set_recent(model(rows));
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
