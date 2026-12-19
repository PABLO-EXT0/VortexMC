//! The log viewer glue: fills `LogViewerState` from the game console (`get_console`, the `"console"` event) or the
//! launcher log (`get_log_tail`), and answers its callbacks. Line storage and filtering live in `model`.
//!
//! The store is thread-local: every read and write happens on the UI thread (callbacks, timer, and the
//! `upgrade_in_event_loop` hops from worker threads and bridge events).

mod model;

use model::LogStore;
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::time::Duration;
use vx_core::events::Subscription;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, ConsoleLine, LogViewerState};

/// How often the launcher log is re-read while the sheet shows it.
const LAUNCHER_POLL_MS: u64 = 2000;
/// Lines read from the launcher log on each load.
const LAUNCHER_TAIL: i64 = 1000;

thread_local! {
    static STORE: RefCell<LogStore> = RefCell::new(LogStore::default());
    /// Bumped whenever the view changes (open, source switch, close). A reply from an older view is dropped.
    static GEN: Cell<u64> = const { Cell::new(0) };
}

fn bump() -> u64 {
    GEN.with(|g| {
        let next = g.get() + 1;
        g.set(next);
        next
    })
}

fn current_gen() -> u64 {
    GEN.with(|g| g.get())
}

/// Pushes the filtered store into the sheet's properties.
fn show(ui: &AppWindow) {
    let g = ui.global::<LogViewerState>();
    let filter = g.get_filter();
    let (rows, total) = STORE.with(|s| {
        let s = s.borrow();
        (s.filtered(filter.as_str()), s.total())
    });
    let lines: Vec<ConsoleLine> = rows
        .into_iter()
        .map(|(level, text)| ConsoleLine {
            text: text.into(),
            level: level.into(),
        })
        .collect();
    g.set_lines(ModelRc::new(VecModel::from(lines)));
    g.set_total_lines(total as i32);
}

fn set_status(ui: &AppWindow, text: String, error: bool) {
    let g = ui.global::<LogViewerState>();
    g.set_status(text.into());
    g.set_status_error(error);
}

/// Reads the game's console after `last_seq` and adds it to the store. Does nothing without an instance.
fn load_game(w: slint::Weak<AppWindow>, bridge: &Bridge, id: String, gen: u64) {
    if id.is_empty() {
        return;
    }
    let after = STORE.with(|s| s.borrow().last_seq);
    let done_w = w.clone();
    bridge.spawn(
        "get_console",
        vec![json!(id), json!(after)],
        move |result| {
            vx_ui_core::upgrade_in_event_loop(done_w, move |ui| {
                if gen != current_gen() {
                    return;
                }
                match result {
                    Ok(v) => {
                        let lines = v.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
                        STORE.with(|s| s.borrow_mut().push_game(lines));
                        show(&ui);
                    }
                    Err(e) => set_status(&ui, e.message, true),
                }
            });
        },
    );
}

/// Reads the launcher log's tail and replaces the store with it.
fn load_launcher(w: slint::Weak<AppWindow>, bridge: &Bridge, gen: u64) {
    let done_w = w.clone();
    bridge.spawn("get_log_tail", vec![json!(LAUNCHER_TAIL)], move |result| {
        vx_ui_core::upgrade_in_event_loop(done_w, move |ui| {
            if gen != current_gen() {
                return;
            }
            match result {
                Ok(v) => {
                    let lines: Vec<String> = v
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|l| l.as_str().map(str::to_string))
                        .collect();
                    if STORE.with(|s| s.borrow_mut().set_launcher(lines)) {
                        show(&ui);
                    }
                }
                Err(e) => set_status(&ui, e.message, true),
            }
        });
    });
}

/// Starts the view for the current source: the game console, or the launcher log.
fn load_source(ui: &AppWindow, bridge: &Bridge, gen: u64) {
    let g = ui.global::<LogViewerState>();
    if g.get_source().as_str() == "launcher" {
        load_launcher(ui.as_weak(), bridge, gen);
    } else {
        load_game(ui.as_weak(), bridge, g.get_instance_id().to_string(), gen);
    }
}

/// Shows the result of Export or Open folder: `ok_prefix` with the returned path, or the error.
fn finish_action(ui: &AppWindow, result: Result<Value, vx_ui_bridge::ApiError>, ok_prefix: &str) {
    match result {
        Ok(v) => {
            let path = v.as_str().unwrap_or_default();
            set_status(ui, format!("{ok_prefix} {path}"), false);
        }
        Err(e) => set_status(ui, e.message, true),
    }
}

