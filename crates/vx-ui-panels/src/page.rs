use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_core::upgrade_in_event_loop as on_ui;
use vx_ui_slint::{
    AppWindow, Chrome, Nav, PanelAccount, PanelInstance, PanelLiveDownload, PanelNotification,
    PanelStoppedGroup, PanelsState, SettingsState,
};

thread_local! {
    /// The action of each notification row on screen, by row id, so a click can run it.
    static NOTIFICATION_ACTIONS: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
}

/// Runs what a notification is about: opens the instance (diagnostics for a crash or a repair), the Updates section,
/// or Storage for a trashed world. A "Keep newest" action has its own button, so a click here does nothing for it.
pub fn open_notification(ui: &AppWindow, action: &Value) {
    let Some(intent) = crate::notification_intent(action) else {
        return;
    };
    let nav = ui.global::<Nav>();
    let open = |id: &str, tab: &str| {
        if !id.is_empty() {
            nav.invoke_open_instance(id.into(), tab.into());
        }
    };
    let settings = |section: &str| {
        nav.invoke_go("settings".into());
        ui.global::<SettingsState>().set_section(section.into());
    };
    match intent {
        crate::NotificationIntent::Analyze(id) | crate::NotificationIntent::Repair(id) => {
            open(&id, "diagnostics")
        }
        crate::NotificationIntent::OpenInstance(id) => open(&id, "overview"),
        crate::NotificationIntent::ViewUpdate => settings("Updates"),
        crate::NotificationIntent::OpenWorldTrash => settings("Storage"),
        crate::NotificationIntent::KeepNewest(_) => return,
    }
    nav.set_active_panel("".into());
}

/// Brings the model a property already holds up to date with `rows`, row by row: only changed rows are written,
/// extra rows are pushed, surplus rows removed. Returns `None` when the existing `VecModel` was updated in place
/// (so the property is not set again), or a new model on the first load, when there is no `VecModel` yet.
fn sync_rows<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    rows: Vec<T>,
) -> Option<ModelRc<T>> {
    let Some(vm) = current.as_any().downcast_ref::<VecModel<T>>() else {
        return Some(model(rows));
    };
    let old = vm.row_count();
    for (i, row) in rows.iter().enumerate().take(old) {
        if vm.row_data(i).as_ref() != Some(row) {
            vm.set_row_data(i, row.clone());
        }
    }
    for i in (rows.len()..old).rev() {
        vm.remove(i);
    }
    rows.into_iter().skip(old).for_each(|row| vm.push(row));
    None
}

fn fail(ui: &AppWindow, message: String) {
    let s = ui.global::<PanelsState>();
    s.set_loading(false);
    s.set_error_message(message.into());
}

fn show_notifications(ui: &AppWindow, v: crate::NotificationsView) {
    let s = ui.global::<PanelsState>();
    s.set_unread_count(v.unread as i32);
    ui.global::<Chrome>().set_has_unread(v.unread > 0);
    let actions = v
        .rows
        .iter()
        .map(|r| (r.id.clone(), r.action.clone()))
        .collect();
    NOTIFICATION_ACTIONS.with(|m| *m.borrow_mut() = actions);
    let rows = v
        .rows
        .into_iter()
        .map(|r| PanelNotification {
            id: r.id.into(),
            title: r.title.into(),
            when: r.when.into(),
            icon: r.icon.into(),
            tone: r.tone.into(),
            body: r.body.into(),
            unread: r.unread,
            action_label: r.action_label.into(),
            instance_id: r.instance_id.into(),
        })
        .collect();
    if let Some(m) = sync_rows(s.get_notifications(), rows) {
        s.set_notifications(m);
    }
    s.set_loading(false);
}

/// Same transfers as on screen: update the rows in place so each progress bar glides to its new value.
/// A different set of transfers replaces the model.
fn set_live_rows(s: &PanelsState, rows: Vec<PanelLiveDownload>) {
    let current = s.get_live_downloads();
    let same = current.row_count() == rows.len()
        && rows
            .iter()
            .enumerate()
            .all(|(i, r)| current.row_data(i).is_some_and(|c| c.id == r.id));
    if same {
        for (i, r) in rows.into_iter().enumerate() {
            if current.row_data(i).as_ref() != Some(&r) {
                current.set_row_data(i, r);
            }
        }
    } else {
        s.set_live_downloads(model(rows));
    }
}

