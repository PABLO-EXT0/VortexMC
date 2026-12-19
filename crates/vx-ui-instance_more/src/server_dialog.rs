//! The add and edit dialog for a saved server (Instance > Saves > Servers): a name and an address. Save calls the
//! backend `add_server`, or `update_server` for the row being edited, then reloads the list. Errors stay in the dialog.
use crate::page;
use serde_json::Value;
use slint::{ComponentHandle, Model};
use std::cell::Cell;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_slint::{AppWindow, InstanceMoreState};

thread_local! {
    /// The server being edited (its index), or None while the dialog adds a new one.
    static EDITING: Cell<Option<i64>> = const { Cell::new(None) };
}

/// Opens the dialog with empty fields to add a server.
pub fn open_add(ui: &AppWindow) {
    EDITING.with(|e| e.set(None));
    show(ui, "Add server", "", "");
}

/// Opens the dialog filled with the server on row `row_id` (its index) to edit it.
pub fn open_edit(ui: &AppWindow, row_id: &str) {
    let s = ui.global::<InstanceMoreState>();
    let rows = s.get_rows();
    let Some(row) = rows.iter().find(|r| r.id.as_str() == row_id) else {
        return;
    };
    let address = crate::server_address(row.detail.as_str()).to_owned();
    EDITING.with(|e| e.set(Some(row_id.parse::<i64>().unwrap_or(-1))));
    show(ui, "Edit server", row.title.as_str(), &address);
}

fn show(ui: &AppWindow, title: &str, name: &str, address: &str) {
    let s = ui.global::<InstanceMoreState>();
    s.set_server_dialog_title(title.into());
    s.set_server_dialog_name(name.into());
    s.set_server_dialog_address(address.into());
    s.set_server_dialog_error("".into());
    s.set_server_dialog_busy(false);
    s.set_server_dialog_open(true);
}

fn close(ui: &AppWindow) {
    let s = ui.global::<InstanceMoreState>();
    s.set_server_dialog_busy(false);
    s.set_server_dialog_error("".into());
    s.set_server_dialog_open(false);
}

/// Connects Save and Cancel of the dialog to the backend.
pub fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceMoreState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_server_saved(move |name, address| {
        if let Some(ui) = w.upgrade() {
            save(&ui, &b, name.trim(), address.trim());
        }
    });
    let w = ui.as_weak();
    s.on_server_cancelled(move || {
        if let Some(ui) = w.upgrade() {
            close(&ui);
        }
    });
}

/// The reason a server cannot be saved yet, or Ok when both fields are filled in.
fn check(name: &str, address: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Give the server a name.");
    }
    if address.is_empty() {
        return Err("Enter the server address.");
    }
    Ok(())
}

fn save(ui: &AppWindow, bridge: &Bridge, name: &str, address: &str) {
    let s = ui.global::<InstanceMoreState>();
    if let Err(message) = check(name, address) {
        s.set_server_dialog_error(message.into());
        return;
    }
    s.set_server_dialog_error("".into());
    s.set_server_dialog_busy(true);
    let id = page::open_id(ui);
    let (w, b) = (ui.as_weak(), bridge.clone());
    let done = move |result: Result<Value, ApiError>| {
        vx_ui_core::upgrade_in_event_loop(w, move |ui| match result {
            Ok(_) => {
                close(&ui);
                page::load_section(&ui, &b, "Servers");
            }
            Err(e) => {
                let s = ui.global::<InstanceMoreState>();
                s.set_server_dialog_busy(false);
                s.set_server_dialog_error(e.message.into());
            }
        });
    };
    match EDITING.with(|e| e.get()) {
        None => crate::add_server(bridge, &id, name, address, done),
        Some(index) => crate::update_server(bridge, &id, index, name, address, done),
    }
}

#[cfg(test)]
mod tests {
    use super::check;
    #[test]
    fn both_fields_are_required() {
        assert_eq!(
            check("", "play.example.net"),
            Err("Give the server a name.")
        );
        assert_eq!(check("Friends", ""), Err("Enter the server address."));
        assert_eq!(check("Friends", "play.example.net"), Ok(()));
    }
}
