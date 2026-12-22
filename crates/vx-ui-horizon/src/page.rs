use crate::{Controller, HorizonViewModel, ServerPanel};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AppWindow, HorizonBuild, HorizonDiskRow, HorizonInstance, HorizonState, Nav};

/// Most build output lines the live log keeps; older ones drop off the top.
const MAX_LOG_LINES: usize = 40;

thread_local! {
    // Task watchers by task id, kept on the UI thread until the task reports its end (BE-HZN-09).
    static TASKS: RefCell<HashMap<String, vx_core::events::Subscription>> = RefCell::new(HashMap::new());
    // Re-reads the server line while the dedicated server starts or stops; kept alive here.
    static SERVER_TICK: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
    // Outcome of the last "Check for new build" (BE-HZN-04): Ok(Some(title)) = a newer build,
    // Ok(None) = nothing new, Err = the check failed. Kept so the reload that follows does not overwrite it.
    static LAST_CHECK: RefCell<Option<Result<Option<String>, String>>> = const { RefCell::new(None) };
}

fn apply(ui: &AppWindow, vm: HorizonViewModel) {
    let s = ui.global::<HorizonState>();
    crate::server_panel::remember(&vm.server);
    let rows: Vec<HorizonInstance> = vm
        .instances
        .iter()
        .map(|r| {
            let cover = Controller::load_cover_image(&r.cover_path);
            HorizonInstance {
                id: r.id.clone().into(),
                name: r.name.clone().into(),
                version: r.version.clone().into(),
                build: r.build.clone().into(),
                ready: r.ready,
                build_id: r.build_id.clone().into(),
                build_title: r.build_title.clone().into(),
                native: r.native,
                has_cover: cover.is_some(),
                cover: cover.unwrap_or_default(),
            }
        })
        .collect();
    if let Some(first) = rows.first() {
        s.set_instance_name(first.name.clone());
        s.set_instance_version(first.version.clone());
        s.set_instance_build(first.build.clone());
        s.set_instance_state(if first.ready { "Ready" } else { "Not prepared" }.into());
        s.set_instance_cover(first.cover.clone());
        s.set_has_instance_cover(first.has_cover);
    }
    s.set_extra_instances(rows.len().saturating_sub(1) as i32);
    s.set_instances(model(rows));
    s.set_builds(model(
        vm.builds
            .iter()
            .map(|b| HorizonBuild {
                id: b.id.clone().into(),
                name: b.name.clone().into(),
                version: b.version.clone().into(),
                in_use: b.in_use,
                size: b.size.clone().into(),
                used_by: b.used_by.clone().into(),
                prepared: b.prepared,
            })
            .collect(),
    ));
    // Header subtitle and the base build the steps name: the first instance's build, else the newest.
    let base = crate::view_model::base_build(&vm);
    let subtitle = match base {
        Some(b) if b.version == "—" || b.version.is_empty() => b.name.clone(),
        Some(b) => format!("{} · Minecraft {}", b.name, b.version),
        None if vm.builds.is_empty() => "No build installed yet".to_string(),
        None => "No build in use".to_string(),
    };
    let base_title = base.map(|b| b.name.clone()).unwrap_or_default();
    let base_version = base
        .map(|b| b.version.clone())
        .filter(|v| v != "—")
        .unwrap_or_default();
    s.set_subtitle(subtitle.into());
    s.set_base_build_title(base_title.into());
    s.set_base_build_version(base_version.into());
    s.set_disk_used_fraction(vm.disk_used_fraction);
    s.set_disk_rows(model(
        vm.disk
            .iter()
            .map(|d| HorizonDiskRow {
                label: d.label.clone().into(),
                value: d.value.clone().into(),
            })
            .collect(),
    ));
    let check = LAST_CHECK.with(|c| c.borrow().clone());
    match &check {
        Some(Ok(Some(title))) => {
            s.set_update_label(format!("Install {title}").into());
            s.set_update_available(true);
        }
        _ => {
            s.set_update_label(vm.update_label.into());
            s.set_update_available(vm.update_available);
        }
    }
    s.set_player_done(vm.setup[0].complete);
    s.set_tools_done(vm.setup[1].complete);
    s.set_prepared_done(vm.setup[2].complete);
    s.set_played_done(vm.setup[3].complete);
    s.set_current_step(
        vm.setup
            .iter()
            .position(|x| x.current)
            .map_or(0, |i| i as i32),
    );
    apply_server(ui, vm.server);
    let error = match check {
        Some(Err(msg)) if vm.error.is_empty() => msg,
        _ => vm.error,
    };
    s.set_error_text(error.into());
    s.set_loading(false);
}