fn show_downloads(ui: &AppWindow, v: crate::DownloadsView) {
    let s = ui.global::<PanelsState>();
    s.set_any_resumable(v.resumable > 0);
    s.set_failed_count(v.failed_count as i32);
    let rows: Vec<PanelLiveDownload> = v
        .live
        .into_iter()
        .map(|r| PanelLiveDownload {
            id: r.id.into(),
            title: r.title.into(),
            detail: r.detail.into(),
            percent: r
                .percent
                .map(|p| format!("{p}%"))
                .unwrap_or_default()
                .into(),
            fraction: r.fraction,
        })
        .collect();
    set_live_rows(&s, rows);
    let stopped = v
        .stopped
        .into_iter()
        .map(|g| PanelStoppedGroup {
            group: g.group.into(),
            title: g.title.into(),
            message: g.message.into(),
            resumable: g.resumable,
            failed_count: g.failed_count as i32,
            failed_text: g.failed_text.into(),
        })
        .collect();
    if let Some(m) = sync_rows(s.get_stopped_groups(), stopped) {
        s.set_stopped_groups(m);
    }
    s.set_loading(false);
}

/// Screenshot tour only: when the open shot names a panel fixture, it stands in for the bridge.
/// Returns false when no fixture is set, so the caller asks the bridge as usual.
fn tour_panel(ui: &AppWindow, show: impl FnOnce(&AppWindow, &crate::Fixture)) -> bool {
    let state = ui.get_screenshot_state();
    let fixture = (!state.is_empty())
        .then(|| crate::screenshot_fixture(state.as_str()))
        .flatten();
    let Some(f) = fixture else {
        return false;
    };
    if f.loading {
        ui.global::<PanelsState>().set_loading(true);
    } else if !f.error.is_empty() {
        fail(ui, f.error.clone());
    } else {
        show(ui, &f);
    }
    true
}

/// "Keep newest" on a duplicate-mod notification: removes the older copies, then marks the notification
/// read by dismissing it, and shows the bridge's message under the list. A failure (such as "Stop the game
/// first") is shown the same way and leaves the notification in place.
fn keep_newest(ui: &AppWindow, c: &crate::PanelController, id: String, instance_id: String) {
    let w = ui.as_weak();
    let c2 = c.clone();
    c.keep_newest_mods(&instance_id, move |result| {
        let (notice, done) = match result {
            Ok(v) => (crate::keep_newest_notice(&v), true),
            Err(e) => (e.message, false),
        };
        on_ui(w, move |ui| {
            ui.global::<PanelsState>()
                .set_notification_notice(notice.into());
            if !done {
                return;
            }
            let (w2, c3) = (ui.as_weak(), c2.clone());
            c2.dismiss_notification(&id, move |_| {
                on_ui(w2, move |ui| load_notifications(&ui, &c3));
            });
        });
    });
}

fn load_notifications(ui: &AppWindow, c: &crate::PanelController) {
    if tour_panel(ui, |ui, f| {
        show_notifications(ui, crate::notifications_view_at(&f.notifications, f.now));
    }) {
        return;
    }
    let w = ui.as_weak();
    c.load_notifications(move |result| {
        on_ui(w, move |ui| match result {
            Ok(v) => show_notifications(&ui, v),
            Err(e) => fail(&ui, e.message),
        });
    });
}

fn load_downloads(ui: &AppWindow, c: &crate::PanelController) {
    if tour_panel(ui, |ui, f| {
        show_downloads(ui, crate::downloads_view(&f.live_downloads, &f.downloads));
    }) {
        return;
    }
    let w = ui.as_weak();
    c.load_downloads(move |result| {
        on_ui(w, move |ui| match result {
            Ok(v) => show_downloads(&ui, v),
            Err(e) => fail(&ui, e.message),
        });
    });
}

/// The head a row shows before its skin arrives: the tour's fixture head, else the default face.
fn placeholder_head(name: &str) -> slint::Image {
    let pixels = if vx_ui_skin::tour::enabled() {
        vx_ui_skin::head::fixture_head_pixels(name, crate::ACCOUNT_HEAD_PX)
    } else {
        None
    };
    slint::Image::from_rgba8(
        pixels.unwrap_or_else(|| vx_ui_skin::head::default_face_pixels(crate::ACCOUNT_HEAD_PX)),
    )
}

/// The head an account row already shows, so a reload of the list does not blank the heads.
fn shown_head(current: &ModelRc<PanelAccount>, id: &str) -> Option<slint::Image> {
    (0..current.row_count())
        .filter_map(|i| current.row_data(i))
        .find(|row| row.id.as_str() == id)
        .map(|row| row.avatar)
}

/// Puts a loaded head on the account row with this id. A row that has gone from the list is skipped.
fn set_account_head(ui: &AppWindow, id: &str, avatar: slint::Image) {
    let model = ui.global::<PanelsState>().get_accounts();
    let Some(vm) = model.as_any().downcast_ref::<VecModel<PanelAccount>>() else {
        return;
    };
    if let Some(i) =
        (0..vm.row_count()).find(|&i| vm.row_data(i).is_some_and(|row| row.id.as_str() == id))
    {
        if let Some(mut row) = vm.row_data(i) {
            row.avatar = avatar;
            vm.set_row_data(i, row);
        }
    }
}

