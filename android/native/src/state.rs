//! UI bindings for the Android app shell. The shared local library is the source of
//! truth; this module only translates it into the existing Slint page models.

use crate::{
    library, AppWindow, HomeInstance, HomeSigns, HomeState, HorizonInstance, HorizonState,
    InstanceRow, InstanceState, InstancesState, Nav,
};
use serde_json::json;
use slint::{ComponentHandle, Model};

/// Register interactions once, before the shared library is loaded.
pub fn setup(app: &AppWindow) {
    let home = app.global::<HomeState>();
    let weak = app.as_weak();
    home.on_select_instance(move |id| {
        if let Some(app) = weak.upgrade() {
            let home = app.global::<HomeState>();
            if let Some(index) = home.get_instances().iter().position(|item| item.id == id) {
                home.set_selected(index as i32);
                home.set_selected_id(id.clone());
            }
            update_signs(&app, id.as_str());
            let instances = app.global::<InstancesState>();
            instances.set_query("".into());
            instances.set_filter_key("all".into());
            instances.set_filter_index(0);
            instances.set_selected_id(id);
            refresh_instances(&app);
        }
    });

    let instances = app.global::<InstancesState>();
    let weak = app.as_weak();
    instances.on_changed(move |action, value| {
        if let Some(app) = weak.upgrade() {
            let state = app.global::<InstancesState>();
            match action.as_str() {
                "search" => state.set_query(value),
                "filter" => state.set_filter_key(value),
                "sort" => state.set_sort_key(value),
                _ => {}
            }
            refresh_instances(&app);
        }
    });

    let weak = app.as_weak();
    instances.on_selected_id_changed(move || {
        if let Some(app) = weak.upgrade() {
            let id = app.global::<InstancesState>().get_selected_id();
            let home = app.global::<HomeState>();
            if let Some(index) = home.get_instances().iter().position(|item| item.id == id) {
                home.set_selected(index as i32);
                home.set_selected_id(id.clone());
                update_signs(&app, id.as_str());
            }
        }
    });

    let weak = app.as_weak();
    instances.on_launch(move |id| {
        if let Some(app) = weak.upgrade() {
            crate::library::play(&app, id.as_str());
        }
    });
    let weak = app.as_weak();
    home.on_launch_instance(move |id| {
        if let Some(app) = weak.upgrade() {
            crate::library::play(&app, id.as_str());
        }
    });

    home.on_stop_instance(|_| library::send(json!({"op":"stop"})));
    instances.on_stop(|_| library::send(json!({"op":"stop"})));

    home.on_open_folder(|id| library::send(json!({"op":"controls","id": id.as_str()})));
    instances.on_open_folder(|id| library::send(json!({"op":"controls","id": id.as_str()})));
    instances.on_trash(|id| library::send(json!({"op":"trash_instance","id": id.as_str()})));

    let weak = app.as_weak();
    home.on_prev_wallpaper(move || {
        if let Some(app) = weak.upgrade() {
            crate::cycle_wallpaper(&app, -1);
        }
    });
    let weak = app.as_weak();
    home.on_next_wallpaper(move || {
        if let Some(app) = weak.upgrade() {
            crate::cycle_wallpaper(&app, 1);
        }
    });
    let weak = app.as_weak();
    home.on_random_wallpaper(move || {
        if let Some(app) = weak.upgrade() {
            crate::cycle_wallpaper(&app, 1);
        }
    });

    let weak = app.as_weak();
    home.on_retry(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<Nav>().invoke_refresh_page();
        }
    });
    let weak = app.as_weak();
    instances.on_retry(move || {
        if let Some(app) = weak.upgrade() {
            app.global::<Nav>().invoke_refresh_page();
        }
    });
}

pub fn refresh_running(app: &AppWindow) {
    let rid = library::running_id();
    let home = app.global::<HomeState>();
    let updated: Vec<HomeInstance> = home
        .get_instances()
        .iter()
        .map(|mut item| {
            let active = !rid.is_empty() && item.id.as_str() == rid;
            item.play_kind = if active { "running" } else { "idle" }.into();
            item.play_label = if active { "Return" } else { "Play" }.into();
            item
        })
        .collect();
    home.set_instances(crate::model(updated));
    refresh_instances(app);

    let inst_id = app.global::<Nav>().get_instance_id();
    if !inst_id.is_empty() {
        let active = !rid.is_empty() && inst_id.as_str() == rid;
        let inst = app.global::<InstanceState>();
        inst.set_play_kind(if active { "running" } else { "idle" }.into());
        inst.set_play_label(if active { "Return" } else { "Play" }.into());
    }
}

