//! The confirm step before a Discover install whose plan has warnings (an optional dependency that is incompatible, a
//! conflict, a file that will be replaced). The warnings are listed; "Install anyway" runs the install again forced.
use crate::controller::{install, push, target_instance};
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, DiscoverState};

thread_local! {
    /// The install waiting for "Install anyway": (hit id, instance id the warnings were read for).
    static PENDING: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// Opens the dialog that lists the warnings of the install of hit `id` into `instance`.
pub(crate) fn ask(ui: &AppWindow, id: &str, instance: &str, problems: &[String]) {
    PENDING.with(|p| *p.borrow_mut() = Some((id.to_owned(), instance.to_owned())));
    let s = ui.global::<DiscoverState>();
    s.set_install_confirm_title("Install with warnings?".into());
    s.set_install_confirm_message(problems.join("\n").into());
    s.set_install_confirm_open(true);
}

/// Connects "Install anyway" (forced install, only into the instance the warnings were read for) and Cancel.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<DiscoverState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_install_confirm_accepted(move || {
        let Some(ui) = w.upgrade() else { return };
        ui.global::<DiscoverState>().set_install_confirm_open(false);
        match PENDING.with(|p| p.borrow_mut().take()) {
            Some((id, instance)) if target_instance() == instance => install(&ui, &b, &id, true),
            _ => push(&ui),
        }
    });
    let w = ui.as_weak();
    s.on_install_confirm_cancelled(move || {
        let Some(ui) = w.upgrade() else { return };
        PENDING.with(|p| p.borrow_mut().take());
        ui.global::<DiscoverState>().set_install_confirm_open(false);
        push(&ui);
    });
}
