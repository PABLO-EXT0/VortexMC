//! Discover controller: wires the DiscoverPage callbacks to the view model and the bridge.
//! `attach` must run on the UI thread. View-model state lives in a thread-local on that thread;
//! worker callbacks carry only owned data and the page's weak handle.
use crate::{
    advance_page, kind_from_label, loader_from_label, sort_from_label,
    source_from_label, spawn_bootstrap, spawn_categories, spawn_install, spawn_search,
    DiscoverViewModel, Instance, ResultItem, ResultState, SearchGate, SearchResults,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{DiscoverPage, DiscoverResult};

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
pub fn attach(ui: &DiscoverPage, bridge: &Bridge) {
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
            ui.set_categories(strings(list));
        }
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.on_search_request(move |query| {
        let Some(ui) = w.upgrade() else { return };
        with(|c| c.vm.filters.query = query.to_string());
        search(&ui, &b);
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.on_filter_changed(move |menu, value| {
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
            if c.vm.filters.horizon() && c.vm.filters.instance_id.is_empty() {
                c.vm.result_state = ResultState::NoHorizonInstance;
            }
        });
        if menu.as_str() == "content" {
            let kind = kind_from_label(&value).to_string();
            spawn_categories(&b, ui.as_weak(), kind, |ui, result| {
                if let Ok(list) = result {
                    ui.set_categories(strings(list));
                }
            });
        }
        push(&ui);
    });

    let w = ui.as_weak();
    ui.on_instance_selected(move |_name, id| {
        let Some(ui) = w.upgrade() else { return };
        with(|c| {
            match c.instances.iter().find(|i| i.id == id.as_str()).cloned() {
                Some(instance) => c.vm.select_instance(&instance),
                None => {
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
    ui.on_install_request(move |id| {
        let Some(ui) = w.upgrade() else { return };
        install(&ui, &b, id.as_str());
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.on_load_more_request(move || {
        let Some(ui) = w.upgrade() else { return };
        load_more(&ui, &b);
    });
}

/// Mirrors the view-model state onto the page. Called on the UI thread only.
fn push(ui: &DiscoverPage) {
    let (rows, state, installing, err_id, err_msg, loading_more, mc) = with(|c| {
        let rows: Vec<DiscoverResult> = c.vm.visible_results().iter().map(row).collect();
        let err = c.vm.install_error.clone();
        (
            rows,
            state_name(&c.vm.result_state),
            c.vm.installing_id.clone().unwrap_or_default(),
            if err.is_some() { c.failed_id.clone() } else { String::new() },
            err.unwrap_or_default(),
            c.loading_more,
            c.vm.filters.mc_version.clone(),
        )
    });
    ui.set_results(ModelRc::new(VecModel::from(rows)));
    ui.set_result_state(state.into());
    ui.set_installing_id(installing.into());
    ui.set_install_error_id(err_id.into());
    if !err_msg.is_empty() {
        ui.set_install_error_message(err_msg.into());
    }
    ui.set_loading_more(loading_more);
    if !mc.is_empty() {
        ui.set_minecraft_value(mc.into());
    }
}

fn apply_bootstrap(ui: &DiscoverPage, bridge: &Bridge, instances: Vec<Instance>, versions: Vec<String>) {
    let (normal, horizon): (Vec<Instance>, Vec<Instance>) =
        instances.into_iter().partition(|i| !i.horizon);
    ui.set_instances(strings(normal.iter().map(|i| i.name.clone())));
    ui.set_instance_ids(strings(normal.iter().map(|i| i.id.clone())));
    ui.set_horizon_instances(strings(horizon.iter().map(|i| i.name.clone())));
    ui.set_horizon_instance_ids(strings(horizon.iter().map(|i| i.id.clone())));
    ui.set_versions(strings(versions));
    with(|c| c.instances = normal.into_iter().chain(horizon).collect());
    search(ui, bridge);
}

/// Starts a fresh search for the current filters. Older replies are dropped by the gate.
fn search(ui: &DiscoverPage, bridge: &Bridge) {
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

fn load_more(ui: &DiscoverPage, bridge: &Bridge) {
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
    let Some((filters, token, gate)) = started else { return };
    push(ui);
    spawn_search(bridge, ui.as_weak(), filters, token, gate, |ui, result| {
        with(|c| {
            c.loading_more = false;
            c.vm.apply_next_page(result);
        });
        push(&ui);
    });
}

fn install(ui: &DiscoverPage, bridge: &Bridge, id: &str) {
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
        icon: item.icon.as_str().into(),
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
        items.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}