/// Runs an action on the current source and reports it in the status line.
fn run_action(w: slint::Weak<AppWindow>, bridge: &Bridge, game: bool, export: bool) {
    let Some(ui) = w.upgrade() else { return };
    let g = ui.global::<LogViewerState>();
    let id = g.get_instance_id().to_string();
    let (method, args, ok_prefix) = match (game, export) {
        (true, true) => ("export_console", vec![json!(id)], "Saved to"),
        (true, false) => ("open_instance_folder", vec![json!(id)], "Opened"),
        (false, _) => ("open_folder", vec![json!("logs")], "Opened"),
    };
    let done_w = w.clone();
    bridge.spawn(method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(done_w, move |ui| finish_action(&ui, result, ok_prefix));
    });
}

/// Wires the log viewer to `LogViewerState`. Returns what must stay alive: the bridge subscriptions and the
/// launcher poll timer. Keep the returned value for as long as the window runs.
pub fn attach(ui: &AppWindow, bridge: &Bridge) -> Box<dyn std::any::Any> {
    let g = ui.global::<LogViewerState>();

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_open_game(move |id, name| {
        let Some(ui) = w.upgrade() else { return };
        let g = ui.global::<LogViewerState>();
        g.set_instance_id(id.clone());
        g.set_instance_name(name);
        g.set_source("game".into());
        g.set_game_state("".into());
        g.set_status("".into());
        g.set_status_error(false);
        g.set_filter("".into());
        g.set_follow(true);
        g.set_open(true);
        STORE.with(|s| s.borrow_mut().clear());
        let gen = bump();
        show(&ui);
        load_game(w.clone(), &b, id.to_string(), gen);
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_open_launcher(move || {
        let Some(ui) = w.upgrade() else { return };
        let g = ui.global::<LogViewerState>();
        g.set_source("launcher".into());
        g.set_open(true);
        let gen = bump();
        load_launcher(w.clone(), &b, gen);
        show(&ui);
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_set_source(move |s| {
        let Some(ui) = w.upgrade() else { return };
        ui.global::<LogViewerState>().set_source(s);
        STORE.with(|st| st.borrow_mut().clear());
        let gen = bump();
        show(&ui);
        load_source(&ui, &b, gen);
    });

    let w = ui.as_weak();
    g.on_filter_changed(move |t| {
        let Some(ui) = w.upgrade() else { return };
        ui.global::<LogViewerState>().set_filter(t);
        show(&ui);
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_refresh(move || {
        let Some(ui) = w.upgrade() else { return };
        load_source(&ui, &b, current_gen());
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_export(move || {
        let Some(ui) = w.upgrade() else { return };
        let game = ui.global::<LogViewerState>().get_source().as_str() != "launcher";
        run_action(w.clone(), &b, game, true);
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    g.on_open_folder(move || {
        let Some(ui) = w.upgrade() else { return };
        let game = ui.global::<LogViewerState>().get_source().as_str() != "launcher";
        run_action(w.clone(), &b, game, false);
    });

    let w = ui.as_weak();
    g.on_close(move || {
        let Some(ui) = w.upgrade() else { return };
        let g = ui.global::<LogViewerState>();
        g.set_open(false);
        STORE.with(|s| s.borrow_mut().clear());
        bump();
        g.set_lines(ModelRc::new(VecModel::from(Vec::<ConsoleLine>::new())));
        g.set_total_lines(0);
        g.set_status("".into());
    });

    // Game console lines arrive on the bus; take them on the UI thread, for the instance on show.
    let w = ui.as_weak();
    let console: Subscription = bridge.on("console", move |ev| {
        let id = ev["instance_id"].as_str().unwrap_or("").to_string();
        let lines: Vec<Value> = ev["lines"].as_array().cloned().unwrap_or_default();
        let w = w.clone();
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let g = ui.global::<LogViewerState>();
            let shown = g.get_open()
                && g.get_source().as_str() == "game"
                && g.get_instance_id().as_str() == id;
            if !shown {
                return;
            }
            STORE.with(|s| s.borrow_mut().push_game(&lines));
            show(&ui);
        });
    });

    let w = ui.as_weak();
    let game: Subscription = bridge.on("game", move |ev| {
        let id = ev["instance_id"].as_str().unwrap_or("").to_string();
        let state = ev["state"].as_str().unwrap_or("").to_string();
        let w = w.clone();
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let g = ui.global::<LogViewerState>();
            if g.get_instance_id().as_str() == id {
                // A new launch starts a new console session, so its seqs begin again at 1.
                if state == "launching" {
                    STORE.with(|s| s.borrow_mut().clear());
                    if g.get_open() && g.get_source().as_str() == "game" {
                        show(&ui);
                    }
                }
                g.set_game_state(state.into());
            }
        });
    });

    let (w, b) = (ui.as_weak(), bridge.clone());
    let timer = Timer::default();
    timer.start(
        TimerMode::Repeated,
        Duration::from_millis(LAUNCHER_POLL_MS),
        move || {
            let Some(ui) = w.upgrade() else { return };
            let g = ui.global::<LogViewerState>();
            if g.get_open() && g.get_source().as_str() == "launcher" {
                load_launcher(w.clone(), &b, current_gen());
            }
        },
    );

    Box::new((console, game, timer))
}
