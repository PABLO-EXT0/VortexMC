use crate::header::{self, face};
use slint::ComponentHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AccountRow, AccountsState, AppWindow, Nav};

/// Whether the active account is offline. Set on every page update; the Change skin callback reads it so a stale
/// button press can never open the skin page for a Microsoft or Ely.by account.
static CHANGE_SKIN_ALLOWED: AtomicBool = AtomicBool::new(false);

fn initials(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

fn apply(ui: &AppWindow, bridge: &Bridge, m: crate::AccountsModel) {
    let state = ui.global::<AccountsState>();
    // A fresh successful load replaces any error left by an earlier failed action.
    state.set_message("".into());
    state.set_token_warning(m.token_warning().into());
    let active = m.active().cloned();
    CHANGE_SKIN_ALLOWED.store(m.active_can_change_skin(), Ordering::SeqCst);
    // The list shows the other players; the active one has its own card. The header counts everyone.
    let rows: Vec<AccountRow> = m
        .others()
        .map(|a| AccountRow {
            id: a.id.clone().into(),
            name: a.name.clone().into(),
            provider: a.kind.label().into(),
            avatar: face(&a.name),
            has_avatar: true,
            avatar_fallback: initials(&a.name).into(),
            active: false,
        })
        .collect();
    // The header counts every account, the active one included.
    state.set_total_count(m.accounts.len() as i32);
    state.set_has_active(active.is_some());
    state.set_active_name(
        active
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default()
            .into(),
    );
    state.set_active_id(
        active
            .as_ref()
            .map(|a| a.id.clone())
            .unwrap_or_default()
            .into(),
    );
    state.set_active_provider(
        active
            .as_ref()
            .map(|a| a.kind.label())
            .unwrap_or_default()
            .into(),
    );
    state.set_active_avatar_fallback(
        active
            .as_ref()
            .map(|a| initials(&a.name))
            .unwrap_or_default()
            .into(),
    );
    if let Some(a) = active.as_ref() {
        state.set_active_avatar(face(&a.name));
        state.set_has_active_avatar(true);
    }
    state.set_accounts(model(rows));
    state.set_loading(false);
    let token = header::begin();
    header::show_account(ui, &m);
    // Live accounts load their real skin heads; the tour has no skin bridge and keeps its fixture heads.
    if !tour::enabled() {
        if let Some((id, name)) = header::head_target(&m) {
            header::load_head(bridge, ui, id, name, token);
        }
        for a in m.accounts.iter() {
            crate::load_avatar(bridge, ui.as_weak(), a.id.clone(), |ui, id, result| {
                let Ok(Some(img)) = result else { return };
                let state = ui.global::<AccountsState>();
                if state.get_active_id() == id.as_str() {
                    state.set_active_avatar(img.clone());
                    state.set_has_active_avatar(true);
                }
                let rows: Vec<AccountRow> = slint::Model::iter(&state.get_accounts())
                    .map(|mut r| {
                        if r.id == id.as_str() {
                            r.avatar = img.clone();
                            r.has_avatar = true;
                        }
                        r
                    })
                    .collect();
                state.set_accounts(model(rows));
            });
        }
    }
}

/// Screenshot tour only: a named accounts state stands in for the bridge.
fn tour_show(ui: &AppWindow, bridge: &Bridge, state: &str) {
    let Some(f) = crate::screenshot_fixture(state) else {
        return;
    };
    let s = ui.global::<AccountsState>();
    if f.loading {
        s.set_loading(true);
    } else if !f.message.is_empty() {
        s.set_loading(false);
        s.set_message(f.message.as_str().into());
    } else {
        apply(ui, bridge, f.model);
        // Mockup 24 is scrolled to the 8th player; the page scrolls its list to this row.
        s.set_first_visible(f.first_visible as i32);
    }
}

fn reload(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    crate::load(bridge, ui.as_weak(), move |ui, result| match result {
        Ok(m) => apply(&ui, &b, m),
        Err(e) => {
            let state = ui.global::<AccountsState>();
            state.set_loading(false);
            state.set_message(e.into());
        }
    });
}

/// Runs an account mutation, then reloads the list (or shows the error). A new action clears the old error first.
fn mutate(ui: &AppWindow, bridge: &Bridge, cmd: (&'static str, Vec<serde_json::Value>)) {
    mutate_then(ui, bridge, cmd, |_| {});
}

/// Like `mutate`, and runs `done` on the UI thread once the backend accepted the change.
fn mutate_then(
    ui: &AppWindow,
    bridge: &Bridge,
    (method, args): (&'static str, Vec<serde_json::Value>),
    done: impl FnOnce(&AppWindow) + Send + 'static,
) {
    ui.global::<AccountsState>().set_message("".into());
    let (w, b) = (ui.as_weak(), bridge.clone());
    crate::action(bridge, method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(_) => {
                done(&ui);
                reload(&ui, &b);
            }
            Err(e) => ui.global::<AccountsState>().set_message(e.message.into()),
        });
    });
}

/// Hides the Microsoft code dialog and cancels its backend sign-in task (it would otherwise poll until it expires).
fn close_microsoft(ui: &AppWindow, bridge: &Bridge) {
    let state = ui.global::<AccountsState>();
    state.set_show_ms_dialog(false);
    let task = state.get_ms_task_id();
    state.set_ms_task_id("".into());
    if !task.is_empty() {
        bridge.spawn(
            "cancel_task",
            vec![serde_json::json!(task.as_str())],
            |_| {},
        );
    }
}