fn show_accounts(ui: &AppWindow, v: &crate::AccountsView) {
    let s = ui.global::<PanelsState>();
    let current = s.get_accounts();
    let rows: Vec<PanelAccount> = v
        .rows
        .iter()
        .map(|a| PanelAccount {
            id: a.id.clone().into(),
            label: crate::account_label(&a.name, &a.kind).into(),
            active: a.active,
            avatar: shown_head(&current, &a.id).unwrap_or_else(|| placeholder_head(&a.name)),
        })
        .collect();
    if let Some(m) = sync_rows(current, rows) {
        s.set_accounts(m);
    }
    s.set_loading(false);
}

fn load_accounts(ui: &AppWindow, c: &crate::PanelController) {
    if tour_panel(ui, |ui, f| {
        show_accounts(ui, &crate::accounts_view(&f.accounts))
    }) {
        return;
    }
    let w = ui.as_weak();
    let heads = c.clone();
    c.load_accounts(move |result| {
        on_ui(w, move |ui| match result {
            Ok(v) => {
                show_accounts(&ui, &v);
                // Each account's own skin head arrives after the list, and lands on its row by id.
                if vx_ui_skin::tour::enabled() {
                    return;
                }
                for a in &v.rows {
                    let (id, w) = (a.id.clone(), ui.as_weak());
                    heads.load_account_head(&a.id, move |pixels| {
                        let Some(pixels) = pixels else { return };
                        on_ui(w, move |ui| {
                            let avatar = slint::Image::from_rgba8(pixels);
                            set_account_head(&ui, &id, avatar);
                        });
                    });
                }
            }
            Err(e) => fail(&ui, e.message),
        });
    });
}

fn load_instances(ui: &AppWindow, c: &crate::PanelController) {
    let w = ui.as_weak();
    c.load_instances(move |result| {
        on_ui(w, move |ui| match result {
            Ok(rows) => {
                let s = ui.global::<PanelsState>();
                let rows = rows
                    .into_iter()
                    .map(|r| PanelInstance {
                        id: r.id.into(),
                        name: r.name.into(),
                    })
                    .collect();
                if let Some(m) = sync_rows(s.get_instances(), rows) {
                    s.set_instances(m);
                }
                s.set_loading(false);
            }
            Err(e) => fail(&ui, e.message),
        });
    });
}

fn check_updates(ui: &AppWindow, c: &crate::PanelController) {
    let s = ui.global::<PanelsState>();
    s.set_checking_updates(true);
    let w = ui.as_weak();
    c.check_for_updates(move |result| {
        on_ui(w, move |ui| {
            let s = ui.global::<PanelsState>();
            s.set_checking_updates(false);
            // The refresh panel opens with loading set; clearing it here lets the menu and button show.
            s.set_loading(false);
            match result {
                Ok(v) => s.set_update_status(crate::update_status(&v).into()),
                Err(e) => s.set_update_status(e.message.into()),
            }
        });
    });
}

fn load_panel(ui: &AppWindow, c: &crate::PanelController, name: &str) {
    ui.global::<PanelsState>().set_error_message("".into());
    match name {
        "downloads" => load_downloads(ui, c),
        "notifications" => load_notifications(ui, c),
        "account" => load_accounts(ui, c),
        "instances" => load_instances(ui, c),
        "refresh" => check_updates(ui, c),
        _ => {}
    }
}

