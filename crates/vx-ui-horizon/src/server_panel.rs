//! Dedicated server setup sheet and console: wires the Horizon server dialogs to the bridge.
use crate::{Controller, ServerPanel};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, SharedString};
use std::cell::RefCell;
use vx_ui_core::model;
use vx_ui_slint::{AppWindow, HorizonState};

const EULA_URL: &str = "https://www.minecraft.net/en-us/eula";

thread_local! {
    // The server line as last applied, used to prefill the setup sheet.
    static LAST_PANEL: RefCell<ServerPanel> = RefCell::new(ServerPanel::default());
    // Re-reads the log while the console is open; dropping it stops the timer.
    static LOG_TIMER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

/// Keeps the server line from the latest page read, so the setup sheet opens with the saved values.
pub(crate) fn remember(panel: &ServerPanel) {
    LAST_PANEL.with(|p| *p.borrow_mut() = panel.clone());
}

/// Reads the last 200 log lines into the console. Skipped while another console call is running.
fn load_logs(w: &slint::Weak<AppWindow>, c: &Controller) {
    let Some(ui) = w.upgrade() else {
        return;
    };
    let s = ui.global::<HorizonState>();
    if s.get_server_console_busy() {
        return;
    }
    s.set_server_console_busy(true);
    let (w, c) = (w.clone(), c.clone());
    c.server_logs(move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<HorizonState>();
            s.set_server_console_busy(false);
            match result {
                Ok(value) => {
                    let lines: Vec<SharedString> = value
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(Into::into)
                        .collect();
                    s.set_server_log_lines(model(lines));
                    s.set_server_console_error("".into());
                }
                Err(e) => s.set_server_console_error(e.message.into()),
            }
        });
    });
}

fn start_log_timer(w: slint::Weak<AppWindow>, c: Controller) {
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(2),
        move || {
            if let Some(ui) = w.upgrade() {
                if ui.global::<HorizonState>().get_server_console_open() {
                    load_logs(&w, &c);
                }
            }
        },
    );
    LOG_TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

pub(crate) fn attach(ui: &AppWindow, c: &Controller) {
    let s = ui.global::<HorizonState>();

    let w = ui.as_weak();
    s.on_server_open_setup(move || {
        if let Some(ui) = w.upgrade() {
            let panel = LAST_PANEL.with(|p| p.borrow().clone());
            let s = ui.global::<HorizonState>();
            s.set_server_setup_world(panel.world.into());
            s.set_server_setup_port(panel.port.into());
            s.set_server_setup_offline(panel.configured && panel.offline);
            s.set_server_setup_eula(panel.configured);
            s.set_server_setup_error("".into());
            s.set_server_setup_busy(false);
            s.set_server_setup_open(true);
        }
    });

    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_submit_setup(move || {
        let Some(ui) = w.upgrade() else {
            return;
        };
        let s = ui.global::<HorizonState>();
        let world = s.get_server_setup_world().trim().to_string();
        let port = match s.get_server_setup_port().trim().parse::<u16>() {
            Ok(port) if port >= 1 => port,
            _ => {
                s.set_server_setup_error("The port is a number from 1 to 65535.".into());
                return;
            }
        };
        if world.is_empty() {
            s.set_server_setup_error("Name the world.".into());
            return;
        }
        s.set_server_setup_error("".into());
        s.set_server_setup_busy(true);
        let spec = json!({
            "eula": s.get_server_setup_eula(),
            "world": world,
            "port": port,
            "offline": s.get_server_setup_offline(),
        });
        let (w, ctl) = (w.clone(), cc.clone());
        cc.server_setup(spec, move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                let s = ui.global::<HorizonState>();
                s.set_server_setup_busy(false);
                match result {
                    Ok(_) => {
                        s.set_server_setup_open(false);
                        crate::page::reload(&ui, &ctl);
                    }
                    Err(e) => s.set_server_setup_error(e.message.into()),
                }
            });
        });
    });

    s.on_open_eula(move || {
        std::thread::spawn(|| {
            let _ = vx_core::osutil::open_url(EULA_URL);
        });
    });

    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_open_console(move || {
        if let Some(ui) = w.upgrade() {
            let s = ui.global::<HorizonState>();
            s.set_server_console_error("".into());
            s.set_server_console_open(true);
        }
        start_log_timer(w.clone(), cc.clone());
        load_logs(&w, &cc);
    });

    let w = ui.as_weak();
    s.on_server_close_console(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<HorizonState>().set_server_console_open(false);
        }
        LOG_TIMER.with(|t| t.borrow_mut().take());
    });

    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_refresh_logs(move || load_logs(&w, &cc));

    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_server_send_command(move |text| {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(ui) = w.upgrade() else {
            return;
        };
        let s = ui.global::<HorizonState>();
        if s.get_server_console_busy() {
            return;
        }
        s.set_server_console_busy(true);
        s.set_server_console_error("".into());
        let (w_done, ctl) = (w.clone(), cc.clone());
        cc.server_command(text.clone(), move |result| {
            vx_ui_core::upgrade_in_event_loop(w_done, move |ui| {
                let s = ui.global::<HorizonState>();
                s.set_server_console_busy(false);
                match result {
                    Ok(reply) => {
                        let mut lines: Vec<SharedString> =
                            s.get_server_log_lines().iter().collect();
                        lines.push(format!("> {text}").into());
                        if let Some(reply) = reply.as_str() {
                            lines.extend(
                                reply
                                    .lines()
                                    .filter(|line| !line.trim().is_empty())
                                    .map(Into::into),
                            );
                        }
                        s.set_server_log_lines(model(lines));
                        load_logs(&ui.as_weak(), &ctl);
                    }
                    Err(e) => s.set_server_console_error(e.message.into()),
                }
            });
        });
    });
}

