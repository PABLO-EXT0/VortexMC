use super::model;
use super::play_flow::{self, Base};
use super::route::RouteDispatch;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model};
use vx_ui_accounts::header::Latest;
use vx_ui_accounts::seen::{classify, seen_of, Change, Seen};
use vx_ui_bridge::Bridge;
use vx_ui_home::{HomeViewModel, InstanceViewModel, Player};
use vx_ui_slint::{AppWindow, Chrome, HomeInstance, HomeSigns, HomeState, World};

/// A launch, stop or folder error shows as a line under the Play button.
fn play_notice(ui: &AppWindow, message: String) {
    ui.global::<HomeState>().set_notice_text(message.into());
}

/// A wallpaper button: runs one appearance method. The new picture arrives through `wallpaper_changed`,
/// so a failure is the only thing to show here.
fn wallpaper_step(bridge: &Bridge, ui: &AppWindow, method: &'static str) -> impl Fn() + 'static {
    let (b, w) = (bridge.clone(), ui.as_weak());
    move || {
        let w = w.clone();
        b.spawn(method, vec![], move |result| {
            if let Err(e) = result {
                vx_ui_core::upgrade_in_event_loop(w, move |ui| play_notice(&ui, e.message));
            }
        });
    }
}

/// The Play button's kind and label for an instance, from its own data.
fn play_base(vm: &InstanceViewModel) -> Base {
    Base::new(
        &vm.state,
        vm.downloading,
        vm.busy_task.as_deref(),
        vm.state == "broken",
    )
}

/// Refreshes the Play buttons and status dots in place.
pub(crate) fn refresh_play(ui: &AppWindow) {
    let state = ui.global::<HomeState>();
    let rows = state.get_instances();
    for i in 0..rows.row_count() {
        let Some(mut row) = rows.row_data(i) else {
            continue;
        };
        let (kind, label) = play_flow::cached_fields(row.id.as_str());
        let label = play_flow::with_clock(row.id.as_str(), &kind, label);
        if row.play_kind != kind.as_str() || row.play_label != label.as_str() {
            row.play_kind = kind.into();
            row.play_label = label.into();
            rows.set_row_data(i, row);
        }
    }
    // A crash of the selected instance shows its reason under the Play button.
    let selected = state.get_selected_id();
    let crash = play_flow::crash_for(selected.as_str());
    state.set_crashed(crash.is_some());
    state.set_can_fix(crash.as_ref().is_some_and(|c| c.has_fix));
    if let Some(crash) = crash {
        state.set_notice_text(crash.line.into());
    }
}

fn row(vm: &InstanceViewModel) -> HomeInstance {
    let (play_kind, play_label) = play_flow::play_fields(&vm.id, &play_base(vm));
    let play_label = play_flow::with_clock(&vm.id, &play_kind, play_label);
    HomeInstance {
        id: vm.id.clone().into(),
        name: vm.name.clone().into(),
        loader: vm.loader.clone().into(),
        version: vm.version.clone().into(),
        played: vm.played_label.clone().into(),
        total: vm.total.clone().into(),
        state: vm.state.clone().into(),
        downloading: vm.downloading,
        play_kind: play_kind.into(),
        play_label: play_label.into(),
        slot: 0,
        hidden: false,
    }
}

/// Counts the sidebar's rows again after the list, its order or what is hidden changed.
fn number_rows(state: &HomeState, mut rows: Vec<HomeInstance>) {
    let mut slot = 0;
    for row in &mut rows {
        row.slot = slot;
        slot += i32::from(!row.hidden);
    }
    state.set_listed(slot);
    state.set_instances(model(rows));
    let selected = state.get_selected_id();
    state.set_selected(place_of(state, &selected));
}

/// Takes an order made on the Instances page: the sidebar, the islands and the arrows follow it.
pub(crate) fn set_order(ui: &AppWindow, bridge: &Bridge, order: &[String]) {
    let state = ui.global::<HomeState>();
    let mut rows: Vec<HomeInstance> = state.get_instances().iter().collect();
    vx_ui_instances::in_order(&mut rows, order, |r| r.id.as_str());
    let hidden: Vec<String> = rows
        .iter()
        .filter(|r| r.hidden)
        .map(|r| r.id.to_string())
        .collect();
    number_rows(&state, rows);
    vx_ui_home::persist_sidebar(bridge, order, &hidden);
}

/// Applies a change made while arranging the sidebar and saves it.
fn arrange(ui: &AppWindow, bridge: &Bridge, change: impl FnOnce(&mut Vec<HomeInstance>)) {
    let state = ui.global::<HomeState>();
    let mut rows: Vec<HomeInstance> = state.get_instances().iter().collect();
    change(&mut rows);
    let order: Vec<String> = rows.iter().map(|r| r.id.to_string()).collect();
    let hidden: Vec<String> = rows
        .iter()
        .filter(|r| r.hidden)
        .map(|r| r.id.to_string())
        .collect();
    number_rows(&state, rows);
    super::instances::order_changed(ui);
    vx_ui_home::persist_sidebar(bridge, &order, &hidden);
}

fn place_of(state: &HomeState, id: &str) -> i32 {
    let found = state.get_instances().iter().position(|r| r.id == id);
    found.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)
}

