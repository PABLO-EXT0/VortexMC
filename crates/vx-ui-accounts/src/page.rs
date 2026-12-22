use crate::header;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AccountRow, AccountsState, AppWindow, Nav, SkinState};

/// Whether the active account is offline. Set on every page update; the Change skin callback reads it so a stale
/// button press can never open the skin import for a Microsoft or Ely.by account.
static CHANGE_SKIN_ALLOWED: AtomicBool = AtomicBool::new(false);

fn initials(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

/// The figure shown before an account's skin arrives. The screenshot tour has no skin bridge, so its fixture
/// accounts show their own figure there (and the default figure otherwise). Live accounts start with the letter.
fn tour_figure(name: &str) -> (slint::Image, bool) {
    if !tour::enabled() {
        return (slint::Image::default(), false);
    }
    let pixels = vx_ui_skin::head::fixture_figure_pixels(name)
        .unwrap_or_else(|| crate::body_or_default(None));
    (slint::Image::from_rgba8(pixels), true)
}

/// The newest Accounts page list request. A reply from an older request is dropped, so it cannot put back what a
/// newer one replaced. Separate from the header's token: both run on every `accounts` event.
static LIST_LATEST: header::Latest = header::Latest::new();

/// Applies a list reply. `head` is the header token taken when the request started; the header part is shown only
/// while no newer header update has started since, and `list` is the list request the avatars belong to.
fn apply(ui: &AppWindow, bridge: &Bridge, m: crate::AccountsModel, head: u64, list: u64) {
    let state = ui.global::<AccountsState>();
    // A fresh successful load replaces any error left by an earlier failed action.
    state.set_message("".into());
    state.set_token_warning(m.token_warning().into());
    CHANGE_SKIN_ALLOWED.store(m.active_can_change_skin(), Ordering::SeqCst);
    let active_id = m.active().map(|a| a.id.clone());
    // Figures that already arrived stay on screen while the list reloads, so the carousel does not flicker.
    let known: HashMap<String, (slint::Image, bool)> = slint::Model::iter(&state.get_accounts())
        .map(|row| (row.id.to_string(), (row.figure, row.has_figure)))
        .collect();
    // Every account is a carousel slot, the active one included.
    let rows: Vec<AccountRow> = m
        .accounts
        .iter()
        .map(|a| {
            let (figure, has_figure) = known
                .get(&a.id)
                .cloned()
                .unwrap_or_else(|| tour_figure(&a.name));
            AccountRow {
                id: a.id.clone().into(),
                name: a.name.clone().into(),
                provider: a.kind.label().into(),
                figure,
                has_figure,
                avatar_fallback: initials(&a.name).into(),
                active: active_id.as_deref() == Some(a.id.as_str()),
            }
        })
        .collect();
    // The chosen account is the active one: the Playing as list and its menu act on it.
    let selected = m
        .accounts
        .iter()
        .position(|a| Some(a.id.as_str()) == active_id.as_deref())
        .unwrap_or(0);
    state.set_total_count(m.accounts.len() as i32);
    state.set_accounts(model(rows));
    state.set_selected(selected as i32);
    state.set_loading(false);
    if header::is_current(head) {
        header::show_account(ui, &m);
    }
    // Live accounts load their real skins; the tour has no skin bridge and keeps its fixture heads.
    if !tour::enabled() {
        if header::is_current(head) {
            if let Some((id, name)) = header::head_target(&m) {
                header::load_head(bridge, ui, id, name, head);
            }
        }
        for a in m.accounts.iter() {
            crate::load_avatar(bridge, ui.as_weak(), a.id.clone(), move |ui, id, figure| {
                if !LIST_LATEST.is_current(list) {
                    return;
                }
                let Some(img) = figure else { return };
                let state = ui.global::<AccountsState>();
                let rows: Vec<AccountRow> = slint::Model::iter(&state.get_accounts())
                    .map(|mut r| {
                        if r.id == id.as_str() {
                            r.figure = img.clone();
                            r.has_figure = true;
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
        let (head, list) = (header::begin(), LIST_LATEST.begin());
        apply(ui, bridge, f.model, head, list);
    }
}

fn reload(ui: &AppWindow, bridge: &Bridge) {
    let b = bridge.clone();
    // Both tokens are taken when the request starts, so a reply that comes back late cannot overwrite a newer one.
    let (head, list) = (header::begin(), LIST_LATEST.begin());
    crate::load(bridge, ui.as_weak(), move |ui, result| {
        // A stale reply is dropped; the newest request still clears the loading state when it answers.
        if !LIST_LATEST.is_current(list) {
            return;
        }
        match result {
            Ok(m) => apply(&ui, &b, m, head, list),
            Err(e) => {
                let state = ui.global::<AccountsState>();
                state.set_loading(false);
                state.set_message(e.into());
            }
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
    // The skin is edited on this page, for the active account: Change skin starts the PNG import there.
    let w = ui.as_weak();
    state.on_change_skin(move |_id| {
        if !CHANGE_SKIN_ALLOWED.load(Ordering::SeqCst) {
            return;
        }
        if let Some(ui) = w.upgrade() {
            ui.global::<SkinState>().invoke_choose_png();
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
    // The accounts live on the Player page (route "skin"). Its screenshot states belong to the skin page.
    routes.add(move |route| {
        if route == "skin" {
            if let Some(ui) = w.upgrade() {
                match tour::state_for(&ui, route) {
                    Some(state) if state.contains("skin") => {}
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
            if ui.global::<Nav>().get_route() == "skin" {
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
