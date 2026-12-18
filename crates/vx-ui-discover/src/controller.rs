//! Discover controller: wires the DiscoverState global callbacks to the view model and the bridge.
//! `attach` must run on the UI thread. View-model state lives in a thread-local on that thread;
//! worker callbacks carry only owned data and the page's weak handle.
use crate::{
    advance_page, category_from_label, kind_from_label, loader_from_label, sort_from_label,
    source_from_label, spawn_bootstrap, spawn_categories, spawn_install, spawn_instances,
    spawn_pack_versions, spawn_search, DiscoverViewModel, Instance, PackPicks, ResultItem,
    ResultState, SearchGate, SearchResults, DEFAULT_VERSION_LABEL,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use vx_ui_bridge::Bridge;
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_slint::{AppWindow, DiscoverResult, DiscoverState, Nav};

/// Resolves a picture URL to a cached local file (blocking). None leaves the card icon blank.
pub type IconFn = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

#[derive(Default)]
struct Ctl {
    vm: DiscoverViewModel,
    instances: Vec<Instance>,
    gate: SearchGate,
    loading_more: bool,
    failed_id: String,
    icons: Option<IconFn>,
    /// The modpack build picks for the results on screen, and the open pack picker.
    picks: PackPicks,
    /// Keyed by picture URL. A present key with None means requested and blank (or still loading).
    icon_paths: HashMap<String, Option<PathBuf>>,
}

thread_local! {
    static CTL: RefCell<Ctl> = RefCell::new(Ctl::default());
}

fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> R {
    CTL.with(|c| f(&mut c.borrow_mut()))
}

/// Connects the page's callbacks and starts loading instances, versions and categories.
pub fn attach(ui: &AppWindow, bridge: &Bridge, icons: Option<IconFn>) {
    with(|c| c.icons = icons);
    load(ui, bridge);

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
                "category" => ("category", category_from_label(&value)),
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
    ui.global::<DiscoverState>().on_version_request(move |id| {
        let Some(ui) = w.upgrade() else { return };
        pack_versions_request(&ui, &b, id.as_str());
    });

    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_pack_version_chosen(move |label| {
            let Some(ui) = w.upgrade() else { return };
            with(|c| {
                c.picks.choose(label.as_str());
            });
            ui.global::<DiscoverState>().set_open_menu("".into());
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

    // Owner decision: both create actions navigate through the shared Nav global.
    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_create_horizon_request(move || {
            let Some(ui) = w.upgrade() else { return };
            ui.global::<Nav>().invoke_go("horizon".into());
        });
    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_create_instance_request(move || {
            let Some(ui) = w.upgrade() else { return };
            ui.global::<Nav>().invoke_go("instances".into());
        });
}

/// Reloads the instance picker, Horizon list, versions and categories. Runs at attach and on every
/// visit to Discover, so instances and categories created since the last visit show up.
pub fn load(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    spawn_bootstrap(bridge, ui.as_weak(), move |ui, result| match result {
        Ok((instances, versions)) => apply_bootstrap(&ui, &b, instances, versions),
        Err(_) => {
            with(|c| c.vm.mark_unreachable());
            push(&ui);
        }
    });
    let kind = with(|c| c.vm.filters.kind.clone());
    spawn_categories(bridge, ui.as_weak(), kind, |ui, result| {
        if let Ok(list) = result {
            ui.global::<DiscoverState>().set_categories(strings(list));
        }
    });
}

/// Screenshot tour only: shows a named Discover state from the fixtures, with no bridge call.
/// Returns false for a name without a fixture, so the caller leaves the page alone.
pub fn tour(ui: &AppWindow, name: &str) -> bool {
    let Some(f) = crate::fixture_state(name) else {
        return false;
    };
    let horizon = name == "16-discover-horizon";
    let rows: Vec<DiscoverResult> = with(|c| {
        f.results
            .items
            .iter()
            .map(|item| row(item, &c.icon_paths, None))
            .collect()
    });
    let s = ui.global::<DiscoverState>();
    s.set_results(ModelRc::new(VecModel::from(rows)));
    s.set_result_state(state_name(&f.state).into());
    s.set_error_source(
        if f.state == ResultState::Error {
            "CurseForge"
        } else {
            ""
        }
        .into(),
    );
    s.set_instance_name(f.instance.into());
    s.set_instance_id(
        if horizon {
            "northstar"
        } else {
            "better-adventures"
        }
        .into(),
    );
    s.set_instances(strings(
        [
            "Northstar",
            "Cherry Grove",
            "Better Adventures",
            "Sky Factory",
            "Winterhold",
            "Create Workshop",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    s.set_horizon_instances(strings(vec!["Northstar".to_owned()]));
    s.set_content_value(if horizon { "Horizon mods" } else { "Mods" }.into());
    s.set_loader_value(if horizon { "Horizon" } else { "Fabric" }.into());
    s.set_minecraft_value(if horizon { "1.21.4" } else { "1.21.1" }.into());
    s.set_source_value(if horizon { "Horizon" } else { "CurseForge" }.into());
    // The mockup 13 list, so the Category menu has its entries without a catalog call.
    s.set_categories(strings(
        [
            "All categories",
            "Adventure",
            "RPG",
            "API and library",
            "Bug fixes",
            "Magic",
            "Biomes",
            "Automation",
            "Performance",
            "Shaders",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    s.set_category_value("All categories".into());
    s.set_sort_value("Relevance".into());
    s.set_show_incompatible(false);
    s.set_open_menu(
        match name {
            "10-discover-content" => "content",
            "11-discover-loader" => "loader",
            "12-discover-minecraft" => "minecraft",
            "13-discover-category" => "category",
            "14-discover-source" => "source",
            "15-discover-sort-by" => "sort",
            _ => "",
        }
        .into(),
    );
    true
}

/// Mirrors the view-model state onto the page. Called on the UI thread only.
fn push(ui: &AppWindow) {
    let (rows, state, source, installing, err_id, err_msg, loading_more, mc) = with(|c| {
        let modpack = c.vm.filters.kind == "modpack";
        let rows: Vec<DiscoverResult> =
            c.vm.visible_results()
                .iter()
                .map(|item| {
                    row(
                        item,
                        &c.icon_paths,
                        modpack.then(|| c.picks.label(&item.id)),
                    )
                })
                .collect();
        let err = c.vm.install_error.clone();
        (
            rows,
            state_name(&c.vm.result_state),
            c.vm.error_source.clone(),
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
    ui.global::<DiscoverState>().set_error_source(source.into());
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
    fetch_missing_icons(ui);
}

fn is_url(icon: &str) -> bool {
    icon.starts_with("https://") || icon.starts_with("http://")
}

/// Resolves picture URLs on a worker thread, then re-renders. Each URL is requested once, so a
/// failed picture stays blank instead of retrying on every push.
fn fetch_missing_icons(ui: &AppWindow) {
    let Some((icons, urls)) = with(|c| {
        let icons = c.icons.clone()?;
        let mut urls: Vec<String> =
            c.vm.visible_results()
                .iter()
                .map(|i| i.icon.clone())
                .filter(|u| is_url(u) && !c.icon_paths.contains_key(u))
                .collect();
        urls.sort();
        urls.dedup();
        for u in &urls {
            c.icon_paths.insert(u.clone(), None);
        }
        Some((icons, urls))
    }) else {
        return;
    };
    if urls.is_empty() {
        return;
    }
    let weak = ui.as_weak();
    std::thread::Builder::new()
        .name("vx-discover-icons".into())
        .spawn(move || {
            let found: Vec<(String, Option<PathBuf>)> = urls
                .into_iter()
                .map(|u| {
                    let path = icons(&u);
                    (u, path)
                })
                .collect();
            upgrade_in_event_loop(weak, move |ui| {
                with(|c| c.icon_paths.extend(found));
                push(&ui);
            });
        })
        .ok();
}

fn apply_bootstrap(
    ui: &AppWindow,
    bridge: &Bridge,
    instances: Vec<Instance>,
    versions: Vec<String>,
) {
    let default_instance = apply_instances(ui, instances);
    ui.global::<DiscoverState>().set_versions(strings(versions));
    // Mockup 09 opens with an instance selected, so Install is live from the first search.
    if let Some(first) = default_instance {
        let state = ui.global::<DiscoverState>();
        if state.get_instance_name().is_empty() {
            state.set_instance_name(first.name.as_str().into());
            state.set_instance_id(first.id.as_str().into());
            with(|c| c.vm.select_instance(&first));
        }
    }
    search(ui, bridge);
}

/// Sets the instance pickers from `instances` (normal first, then Horizon). Returns the first normal instance.
fn apply_instances(ui: &AppWindow, instances: Vec<Instance>) -> Option<Instance> {
    let (normal, horizon): (Vec<Instance>, Vec<Instance>) =
        instances.into_iter().partition(|i| !i.horizon);
    let default_instance = normal.first().cloned();
    ui.global::<DiscoverState>()
        .set_instances(strings(normal.iter().map(|i| i.name.clone())));
    ui.global::<DiscoverState>()
        .set_instance_ids(strings(normal.iter().map(|i| i.id.clone())));
    ui.global::<DiscoverState>()
        .set_horizon_instances(strings(horizon.iter().map(|i| i.name.clone())));
    ui.global::<DiscoverState>()
        .set_horizon_instance_ids(strings(horizon.iter().map(|i| i.id.clone())));
    with(|c| c.instances = normal.into_iter().chain(horizon).collect());
    default_instance
}

/// Starts a fresh search for the current filters. Older replies are dropped by the gate.
fn search(ui: &AppWindow, bridge: &Bridge) {
    let started = with(|c| {
        c.loading_more = false;
        c.vm.results = SearchResults::default();
        c.vm.filters.page = 0;
        c.picks.clear();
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

/// Opens the pack picker for a modpack hit: its builds for the active filters are listed first.
fn pack_versions_request(ui: &AppWindow, bridge: &Bridge, id: &str) {
    let started = with(|c| {
        let hit = c.vm.results.items.iter().find(|i| i.id == id)?.clone();
        if c.vm.filters.kind != "modpack" || hit.source == "horizon" || hit.installed {
            return None;
        }
        Some((hit, c.vm.filters.clone()))
    });
    let Some((hit, f)) = started else { return };
    let owned = id.to_string();
    spawn_pack_versions(
        bridge,
        ui.as_weak(),
        hit.source.clone(),
        hit.id.clone(),
        f.mc_version.clone(),
        f.loader.clone(),
        move |ui, result| match result {
            Ok(rows) => {
                let labels = std::iter::once(DEFAULT_VERSION_LABEL.to_string())
                    .chain(rows.iter().map(|(label, _)| label.clone()))
                    .collect::<Vec<_>>();
                let value = with(|c| {
                    c.picks.open(&owned, rows);
                    c.picks.label(&owned)
                });
                let state = ui.global::<DiscoverState>();
                state.set_pack_versions(strings(labels));
                state.set_pack_version_value(value.into());
                state.set_open_menu("pack-version".into());
            }
            Err(e) => {
                with(|c| {
                    c.failed_id = owned.clone();
                    c.vm.finish_install(&owned, false, Some(e.message));
                });
                push(&ui);
            }
        },
    );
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
        // A build picked in the pack picker wins; otherwise the filter's build, else the newest that fits.
        let selected = c
            .picks
            .version_id(id)
            .unwrap_or_else(|| c.vm.filters.version_id.clone());
        c.vm.begin_install(id);
        c.failed_id.clear();
        Some((hit, c.vm.filters.clone(), selected))
    });
    let Some((hit, f, selected)) = started else {
        return;
    };
    push(ui);
    let owned = id.to_string();
    let refresh = bridge.clone();
    let modpack = f.kind == "modpack";
    spawn_install(
        bridge,
        ui.as_weak(),
        f.instance_id.clone(),
        hit,
        f.kind.clone(),
        f.mc_version.clone(),
        f.loader.clone(),
        selected,
        move |ui, result| {
            let created = result.is_ok() && modpack;
            with(|c| {
                let ok = result.is_ok();
                if !ok {
                    c.failed_id = owned.clone();
                }
                c.vm.finish_install(&owned, ok, result.err().map(|e| e.to_string()));
            });
            push(&ui);
            if created {
                // A modpack made a new instance: the pickers must list it.
                spawn_instances(&refresh, ui.as_weak(), |ui, result| {
                    if let Ok(list) = result {
                        apply_instances(&ui, list);
                    }
                });
            }
        },
    );
}

/// One result card. `pack_version` is the picker label for a modpack card (None for other kinds).
fn row(
    item: &ResultItem,
    icon_paths: &HashMap<String, Option<PathBuf>>,
    pack_version: Option<String>,
) -> DiscoverResult {
    // A picture URL is blank until its background fetch lands; a local path loads directly.
    let path = if is_url(&item.icon) {
        icon_paths.get(&item.icon).cloned().flatten()
    } else {
        Some(PathBuf::from(&item.icon))
    };
    DiscoverResult {
        id: item.id.as_str().into(),
        title: item.title.as_str().into(),
        author: item.author.as_str().into(),
        horizon: item.source == "horizon",
        category: item.category.as_str().into(),
        updated: item.relative_updated.as_str().into(),
        icon: path
            .and_then(|p| {
                vx_ui_skin::cover::cover_image(
                    &p.to_string_lossy(),
                    vx_ui_skin::cover::DISCOVER_ICON,
                )
            })
            .unwrap_or_default(),
        installed: item.installed,
        compatible: item.compatible != Some(false),
        can_install: item.can_install,
        modpack: pack_version.is_some(),
        pack_version: pack_version.unwrap_or_default().into(),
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
