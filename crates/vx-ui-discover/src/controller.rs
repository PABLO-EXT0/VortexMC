//! Discover controller: wires the DiscoverState global callbacks to the view model and the bridge.
//! `attach` must run on the UI thread. View-model state lives in a thread-local on that thread;
//! worker callbacks carry only owned data and the page's weak handle.
use crate::{
    advance_page, kind_from_label, loader_from_label, sort_from_label, source_from_label,
    spawn_bootstrap, spawn_categories, spawn_install, spawn_search, DiscoverViewModel, Instance,
    ResultItem, ResultState, SearchGate, SearchResults,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, DiscoverResult, DiscoverState};

#[derive(Default)]
struct Ctl {
    vm: DiscoverViewModel,
    instances: Vec<Instance>,
    gate: SearchGate,
    loading_more: bool,
    failed_id: String,
}

thread_local! {
    static CTL: RefCell<Ctl> = RefCell::new(Ctl::default());
}

fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> R {
    CTL.with(|c| f(&mut c.borrow_mut()))
}

/// Connects the page's callbacks and starts loading instances, versions and categories.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    spawn_bootstrap(bridge, ui.as_weak(), move |ui, result| match result {
        Ok((instances, versions)) => apply_bootstrap(&ui, &b, instances, versions),
        Err(_) => {
            with(|c| c.vm.result_state = ResultState::Error);
            push(&ui);
        }
    });
    spawn_categories(bridge, ui.as_weak(), "mod".into(), |ui, result| {
        if let Ok(list) = result {
            ui.global::<DiscoverState>().set_categories(strings(list));
        }
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>()
        .on_search_request(move |query| {
            let Some(ui) = w.upgrade() else { return };
            with(|c| c.vm.filters.query = query.to_string());
            search(&ui, &b);
        });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>()
        .on_filter_changed(move |menu, value| {
            let Some(ui) = w.upgrade() else { return };
            let (key, mapped) = match menu.as_str() {
                "content" => ("kind", kind_from_label(&value).to_string()),
                "loader" => ("loader", loader_from_label(&value).to_string()),
                "minecraft" => ("mc_version", value.to_string()),
                "category" => ("category", value.to_string()),
                "source" => ("source", source_from_label(&value).to_string()),
                "sort" => ("sort", sort_from_label(&value).to_string()),
                "show-incompatible" => ("show_incompatible", value.to_string()),
                _ => return,
            };
            with(|c| {
                c.vm.update_filter(key, &mapped);
                c.loading_more = false;
                if menu.as_str() == "loader" || menu.as_str() == "content" {
                    let name = ui.global::<DiscoverState>().get_instance_name();
                    if let Some(instance) = c
                        .instances
                        .iter()
                        .find(|i| i.name == name.as_str())
                        .cloned()
                    {
                        ui.global::<DiscoverState>()
                            .set_instance_id(instance.id.as_str().into());
                        c.vm.select_instance(&instance);
                    }
                }
                if c.vm.filters.horizon() && c.vm.filters.instance_id.is_empty() {
                    c.vm.result_state = ResultState::NoHorizonInstance;
                }
            });
            if menu.as_str() == "content" {
                let kind = kind_from_label(&value).to_string();
                spawn_categories(&b, ui.as_weak(), kind, |ui, result| {
                    if let Ok(list) = result {
                        ui.global::<DiscoverState>().set_categories(strings(list));
                    }
                });
            }
            push(&ui);
        });

    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_instance_selected(move |name, _| {
            let Some(ui) = w.upgrade() else { return };
            with(|c| {
                match c
                    .instances
                    .iter()
                    .find(|i| i.name == name.as_str())
                    .cloned()
                {
                    Some(instance) => {
                        ui.global::<DiscoverState>()
                            .set_instance_id(instance.id.as_str().into());
                        c.vm.select_instance(&instance);
                    }
                    None => {
                        ui.global::<DiscoverState>().set_instance_id("".into());
                        c.vm.filters.instance_id.clear();
                        c.vm.results = SearchResults::default();
                        c.vm.result_state = if c.vm.filters.horizon() {
                            ResultState::NoHorizonInstance
                        } else {
                            ResultState::Loading
                        };
                    }
                }
            });
            push(&ui);
        });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>().on_install_request(move |id| {
        let Some(ui) = w.upgrade() else { return };
        install(&ui, &b, id.as_str());
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>().on_load_more_request(move || {
        let Some(ui) = w.upgrade() else { return };
        load_more(&ui, &b);
    });
}

/// Mirrors the view-model state onto the page. Called on the UI thread only.
fn push(ui: &AppWindow) {
    let (rows, state, installing, err_id, err_msg, loading_more, mc) = with(|c| {
        let rows: Vec<DiscoverResult> = c.vm.visible_results().iter().map(row).collect();
        let err = c.vm.install_error.clone();
        (
            rows,
            state_name(&c.vm.result_state),
            c.vm.installing_id.clone().unwrap_or_default(),
            if err.is_some() {
                c.failed_id.clone()
            } else {
                String::new()
            },
            err.unwrap_or_default(),
            c.loading_more,
            c.vm.filters.mc_version.clone(),
        )
    });
    ui.global::<DiscoverState>()
        .set_results(ModelRc::new(VecModel::from(rows)));
    ui.global::<DiscoverState>().set_result_state(state.into());
    ui.global::<DiscoverState>()
        .set_installing_id(installing.into());
    ui.global::<DiscoverState>()
        .set_install_error_id(err_id.into());
    if !err_msg.is_empty() {
        ui.global::<DiscoverState>()
            .set_install_error_message(err_msg.into());
    }
    ui.global::<DiscoverState>().set_loading_more(loading_more);
    if !mc.is_empty() {
        ui.global::<DiscoverState>().set_minecraft_value(mc.into());
    }
}

fn apply_bootstrap(
    ui: &AppWindow,
    bridge: &Bridge,
    instances: Vec<Instance>,
    versions: Vec<String>,
) {
    let (normal, horizon): (Vec<Instance>, Vec<Instance>) =
        instances.into_iter().partition(|i| !i.horizon);
    ui.global::<DiscoverState>()
        .set_instances(strings(normal.iter().map(|i| i.name.clone())));
    ui.global::<DiscoverState>()
        .set_instance_ids(strings(normal.iter().map(|i| i.id.clone())));
    ui.global::<DiscoverState>()
        .set_horizon_instances(strings(horizon.iter().map(|i| i.name.clone())));
    ui.global::<DiscoverState>()
        .set_horizon_instance_ids(strings(horizon.iter().map(|i| i.id.clone())));
    ui.global::<DiscoverState>().set_versions(strings(versions));
    with(|c| c.instances = normal.into_iter().chain(horizon).collect());
    search(ui, bridge);
}

/// Starts a fresh search for the current filters. Older replies are dropped by the gate.
fn search(ui: &AppWindow, bridge: &Bridge) {
    let started = with(|c| {
        c.loading_more = false;
        c.vm.results = SearchResults::default();
        c.vm.filters.page = 0;
        if c.vm.filters.horizon() && c.vm.filters.instance_id.is_empty() {
            c.vm.result_state = ResultState::NoHorizonInstance;
            return None;
        }
        c.vm.result_state = ResultState::Loading;
        Some((c.vm.filters.clone(), c.gate.begin(), c.gate.clone()))
    });
    let Some((filters, token, gate)) = started else {
        push(ui);
        return;
    };
    push(ui);
    spawn_search(bridge, ui.as_weak(), filters, token, gate, |ui, result| {
        with(|c| c.vm.apply_search(result));
        push(&ui);
    });
}

fn load_more(ui: &AppWindow, bridge: &Bridge) {
    let started = with(|c| {
        if c.loading_more
            || c.vm.filters.horizon()
            || !c.vm.results.has_more
            || c.vm.result_state != ResultState::Ready
        {
            return None;
        }
        advance_page(&mut c.vm.filters);
        c.loading_more = true;
        Some((c.vm.filters.clone(), c.gate.begin(), c.gate.clone()))
    });
    let Some((filters, token, gate)) = started else {
        return;
    };
    push(ui);
    spawn_search(bridge, ui.as_weak(), filters, token, gate, |ui, result| {
        with(|c| {
            c.loading_more = false;
            c.vm.apply_next_page(result);
        });
        push(&ui);
    });
}

fn install(ui: &AppWindow, bridge: &Bridge, id: &str) {
    let started = with(|c| {
        if c.vm.installing_id.is_some() {
            return None;
        }
        let hit: ResultItem = c.vm.results.items.iter().find(|i| i.id == id)?.clone();
        if c.vm.filters.instance_id.is_empty() || hit.installed {
            return None;
        }
        c.vm.begin_install(id);
        c.failed_id.clear();
        Some((hit, c.vm.filters.clone()))
    });
    let Some((hit, f)) = started else { return };
    push(ui);
    let owned = id.to_string();
    spawn_install(
        bridge,
        ui.as_weak(),
        f.instance_id.clone(),
        hit,
        f.kind.clone(),
        f.mc_version.clone(),
        f.loader.clone(),
        move |ui, result| {
            with(|c| {
                let ok = result.is_ok();
                if !ok {
                    c.failed_id = owned.clone();
                }
                c.vm.finish_install(&owned, ok, result.err().map(|e| e.to_string()));
            });
            push(&ui);
        },
    );
}

fn row(item: &ResultItem) -> DiscoverResult {
    DiscoverResult {
        id: item.id.as_str().into(),
        title: item.title.as_str().into(),
        author: item.author.as_str().into(),
        horizon: item.source == "horizon",
        category: item.category.as_str().into(),
        updated: item.relative_updated.as_str().into(),
        icon: slint::Image::load_from_path(std::path::Path::new(&item.icon)).unwrap_or_default(),
        installed: item.installed,
        compatible: item.compatible != Some(false),
        can_install: item.can_install,
    }
}

fn state_name(state: &ResultState) -> &'static str {
    match state {
        ResultState::Loading => "loading",
        ResultState::Ready => "ready",
        ResultState::Empty => "empty",
        ResultState::Error => "error",
        ResultState::NoHorizonInstance => "no-horizon",
    }
}

fn strings<I: IntoIterator<Item = String>>(items: I) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        items
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}
