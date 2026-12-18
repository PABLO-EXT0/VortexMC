use slint::ComponentHandle;
use vx_ui_bridge::Bridge;
use vx_ui_core::model;
use vx_ui_core::route::RouteDispatch;
use vx_ui_skin::tour;
use vx_ui_slint::{AccountRow, AccountsState, AppWindow, Nav};

fn initials(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

/// The head shown for an account before (or instead of) its own skin: the tour's fixture skin, else the default face.
fn face(name: &str) -> slint::Image {
    let pixels = if tour::enabled() {
        vx_ui_skin::head::fixture_head_pixels(name, HEAD_PX)
    } else {
        None
    };
    slint::Image::from_rgba8(
        pixels.unwrap_or_else(|| vx_ui_skin::head::default_face_pixels(HEAD_PX)),
    )
}

/// Side of an account head in pixels: 2x the 56px slot, so it stays sharp on HiDPI.
const HEAD_PX: u32 = 112;

fn apply(ui: &AppWindow, bridge: &Bridge, m: crate::AccountsModel) {
    let state = ui.global::<AccountsState>();
    // A fresh successful load replaces any error left by an earlier failed action.
    state.set_message("".into());
    let active = m.active().cloned();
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
        let img = face(&a.name);
        state.set_active_avatar(img.clone());
        state.set_has_active_avatar(true);
        let chrome = ui.global::<vx_ui_slint::Chrome>();
        chrome.set_avatar(img);
        chrome.set_has_avatar(true);
    }
    state.set_accounts(model(rows));
    state.set_loading(false);
    // Live accounts load their real skin heads; the tour has no skin bridge and keeps its fixture heads.
    if !tour::enabled() {
        for a in m.accounts.iter() {
            crate::load_avatar(bridge, ui.as_weak(), a.id.clone(), |ui, id, result| {
                let Ok(Some(img)) = result else { return };
                let state = ui.global::<AccountsState>();
                if state.get_active_id() == id.as_str() {
                    state.set_active_avatar(img.clone());
                    state.set_has_active_avatar(true);
                    let chrome = ui.global::<vx_ui_slint::Chrome>();
                    chrome.set_avatar(img.clone());
                    chrome.set_has_avatar(true);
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
    let chrome = ui.global::<vx_ui_slint::Chrome>();
    chrome.set_signed_in(active.is_some());
    chrome.set_account_name(
        active
            .map(|a| a.name)
            .unwrap_or_else(|| "Sign in".into())
            .into(),
    );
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

/// Runs an account mutation, then reloads the list (or shows the error).
fn mutate(ui: &AppWindow, bridge: &Bridge, call: (&'static str, Vec<serde_json::Value>)) {
    mutate_then(ui, bridge, call, || {});
}

/// Like `mutate`, and runs `on_success` before the reload once the backend accepted the change.
fn mutate_then(
    ui: &AppWindow,
    bridge: &Bridge,
    (method, args): (&'static str, Vec<serde_json::Value>),
    on_success: fn(),
) {
    let (w, b) = (ui.as_weak(), bridge.clone());
    crate::action(bridge, method, args, move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(_) => {
                on_success();
                reload(&ui, &b);
            }
            Err(e) => ui.global::<AccountsState>().set_message(e.message.into()),
        });
    });
}

pub fn attach(ui: &AppWindow, bridge: &Bridge, routes: &mut RouteDispatch) {
    let state = ui.global::<AccountsState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_add_offline(move |name| {
        if let Some(ui) = w.upgrade() {
            mutate(&ui, &b, crate::add_offline(name.as_str()));
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    state.on_make_active(move |id| {
        if let Some(ui) = w.upgrade() {
            mutate_then(
                &ui,
                &b,
                crate::set_active(id.as_str()),
                vx_ui_skin::page::account_switched,
            );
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
    state.on_sign_in_microsoft(move || {
        if let Some(ui) = w.upgrade() {
            mutate(&ui, &b, crate::start_microsoft_login(None));
        }
    });
    // The Skin page edits the active account, which is the only one with a Change skin button.
    let w = ui.as_weak();
    state.on_change_skin(move |_id| {
        if let Some(ui) = w.upgrade() {
            ui.global::<Nav>().invoke_go("skin".into());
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
    reload(ui, bridge);
}
