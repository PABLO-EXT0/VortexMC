//! Discover controller: wires the DiscoverState global callbacks to the view model and the bridge.
//! `attach` must run on the UI thread. View-model state lives in a thread-local on that thread;
//! worker callbacks carry only owned data and the page's weak handle.
use crate::cascade::{
    cascade_horizon, kind_label, loader_label, settle_instance, show_categories, source_label,
};
use crate::tint;
use crate::{
    advance_page, can_load_more, category_slug, kind_from_label, loader_from_label, mark_installed,
    model::format_downloads, more_pages, results_summary, review, sort_from_label,
    source_from_label, spawn_bootstrap, spawn_categories, spawn_install, spawn_installed,
    spawn_pack_versions, spawn_search, DiscoverViewModel, Instance, PackPicks, ResultItem,
    ResultState, SearchGate, SearchResults, DEFAULT_VERSION_LABEL,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use vx_ui_bridge::Bridge;
use vx_ui_skin::cover::Picture;
use vx_ui_slint::{AppWindow, DiscoverResult, DiscoverState, Nav, NewInstanceState};

#[path = "icon_load.rs"]
mod icon_load;
#[path = "icon_pool.rs"]
mod icon_pool;

/// Resolves a picture URL to a cached local file (blocking). None leaves the card icon blank.
/// Only http(s) URLs are passed in; the shell's resolver returns files from the launcher's own icon cache.
pub type IconFn = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

#[derive(Default)]
pub(crate) struct Ctl {
    pub(crate) vm: DiscoverViewModel,
    pub(crate) instances: Vec<Instance>,
    /// (label shown in the instance menu, instance id). Labels are unique, so a picked label maps to one id.
    pub(crate) labels: Vec<(String, String)>,
    pub(crate) gate: SearchGate,
    /// True while a next page is being fetched (the page shows its spinner and a disabled Load more).
    pub(crate) loading_more: bool,
    pub(crate) failed_id: String,
    pub(crate) icons: Option<IconFn>,
    /// The modpack build picks for the results on screen, and the open pack picker.
    pub(crate) picks: PackPicks,
    /// The target instance's content listing (`list_installed_content` rows), with the instance id it belongs to.
    /// Results for that instance are marked installed from it; a listing for another instance is ignored.
    pub(crate) installed: Option<(String, serde_json::Value)>,
    /// Keyed by picture URL. A present key with None means requested and blank (or still loading).
    /// The picture is decoded on the icon worker, so the UI thread only wraps it.
    pub(crate) icon_pictures: HashMap<String, Option<Picture>>,
    /// Icon URLs with a fetch running now, so a re-render does not start the same fetch twice.
    pub(crate) icon_inflight: HashSet<String>,
    /// Keys of `icon_pictures` in arrival order, for the `ICON_MEMORY` limit.
    pub(crate) icon_order: VecDeque<String>,
    /// The rows on screen and the icon URL behind each one ("" for none), so an arriving icon updates only its row.
    pub(crate) results_model: Option<Rc<VecModel<DiscoverResult>>>,
    pub(crate) row_urls: Vec<String>,
    /// The raw category list (`[{slug, name, sources}]`) for the content kind on the page. The menu names and the
    /// slug sent to the search both come from it.
    pub(crate) category_rows: serde_json::Value,
}

thread_local! {
    static CTL: RefCell<Ctl> = RefCell::new(Ctl::default());
}

/// The instance the page is installing into (the filter's instance id).
pub(crate) fn target_instance() -> String {
    with(|c| c.vm.filters.instance_id.clone())
}

pub(crate) fn with<R>(f: impl FnOnce(&mut Ctl) -> R) -> R {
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
            if menu == "installed" {
                push(&ui);
                return;
            }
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

    let w = ui.as_weak();
    ui.global::<DiscoverState>()
        .on_project_page_request(move |id| {
            let Some(ui) = w.upgrade() else { return };
            crate::project_page::open(&ui, id.as_str());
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

    crate::install_confirm::attach(ui, bridge);
    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>().on_install_request(move |id| {
        let Some(ui) = w.upgrade() else { return };
        install(&ui, &b, id.as_str(), false);
    });

    let (b, w) = (bridge.clone(), ui.as_weak());
    ui.global::<DiscoverState>().on_load_more_request(move || {
        let Some(ui) = w.upgrade() else { return };
        load_more(&ui, &b);
    });

    // Owner decision: both create actions navigate through the shared Nav global.
    review::attach(ui, bridge);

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
            ui.global::<NewInstanceState>()
                .invoke_show(0, SharedString::new());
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
    if name == review::TOUR_STATE {
        review::show(ui, &review::sample_dialog());
    }
    // A fixture can show the paging footer: the same "Load more" and "Showing N of M" as a live list.
    let shown = f.results.items.len();
    tour_paging(ui, &f.results, shown);
    let rows: Vec<DiscoverResult> = with(|c| {
        // The screenshot rows are not the live model, so an icon arriving later must not patch them.
        c.results_model = None;
        c.row_urls.clear();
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
            "Meadowcraft",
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
pub(crate) fn push(ui: &AppWindow) {
    // The page shows the filter values the view model holds, so the labels follow the cascade and the instance.
    let installed_only = ui.global::<DiscoverState>().get_installed_only();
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
        let visible: Vec<ResultItem> =
            c.vm.visible_results()
                .into_iter()
                .filter(|item| !installed_only || item.installed)
                .collect();
        let rows: Vec<DiscoverResult> = visible
            .iter()
            .map(|item| {
                row(
                    item,
                    &c.icon_pictures,
                    modpack.then(|| c.picks.label(&item.id)),
                )
            })
            .collect();
        c.row_urls = visible
            .iter()
            .map(|item| {
                if is_url(&item.icon) {
                    item.icon.clone()
                } else {
                    String::new()
                }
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
    // Kept, so an icon that arrives later can update its own row without rebuilding the list.
    let model = Rc::new(VecModel::from(rows));
    with(|c| c.results_model = Some(model.clone()));
    ui.global::<DiscoverState>()
        .set_results(ModelRc::new(model));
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
    icon_load::fetch_missing_icons(ui);
}

pub(super) fn is_url(icon: &str) -> bool {
    icon.starts_with("https://") || icon.starts_with("http://")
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

pub(crate) fn apply_instances(ui: &AppWindow, instances: Vec<Instance>) {
    let (normal, horizon): (Vec<Instance>, Vec<Instance>) =
        instances.into_iter().partition(|i| !i.horizon);
    let normal_labels = unique_labels(&normal);
    let horizon_labels = unique_labels(&horizon);
    // Labels are unique across both lists, so a label picked in either menu maps to one id.
    let mut all_labels = normal_labels.clone();
    all_labels.extend(horizon_labels.iter().cloned());
    let all: Vec<Instance> = normal.into_iter().chain(horizon).collect();
    let pairs: Vec<(String, String)> = all_labels
        .clone()
        .into_iter()
        .zip(all.iter().map(|i| i.id.clone()))
        .collect();
    let normal_count = all.iter().take_while(|i| !i.horizon).count();
    let state = ui.global::<DiscoverState>();
    state.set_instances(strings(normal_labels.iter().cloned()));
    state.set_instance_ids(strings(all[..normal_count].iter().map(|i| i.id.clone())));
    state.set_horizon_instances(strings(horizon_labels.iter().cloned()));
    state.set_horizon_instance_ids(strings(all[normal_count..].iter().map(|i| i.id.clone())));
    // Resource packs and shaders list both kinds of instance (see discover.slint's menu-options).
    state.set_all_instances(strings(all_labels));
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
pub(crate) fn refresh_installed(ui: &AppWindow, bridge: &Bridge) {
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

/// Starts the install of hit `id`. `force` is the confirmed install ("Install anyway") that ignores warnings.
pub(crate) fn install(ui: &AppWindow, bridge: &Bridge, id: &str, force: bool) {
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
    let confirm_instance = f.instance_id.clone();
    spawn_install(
        bridge,
        ui.as_weak(),
        f.instance_id.clone(),
        hit,
        f.kind.clone(),
        f.mc_version.clone(),
        f.loader.clone(),
        selected,
        force,
        move |ui, result| {
            if let Err(e) = &result {
                if e.code == "needs_confirm" {
                    let problems = crate::bridge::problem_messages(&e.details);
                    crate::install_confirm::ask(&ui, &owned, &confirm_instance, &problems);
                    with(|c| c.vm.cancel_install(&owned));
                    push(&ui);
                    return;
                }
                if e.code == "needs_review" {
                    // Not an error: the install waits for the person's answer in the review dialog.
                    with(|c| c.vm.cancel_install(&owned));
                    push(&ui);
                    review::open(&ui, &owned, &e.details);
                    return;
                }
            }
            review::finish_install(&ui, &refresh, &owned, modpack, result);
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
    let picture = if is_url(&item.icon) {
        pictures.get(&item.icon).and_then(Option::as_ref)
    } else {
        None
    };
    let tint = picture.and_then(tint::block_tint);
    let icon = picture.cloned().and_then(Picture::into_image);
    DiscoverResult {
        id: item.id.as_str().into(),
        title: item.title.as_str().into(),
        author: item.author.as_str().into(),
        horizon: item.source == "horizon",
        category: item.category.as_str().into(),
        updated: item.relative_updated.as_str().into(),
        icon: icon.unwrap_or_default(),
        tint: tint.unwrap_or_default(),
        installed: item.installed,
        compatible: item.compatible != Some(false),
        can_install: item.can_install,
        modpack: pack_version.is_some(),
        pack_version: pack_version.unwrap_or_default().into(),
        summary: item.summary.as_str().into(),
        downloads: if item.downloads > 0 {
            format!("{} downloads", format_downloads(item.downloads)).into()
        } else {
            Default::default()
        },
        count: if item.downloads > 0 {
            format_downloads(item.downloads).into()
        } else {
            Default::default()
        },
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

pub(crate) fn strings<I: IntoIterator<Item = String>>(items: I) -> ModelRc<SharedString> {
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
