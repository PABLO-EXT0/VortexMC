//! components/dialog.js + name_dialog.js + external.js: what a dialog does that the toolkit does not do for us.
//! The JS leans on `<dialog>` (inert page, Esc, focus trap); here those are explicit: initial focus rule, Tab wrap,
//! the grow-from-opener origin, confirm/ask-name answers, and the external-link confirmation flow.

use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use crate::overlay::tab_wrap;

/// What kind of focusable a dialog contains, in document order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// An input / select / textarea / select face inside the body.
    Field,
    /// An action button.
    Primary,
    Button,
    Danger,
    /// The header close button and anything else.
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct Focusable {
    pub kind: Focus,
    pub disabled: bool,
}

/// Start in the body when it has a field; else on the main action; else on the first safe action (a destroying main
/// action never takes focus).
pub fn initial_focus(items: &[Focusable]) -> Option<usize> {
    let find = |f: &dyn Fn(&Focusable) -> bool| items.iter().position(|i| !i.disabled && f(i));
    find(&|i| i.kind == Focus::Field)
        .or_else(|| find(&|i| i.kind == Focus::Primary))
        .or_else(|| find(&|i| matches!(i.kind, Focus::Button | Focus::Primary)))
}

/// Tab inside a dialog: the index to focus (wrapping), or None to let focus move on its own. `visible` counts
/// focusables on screen; no focusables swallows Tab (returns Err).
pub fn trap_tab(visible: usize, current: Option<usize>, shift: bool) -> Result<Option<usize>, ()> {
    if visible == 0 {
        return Err(());
    }
    // Shift+Tab from outside the dialog also lands on the last item.
    Ok(tab_wrap(visible, current, shift))
}

/// The modal grows from the opener's centre: that point in the dialog's own box, clamped. None when the opener has no size.
pub fn origin_from(opener: Option<(f32, f32, f32, f32)>, dialog: (f32, f32, f32, f32)) -> Option<(f32, f32)> {
    let (l, t, w, h) = opener?;
    if w <= 0.0 {
        return None;
    }
    let x = (l + w / 2.0 - dialog.0).clamp(0.0, dialog.2);
    let y = (t + h / 2.0 - dialog.1).clamp(0.0, dialog.3);
    Some((x.round(), y.round()))
}

/// confirmDialog's model: Cancel (closes false) and a confirm button (primary, or danger).
#[derive(Debug, Clone, PartialEq)]
pub struct Confirm {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub cancel: String,
    pub danger: bool,
}

impl Confirm {
    pub fn new(title: &str, body: &str, confirm: &str, danger: bool) -> Self {
        Self { title: title.into(), body: body.into(), confirm: confirm.into(), cancel: t("common.cancel"), danger }
    }
    /// Focus when opened: the safe button when the confirm destroys, else the primary one. Index into [cancel, confirm].
    pub fn initial(&self) -> usize {
        if self.danger {
            0
        } else {
            1
        }
    }
    /// Esc, the X and Cancel answer false; only the confirm button answers true.
    pub fn answer_for(&self, button: usize) -> bool {
        button == 1
    }
}

// ---- name_dialog.js ----

pub const NAME_MAX: usize = 60;

/// The saved name must be plain: not empty, no `<` `>` `{` `}`, no `://`, no `url(`.
pub fn name_ok(name: &str) -> bool {
    let n = name.trim();
    let l = n.to_lowercase();
    !n.is_empty() && !n.contains(['<', '>', '{', '}']) && !l.contains("://") && !l.contains("url(")
}

#[derive(Debug, PartialEq)]
pub enum NameResult {
    /// Saved: the trimmed name.
    Saved(String),
    /// Invalid: show the alert note and mark the field invalid; the dialog stays.
    Invalid,
}

pub struct NameDialog {
    pub value: String,
    pub error: bool,
    pub answer: Option<String>,
}

impl NameDialog {
    pub fn new(value: &str) -> Self {
        // maxlength 60: characters, not bytes.
        Self { value: value.chars().take(NAME_MAX).collect(), error: false, answer: None }
    }
    pub fn input(&mut self, text: &str) {
        self.value = text.chars().take(NAME_MAX).collect();
    }
    /// Enter or the save button.
    pub fn save(&mut self) -> NameResult {
        let ok = name_ok(&self.value);
        self.error = !ok;
        if ok {
            let n = self.value.trim().to_owned();
            self.answer = Some(n.clone());
            NameResult::Saved(n)
        } else {
            NameResult::Invalid
        }
    }
    /// The dialog closed: the answer (None when cancelled).
    pub fn closed(self) -> Option<String> {
        self.answer
    }
}

// ---- external.js ----

/// `api.open_content_page(url)` failed with `err`: what the page does next.
#[derive(Debug, PartialEq)]
pub enum External {
    /// A real failure: an error toast with the message.
    Toast(String),
    /// Ask first; on yes call `open_content_page(url, true)`.
    Confirm(Confirm),
}