fn update_signs(app: &AppWindow, id: &str) {
    let home = app.global::<HomeState>();
    let metrics = library::metrics();
    let selected = home
        .get_instances()
        .iter()
        .find(|item| item.id.as_str() == id);
    if let Some(item) = selected {
        let (worlds, shots) = metrics.get(id).map_or((0, 0), |m| (m.2, m.3));
        home.set_signs(HomeSigns {
            world: if worlds > 0 {
                format!("{worlds} {}", if worlds == 1 { "world" } else { "worlds" }).into()
            } else {
                "".into()
            },
            world_when: item.played.clone(),
            world_folder: id.into(),
            mods_kind: if item.loader.eq_ignore_ascii_case("Vanilla") {
                "add".into()
            } else {
                "mods".into()
            },
            mods_title: format!("{} {}", item.loader, item.version).into(),
            mods_detail: if item.total != "0m" {
                format!("Played {}", item.total).into()
            } else {
                "Ready to play".into()
            },
            shots: if shots > 0 {
                format!("{shots} {}", if shots == 1 { "shot" } else { "shots" }).into()
            } else {
                "".into()
            },
        });
    } else {
        home.set_signs(HomeSigns::default());
    }
}

/// Apply the current local library snapshot to Home, Instances, Horizon, and island art.
pub fn apply(app: &AppWindow, items: Vec<crate::library::Item>, selected: &str) {
    let selected_id = if items.iter().any(|item| item.id == selected) {
        selected.to_owned()
    } else {
        items
            .first()
            .map(|item| item.id.clone())
            .unwrap_or_default()
    };
    let selected_index = items.iter().position(|item| item.id == selected_id);

    let home = app.global::<HomeState>();
    home.set_loading(false);
    home.set_listed(items.len() as i32);
    home.set_selected_id(selected_id.clone().into());
    home.set_selected(selected_index.map(|index| index as i32).unwrap_or(-1));
    home.set_instances(crate::model(
        items
            .iter()
            .enumerate()
            .map(|(index, item)| HomeInstance {
                id: item.id.clone().into(),
                name: item.name.clone().into(),
                loader: display_loader(&item.loader).into(),
                version: item.version.clone().into(),
                played: if item.played == 0 { "Never".into() } else {
                    let age = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(item.played);
                    if age < 60 { "Just now".into() } else if age < 3600 { format!("{}m ago",age/60).into() }
                    else if age < 86400 { format!("{}h ago",age/3600).into() } else { format!("{}d ago",age/86400).into() }
                },
                total: if item.sessions == 0 { "0m".into() } else if item.seconds<60 { format!("{}s",item.seconds).into() } else { format!("{}h {}m",item.seconds/3600,item.seconds/60%60).into() },
                state: "ready".into(),
                downloading: false,
                play_kind: if library::is_running(&item.id) {
                    "running"
                } else {
                    "idle"
                }
                .into(),
                play_label: if library::is_running(&item.id) {
                    "Return"
                } else {
                    "Play"
                }
                .into(),
                slot: index as i32,
                hidden: false,
            })
            .collect::<Vec<_>>(),
    ));
    update_signs(app, &selected_id);

    let instances = app.global::<InstancesState>();
    instances.set_loading(false);
    instances.set_query("".into());
    instances.set_filter_key("all".into());
    instances.set_filter_index(0);
    instances.set_selected_id(selected_id.clone().into());
    let mut keys = vec!["all".to_owned()];
    for item in &items {
        let key = item.loader.to_lowercase();
        if !key.is_empty() && !keys.contains(&key) {
            keys.push(key);
        }
    }
    let labels = keys.iter().map(|key| title_case(key)).collect::<Vec<_>>();
    instances.set_filter_keys(crate::model(keys.into_iter().map(Into::into).collect()));
    instances.set_filter_labels(crate::model(labels.into_iter().map(Into::into).collect()));
    refresh_instances(app);

    let mut horizon_items: Vec<_> = items
        .iter()
        .filter(|item| item.loader.eq_ignore_ascii_case("horizon"))
        .collect();
    let horizon = app.global::<HorizonState>();
    horizon_items.sort_by_key(|item| item.id != selected_id);
    let signed_in=!app.global::<HomeState>().get_account_name().is_empty();
    let host=cfg!(target_arch="aarch64");
    let prepared=horizon_items.first().is_some_and(|i|i.prepared);
    let played=horizon_items.first().is_some_and(|i|i.sessions>0);
    horizon.set_tools_done(host);
    horizon.set_player_done(signed_in);
    horizon.set_prepared_done(prepared);
    horizon.set_played_done(played);
    horizon.set_current_step(if !signed_in {0} else if !host {1} else if !prepared {2} else if !played {3} else {-1});
    horizon.set_update_label("Engine info".into());
    horizon.set_loading(false);
    horizon.set_instances(crate::model(
        horizon_items
            .iter()
            .map(|item| HorizonInstance {
                id: item.id.clone().into(),
                name: item.name.clone().into(),
                version: item.version.clone().into(),
                build: item.version.clone().into(),
                ready: item.prepared,
                build_id: item.id.clone().into(),
                build_title: item.name.clone().into(),
                native: true,
                cover: Default::default(),
                has_cover: false,
            })
            .collect::<Vec<_>>(),
    ));
    if let Some(item) = horizon_items
        .iter()
        .find(|item| item.id == selected_id)
        .or_else(|| horizon_items.first())
    {
        horizon.set_instance_name(item.name.clone().into());
        horizon.set_instance_version(item.version.clone().into());
        horizon.set_instance_build(item.version.clone().into());
        horizon.set_instance_state("Local profile".into());
        horizon.set_subtitle("Native Horizon instance".into());
        horizon.set_notice(if item.prepared { "Open the instance to manage mods and copy worlds.".into() }
            else { "Play prepares this instance. Manage also supports importing existing resources.".into() });
    } else {
        horizon.set_instance_name("".into());
        horizon.set_instance_version("".into());
        horizon.set_instance_build("".into());
        horizon.set_instance_state("No Horizon instance".into());
        horizon.set_subtitle("".into());
        horizon.set_notice("".into());
    }

    let island_rows: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(index, item)| vx_world::pick::Row {
            id: item.id.as_str(),
            name: item.name.as_str(),
            loader: item.loader.as_str(),
            created: index as f64,
            copied_from: "",
        })
        .collect();
    crate::islands::set_library(app, &island_rows);
}

