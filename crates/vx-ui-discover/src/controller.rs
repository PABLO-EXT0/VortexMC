//! Discover controller: wires the DiscoverState global callbacks to the view model and the bridge.
//! `attach` must run on the UI thread. View-model state lives in a thread-local on that thread;
//! worker callbacks carry only owned data and the page's weak handle.
use crate::{
    advance_page, can_load_more, category_slug, kind_from_label, loader_from_label, mark_installed,
    more_pages, results_summary, sort_from_label, source_from_label, spawn_bootstrap,
    spawn_categories, spawn_install, spawn_installed, spawn_instances, spawn_pack_versions,
    spawn_search, DiscoverViewModel, Instance, PackPicks, ResultItem, ResultState, SearchGate,
    SearchResults, DEFAULT_VERSION_LABEL,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use vx_ui_bridge::Bridge;
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_skin::cover::Picture;
use vx_ui_slint::{AppWindow, DiscoverResult, DiscoverState, Nav};

/// Resolves a picture URL to a cached local file (blocking). None leaves the card icon blank.
/// Only http(s) URLs are passed in; the shell's resolver returns files from the launcher's own icon cache.
pub type IconFn = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

#[derive(Default)]
struct Ctl {
    vm: DiscoverViewModel,
    instances: Vec<Instance>,
    /// (label shown in the instance menu, instance id). Labels are unique, so a picked label maps to one id.
    labels: Vec<(String, String)>,
    gate: SearchGate,
    /// True while a next page is being fetched (the page shows its spinner and a disabled Load more).
    loading_more: bool,
    failed_id: String,
    icons: Option<IconFn>,
    /// The modpack build picks for the results on screen, and the open pack picker.
    picks: PackPicks,
    /// The target instance's content listing (`list_installed_content` rows), with the instance id it belongs to.
    /// Results for that instance are marked installed from it; a listing for another instance is ignored.
    installed: Option<(String, serde_json::Value)>,
    /// Keyed by picture URL. A present key with None means requested and blank (or still loading).
    /// The picture is decoded on the icon worker, so the UI thread only wraps it.
    icon_pictures: HashMap<String, Option<Picture>>,
    /// The raw category list (`[{slug, name, sources}]`) for the content kind on the page. The menu names and the
    /// slug sent to the search both come from it.
    category_rows: serde_json::Value,
}

thread_local! {
    static CTL: RefCell<Ctl> = RefCell::new(Ctl::default());
}

fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> R {
    CTL.with(|c| f(&mut c.borrow_mut()))
}

/// Menu labels for instances: the name, or "name (2)", "name (3)" for later duplicates, so two
/// instances with the same name get different labels. Labels are also unique across the list.
fn unique_labels(items: &[Instance]) -> Vec<String> {
    let mut used: HashSet<String> = HashSet::new();
    items
        .iter()
        .map(|i| {
            let label = if used.contains(&i.name) {
                (2..)
                    .map(|k| format!("{} ({k})", i.name))
                    .find(|cand| !used.contains(cand))
                    .unwrap_or_else(|| i.name.clone())
            } else {
                i.name.clone()
            };
            used.insert(label.clone());
            label
        })
        .collect()
}

/// The instance behind a menu label the page sent back. The label is mapped to an id first.
fn instance_for_label(c: &Ctl, label: &str) -> Option<Instance> {
    let id = &c.labels.iter().find(|(l, _)| l == label)?.1;
    c.instances.iter().find(|i| &i.id == id).cloned()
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
            let menu = menu.as_str();
            if !matches!(
                menu,
                "content"
                    | "loader"
                    | "minecraft"
                    | "category"
                    | "source"
                    | "sort"
                    | "show-incompatible"
            ) {
                return;
            }
            let refetch = menu == "content";
            // Rust owns the filter cascade: the page sends only the picked menu and value, and `push` writes the
            // labels that go with it back.
            with(|c| {
                let (key, mapped) = match menu {
                    "content" => ("kind", kind_from_label(&value).to_string()),
                    "loader" => ("loader", loader_from_label(&value).to_string()),
                    "minecraft" => ("mc_version", value.to_string()),
                    "category" => ("category", category_slug(&c.category_rows, &value)),
                    "source" => ("source", source_from_label(&value).to_string()),
                    "sort" => ("sort", sort_from_label(&value).to_string()),
                    _ => ("show_incompatible", value.to_string()),
                };
                c.vm.update_filter(key, &mapped);
                c.loading_more = false;
                cascade_horizon(c, menu, &value);
                if refetch {
                    // Categories are per kind: drop the old pick and list until the new kind's list arrives.
                    c.vm.filters.category.clear();
                    c.category_rows = serde_json::Value::Null;
                    ui.global::<DiscoverState>()
                        .set_category_value("All categories".into());
                }
                if menu == "content" || menu == "source" {
                    show_categories(&ui, c);
                }
                settle_instance(&ui, c, false);
            });
            if refetch {
                let kind = with(|c| c.vm.filters.kind.clone());
                spawn_categories(&b, ui.as_weak(), kind, |ui, result| {
                    if let Ok(rows) = result {
                        with(|c| {
                            c.category_rows = rows;
                            show_categories(&ui, c);
                        });
                    }
                });
            }
            push(&ui);
        });

    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_instance_selected(move |name, _| {
            let Some(ui) = w.upgrade() else { return };
            with(|c| match instance_for_label(c, name.as_str()) {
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
    spawn_bootstrap(
        bridge,
        ui.as_weak(),
        move |ui, instances, versions| match instances {
            Ok(instances) => apply_bootstrap(&ui, &b, instances, versions),
            Err(_) => {
                with(|c| c.vm.mark_unreachable());
                push(&ui);
            }
        },
    );
    let kind = with(|c| c.vm.filters.kind.clone());
    spawn_categories(bridge, ui.as_weak(), kind, |ui, result| {
        if let Ok(rows) = result {
            with(|c| {
                c.category_rows = rows;
                show_categories(&ui, c);
            });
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
    // A fixture can show the paging footer: the same "Load more" and "Showing N of M" as a live list.
    let shown = f.results.items.len();
    tour_paging(ui, &f.results, shown);
    let rows: Vec<DiscoverResult> = with(|c| {
        f.results
            .items
            .iter()
            .map(|item| row(item, &c.icon_pictures, None))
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
    // The page shows the filter values the view model holds, so the labels follow the cascade and the instance.
    let (content, loader, source) = with(|c| {
        (
            kind_label(&c.vm.filters.kind),
            loader_label(&c.vm.filters.loader),
            source_label(&c.vm.filters.source),
        )
    });
    {
        let state = ui.global::<DiscoverState>();
        state.set_content_value(content.into());
        state.set_loader_value(loader.into());
        state.set_source_value(source.into());
    }
    let (rows, state, source, installing, err_id, err_msg, loading_more, mc, paging) = with(|c| {
        if let Some((id, listing)) = &c.installed {
            if *id == c.vm.filters.instance_id {
                mark_installed(&mut c.vm.results, listing);
            }
        }
        let modpack = c.vm.filters.kind == "modpack";
        let rows: Vec<DiscoverResult> =
            c.vm.visible_results()
                .iter()
                .map(|item| {
                    row(
                        item,
                        &c.icon_pictures,
                        modpack.then(|| c.picks.label(&item.id)),
                    )
                })
                .collect();
        let err = c.vm.install_error.clone();
        let paging = Paging {
            has_more: more_pages(&c.vm.filters, &c.vm.results, &c.vm.result_state),
            summary: results_summary(rows.len(), c.vm.results.total),
            wave_start: c.vm.wave_start,
        };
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
            paging,
        )
    });
    paging.apply(ui);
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
                .filter(|u| is_url(u) && !c.icon_pictures.contains_key(u))
                .collect();
        urls.sort();
        urls.dedup();
        for u in &urls {
            c.icon_pictures.insert(u.clone(), None);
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
            let found: Vec<(String, Option<Picture>)> = urls
                .into_iter()
                .map(|u| {
                    let picture = icons(&u).map(|path| {
                        Picture::decode(&path.to_string_lossy(), vx_ui_skin::cover::DISCOVER_ICON)
                    });
                    (u, picture)
                })
                .collect();
            upgrade_in_event_loop(weak, move |ui| {
                with(|c| c.icon_pictures.extend(found));
                push(&ui);
            });
        })
        .ok();
}

fn apply_bootstrap(
    ui: &AppWindow,
    bridge: &Bridge,
    instances: Vec<Instance>,
    versions: Option<Vec<String>>,
) {
    apply_instances(ui, instances);
    if let Some(versions) = versions {
        ui.global::<DiscoverState>().set_versions(strings(versions));
    }
    // Mockup 09 opens with an instance selected, so Install is live from the first search.
    with(|c| settle_instance(ui, c, true));
    search(ui, bridge);
}

/// Keeps the Loader, Source and Content filters in step for the Horizon cascade. The page sends only the menu that
/// changed, so this sets the other fields it implies. Leaving Horizon moves to Modrinth and Fabric.
fn cascade_horizon(c: &mut Ctl, menu: &str, value: &str) {
    let f = &mut c.vm.filters;
    if menu == "loader" && value == "Horizon" {
        f.kind = "horizon_mod".into();
        f.source = "horizon".into();
    } else if menu == "content" && value == "Horizon mods" {
        f.loader = "horizon".into();
        f.source = "horizon".into();
    } else if menu == "content" && f.loader == "horizon" {
        f.loader = "fabric".into();
        f.source = "modrinth".into();
    } else if (menu == "loader" && value != "Horizon") && f.source == "horizon" {
        f.kind = "mod".into();
        f.source = "modrinth".into();
    }
}

/// Puts the instance that matches the Horizon mode in the Install-to field. An instance already of that kind stays.
/// With none, the field is cleared (the page then shows its placeholder, not a stale name).
/// `follow_loader` lets a newly picked instance set the loader filter; a switch made by a filter keeps the loader.
fn settle_instance(ui: &AppWindow, c: &mut Ctl, follow_loader: bool) {
    let horizon = c.vm.filters.horizon();
    let current = c
        .instances
        .iter()
        .find(|i| i.id == c.vm.filters.instance_id)
        .cloned();
    if let Some(instance) = current.filter(|i| i.horizon == horizon) {
        show_instance(ui, c, &instance);
        return;
    }
    match c.instances.iter().find(|i| i.horizon == horizon).cloned() {
        Some(instance) => {
            let keep = (
                c.vm.filters.loader.clone(),
                c.vm.filters.source.clone(),
                c.vm.filters.kind.clone(),
            );
            c.vm.select_instance(&instance);
            if !follow_loader {
                (c.vm.filters.loader, c.vm.filters.source, c.vm.filters.kind) = keep;
            }
            show_instance(ui, c, &instance);
        }
        None => {
            let state = ui.global::<DiscoverState>();
            state.set_instance_name("".into());
            state.set_instance_id("".into());
            c.vm.instance_name.clear();
            c.vm.filters.instance_id.clear();
            c.vm.results = SearchResults::default();
            c.vm.result_state = if horizon {
                ResultState::NoHorizonInstance
            } else {
                ResultState::Loading
            };
        }
    }
}

/// Writes an instance's label and id to the Install-to field.
fn show_instance(ui: &AppWindow, c: &Ctl, instance: &Instance) {
    let label = c
        .labels
        .iter()
        .find(|(_, id)| *id == instance.id)
        .map(|(l, _)| l.clone())
        .unwrap_or_default();
    let state = ui.global::<DiscoverState>();
    state.set_instance_name(label.as_str().into());
    state.set_instance_id(instance.id.as_str().into());
}

/// Fills the category menu with the names that the current source has, and drops a pick the source lacks.
fn show_categories(ui: &AppWindow, c: &mut Ctl) {
    let names = category_menu(&c.category_rows, &c.vm.filters.source);
    let state = ui.global::<DiscoverState>();
    let has_rows = c
        .category_rows
        .as_array()
        .is_some_and(|rows| !rows.is_empty());
    let pick = c.vm.filters.category.clone();
    if has_rows
        && !pick.is_empty()
        && !names
            .iter()
            .any(|n| category_slug(&c.category_rows, n) == pick)
    {
        c.vm.filters.category.clear();
        state.set_category_value("All categories".into());
    }
    state.set_categories(strings(names));
}

/// Menu names for the categories one source offers. "All categories" comes first.
fn category_menu(rows: &serde_json::Value, source: &str) -> Vec<String> {
    let mut names: Vec<String> = rows
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| {
            // Horizon and unknown sources have no category list of their own: show every name.
            !matches!(source, "curseforge" | "modrinth")
                || row["sources"]
                    .as_array()
                    .is_some_and(|sources| sources.iter().any(|s| s.as_str() == Some(source)))
        })
        .filter_map(|row| row["name"].as_str().map(str::to_owned))
        .collect();
    names.insert(0, "All categories".into());
    names
}

/// The page label for a view-model kind, loader and source (the inverse of the label mappers).
fn kind_label(kind: &str) -> &'static str {
    match kind {
        "modpack" => "Modpacks",
        "shader" => "Shaders",
        "resourcepack" => "Resource packs",
        "datapack" => "Data packs",
        "world" => "Worlds",
        "horizon_mod" => "Horizon mods",
        _ => "Mods",
    }
}

fn loader_label(loader: &str) -> &'static str {
    match loader {
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        "horizon" => "Horizon",
        _ => "Fabric",
    }
}

fn source_label(source: &str) -> &'static str {
    match source {
        "modrinth" => "Modrinth",
        "horizon" => "Horizon",
        _ => "CurseForge",
    }
}

fn apply_instances(ui: &AppWindow, instances: Vec<Instance>) {
    let (normal, horizon): (Vec<Instance>, Vec<Instance>) =
        instances.into_iter().partition(|i| !i.horizon);
    let normal_labels = unique_labels(&normal);
    let horizon_labels = unique_labels(&horizon);
    // Labels are unique across both lists, so a label picked in either menu maps to one id.
    let mut all_labels = normal_labels.clone();
    all_labels.extend(horizon_labels.iter().cloned());
    let all: Vec<Instance> = normal.into_iter().chain(horizon).collect();
    let pairs: Vec<(String, String)> = all_labels
        .into_iter()
        .zip(all.iter().map(|i| i.id.clone()))
        .collect();
    let normal_count = all.iter().take_while(|i| !i.horizon).count();
    let state = ui.global::<DiscoverState>();
    state.set_instances(strings(normal_labels.iter().cloned()));
    state.set_instance_ids(strings(all[..normal_count].iter().map(|i| i.id.clone())));
    state.set_horizon_instances(strings(horizon_labels.iter().cloned()));
    state.set_horizon_instance_ids(strings(all[normal_count..].iter().map(|i| i.id.clone())));
    with(|c| {
        c.labels = pairs;
        c.instances = all;
    });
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
    refresh_installed(ui, bridge);
    spawn_search(bridge, ui.as_weak(), filters, token, gate, |ui, result| {
        with(|c| c.vm.apply_search(result));
        push(&ui);
    });
}

/// Reads the target instance's installed content, so results already in it show as Installed. Runs with each search and
/// after an install. The reply is kept only if the target is still that instance when it arrives.
fn refresh_installed(ui: &AppWindow, bridge: &Bridge) {
    let id = with(|c| c.vm.filters.instance_id.clone());
    if id.is_empty() {
        return;
    }
    let for_id = id.clone();
    spawn_installed(bridge, ui.as_weak(), id, move |ui, result| {
        if let Ok(listing) = result {
            with(|c| {
                if c.vm.filters.instance_id == for_id {
                    c.installed = Some((for_id, listing));
                }
            });
            push(&ui);
        }
    });
}

/// The paging footer's state, mirrored onto DiscoverState.
struct Paging {
    has_more: bool,
    summary: String,
    wave_start: usize,
}

impl Paging {
    fn apply(&self, ui: &AppWindow) {
        let s = ui.global::<DiscoverState>();
        s.set_has_more(self.has_more);
        s.set_results_summary(self.summary.as_str().into());
        s.set_wave_start(self.wave_start as i32);
    }
}

/// Screenshot tour: the footer for a fixture page, with no paging.
fn tour_paging(ui: &AppWindow, results: &SearchResults, shown: usize) {
    let s = ui.global::<DiscoverState>();
    s.set_has_more(results.has_more);
    s.set_results_summary(results_summary(shown, results.total).as_str().into());
    s.set_wave_start(0);
}

fn load_more(ui: &AppWindow, bridge: &Bridge) {
    // The screenshot tour shows fixed states: its footer and auto-fill never reach the bridge.
    if vx_ui_skin::tour::enabled() {
        return;
    }
    let started = with(|c| {
        if !can_load_more(
            &c.vm.filters,
            &c.vm.results,
            &c.vm.result_state,
            c.loading_more,
        ) {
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
    let instance_name = with(|c| c.vm.instance_name.clone());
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
            let installed_ok = result.is_ok();
            let message = result.as_ref().err().map(|e| {
                if e.code == "already_installed" {
                    format!("Already installed in {instance_name}")
                } else {
                    e.to_string()
                }
            });
            with(|c| {
                if !installed_ok {
                    c.failed_id = owned.clone();
                }
                c.vm.finish_install(&owned, installed_ok, message);
            });
            push(&ui);
            if installed_ok && !created {
                refresh_installed(&ui, &refresh);
            }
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
    pictures: &HashMap<String, Option<Picture>>,
    pack_version: Option<String>,
) -> DiscoverResult {
    // Only http(s) picture URLs are fetched and cached. Any other icon string is never opened as a
    // file, so a remote value cannot make the UI thread read a network or arbitrary local path.
    // A URL is blank until its background fetch lands.
    let icon = if is_url(&item.icon) {
        pictures
            .get(&item.icon)
            .cloned()
            .flatten()
            .and_then(Picture::into_image)
    } else {
        None
    };
    DiscoverResult {
        id: item.id.as_str().into(),
        title: item.title.as_str().into(),
        author: item.author.as_str().into(),
        horizon: item.source == "horizon",
        category: item.category.as_str().into(),
        updated: item.relative_updated.as_str().into(),
        icon: icon.unwrap_or_default(),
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

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
