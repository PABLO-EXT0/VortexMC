//! Reset an instance's config folder (Diagnostics) and undo the reset from the backup it saved.
//! The reset asks first through the shared confirm dialog (`vx_ui_instance_more::confirm`).
use serde_json::json;
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_instance_more::confirm;
use vx_ui_slint::{AppWindow, Nav, TransferState};

thread_local! {
    /// The instance whose config the last reset backed up. Its backup is restored only there.
    static BACKUP_OWNER: RefCell<String> = const { RefCell::new(String::new()) };
}

pub(crate) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    let w = ui.as_weak();
    s.on_reset_config(move || {
        if let Some(ui) = w.upgrade() {
            ask_reset(&ui);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_restore_config(move || {
        if let Some(ui) = w.upgrade() {
            restore(&ui, &b);
        }
    });
}

/// The instance the Diagnostics tab is showing.
fn open_id(ui: &AppWindow) -> String {
    ui.global::<Nav>().get_instance_id().to_string()
}

fn ask_reset(ui: &AppWindow) {
    if ui.global::<TransferState>().get_config_busy() {
        return;
    }
    let id = open_id(ui);
    confirm::ask(
        ui,
        "Reset this instance's config?",
        "The config folder is saved to a backup, then emptied. Mods write fresh default settings on the next launch. You can undo it here right after.",
        "Reset config",
        move |ui: &AppWindow, bridge: &Bridge| reset(ui, bridge, id),
    );
}

fn reset(ui: &AppWindow, bridge: &Bridge, id: String) {
    let s = ui.global::<TransferState>();
    s.set_config_busy(true);
    s.set_config_status("".into());
    let (w, owner) = (ui.as_weak(), id.clone());
    bridge.spawn("reset_instance_config", vec![json!(id)], move |result| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| {
            let s = ui.global::<TransferState>();
            s.set_config_busy(false);
            match result {
                Ok(answer) => {
                    let backup = answer["backup"].as_str().unwrap_or("").to_owned();
                    BACKUP_OWNER.with(|o| *o.borrow_mut() = owner);
                    s.set_config_status(reset_text(&backup).into());
                    s.set_config_backup(backup.into());
                }
                Err(e) => s.set_config_status(e.message.into()),
            }
        });
    });
}

fn restore(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<TransferState>();
    if s.get_config_busy() {
        return;
    }
    let backup = s.get_config_backup().to_string();
    if backup.is_empty() {
        return;
    }
    let id = open_id(ui);
    let owned = BACKUP_OWNER.with(|o| *o.borrow() == id);
    if !owned {
        // The backup belongs to another instance: forget it rather than restore it here.
        s.set_config_backup("".into());
        return;
    }
    s.set_config_busy(true);
    s.set_config_status("".into());
    let w = ui.as_weak();
    bridge.spawn(
        "restore_instance_config",
        vec![json!(id), json!(backup)],
        move |result| {
            vx_ui_core::upgrade_in_event_loop(w, move |ui| {
                let s = ui.global::<TransferState>();
                s.set_config_busy(false);
                match result {
                    Ok(_) => {
                        BACKUP_OWNER.with(|o| o.borrow_mut().clear());
                        s.set_config_backup("".into());
                        s.set_config_status("Config restored.".into());
                    }
                    Err(e) => s.set_config_status(e.message.into()),
                }
            });
        },
    );
}

/// The line under "Reset config" after a reset.
pub(crate) fn reset_text(backup: &str) -> String {
    if backup.is_empty() {
        "Config reset.".into()
    } else {
        format!("Config reset. Saved a copy as {backup}.")
    }
}

#[cfg(test)]
mod tests {
    use super::reset_text;

    #[test]
    fn reset_line_names_the_backup() {
        assert_eq!(
            reset_text("config-reset-1.zip"),
            "Config reset. Saved a copy as config-reset-1.zip."
        );
        assert_eq!(reset_text(""), "Config reset.");
    }
}