fn refresh_instances(app: &AppWindow) {
    let home = app.global::<HomeState>();
    let state = app.global::<InstancesState>();
    let query = state.get_query().to_lowercase();
    let filter = state.get_filter_key();
    let sort = state.get_sort_key();
    let metrics=crate::library::metrics();
    let mut rows: Vec<InstanceRow> = home
        .get_instances()
        .iter()
        .filter(|item| {
            (filter == "all" || item.loader.to_lowercase() == filter.as_str())
                && (query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.loader.to_lowercase().contains(&query)
                    || item.version.to_lowercase().contains(&query))
        })
        .map(|item| {
            let active = library::is_running(item.id.as_str());
            InstanceRow {
                id: item.id.clone(),
                name: item.name.clone(),
                loader: item.loader.clone(),
                version: item.version.clone(),
                playtime: item.total.clone(),
                last_played: item.played.clone(),
                cover: Default::default(),
                running: active,
                installing: false,
                downloading: false,
                broken: false,
                play_kind: if active { "running" } else { "idle" }.into(),
                play_label: if active { "Return" } else { "Play" }.into(),
                worlds: metrics.get(item.id.as_str()).map_or(0, |m| m.2),
                screenshots: metrics.get(item.id.as_str()).map_or(0, |m| m.3),
            }
        })
        .collect();
    if sort == "recent" || sort == "played" {
        rows.sort_by_key(|row|std::cmp::Reverse(metrics.get(row.id.as_str()).map_or(0,|m|
            if sort=="played" {m.1} else {m.0})));
    }
    if sort == "name" {
        rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    }
    let selected = rows
        .iter()
        .find(|row| row.id == state.get_selected_id())
        .or_else(|| rows.first())
        .cloned()
        .unwrap_or_else(empty_instance_row);
    state.set_instances(crate::model(rows));
    state.set_selected_id(selected.id.clone());
    state.set_chosen(selected);
}

fn empty_instance_row() -> InstanceRow {
    InstanceRow {
        id: "".into(),
        name: "".into(),
        loader: "".into(),
        version: "".into(),
        playtime: "".into(),
        last_played: "".into(),
        cover: Default::default(),
        running: false,
        installing: false,
        downloading: false,
        broken: false,
        play_kind: "idle".into(),
        play_label: "Play".into(),
        worlds: 0,
        screenshots: 0,
    }
}

fn display_loader(loader: &str) -> String {
    title_case(&loader.to_lowercase())
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