fn apply(ui: &AppWindow, vm: HomeViewModel) {
    let library: Vec<_> = vm
        .instances
        .iter()
        .map(|i| vx_ui_world::Row {
            id: &i.id,
            name: &i.name,
            loader: &i.loader,
            created: i.created,
            copied_from: &i.copied_from,
        })
        .collect();
    vx_ui_world::set_library(ui, &library);
    let state = ui.global::<HomeState>();
    state.set_account_name(vm.account_name.clone().into());
    state.set_account_type(vm.account_type.clone().into());
    state.set_launch_state(vm.launch_state.clone().into());
    let rows = vm.instances.iter().map(|i| HomeInstance {
        hidden: vm.hidden.contains(&i.id),
        ..row(i)
    });
    number_rows(&state, rows.collect());
    super::instances::order_changed(ui);
    // A new launcher has never played anything: the first instance is the one to show.
    let fresh = state.get_fresh_id().to_string();
    let made = !fresh.is_empty() && vm.instances.iter().any(|i| i.id == fresh);
    // Once the page shows an instance, only the player (or `welcome`) picks another: a reload that began before the
    // choice was saved must not undo it.
    let current = state.get_selected_id().to_string();
    let kept = vm.instances.iter().any(|i| i.id == current);
    let selected = Some(if made {
        fresh
    } else if kept {
        current
    } else {
        vm.selected_id.clone()
    })
    .filter(|id| !id.is_empty())
    .or_else(|| vm.instances.first().map(|i| i.id.clone()))
    .unwrap_or_default();
    let world = ui.global::<World>();
    if made {
        state.set_fresh_id("".into());
        world.set_building(format!("@{selected}").into());
    }
    state.set_selected_id(selected.as_str().into());
    state.set_selected(place_of(&state, &selected));
    if !world.get_arrived() && world.get_building().is_empty() {
        if selected.is_empty() {
            world.invoke_risen();
        } else {
            world.set_building(format!("@{selected}").into());
        }
    }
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

/// What the signs on an island say, read on a bridge worker.
struct Signs {
    world: Option<(String, String, String)>,
    mods: usize,
    findings: Vec<String>,
    shots: u64,
}

fn read_signs(bridge: &Bridge, id: &str) -> Signs {
    let list = |method: &str, args: Vec<Value>| bridge.call(method, args).unwrap_or(Value::Null);
    let worlds = list("list_worlds", vec![json!(id)]);
    let newest = worlds.as_array().and_then(|w| w.first());
    let world = newest.and_then(|w| {
        let when = vx_ui_home::relative_time(w["last_played"].as_f64()?, vx_ui_home::now());
        Some((
            w["name"].as_str()?.to_owned(),
            when,
            w["folder"].as_str()?.to_owned(),
        ))
    });
    let mods = list("list_mods", vec![json!(id), json!(false)]);
    let health = list("check_health", vec![json!(id)]);
    let shots = list("get_instance", vec![json!(id)])["screenshot_count"].as_u64();
    Signs {
        world,
        mods: mods["mods"].as_array().map_or(0, Vec::len),
        findings: health["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| matches!(f["severity"].as_str(), Some("red" | "amber")))
            .map(|f| f["title"].as_str().unwrap_or_default().to_owned())
            .collect(),
        shots: shots.unwrap_or(0),
    }
}

fn plural(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

fn sign_texts(signs: Signs, vanilla: bool) -> HomeSigns {
    let (world, when, folder) = signs.world.unwrap_or_default();
    let (kind, title, detail) = match (signs.findings.first(), signs.mods) {
        (Some(first), _) => (
            "clash",
            plural(signs.findings.len(), "problem"),
            first.clone(),
        ),
        (None, 0) if vanilla => ("", String::new(), String::new()),
        (None, 0) => ("add", "Add mods".to_owned(), "None yet".to_owned()),
        (None, n) => ("mods", plural(n, "mod"), "All working".to_owned()),
    };
    let short = |text: String| match text.char_indices().nth(26) {
        Some((at, _)) => format!("{}…", text[..at].trim_end()),
        None => text,
    };
    HomeSigns {
        world: short(world).into(),
        world_when: when.to_lowercase().into(),
        world_folder: folder.into(),
        mods_kind: kind.into(),
        mods_title: title.into(),
        mods_detail: short(detail).into(),
        shots: signs.shots.to_string().into(),
    }
}

/// Reads the selected instance's signs. They pop up when they arrive; an answer for an island that is no longer
/// selected is dropped.
fn load_signs(ui: &AppWindow, bridge: &Bridge) {
    let state = ui.global::<HomeState>();
    let id = state.get_selected_id();
    let place = usize::try_from(state.get_selected()).ok();
    let Some(row) = place.and_then(|i| state.get_instances().row_data(i)) else {
        state.set_signs(HomeSigns::default());
        return;
    };
    let (w, reader, id) = (ui.as_weak(), bridge.clone(), id.to_string());
    let vanilla = row.loader == "Vanilla";
    bridge.spawn("get_instance", vec![json!(id)], move |_| {
        let texts = sign_texts(read_signs(&reader, &id), vanilla);
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let state = ui.global::<HomeState>();
            if state.get_selected_id() == id.as_str() {
                state.set_signs(texts);
            }
        });
    });
}

/// Finds a saved server that is up, for the Join card.
fn load_friend(ui: &AppWindow, bridge: &Bridge) {
    let (w, reader) = (ui.as_weak(), bridge.clone());
    bridge.spawn("list_home_servers", vec![], move |result| {
        let rows = result.unwrap_or(Value::Null);
        let Some(rows) = rows.as_array().filter(|r| !r.is_empty()) else {
            return;
        };
        let pings = reader
            .call("ping_home_servers", vec![])
            .unwrap_or(Value::Null);
        let up = rows
            .iter()
            .filter_map(|r| {
                let ping = &pings[r["id"].as_str()?];
                let online = ping["ok"]
                    .as_bool()?
                    .then(|| ping["online"].as_i64().unwrap_or(0))?;
                let ms = ping["latency_ms"].as_i64().unwrap_or(0);
                Some((
                    online,
                    ms,
                    r["name"].as_str()?.to_owned(),
                    r["address"].as_str()?.to_owned(),
                ))
            })
            .max_by_key(|(online, ..)| *online);
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let state = ui.global::<HomeState>();
            let (online, ms, name, address) = up.unwrap_or_default();
            state.set_friend_detail(format!("{online} playing, {ms} ms").into());
            state.set_friend_address(address.into());
            state.set_friend_server(name.into());
        });
    });
}