pub fn external_plan(err: &ApiError) -> External {
    if err.code != "confirm_required" {
        return External::Toast(err.message.clone());
    }
    let host = err.details.get("host").and_then(|h| h.as_str()).map(String::from).unwrap_or_else(|| t("external.this_site"));
    External::Confirm(Confirm::new(
        &t_with("external.open_host", &[("host", &host)]),
        &t_with("external.message_it_opens_in_your_browser", &[("message", &err.message)]),
        &t("external.open_in_browser"),
        false,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn f(kind: Focus, disabled: bool) -> Focusable {
        Focusable { kind, disabled }
    }

    #[test]
    fn initial_focus_prefers_field_then_primary_then_safe_button() {
        let close = f(Focus::Other, false);
        assert_eq!(initial_focus(&[close, f(Focus::Field, false), f(Focus::Primary, false)]), Some(1));
        assert_eq!(initial_focus(&[close, f(Focus::Button, false), f(Focus::Primary, false)]), Some(2));
        assert_eq!(initial_focus(&[close, f(Focus::Button, false), f(Focus::Primary, true)]), Some(1));
        assert_eq!(initial_focus(&[close, f(Focus::Button, false), f(Focus::Danger, false)]), Some(1));
        assert_eq!(initial_focus(&[close, f(Focus::Danger, false)]), None);
        assert_eq!(initial_focus(&[f(Focus::Field, true), f(Focus::Primary, false)]), Some(1));
    }

    #[test]
    fn tab_is_trapped_both_ways() {
        assert_eq!(trap_tab(3, Some(2), false), Ok(Some(0)));
        assert_eq!(trap_tab(3, Some(0), true), Ok(Some(2)));
        assert_eq!(trap_tab(3, None, true), Ok(Some(2)));
        assert_eq!(trap_tab(3, Some(1), false), Ok(None));
        assert_eq!(trap_tab(0, None, false), Err(()));
    }

    #[test]
    fn origin_is_clamped_into_the_dialog() {
        let d = (100.0, 100.0, 400.0, 300.0);
        assert_eq!(origin_from(Some((120.0, 120.0, 40.0, 20.0)), d), Some((40.0, 30.0)));
        assert_eq!(origin_from(Some((0.0, 0.0, 10.0, 10.0)), d), Some((0.0, 0.0)));
        assert_eq!(origin_from(Some((900.0, 900.0, 10.0, 10.0)), d), Some((400.0, 300.0)));
        assert_eq!(origin_from(Some((0.0, 0.0, 0.0, 0.0)), d), None);
        assert_eq!(origin_from(None, d), None);
    }

    #[test]
    fn confirm_focus_and_answers() {
        let c = Confirm::new("t", "b", "Delete", true);
        assert_eq!((c.initial(), c.answer_for(0), c.answer_for(1)), (0, false, true));
        assert_eq!(Confirm::new("t", "b", "Go", false).initial(), 1);
    }

    #[test]
    fn names_must_be_plain() {
        for bad in ["", "   ", "a<b", "x{y}", "http://x", "my url(a)", "A://b", "URL(x"] {
            assert!(!name_ok(bad), "{bad:?}");
        }
        for good in ["My preset", "Ünï 2", " padded "] {
            assert!(name_ok(good), "{good:?}");
        }
    }

    #[test]
    fn name_dialog_flow() {
        let mut d = NameDialog::new("Old");
        assert_eq!(d.save(), NameResult::Saved("Old".into()));
        let mut d = NameDialog::new("");
        assert_eq!(d.save(), NameResult::Invalid);
        assert!(d.error);
        d.input("  ok ");
        assert_eq!(d.save(), NameResult::Saved("ok".into()));
        assert!(!d.error);
        assert_eq!(d.closed().as_deref(), Some("ok"));
        let d = NameDialog::new("x");
        assert_eq!(d.closed(), None);
        assert_eq!(NameDialog::new(&"é".repeat(80)).value.chars().count(), NAME_MAX);
    }

    #[test]
    fn external_plan_confirms_only_when_the_backend_asks() {
        let err = |code: &str, details| ApiError { code: code.into(), message: "Careful.".into(), details };
        assert_eq!(external_plan(&err("offline", json!({}))), External::Toast("Careful.".into()));
        crate::i18n::set_locale("en");
        match external_plan(&err("confirm_required", json!({"host": "evil.example"}))) {
            External::Confirm(c) => {
                assert_eq!(c.title, "Open evil.example?");
                assert!(c.body.starts_with("Careful. It opens in your browser"));
                assert_eq!(c.confirm, "Open in browser");
                assert!(!c.danger);
            }
            o => panic!("{o:?}"),
        }
        match external_plan(&err("confirm_required", json!({}))) {
            External::Confirm(c) => assert_eq!(c.title, "Open this site?"),
            o => panic!("{o:?}"),
        }
    }
}