/// Runs a controller action, then reloads the named panel. Failures show in the panel.
fn act(
    ui: &AppWindow,
    c: &crate::PanelController,
    panel: &'static str,
    start: impl FnOnce(&crate::PanelController, Box<dyn FnOnce(Result<(), String>) + Send>),
) {
    let (w, c2) = (ui.as_weak(), c.clone());
    start(
        c,
        Box::new(move |result| {
            on_ui(w, move |ui| match result {
                Ok(()) => load_panel(&ui, &c2, panel),
                Err(e) => fail(&ui, e),
            });
        }),
    );
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) -> Rc<slint::Timer> {
    let c = crate::PanelController::new(bridge.clone());
    let s = ui.global::<PanelsState>();

    // Live transfers change every second, so keep the open Downloads panel current.
    // The poll runs only while that panel is open, so an idle launcher does not wake up for it.
    let timer = Rc::new(slint::Timer::default());
    let (w, cc, tt) = (ui.as_weak(), c.clone(), Rc::downgrade(&timer));
    ui.global::<Nav>().on_panel_opened(move |name| {
        if let Some(ui) = w.upgrade() {
            ui.global::<PanelsState>().set_loading(true);
            if name == "notifications" {
                // A notice from an earlier "Keep newest" does not belong to a fresh look at the list.
                ui.global::<PanelsState>()
                    .set_notification_notice("".into());
            }
            load_panel(&ui, &cc, name.as_str());
        }
        if let (Some(t), true) = (tt.upgrade(), name == "downloads") {
            let (w, cc, stop) = (w.clone(), cc.clone(), tt.clone());
            t.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_secs(2),
                move || match w.upgrade() {
                    Some(ui) if ui.global::<Nav>().get_active_panel() == "downloads" => {
                        load_downloads(&ui, &cc);
                    }
                    _ => {
                        if let Some(t) = stop.upgrade() {
                            t.stop();
                        }
                    }
                },
            );
        }
    });
    // The bell dot comes from the notification list, so refresh it whenever the page changes.
    let (w, cc) = (ui.as_weak(), c.clone());
    routes.add(move |_| {
        if let Some(ui) = w.upgrade() {
            load_notifications(&ui, &cc);
        }
    });

    macro_rules! action {
        ($on:ident, $panel:expr, |$ctl:ident, $done:ident $(, $arg:ident)*| $call:expr) => {{
            let (w, cc) = (ui.as_weak(), c.clone());
            s.$on(move |$($arg),*| {
                if let Some(ui) = w.upgrade() {
                    act(&ui, &cc, $panel, |$ctl, $done| $call);
                }
            });
        }};
    }
    action!(on_pause_all_downloads, "downloads", |ctl, done| ctl
        .pause_all_downloads(move |r| done(
            r.map(|_| ()).map_err(|e| e.message)
        )));
    action!(on_resume_all_downloads, "downloads", |ctl, done| ctl
        .resume_all_downloads(move |r| done(
            r.map(|_| ()).map_err(|e| e.message)
        )));
    action!(on_resume_download_group, "downloads", |ctl, done, g| ctl
        .resume_download_group(g.as_str(), move |r| done(
            r.map(|_| ()).map_err(|e| e.message)
        )));
    action!(on_dismiss_download_group, "downloads", |ctl, done, g| ctl
        .dismiss_download_group(g.as_str(), move |r| done(
            r.map(|_| ()).map_err(|e| e.message)
        )));
    // An empty group name means every group ("Retry failed" in the panel header).
    action!(on_retry_failed_downloads, "downloads", |ctl, done, g| ctl
        .retry_failed((!g.is_empty()).then_some(g.as_str()), move |r| {
            done(r.map(|_| ()).map_err(|e| e.message))
        }));
    action!(
        on_mark_all_notifications_read,
        "notifications",
        |ctl, done| ctl.mark_all_read(move |r| done(r.map(|_| ()).map_err(|e| e.message)))
    );
    action!(on_clear_notifications_read, "notifications", |ctl, done| {
        ctl.clear_read(move |r| done(r.map(|_| ()).map_err(|e| e.message)))
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_notification_activate(move |id| {
        let Some(ui) = w.upgrade() else {
            return;
        };
        let action = NOTIFICATION_ACTIONS
            .with(|m| m.borrow().get(id.as_str()).cloned())
            .unwrap_or(Value::Null);
        open_notification(&ui, &action);
        act(&ui, &cc, "notifications", |ctl, done| {
            ctl.mark_read(id.as_str(), move |r| {
                done(r.map(|_| ()).map_err(|e| e.message))
            })
        });
    });
    action!(on_notification_dismiss, "notifications", |ctl, done, id| {
        ctl.dismiss_notification(id.as_str(), move |r| {
            done(r.map(|_| ()).map_err(|e| e.message))
        })
    });
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_notification_keep_newest(move |id, instance_id| {
        let Some(ui) = w.upgrade() else {
            return;
        };
        keep_newest(&ui, &cc, id.to_string(), instance_id.to_string());
    });
    action!(on_activate_account, "account", |ctl, done, id| ctl
        .activate_account(id.as_str(), move |r| done(
            r.map(|_| ()).map_err(|e| e.message)
        )));
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_retry_panel(move |name| {
        if let Some(ui) = w.upgrade() {
            load_panel(&ui, &cc, name.as_str());
        }
    });
    let b = bridge.clone();
    let w = ui.as_weak();
    s.on_select_instance(move |id| {
        // Same key the Home page persists its selection in.
        b.spawn(
            "set_config",
            vec![serde_json::json!({"ui": {"home": {"selected_instance": id.as_str()}}})],
            |_| {},
        );
        if let Some(ui) = w.upgrade() {
            ui.global::<PanelsState>().set_selected_instance(id.clone());
            ui.global::<vx_ui_slint::HomeState>().set_selected_id(id);
        }
    });
    s.on_open_settings(|_| {});
    // "Check for updates" runs the update check (check_for_updates), not the instance refresh.
    let (w, cc) = (ui.as_weak(), c.clone());
    s.on_refresh_now(move || {
        if let Some(ui) = w.upgrade() {
            load_panel(&ui, &cc, "refresh");
        }
    });

    load_notifications(ui, &c);
    timer
}