fn show_player(ui: &AppWindow, player: Player) {
    let images = |frames: Vec<_>| model(frames.into_iter().map(Image::from_rgba8).collect());
    let world = ui.global::<World>();
    world.set_idle(images(player.idle));
    world.set_walk(images(player.walk));
}

/// The newest Home reload and the newest figure load. A reply from an older one is dropped.
static RELOAD_LATEST: Latest = Latest::new();
static FIGURE_LATEST: Latest = Latest::new();

fn load_player(ui: &AppWindow, bridge: &Bridge, account_id: String) {
    let dpr = f64::from(ui.window().scale_factor());
    let token = FIGURE_LATEST.begin();
    vx_ui_home::load_player(
        bridge.clone(),
        account_id,
        dpr,
        ui.as_weak(),
        move |ui, player| {
            if FIGURE_LATEST.is_current(token) {
                show_player(&ui, player);
            }
        },
    );
}

pub(crate) fn reload(ui: &AppWindow, bridge: &Bridge) {
    if let Some(vm) = vx_ui_home::tour_fixture(ui) {
        let loading = vm.loading;
        apply(ui, vm);
        let state = ui.global::<HomeState>();
        state.set_loading(loading);
        state.set_signs(HomeSigns {
            world: "Frostholm".into(),
            world_when: "12 min ago".into(),
            world_folder: "Frostholm".into(),
            mods_kind: "mods".into(),
            mods_title: "24 mods".into(),
            mods_detail: "All working".into(),
            shots: "24".into(),
        });
        state.set_friend_server("Pine Valley".into());
        state.set_friend_detail("14 playing, 24 ms".into());
        // The figure wears the bundled tour skin; the bridge is not asked in the tour.
        if let Some(texture) = super::tour::skin() {
            show_player(
                ui,
                Player::draw(&texture, false, f64::from(ui.window().scale_factor())),
            );
        }
        return;
    }
    ui.global::<HomeState>().set_loading(true);
    let b = bridge.clone();
    let token = RELOAD_LATEST.begin();
    vx_ui_home::load(
        bridge.clone(),
        ui.as_weak(),
        vx_ui_home::now(),
        move |ui, result| {
            // A stale reply is dropped; the newest reload still clears the loading state.
            if !RELOAD_LATEST.is_current(token) {
                return;
            }
            match result {
                Ok(vm) => {
                    let account_id = vm.account_id.clone();
                    apply(&ui, vm);
                    load_signs(&ui, &b);
                    load_player(&ui, &b, account_id);
                }
                Err(e) => {
                    ui.global::<World>().invoke_risen();
                    let state = ui.global::<HomeState>();
                    state.set_loading(false);
                    state.set_error_text(e.message.into());
                }
            }
        },
    );
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let state = ui.global::<HomeState>();
    // An account switch changes the figure on the island: reload Home when the account list is published. A new
    // skin on the same account only redraws the figure.
    let (b, w) = (bridge.clone(), ui.as_weak());
    let last = std::sync::Mutex::new(None::<Seen>);
    let _ = bridge.on("accounts", move |data| {
        // Token refreshes publish too; they change nothing here.
        let now = seen_of(data);
        let change = {
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            let change = classify(last.as_ref(), &now);
            *last = Some(now);
            change
        };
        let b = b.clone();
        match change {
            Change::Nothing => {}
            Change::Reload => {
                let _ = w.upgrade_in_event_loop(move |ui| reload(&ui, &b));
            }
            Change::Figure(id) => {
                let _ = w.upgrade_in_event_loop(move |ui| load_player(&ui, &b, id));
            }
        }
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
            state.set_notice_text("".into());
            state.set_signs(HomeSigns::default());
            state.set_selected_id(id.clone());
            state.set_selected(place_of(&state, &id));
            // The crash reason of the newly selected instance, if it has one (the notice was just cleared).
            refresh_play(&ui);
            load_signs(&ui, &b);
        }
        vx_ui_home::persist_selection(&b, id.as_str(), |_| {});
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_welcome(move |id| {
        let Some(ui) = w.upgrade() else { return };
        let state = ui.global::<HomeState>();
        if place_of(&state, &id) < 0 {
            // Not in the list yet: the next reload finds it.
            state.set_fresh_id(id);
            return reload(&ui, &b);
        }
        ui.global::<World>().set_building(format!("@{id}").into());
        state.invoke_select_instance(id);
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_place_instance(move |id, to| {
        let Some(ui) = w.upgrade() else { return };
        arrange(&ui, &b, |rows| {
            let Some(from) = rows.iter().position(|r| r.id == id) else {
                return;
            };
            let row = rows.remove(from);
            rows.insert(usize::try_from(to).unwrap_or(0).min(rows.len()), row);
        });
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_hide_instance(move |id, hidden| {
        let Some(ui) = w.upgrade() else { return };
        arrange(&ui, &b, |rows| {
            for row in rows.iter_mut().filter(|r| r.id == id) {
                row.hidden = hidden;
            }
        });
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_reset_order(move || {
        vx_ui_home::persist_sidebar(&b, &[], &[]);
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_fix_crash(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<HomeState>().set_notice_text("".into());
            play_flow::fix_crash(&ui, &b, id.as_str(), play_notice);
        }
    });
    let w = ui.as_weak();
    state.on_dismiss_crash(move |id| {
        if let Some(ui) = w.upgrade() {
            play_flow::dismiss_crash(&ui, id.as_str());
            ui.global::<HomeState>().set_notice_text("".into());
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_launch_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<HomeState>().set_notice_text("".into());
            play_flow::play(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_play_world(move |id, folder| {
        if let Some(ui) = w.upgrade() {
            ui.global::<HomeState>().set_notice_text("".into());
            play_flow::play_world(&ui, &b, id.as_str(), folder.as_str(), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_join_friend(move |address| {
        if let Some(ui) = w.upgrade() {
            let id = ui.global::<HomeState>().get_selected_id();
            play_flow::play_with_server(&ui, &b, id.as_str(), Some(address.as_str()), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_stop_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            play_flow::stop(&ui, &b, id.as_str(), play_notice);
        }
    });
    let (b, w) = (bridge.clone(), ui.as_weak());
    state.on_open_folder(move |id| {
        let intent = vx_ui_instance::InstanceIntent::OpenInstanceFolder {
            instance_id: id.to_string(),
        };
        vx_ui_instance::InstanceController::new(b.clone()).perform(
            w.clone(),
            intent,
            |ui, result| {
                if let Err(vx_ui_instance::ViewError::Backend(message)) = result {
                    play_notice(&ui, message);
                }
            },
        );
    });
    state.on_random_wallpaper(wallpaper_step(bridge, ui, "random_wallpaper"));
    state.on_prev_wallpaper(wallpaper_step(bridge, ui, "prev_wallpaper"));
    state.on_next_wallpaper(wallpaper_step(bridge, ui, "next_wallpaper"));
    // Reload whenever the user comes back to Home so launches and new instances show up.
    let (b, w) = (bridge.clone(), ui.as_weak());
    routes.add(move |route| {
        if route == "home" {
            if let Some(ui) = w.upgrade() {
                reload(&ui, &b);
                load_friend(&ui, &b);
            }
        }
    });
    reload(ui, bridge);
    load_friend(ui, bridge);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signs(mods: usize, findings: &[&str]) -> Signs {
        Signs {
            world: None,
            mods,
            findings: findings.iter().map(|f| (*f).to_owned()).collect(),
            shots: 0,
        }
    }

    #[test]
    fn the_mods_sign_puts_problems_first_and_leaves_vanilla_alone() {
        let kind = |s, vanilla| sign_texts(s, vanilla).mods_kind.to_string();
        assert_eq!(kind(signs(12, &["Two mods clash"]), false), "clash");
        assert_eq!(kind(signs(12, &[]), false), "mods");
        assert_eq!(kind(signs(0, &[]), false), "add");
        assert_eq!(kind(signs(0, &[]), true), "");
        assert_eq!(sign_texts(signs(1, &[]), false).mods_title, "1 mod");
    }
}