/// Screenshot tour only: opens the setup sheet or the console over the Linux mockup fixture.
pub(crate) fn tour(ui: &AppWindow, state: &str) {
    let s = ui.global::<HorizonState>();
    match state {
        "server-setup" => {
            s.set_server_label("Not set up yet".into());
            s.set_server_can_start(false);
            s.set_server_can_stop(false);
            s.set_server_configured(false);
            s.set_server_can_setup(true);
            s.set_server_setup_world("world".into());
            s.set_server_setup_port("25565".into());
            s.set_server_setup_offline(false);
            s.set_server_setup_eula(false);
            s.set_server_setup_error("".into());
            s.set_server_setup_busy(false);
            s.set_server_setup_open(true);
        }
        "server-console" => {
            s.set_server_label("Running".into());
            s.set_server_can_start(false);
            s.set_server_can_stop(true);
            s.set_server_configured(true);
            s.set_server_can_console(true);
            s.set_server_log_lines(model(
                [
                    "[12:00:01] [Server thread/INFO]: Starting minecraft server version 1.21.4",
                    "[12:00:02] [Server thread/INFO]: Loading properties",
                    "[12:00:02] [Server thread/INFO]: Default game type: SURVIVAL",
                    "[12:00:03] [Server thread/INFO]: Preparing level \"world\"",
                    "[12:00:07] [Server thread/INFO]: Preparing spawn area: 0%",
                    "[12:00:09] [Server thread/INFO]: Preparing spawn area: 84%",
                    "[12:00:10] [Server thread/INFO]: Done (3.2s)! For help, type \"help\"",
                    "[12:01:44] [Server thread/INFO]: Steve joined the game",
                    "[12:01:44] [Server thread/INFO]: Steve[/127.0.0.1:52114] logged in with entity id 88 at (0.5, 64.0, 0.5)",
                    "[12:03:10] [Server thread/INFO]: <Steve> hello from the console",
                    "[12:05:31] [Server thread/INFO]: There are 1 of a max of 20 players online: Steve",
                    "[12:05:31] [Server thread/INFO]: Saving the game (this may take a moment!)",
                ]
                .into_iter()
                .map(SharedString::from)
                .collect(),
            ));
            s.set_server_console_error("".into());
            s.set_server_console_busy(false);
            s.set_server_console_open(true);
        }
        _ => {}
    }
}
