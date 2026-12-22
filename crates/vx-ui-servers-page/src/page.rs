//! The Servers page: the list of hosted servers and one server's detail. Slint shows what `ServersState` holds; this
//! module fills it from the bridge (vx-ui-servers) and answers its callbacks. The console and live statuses are read
//! on timers, and every reply is checked against the request that made it before it is shown.

mod addons;
mod create;
mod detail;
mod fixture;
mod saved;

use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Duration;
use vx_core::events::SubscriptionGuard;
use vx_ui_bridge::Bridge;
use vx_ui_servers::model::uptime_label;
use vx_ui_servers::{
    glue, ConsoleBuffer, ConsoleCursor, KindOption, Latest, SearchHit, ServerRow, CONSOLE_POLL_MS,
    STATUS_POLL_MS,
};
use vx_ui_slint::{AppWindow, ConsoleLine, ServerCard, ServersState};

/// A route hook: runs with the route the user moved to.
pub type RouteHook = Box<dyn Fn(&str)>;

/// The console lines the page keeps.
const CONSOLE_CAP: usize = 500;

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// Everything the page knows that is not a Slint property: the rows, the cursors, and the running task watchers.
pub(super) struct Page {
    pub(super) servers: Vec<ServerRow>,
    pub(super) kinds: Vec<KindOption>,
    /// The server the detail shows; empty for the list.
    pub(super) selected: String,
    /// console, addons, settings or join.
    pub(super) tab: String,
    /// The Servers route is showing (the timers read only while it does).
    pub(super) active: bool,
    pub(super) list_seq: Latest,
    pub(super) status_busy: HashSet<String>,
    pub(super) console: ConsoleBuffer,
    pub(super) cursor: ConsoleCursor,
    pub(super) search_seq: Latest,
    pub(super) versions_seq: Latest,
    pub(super) create_versions_seq: Latest,
    /// The last search's hits; an install takes its title from here.
    pub(super) hits: Vec<SearchHit>,
    /// Task watchers, by task id. Dropped when the task finishes.
    pub(super) tasks: Vec<(String, SubscriptionGuard)>,
}

impl Page {
    fn new() -> Self {
        Self {
            servers: Vec::new(),
            kinds: Vec::new(),
            selected: String::new(),
            tab: "console".into(),
            active: false,
            list_seq: Latest::default(),
            status_busy: HashSet::new(),
            console: ConsoleBuffer::new(CONSOLE_CAP),
            cursor: ConsoleCursor::default(),
            search_seq: Latest::default(),
            versions_seq: Latest::default(),
            create_versions_seq: Latest::default(),
            hits: Vec::new(),
            tasks: Vec::new(),
        }
    }

    pub(super) fn selected_row(&self) -> Option<&ServerRow> {
        self.servers.iter().find(|s| s.id == self.selected)
    }

    pub(super) fn row_mut(&mut self, id: &str) -> Option<&mut ServerRow> {
        self.servers.iter_mut().find(|s| s.id == id)
    }
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::new(Page::new());
}

/// Runs `f` on the page state. Never call UI code inside `f`: the state is borrowed while it runs.
pub(super) fn with<R>(f: impl FnOnce(&mut Page) -> R) -> R {
    PAGE.with(|p| f(&mut p.borrow_mut()))
}

/// Watches one task (a create, start, stop or install) until it ends. `on_event` runs on the UI thread for each
/// update; the watcher is dropped after the update that ends the task.
pub(super) fn follow_task(
    bridge: &Bridge,
    ui: &AppWindow,
    task_id: String,
    on_event: impl Fn(AppWindow, Value) + Send + Sync + 'static,
) {
    let (key, kept) = (task_id.clone(), task_id.clone());
    let sub = glue::watch_task(bridge, task_id, ui.as_weak(), move |ui, event| {
        let finished = event["state"].as_str().is_some_and(|s| s != "running");
        on_event(ui, event);
        if finished {
            with(|p| p.tasks.retain(|(id, _)| *id != key));
        }
    });
    with(|p| p.tasks.push((kept, sub)));
}