/// Shows the dedicated server's line. Polling continues while the server is between states or a start or stop
/// request is still running.
fn apply_server(ui: &AppWindow, server: ServerPanel) {
    let s = ui.global::<HorizonState>();
    s.set_server_label(server.label.into());
    s.set_server_port(server.port.into());
    s.set_server_world(server.world.into());
    s.set_server_offline(server.offline);
    s.set_server_address(server.address.into());
    s.set_server_can_start(server.can_start);
    s.set_server_can_stop(server.can_stop);
    s.set_server_configured(server.configured);
    s.set_server_can_setup(server.can_setup);
    s.set_server_can_console(server.can_console);
    s.set_server_polling(server.transitional || s.get_server_busy());
}

/// Server ticks are 2 s apart. While the server is running, only every fifth tick (10 s) re-reads it, so a crash
/// shows up without a manual reload (BE-HZN-08).
const RUNNING_TICKS: u32 = 5;

/// Whether a tick should re-read the server: every tick while it is between states, and slowly while it runs.
fn tick_due(polling: bool, running: bool, tick: u32) -> bool {
    polling || (running && tick.is_multiple_of(RUNNING_TICKS))
}

/// Clears the in-flight flag when dropped, so a refresh that never answers (for example a failed spawn) does not
/// block the next one.
struct InFlight(Arc<AtomicBool>);

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn reload(ui: &AppWindow, c: &Controller) {
    reload_then(ui, c, |_| {});
}

/// Reloads the page, then runs `after` on the UI thread once the fresh state is applied (so what it sets stays).
fn reload_then(ui: &AppWindow, c: &Controller, after: impl FnOnce(&AppWindow) + Send + 'static) {
    ui.global::<HorizonState>().set_loading(true);
    c.refresh_in_event_loop(ui.as_weak(), move |ui, result| match result {
        Ok(vm) => {
            apply(&ui, vm);
            after(&ui);
        }
        Err(e) => {
            let s = ui.global::<HorizonState>();
            s.set_loading(false);
            s.set_error_text(e.message.into());
        }
    });
}

/// After install or prepare returns a task, show busy until the task ends, then reload. A `notice` is shown once the
/// task is done (not when it fails); a failed task's error is shown after the reload.
fn follow(
    ui: &AppWindow,
    c: &Controller,
    result: Result<serde_json::Value, ApiError>,
    notice: Option<String>,
) {
    let s = ui.global::<HorizonState>();
    let task = match result {
        Ok(v) => v["id"].as_str().map(str::to_owned),
        Err(e) => {
            s.set_busy(false);
            s.set_error_text(e.message.into());
            return;
        }
    };
    let Some(id) = task else {
        s.set_busy(false);
        reload(ui, c);
        return;
    };
    start_log(ui);
    // Live output: the task's messages and progress, into the log and the running step.
    let log_key = format!("{id}#log");
    let log = c.on_task_in_event_loop(ui.as_weak(), id.clone(), apply_task_event);
    keep_task(log_key.clone(), log);
    let (c2, key) = (c.clone(), id.clone());
    // The end is judged here, not by a separate subscription: a task that ended before one existed still gets its
    // notice (done) or error (failed) shown.
    let sub = c.on_task_end(
        ui.as_weak(),
        id.clone(),
        move |ui: AppWindow, done: bool, error: String| {
            drop_task(&key);
            drop_task(&log_key);
            // the build changed, so the last check is stale (BE-HZN-04)
            LAST_CHECK.with(|c| *c.borrow_mut() = None);
            ui.global::<HorizonState>().set_busy(false);
            let note = notice.clone().filter(|_| done);
            if let Some(text) = &note {
                ui.global::<HorizonState>().set_notice(text.clone().into());
            }
            reload_then(&ui, &c2, move |ui| {
                if !done && !error.is_empty() {
                    ui.global::<HorizonState>().set_error_text(error.into());
                }
            });
        },
    );
    keep_task(id, sub);
}

/// The first instance's build, which setup and the bar prepare ("" or no instance means none).
fn first_build_id(ui: &AppWindow) -> Option<String> {
    ui.global::<HorizonState>()
        .get_instances()
        .row_data(0)
        .map(|row| row.build_id.to_string())
        .filter(|id| !id.is_empty())
}

/// The note after a Native instance's build changes: its mods have to be built again before it plays the build.
fn native_notice(ui: &AppWindow, id: &str) -> Option<String> {
    let row = ui
        .global::<HorizonState>()
        .get_instances()
        .iter()
        .find(|r| r.id == id)?;
    row.native.then(|| {
        format!(
            "{} will use this build after you build its mods again. Open the instance, then Mods, then Build mods.",
            row.name
        )
    })
}

/// The note under the builds clears on the user's next action.
fn clear_notice(w: &slint::Weak<AppWindow>) {
    if let Some(ui) = w.upgrade() {
        ui.global::<HorizonState>().set_notice("".into());
    }
}