fn text(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned()
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let state = ui.global::<AccountsState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_add_offline(move |name| {
        let Some(ui) = w.upgrade() else { return };
        let name = name.trim();
        if !crate::valid_offline_name(name) {
            ui.global::<AccountsState>()
                .set_message("Offline names are 3-16 letters, numbers or underscores.".into());
            return;
        }
        // The field clears only once the profile exists, so a failed name stays for editing.
        mutate_then(&ui, &b, crate::add_offline(name), |ui| {
            ui.global::<AccountsState>().set_offline_name("".into());
        });
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_make_active(move |id| {
        if let Some(ui) = w.upgrade() {
            mutate(&ui, &b, crate::set_active(id.as_str()));
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_sign_out(move |id| {
        if let Some(ui) = w.upgrade() {
            mutate(&ui, &b, crate::sign_out(id.as_str()));
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_confirm_remove_account(move |id| {
        if let Some(ui) = w.upgrade() {
            mutate(&ui, &b, crate::remove_account(id.as_str()));
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    // Starting the sign-in returns the device code; the dialog shows it until the `login` event reports the outcome.
    state.on_sign_in_microsoft(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<AccountsState>().set_message("".into());
            let (method, args) = crate::start_microsoft_login(None);
            let (w, b) = (w.clone(), b.clone());
            crate::action(&b, method, args, move |result| {
                vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                    let state = ui.global::<AccountsState>();
                    match result {
                        Ok(view) => {
                            state.set_ms_user_code(text(&view, "user_code").into());
                            state.set_ms_task_id(text(&view, "task_id").into());
                            state.set_show_ms_dialog(true);
                        }
                        Err(e) => state.set_message(e.message.into()),
                    }
                });
            });
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_open_microsoft_login(move || {
        let (w, b2) = (w.clone(), b.clone());
        b.spawn("open_microsoft_login", vec![], move |result| {
            if let Err(e) = result {
                vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                    close_microsoft(&ui, &b2);
                    ui.global::<AccountsState>().set_message(e.message.into());
                });
            }
        });
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_cancel_microsoft(move || {
        if let Some(ui) = w.upgrade() {
            close_microsoft(&ui, &b);
        }
    });
    // The Skin page edits the active account; the Change skin button exists only on the active card.
    let w = ui.as_weak();
    state.on_change_skin(move |_id| {
        if !CHANGE_SKIN_ALLOWED.load(Ordering::SeqCst) {
            return;
        }
        if let Some(ui) = w.upgrade() {
            ui.global::<Nav>().invoke_go("skin".into());
        }
    });
    // Closing the Ely.by dialog drops its error, so the next open starts clean.
    let w = ui.as_weak();
    state.on_cancel_elyby(move || {
        if let Some(ui) = w.upgrade() {
            ui.global::<AccountsState>().set_elyby_error("".into());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_submit_elyby(move |user, pass, code| {
        let Some(ui) = w.upgrade() else { return };
        let state = ui.global::<AccountsState>();
        state.set_elyby_busy(true);
        state.set_elyby_error("".into());
        let code = (!code.is_empty()).then(|| code.to_string());
        let (method, args) =
            crate::sign_in_elyby(user.as_str(), pass.as_str(), code.as_deref(), None);
        let (w, b) = (w.clone(), b.clone());
        crate::action(&b.clone(), method, args, move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                let state = ui.global::<AccountsState>();
                state.set_elyby_busy(false);
                match result {
                    Ok(_) => {
                        state.set_show_elyby_dialog(false);
                        reload(&ui, &b);
                    }
                    Err(e) => state.set_elyby_error(e.message.into()),
                }
            });
        });
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    routes.add(move |route| {
        if route == "accounts" {
            if let Some(ui) = w.upgrade() {
                match tour::state_for(&ui, route) {
                    Some(state) => tour_show(&ui, &b, &state),
                    None => reload(&ui, &b),
                }
            }
        }
    });
    // The backend publishes `accounts` on every switch, sign in or out, add or remove, and Microsoft or Ely.by
    // skin change. Each one refreshes the header name and head, so the header follows the active account and skin.
    let (w, b) = (ui.as_weak(), bridge.clone());
    // The Accounts page itself also reloads, so a switch from the header menu shows the new active account.
    let _ = bridge.on("accounts", move |_| {
        let (w, b) = (w.clone(), b.clone());
        let _ = w.upgrade_in_event_loop(move |ui| {
            header::refresh(&ui, &b);
            if ui.global::<Nav>().get_route() == "accounts" {
                reload(&ui, &b);
            }
        });
    });
    // The backend reports the Microsoft sign-in outcome on the `login` event; a stale task id is ignored.
    let (w, b) = (ui.as_weak(), bridge.clone());
    let _ = bridge.on("login", move |data| {
        let state = text(data, "state");
        if !matches!(state.as_str(), "done" | "error" | "cancelled") {
            return;
        }
        let (task, message) = (text(data, "task_id"), text(data, "message"));
        let (w, b) = (w.clone(), b.clone());
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let st = ui.global::<AccountsState>();
            if st.get_ms_task_id() == task.as_str() {
                st.set_show_ms_dialog(false);
                st.set_ms_task_id("".into());
            }
            match state.as_str() {
                "done" => reload(&ui, &b),
                "error" => st.set_message(message.into()),
                _ => {}
            }
        });
    });
    reload(ui, bridge);
}
