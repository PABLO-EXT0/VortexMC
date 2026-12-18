//! The yes/no step before a delete or a risky change on the instance pages. The action waits here and
//! runs only when the person presses Confirm in ConfirmDialog (driven by InstanceMoreState).
use serde_json::Value;
use slint::ComponentHandle;
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_slint::{AppWindow, InstanceMoreState};

type Action = Box<dyn FnOnce(&AppWindow, &Bridge)>;

thread_local! {
    /// The action waiting for Confirm. A newer request replaces an unanswered one.
    static PENDING: RefCell<Option<Action>> = const { RefCell::new(None) };
}

/// Opens the dialog and keeps `action` until the person confirms.
pub(super) fn ask(
    ui: &AppWindow,
    title: &str,
    message: &str,
    label: &str,
    action: impl FnOnce(&AppWindow, &Bridge) + 'static,
) {
    PENDING.with(|p| *p.borrow_mut() = Some(Box::new(action)));
    let s = ui.global::<InstanceMoreState>();
    s.set_confirm_title(title.into());
    s.set_confirm_message(message.into());
    s.set_confirm_label(label.into());
    s.set_confirm_open(true);
}

/// Connects the dialog's Confirm and Cancel to the waiting action.
pub(super) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<InstanceMoreState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_confirm_accepted(move || {
        if let Some(ui) = w.upgrade() {
            // Take the action out before running it: it may call `ask` again.
            let action = PENDING.with(|p| p.borrow_mut().take());
            ui.global::<InstanceMoreState>().set_confirm_open(false);
            if let Some(action) = action {
                action(&ui, &b);
            }
        }
    });
    let w = ui.as_weak();
    s.on_confirm_cancelled(move || {
        if let Some(ui) = w.upgrade() {
            PENDING.with(|p| p.borrow_mut().take());
            ui.global::<InstanceMoreState>().set_confirm_open(false);
        }
    });
}

/// The text for a `confirm_required` reply: each risk's title, what it means, and the value.
pub(super) fn risk_message(details: &Value) -> String {
    let mut parts = Vec::new();
    for risk in details["risks"].as_array().into_iter().flatten() {
        let mut part = format!(
            "{}\n{}\n{}",
            risk["title"].as_str().unwrap_or("Risky change"),
            risk["detail"].as_str().unwrap_or(""),
            risk["value"].as_str().unwrap_or("")
        );
        for arg in risk["args"].as_array().into_iter().flatten() {
            part.push_str(&format!(
                "\n- {}: {}",
                arg["arg"].as_str().unwrap_or(""),
                arg["reason"].as_str().unwrap_or("")
            ));
        }
        parts.push(part);
    }
    if parts.is_empty() {
        "This change needs your confirmation first.".to_owned()
    } else {
        parts.join("\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::risk_message;
    use serde_json::json;

    #[test]
    fn risk_message_lists_each_risk_with_its_flags() {
        let details = json!({"risks": [
            {"title": "Use a custom Java program", "detail": "Every start runs it.", "value": "/opt/java"},
            {"title": "Replace the JVM arguments", "detail": "Passed as written.", "value": "-javaagent:x.jar",
             "args": [{"arg": "-javaagent:x.jar", "reason": "runs code", "level": "red"}]}
        ]});
        let text = risk_message(&details);
        assert!(text.contains("Use a custom Java program\nEvery start runs it.\n/opt/java"));
        assert!(text.contains("- -javaagent:x.jar: runs code"));
    }

    #[test]
    fn risk_message_has_a_fallback_without_risks() {
        assert!(risk_message(&json!({})).contains("confirmation"));
    }
}
