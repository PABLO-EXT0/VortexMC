use crate::{Controller, HorizonViewModel};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AppWindow, HorizonBuild, HorizonDiskRow, HorizonInstance, HorizonState, Nav};

thread_local! {
    // Task subscriptions live on the UI thread until the task reports its end.
    static TASKS: RefCell<Vec<vx_core::events::Subscription>> = const { RefCell::new(Vec::new()) };
    // Re-reads the page while the dedicated server starts or stops; kept alive here.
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
            })
            .collect(),
    ));
    // Header subtitle: the build the instances use, with its Minecraft version when it is known.
    let subtitle = match vm.builds.iter().find(|b| b.in_use) {
        Some(b) if b.version == "—" || b.version.is_empty() => b.name.clone(),
        Some(b) => format!("{} · Minecraft {}", b.name, b.version),
        None if vm.builds.is_empty() => "No build installed yet".to_string(),
        None => "No build in use".to_string(),
    };
    s.set_subtitle(subtitle.into());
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
    s.set_server_label(vm.server.label.into());
    s.set_server_offline(vm.server.offline);
    s.set_server_can_start(vm.server.can_start);
    s.set_server_can_stop(vm.server.can_stop);
    s.set_server_configured(vm.server.configured);
    s.set_server_can_setup(vm.server.can_setup);
    s.set_server_can_console(vm.server.can_console);
    // keep reading while the server is between states, or while a start or stop request is still running
    s.set_server_polling(vm.server.transitional || s.get_server_busy());
    let error = match check {
        Some(Err(msg)) if vm.error.is_empty() => msg,
        _ => vm.error,
    };
    s.set_error_text(error.into());
    s.set_loading(false);
}

pub(crate) fn reload(ui: &AppWindow, c: &Controller) {
    ui.global::<HorizonState>().set_loading(true);
    c.refresh_in_event_loop(ui.as_weak(), |ui, result| match result {
        Ok(vm) => apply(&ui, vm),
        Err(e) => {
            let s = ui.global::<HorizonState>();
            s.set_loading(false);
            s.set_error_text(e.message.into());
        }
    });
}

/// After install or prepare returns a task, show busy until the task ends, then reload.
fn follow(ui: &AppWindow, c: &Controller, result: Result<serde_json::Value, ApiError>) {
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
    let c2 = c.clone();
    let sub = c.on_task_end(ui.as_weak(), id, move |ui: AppWindow| {
        // the build changed, so the last check is stale (BE-HZN-04)
        LAST_CHECK.with(|c| *c.borrow_mut() = None);
        ui.global::<HorizonState>().set_busy(false);
        reload(&ui, &c2);
    });
    TASKS.with(|t| t.borrow_mut().push(sub));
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
    let c2 = c.clone();
    let sub = c.on_task_end(ui.as_weak(), id, move |ui: AppWindow| {
        ui.global::<HorizonState>().set_server_busy(false);
        reload(&ui, &c2);
    });
    TASKS.with(|t| t.borrow_mut().push(sub));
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
    tick.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            if let Some(ui) = w.upgrade() {
                if ui.global::<HorizonState>().get_server_polling() {
                    cc.refresh_in_event_loop(ui.as_weak(), |ui, result| {
                        if let Ok(vm) = result {
                            apply(&ui, vm);
                        }
                    });
                }
            }
        },
    );
    SERVER_TICK.with(|t| *t.borrow_mut() = Some(tick));
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_retry_step(move || {
        if let Some(ui) = w.upgrade() {
            reload(&ui, &cc);
        }
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_check_update(move || {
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
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        cc.install(move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow(&ui, &ctl, result));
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
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_busy(true);
        }
        let (w, ctl) = (w.clone(), cc.clone());
        let done = move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| follow(&ui, &ctl, result));
        };
        if step < 2 {
            cc.install(done);
        } else {
            cc.prepare(None, done);
        }
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_remove_build(move |id| {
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