/// The text for a failed task: its error, or `fallback` when the task gave none.
pub(super) fn task_error(event: &Value, fallback: &str) -> String {
    event["error"]
        .as_str()
        .filter(|e| !e.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

/// "2 GB RAM" for whole gigabytes, "1536 MB RAM" otherwise.
fn ram_label(mb: u32) -> String {
    if mb >= 1024 && mb.is_multiple_of(1024) {
        format!("{} GB RAM", mb / 1024)
    } else {
        format!("{mb} MB RAM")
    }
}

fn server_card(row: &ServerRow) -> ServerCard {
    let live = row.state.is_live();
    ServerCard {
        id: row.id.clone().into(),
        name: row.name.clone().into(),
        kind: row.kind.label().into(),
        version: row.version_line().into(),
        port: row.port.to_string().into(),
        state: row.state.id().into(),
        state_label: row.state.label().into(),
        players: if live {
            row.players_label()
        } else {
            String::new()
        }
        .into(),
        online: if live {
            row.players.len().to_string()
        } else {
            "0".to_string()
        }
        .into(),
        uptime: uptime_label(row.uptime).into(),
        ram: ram_label(row.ram_mb).into(),
        live,
        can_start: row.state.can_start(),
        can_stop: row.state.can_stop(),
    }
}

/// Shows the rows as cards.
pub(super) fn show_list(ui: &AppWindow) {
    thread_local! {
        // The list model the page shows. Rows are updated in place, so a card keeps its identity between polls
        // (focus, hover and a press in progress survive a status tick), see UI-HSS-19.
        static CARDS: RefCell<Option<std::rc::Rc<VecModel<ServerCard>>>> = const { RefCell::new(None) };
    }
    let cards = with(|p| p.servers.iter().map(server_card).collect::<Vec<_>>());
    let state = ui.global::<ServersState>();
    let same_length = CARDS.with(|c| {
        let c = c.borrow();
        c.as_ref()
            .filter(|vm| vm.row_count() == cards.len())
            .cloned()
    });
    match same_length {
        Some(vm) => {
            for (i, card) in cards.into_iter().enumerate() {
                vm.set_row_data(i, card);
            }
        }
        None => {
            let vm = std::rc::Rc::new(VecModel::from(cards));
            CARDS.with(|c| *c.borrow_mut() = Some(vm.clone()));
            state.set_servers(ModelRc::from(vm));
        }
    }
    state.set_hosted_focus(with(|p| saved::focus_index(&p.servers)));
}

/// Shows the selected server's header, or returns to the list when it is gone.
pub(super) fn show_detail(ui: &AppWindow) {
    let s = ui.global::<ServersState>();
    let detail = with(|p| {
        p.selected_row().map(|row| {
            (
                row.clone(),
                p.tab.clone(),
                row.kind.addon_label().unwrap_or("").to_string(),
            )
        })
    });
    let Some((row, tab, addon_label)) = detail else {
        s.set_selected_id("".into());
        return;
    };
    let live = row.state.is_live();
    s.set_selected_id(row.id.clone().into());
    s.set_detail_tab(tab.into());
    s.set_detail_name(row.name.clone().into());
    s.set_detail_eula_accepted(row.eula_accepted);
    s.set_detail_kind(row.kind.label().into());
    s.set_detail_version(row.mc_version.clone().into());
    s.set_detail_port(row.port.to_string().into());
    s.set_detail_state_label(row.state.label().into());
    s.set_detail_players(
        if live {
            row.players_label()
        } else {
            String::new()
        }
        .into(),
    );
    s.set_detail_uptime(uptime_label(row.uptime).into());
    s.set_detail_live(live);
    s.set_detail_can_start(row.state.can_start());
    s.set_detail_can_stop(row.state.can_stop());
    s.set_addon_label(addon_label.into());
}

pub(super) fn show_console(ui: &AppWindow) {
    let lines = with(|p| {
        p.console
            .lines()
            .iter()
            .map(|(level, text)| ConsoleLine {
                level: level.clone().into(),
                text: text.clone().into(),
            })
            .collect::<Vec<_>>()
    });
    ui.global::<ServersState>().set_console_lines(model(lines));
}

/// Reloads the list. The first load shows "Loading"; later ones keep the cards on screen.
pub(super) fn reload(ui: &AppWindow, bridge: &Bridge) {
    let seq = with(|p| p.list_seq.begin());
    let b = bridge.clone();
    glue::load_list(bridge, ui.as_weak(), move |ui, result| {
        if !with(|p| p.list_seq.accept(seq)) {
            return;
        }
        let s = ui.global::<ServersState>();
        match result {
            Ok(rows) => {
                with(|p| p.servers = rows);
                s.set_page_status("ready".into());
                show_list(&ui);
                show_detail(&ui);
                saved::reload(&ui, &b);
            }
            Err(e) => {
                s.set_page_status("error".into());
                s.set_error_message(e.message.into());
            }
        }
    });
}

/// Reads one server's status and updates its row (and the detail header when it is open).
pub(super) fn refresh_status(ui: &AppWindow, bridge: &Bridge, id: String) {
    if !with(|p| p.status_busy.insert(id.clone())) {
        return;
    }
    let key = id.clone();
    glue::call(
        bridge,
        "server_status",
        vec![json!(id)],
        ui.as_weak(),
        move |ui, result| {
            with(|p| p.status_busy.remove(&key));
            let Ok(status) = result else {
                return;
            };
            let changed = with(|p| match p.row_mut(&key) {
                Some(row) => {
                    row.apply_status(&status);
                    true
                }
                None => false,
            });
            if changed {
                show_list(&ui);
                show_detail(&ui);
            }
        },
    );
}

/// Every 2 seconds: the live servers' status (the list shows them, the detail header follows).
fn poll_status(ui: &AppWindow, bridge: &Bridge) {
    if !with(|p| p.active) {
        return;
    }
    let live: Vec<String> = with(|p| {
        p.servers
            .iter()
            .filter(|s| s.state.is_live())
            .map(|s| s.id.clone())
            .collect()
    });
    for id in live {
        refresh_status(ui, bridge, id);
    }
}

/// Every 500 ms, while the console tab of an open server shows: the lines after the last one seen.
fn poll_console(ui: &AppWindow, bridge: &Bridge) {
    if !with(|p| p.active && p.tab == "console") {
        return;
    }
    let Some(req) = with(|p| p.cursor.next_request()) else {
        return;
    };
    glue::call(
        bridge,
        "server_console",
        vec![json!(req.server), json!(req.since)],
        ui.as_weak(),
        move |ui, result| {
            let Ok(reply) = result else {
                with(|p| p.cursor.failed(&req));
                return;
            };
            let shown = with(|p| match p.cursor.apply(&req, &reply) {
                Some((lines, replace)) => {
                    p.console.push(&lines, replace);
                    true
                }
                None => false,
            });
            if shown {
                show_console(&ui);
            }
        },
    );
}

/// Reads the kinds once: the create dialog's type list is built from them.
pub(super) fn load_kinds(ui: &AppWindow, bridge: &Bridge) {
    glue::load_kinds(bridge, ui.as_weak(), |ui, result| {
        let Ok(kinds) = result else {
            return;
        };
        let labels: Vec<slint::SharedString> =
            kinds.iter().map(|k| k.label.clone().into()).collect();
        with(|p| p.kinds = kinds);
        ui.global::<ServersState>().set_create_kinds(model(labels));
    });
}

/// Wires the page to its globals. `on_route` registers a hook that runs on every `Nav.route-changed`; the page
/// loads when it is shown. Returns the console and status timers, which the caller must keep alive.
pub fn attach(
    ui: &AppWindow,
    bridge: &Bridge,
    on_route: &mut dyn FnMut(RouteHook),
) -> (Timer, Timer) {
    let s = ui.global::<ServersState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_refresh(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_server(move |id| {
        if let Some(ui) = w.upgrade() {
            detail::open(&ui, &b, id.to_string());
        }
    });
    let w = ui.as_weak();
    s.on_back_to_list(move || {
        if let Some(ui) = w.upgrade() {
            with(|p| {
                p.selected.clear();
                p.cursor.switch("");
                p.console.clear();
            });
            show_detail(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_start_server(move |id| {
        if let Some(ui) = w.upgrade() {
            detail::start_or_stop(&ui, &b, id.to_string(), true);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_stop_server(move |id| {
        if let Some(ui) = w.upgrade() {
            detail::start_or_stop(&ui, &b, id.to_string(), false);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_kill_server(move |id| {
        if let Some(ui) = w.upgrade() {
            detail::kill(&ui, &b, id.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_tab_changed(move |tab| {
        if let Some(ui) = w.upgrade() {
            detail::change_tab(&ui, &b, tab.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_console_send(move |line| {
        if let Some(ui) = w.upgrade() {
            detail::send_command(&ui, &b, line.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_settings_save(move || {
        if let Some(ui) = w.upgrade() {
            detail::save_settings(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_accept_eula(move |id| {
        if let Some(ui) = w.upgrade() {
            detail::accept_eula(&ui, &b, id.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_delete_confirm(move || {
        if let Some(ui) = w.upgrade() {
            detail::delete(&ui, &b);
        }
    });
    let w = ui.as_weak();
    s.on_delete_ask(move || {
        if let Some(ui) = w.upgrade() {
            let s = ui.global::<ServersState>();
            s.set_delete_permanent(false);
            s.set_delete_open(true);
        }
    });
    let w = ui.as_weak();
    s.on_delete_cancel(move || {
        if let Some(ui) = w.upgrade() {
            let s = ui.global::<ServersState>();
            s.set_delete_permanent(false);
            s.set_delete_open(false);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_link(move |url| {
        if let Some(ui) = w.upgrade() {
            detail::open_link(&ui, &b, url.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_open_create(move || {
        if let Some(ui) = w.upgrade() {
            create::open(&ui, &b);
        }
    });
    let w = ui.as_weak();
    s.on_create_cancel(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<ServersState>().set_create_open(false);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_create_submit(move || {
        if let Some(ui) = w.upgrade() {
            create::submit(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_create_kind_changed(move |index| {
        if let Some(ui) = w.upgrade() {
            create::load_versions(&ui, &b, index);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_addon_search(move |query| {
        if let Some(ui) = w.upgrade() {
            addons::search(&ui, &b, query.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_addon_install(move |project, version| {
        if let Some(ui) = w.upgrade() {
            addons::install(&ui, &b, project.to_string(), version.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_addon_open_versions(move |project, title| {
        if let Some(ui) = w.upgrade() {
            addons::open_versions(&ui, &b, project.to_string(), title.to_string());
        }
    });
    let w = ui.as_weak();
    s.on_addon_close_versions(move || {
        if let Some(ui) = w.upgrade() {
            addons::close_versions(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_addon_toggle(move |file, enabled| {
        if let Some(ui) = w.upgrade() {
            addons::toggle(&ui, &b, file.to_string(), enabled);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_addon_remove(move |file| {
        if let Some(ui) = w.upgrade() {
            addons::remove(&ui, &b, file.to_string());
        }
    });
    let w = ui.as_weak();
    s.on_copy_address(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<ServersState>()
                .set_notice("Copied the address.".into());
        }
    });

    // The route: the page loads when it is shown, and the timers read only while it shows.
    let (w, b) = (ui.as_weak(), bridge.clone());
    on_route(Box::new(move |route: &str| {
        let active = route == "servers";
        // A tour state shows its seeded rows; the bridge and the timers stay out of it.
        let fixture = if active {
            w.upgrade().and_then(|ui| fixture::current(&ui))
        } else {
            None
        };
        with(|p| p.active = active && fixture.is_none());
        if let (Some(ui), Some(fixture)) = (w.upgrade(), fixture) {
            fixture::show(&ui, fixture);
        } else if active {
            if let Some(ui) = w.upgrade() {
                reload(&ui, &b);
            }
        }
    }));

    load_kinds(ui, bridge);
    saved::attach(ui, bridge);

    let console_timer = Timer::default();
    let (w, b) = (ui.as_weak(), bridge.clone());
    console_timer.start(
        TimerMode::Repeated,
        Duration::from_millis(CONSOLE_POLL_MS),
        move || {
            if let Some(ui) = w.upgrade() {
                poll_console(&ui, &b);
            }
        },
    );
    let status_timer = Timer::default();
    let (w, b) = (ui.as_weak(), bridge.clone());
    status_timer.start(
        TimerMode::Repeated,
        Duration::from_millis(STATUS_POLL_MS),
        move || {
            if let Some(ui) = w.upgrade() {
                poll_status(&ui, &b);
            }
        },
    );
    (console_timer, status_timer)
}
