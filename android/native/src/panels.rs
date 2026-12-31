//! Top-right header panels (Downloads, Notifications, Updates, Account menu) & Nav routing hooks.
use crate::{
    library, pages, AccountRow, AccountsState, AppWindow, Chrome, HomeState, Nav, PanelAccount,
    PanelLiveDownload, PanelNotification, PanelsState, SettingsState,
};
use serde::Deserialize;
use serde_json::json;
use slint::{ComponentHandle, Model, SharedString};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct PrepPayload {
    pub id: String,
    pub title: String,
    pub stage: String,
    pub detail: String,
    pub fraction: f32,
    pub done: bool,
    pub open: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NotificationPayload {
    pub id: String,
    pub title: String,
    pub body: String,
    pub level: String,
    pub instance_id: String,
    pub crash_log: String,
    pub action_label: String,
    pub action_op: String,
}

#[derive(Clone)]
struct StoredNotification {
    id: String,
    title: String,
    body: String,
    meta: String,
    when: String,
    icon: String,
    tone: String,
    unread: bool,
    action_label: String,
    action_op: String,
    instance_id: String,
}

thread_local! {
    static NOTIFS: RefCell<Vec<StoredNotification>> = const { RefCell::new(Vec::new()) };
    static CRASH_LOGS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    static NOTIFY_SEQ: Cell<i32> = const { Cell::new(0) };
}

pub fn setup(app: &AppWindow) {
    let panels = app.global::<PanelsState>();
    panels.set_loading(false);
    panels.set_update_status("Ready · Check for updates".into());

    let weak = app.as_weak();
    panels.on_pause_all_downloads(move || {
        library::send(json!({"op":"cancel_prep"}));
        if let Some(app) = weak.upgrade() {
            app.global::<Chrome>().set_download_progress(-1.0);
        }
    });

    let weak = app.as_weak();
    panels.on_mark_all_notifications_read(move || {
        NOTIFS.with_borrow_mut(|rows| {
            for r in rows.iter_mut() {
                r.unread = false;
            }
        });
        if let Some(app) = weak.upgrade() {
            refresh_notifications(&app);
        }
    });

    let weak = app.as_weak();
    panels.on_clear_notifications_read(move || {
        NOTIFS.with_borrow_mut(|rows| rows.retain(|r| r.unread));
        if let Some(app) = weak.upgrade() {
            refresh_notifications(&app);
        }
    });

    let weak = app.as_weak();
    panels.on_notification_dismiss(move |id| {
        NOTIFS.with_borrow_mut(|rows| rows.retain(|r| r.id != id.as_str()));
        if let Some(app) = weak.upgrade() {
            refresh_notifications(&app);
        }
    });

    let weak = app.as_weak();
    panels.on_notification_activate(move |id| {
        let mut target_instance = String::new();
        let mut target_action_op = String::new();
        NOTIFS.with_borrow_mut(|rows| {
            if let Some(r) = rows.iter_mut().find(|r| r.id == id.as_str()) {
                r.unread = false;
                target_instance = r.instance_id.clone();
                target_action_op = r.action_op.clone();
            }
        });
        let cached = CRASH_LOGS.with_borrow(|m| m.get(id.as_str()).cloned());
        if let Some(app) = weak.upgrade() {
            refresh_notifications(&app);
            app.global::<Nav>().set_active_panel("".into());
            if !target_action_op.is_empty() {
                library::send(json!({"op": target_action_op}));
            } else if let Some(text) = cached {
                pages::open_crash_log(&app, &target_instance, &text);
            }
        }
    });

    panels.on_refresh_now(|| {
        library::send(json!({"op":"check_updates"}));
        library::send(json!({"op":"list"}));
    });

    let weak = app.as_weak();
    panels.on_open_settings(move |section| {
        if let Some(app) = weak.upgrade() {
            app.global::<Nav>().set_active_panel("".into());
            if section == "controls" {
                let id = app.global::<HomeState>().get_selected_id();
                library::send(json!({"op":"controls","id": id.as_str()}));
            } else {
                if !section.is_empty() {
                    app.global::<SettingsState>().set_section(section);
                }
                app.global::<Nav>().invoke_go("settings".into());
            }
        }
    });

    panels.on_activate_account(|id| match id.as_str() {
        "offline" => library::send(json!({"op":"account_use_offline"})),
        "microsoft" => library::send(json!({"op":"account_use_microsoft"})),
        "signin" => library::send(json!({"op":"account_sign_in"})),
        "signout_ms" => library::send(json!({"op":"account_sign_out"})),
        _ => {}
    });

    let accounts = app.global::<AccountsState>();
    accounts.on_sign_in_microsoft(|| library::send(json!({"op":"account_sign_in"})));
    accounts.on_open_microsoft_login(|| library::send(json!({"op":"account_sign_in"})));
    accounts.on_make_active(|id| match id.as_str() {
        "offline" => library::send(json!({"op":"account_use_offline"})),
        "microsoft" => library::send(json!({"op":"account_use_microsoft"})),
        _ => {}
    });
    accounts.on_sign_out(|id| {
        if id.as_str() == "microsoft" {
            library::send(json!({"op":"account_sign_out"}));
        }
    });
    accounts.on_confirm_remove_account(|id| {
        if id.as_str() == "microsoft" {
            library::send(json!({"op":"account_sign_out"}));
        }
    });
    let weak = app.as_weak();
    accounts.on_change_skin(move |_| {
        if let Some(app) = weak.upgrade() {
            app.global::<Nav>().invoke_go("skin".into());
        }
    });

    let nav = app.global::<Nav>();
    let weak = app.as_weak();
    nav.on_panel_opened(move |name| {
        let Some(app) = weak.upgrade() else { return };
        match name.as_str() {
            "controls" => {
                app.global::<Nav>().set_active_panel("".into());
                let id = app.global::<HomeState>().get_selected_id();
                library::send(json!({"op":"controls","id": id.as_str()}));
            }
            "logs" => {
                app.global::<Nav>().set_active_panel("".into());
                pages::open_launcher_logs(&app);
            }
            "refresh" => {
                library::send(json!({"op":"check_updates"}));
            }
            _ => {}
        }
    });

    let weak = app.as_weak();
    nav.on_route_changed(move |route| {
        let Some(app) = weak.upgrade() else { return };
        match route.as_str() {
            "instance" => {
                let id = app.global::<Nav>().get_instance_id();
                if !id.is_empty() {
                    pages::request_instance_detail(&app, id.as_str());
                }
            }
            "trash" => {
                library::send(json!({"op":"trash_list"}));
            }
            "servers" => {
                pages::sync_join_instances(&app);
                library::send(json!({"op":"servers_list"}));
                library::send(json!({"op":"servers_ping"}));
            }
            _ => {}
        }
    });
}

pub fn apply_prep(app: &AppWindow, prep: PrepPayload) {
    let chrome = app.global::<Chrome>();
    let panels = app.global::<PanelsState>();
    if prep.done {
        chrome.set_download_progress(-1.0);
        chrome.set_download_done_serial(chrome.get_download_done_serial() + 1);
        panels.set_live_downloads(crate::model(Vec::new()));
        return;
    }
    if prep.open && prep.id.is_empty() {
        app.global::<Nav>().set_active_panel("downloads".into());
        return;
    }
    let was_empty = panels.get_live_downloads().row_count() == 0;
    let frac = if prep.fraction >= 0.0 {
        prep.fraction.clamp(0.0, 1.0)
    } else {
        0.08
    };
    let pct: SharedString = if prep.fraction >= 0.0 {
        format!("{}%", (frac * 100.0).round() as i32).into()
    } else {
        "…".into()
    };
    chrome.set_download_progress(frac);
    panels.set_live_downloads(crate::model(vec![PanelLiveDownload {
        id: prep.id.into(),
        title: if prep.title.is_empty() {
            prep.stage.into()
        } else {
            prep.title.into()
        },
        detail: prep.detail.into(),
        percent: pct,
        fraction: frac,
    }]));
    if was_empty || prep.open {
        app.global::<Nav>().set_active_panel("downloads".into());
    }
}

pub fn push_notification(app: &AppWindow, item: NotificationPayload) {
    let id = if item.id.is_empty() {
        format!("note-{}", NOTIFY_SEQ.with(|s| { s.set(s.get() + 1); s.get() }))
    } else {
        item.id.clone()
    };
    let is_error = item.level == "error";
    let has_log = !item.crash_log.is_empty();
    if has_log {
        CRASH_LOGS.with_borrow_mut(|map| {
            map.insert(id.clone(), item.crash_log.clone());
        });
    }
    NOTIFS.with_borrow_mut(|rows| {
        rows.retain(|r| r.id != id);
        rows.insert(
            0,
            StoredNotification {
                id,
                title: item.title,
                body: item.body,
                meta: if is_error { "Engine" } else { "VortexMC" }.into(),
                when: "Just now".into(),
                icon: if is_error {
                    "triangle-exclamation-point"
                } else {
                    "bell"
                }
                .into(),
                tone: if is_error { "danger" } else { "success" }.into(),
                unread: true,
                action_label: if !item.action_label.is_empty() {
                    item.action_label
                } else if has_log {
                    "View log".into()
                } else {
                    String::new()
                },
                action_op: item.action_op,
                instance_id: item.instance_id,
            },
        );
        if rows.len() > 30 {
            rows.truncate(30);
        }
    });
    let chrome = app.global::<Chrome>();
    chrome.set_notify_serial(chrome.get_notify_serial() + 1);
    refresh_notifications(app);
}

fn refresh_notifications(app: &AppWindow) {
    let (ui_rows, unread) = NOTIFS.with_borrow(|rows| {
        let unread = rows.iter().filter(|r| r.unread).count() as i32;
        let mapped = rows
            .iter()
            .map(|r| PanelNotification {
                id: r.id.clone().into(),
                title: r.title.clone().into(),
                body: r.body.clone().into(),
                meta: r.meta.clone().into(),
                when: r.when.clone().into(),
                icon: r.icon.clone().into(),
                tone: r.tone.clone().into(),
                unread: r.unread,
                action_label: r.action_label.clone().into(),
                keep_newest: false,
                instance_id: r.instance_id.clone().into(),
            })
            .collect::<Vec<_>>();
        (mapped, unread)
    });
    app.global::<PanelsState>()
        .set_notifications(crate::model(ui_rows));
    app.global::<PanelsState>().set_unread_count(unread);
    app.global::<Chrome>().set_has_unread(unread > 0);
}

pub fn sync_profile(app: &AppWindow, name: &str, status: &str, ms_name: &str) {
    let ms_signed_in = !ms_name.is_empty();
    let ms_active = ms_signed_in && name == ms_name && !status.to_lowercase().contains("offline");
    let display_name = if ms_active { ms_name } else { "Player" };

    let chrome = app.global::<Chrome>();
    chrome.set_signed_in(true);
    chrome.set_account_name(display_name.into());
    app.global::<HomeState>().set_account_name(display_name.into());
    app.global::<SettingsState>().set_account_name(display_name.into());

    let mut panel_accounts = vec![PanelAccount {
        id: "offline".into(),
        label: "Player (Offline)".into(),
        avatar: Default::default(),
        active: !ms_active,
    }];
    let mut page_accounts = vec![AccountRow {
        id: "offline".into(),
        name: "Player".into(),
        provider: "Offline".into(),
        figure: Default::default(),
        has_figure: false,
        avatar_fallback: "P".into(),
        active: !ms_active,
    }];

    if ms_signed_in {
        panel_accounts.push(PanelAccount {
            id: "microsoft".into(),
            label: ms_name.into(),
            avatar: Default::default(),
            active: ms_active,
        });
        panel_accounts.push(PanelAccount {
            id: "signout_ms".into(),
            label: "Sign out Microsoft".into(),
            avatar: Default::default(),
            active: false,
        });
        page_accounts.push(AccountRow {
            id: "microsoft".into(),
            name: ms_name.into(),
            provider: "Microsoft".into(),
            figure: Default::default(),
            has_figure: false,
            avatar_fallback: ms_name
                .chars()
                .next()
                .map(|c| c.to_string())
                .unwrap_or_default()
                .into(),
            active: ms_active,
        });
    } else {
        panel_accounts.push(PanelAccount {
            id: "signin".into(),
            label: "Add Microsoft account".into(),
            avatar: Default::default(),
            active: false,
        });
    }

    let panels = app.global::<PanelsState>();
    panels.set_accounts(crate::model(panel_accounts));

    let accounts = app.global::<AccountsState>();
    accounts.set_loading(false);
    accounts.set_total_count(page_accounts.len() as i32);
    accounts.set_selected(if ms_active { 1 } else { 0 });
    accounts.set_message(status.into());
    accounts.set_accounts(crate::model(page_accounts));
}