/// Clears the live log for a task that is starting, then shows its progress and messages as they arrive.
fn start_log(ui: &AppWindow) {
    let s = ui.global::<HorizonState>();
    s.set_build_log(model(Vec::new()));
    s.set_build_progress(-1.0);
    s.set_build_message("".into());
}

/// One update from a build task: its progress (-1 when it reports none) and its newest message, added to the log.
fn apply_task_event(ui: AppWindow, event: serde_json::Value) {
    let s = ui.global::<HorizonState>();
    let progress = event["progress"]
        .as_f64()
        .map_or(-1.0, |p| p.clamp(0.0, 1.0) as f32);
    s.set_build_progress(progress);
    let message = event["message"].as_str().unwrap_or("").trim().to_owned();
    if message.is_empty() {
        return;
    }
    s.set_build_message(message.clone().into());
    let lines: Vec<String> = s.get_build_log().iter().map(|l| l.to_string()).collect();
    let lines = with_log_line(lines, &message);
    s.set_build_log(model(lines.into_iter().map(Into::into).collect()));
}

/// Appends a line unless it repeats the last one, and keeps only the newest `MAX_LOG_LINES`.
fn with_log_line(mut lines: Vec<String>, message: &str) -> Vec<String> {
    if lines.last().map(String::as_str) != Some(message) {
        lines.push(message.to_owned());
    }
    let excess = lines.len().saturating_sub(MAX_LOG_LINES);
    lines.drain(..excess);
    lines
}

/// After a dedicated server start or stop returns a task, show it as busy until the task ends, then reload.
fn follow_server(ui: &AppWindow, c: &Controller, result: Result<serde_json::Value, ApiError>) {
    let s = ui.global::<HorizonState>();
    let task = match result {
        Ok(v) => v["id"].as_str().map(str::to_owned),
        Err(e) => {
            s.set_server_busy(false);
            s.set_error_text(e.message.into());
            return;
        }
    };
    let Some(id) = task else {
        s.set_server_busy(false);
        reload(ui, c);
        return;
    };
    let (c2, key) = (c.clone(), id.clone());
    let sub = c.on_task_end(
        ui.as_weak(),
        id.clone(),
        move |ui: AppWindow, _done, _error| {
            drop_task(&key);
            ui.global::<HorizonState>().set_server_busy(false);
            reload(&ui, &c2);
        },
    );
    keep_task(id, sub);
}

/// Keeps a task watcher alive until the task ends (BE-HZN-09).
fn keep_task(id: String, sub: vx_core::events::Subscription) {
    let old = TASKS.with(|t| t.borrow_mut().insert(id, sub));
    if let Some(old) = old {
        old.unsubscribe();
    }
}

/// Stops and forgets a finished task's watcher. Runs on the event loop, never inside a bus dispatch.
fn drop_task(id: &str) {
    let sub = TASKS.with(|t| t.borrow_mut().remove(id));
    if let Some(sub) = sub {
        sub.unsubscribe();
    }
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let c = Controller::new(bridge.clone());
    crate::server_panel::attach(ui, &c);
    let s = ui.global::<HorizonState>();
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_start(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_server_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        cc.server_start(move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow_server(&ui, &ctl, result));
        });
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_stop(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_server_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        cc.server_stop(move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow_server(&ui, &ctl, result));
        });
    });
    // Silent re-read (no loading state) while the server is between states.
    let tick = slint::Timer::default();
    let (w, cc) = (ui.as_weak(), c.clone());
    let in_flight = Arc::new(AtomicBool::new(false));
    let mut beats = 0u32;
    tick.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            beats = beats.wrapping_add(1);
            let Some(ui) = w.upgrade() else { return };
            let s = ui.global::<HorizonState>();
            if !tick_due(s.get_server_polling(), s.get_server_can_stop(), beats) {
                return;
            }
            // one read at a time: a slow read must not pile up the next one (BE-HZN-08)
            if in_flight.swap(true, Ordering::SeqCst) {
                return;
            }
            let guard = InFlight(in_flight.clone());
            let w = w.clone();
            cc.refresh_server(move |result| {
                let _guard = guard;
                if let Ok(server) = result {
                    vx_ui_core::upgrade_in_event_loop(w, move |ui| apply_server(&ui, server));
                }
            });
        },
    );
    SERVER_TICK.with(|t| *t.borrow_mut() = Some(tick));
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_retry_step(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_notice("".into());
            reload(&ui, &cc);
        }
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_check_update(move || {
        clear_notice(&w);
        let (w, ctl) = (w.clone(), cc.clone());
        cc.check_update(move |result| {
            let outcome = match result {
                Ok(v) if v["installed"] == false => Ok(v["title"].as_str().map(str::to_owned)),
                Ok(_) => Ok(None),
                Err(e) => Err(e.message),
            };
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                LAST_CHECK.with(|c| *c.borrow_mut() = Some(outcome));
                reload(&ui, &ctl);
            });
        });
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_install_update(move || {
        clear_notice(&w);
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        cc.install(move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow(&ui, &ctl, result, None));
        });
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_setup_step(move |step| {
        // Step 0 (player) opens Accounts; step 1 installs the tools; step 2 prepares the build;
        // step 3 (Play) opens the first Horizon instance (BE-HZN-05).
        if step == 0 {
            if let Some(ui) = w.upgrade() {
                ui.global::<Nav>().invoke_go("accounts".into());
            }
            return;
        }
        if step == 3 {
            if let Some(ui) = w.upgrade() {
                let first = ui.global::<HorizonState>().get_instances().row_data(0);
                if let Some(row) = first {
                    ui.global::<Nav>()
                        .invoke_open_instance(row.id, "overview".into());
                }
            }
            return;
        }
        if !(1..=2).contains(&step) {
            return;
        }
        clear_notice(&w);
        // Step 2 prepares the first instance's build; with no instance, the newest one.
        let build = w.upgrade().and_then(|ui| first_build_id(&ui));
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        let done = move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow(&ui, &ctl, result, None));
        };
        if step < 2 {
            cc.install(done);
        } else {
            cc.prepare(build, done);
        }
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    // Use: the instance runs this build (horizon_use_build prepares it as a task).
    s.on_use_build(move |instance, build| {
        let mut notice = None;
        if let Some(ui) = w.upgrade() {
            clear_notice(&w);
            ui.global::<HorizonState>().set_busy(true);
            notice = native_notice(&ui, instance.as_str());
        }
        let (w, ctl) = (w.clone(), cc.clone());
        cc.use_build(instance.to_string(), build.to_string(), move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow(&ui, &ctl, result, notice));
        });
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_remove_build(move |id| {
        clear_notice(&w);
        let (w, ctl) = (w.clone(), cc.clone());
        cc.remove_build(id.to_string(), move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
                Ok(_) => reload(&ui, &ctl),
                Err(e) => ui.global::<HorizonState>().set_error_text(e.message.into()),
            });
        });
    });
    let w = ui.as_weak();
    s.on_open_instance(move |id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<Nav>()
                .invoke_open_instance(id, "overview".into());
        }
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    routes.add(move |route| {
        if route == "horizon" {
            if let Some(ui) = w.upgrade() {
                match tour::state_for(&ui, route) {
                    // Screenshot tour only: the Linux mockup fixture stands in for the bridge.
                    Some(state) => {
                        // The server sheets open over the Linux mockup, scrolled to the server card.
                        let server_tour =
                            matches!(state.as_str(), "server-setup" | "server-console");
                        let name =
                            if state == "25-horizon" || state == "scrolled-bottom" || server_tour {
                                "mockup-linux"
                            } else {
                                state.as_str()
                            };
                        if let Some(vm) = crate::screenshot_fixture(name) {
                            apply(&ui, vm);
                        }
                        // Horizon@scrolled-bottom: scroll the page to its end so the server card is in view.
                        ui.global::<HorizonState>()
                            .set_scroll_to_end(state == "scrolled-bottom" || server_tour);
                        if server_tour {
                            crate::server_panel::tour(&ui, &state);
                        }
                    }
                    None => reload(&ui, &cc),
                }
            }
        }
    });
    reload(ui, &c);
}

#[cfg(test)]
mod tests {
    use super::{tick_due, with_log_line, MAX_LOG_LINES};

    #[test]
    fn a_running_server_is_read_every_fifth_tick_and_a_transition_every_tick() {
        assert!(tick_due(true, false, 1));
        assert!(tick_due(true, true, 7));
        assert!(!tick_due(false, false, 5));
        assert!(!tick_due(false, true, 4));
        assert!(tick_due(false, true, 5));
        assert!(tick_due(false, true, 10));
    }

    #[test]
    fn the_log_skips_a_repeated_line_and_keeps_only_the_newest() {
        let lines = with_log_line(vec!["a".into()], "a");
        assert_eq!(lines, vec!["a".to_string()]);
        let lines = with_log_line(lines, "b");
        assert_eq!(lines, vec!["a".to_string(), "b".to_string()]);
        let full: Vec<String> = (0..MAX_LOG_LINES).map(|n| n.to_string()).collect();
        let lines = with_log_line(full, "new");
        assert_eq!(lines.len(), MAX_LOG_LINES);
        assert_eq!(lines.last().map(String::as_str), Some("new"));
        assert_eq!(lines.first().map(String::as_str), Some("1"));
    }
}
