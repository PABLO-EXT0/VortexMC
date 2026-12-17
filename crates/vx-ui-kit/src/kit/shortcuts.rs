//! components/shortcuts.js: the global key table. Pure: a key event in, an action out; the shell runs the action.
//! Alt+digit uses the physical key (`code`) because Alt+digit types a symbol on some layouts.

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    Preset(u8),
    PresetStep(i8),
    Palette,
    Settings,
    Undo,
    Help,
}

#[derive(Default, Clone, Copy)]
pub struct Key<'a> {
    pub key: &'a str,
    pub code: &'a str,
    pub ctrl: bool,
    pub meta: bool,
    pub alt: bool,
    pub shift: bool,
}

/// `typing`: focus is in a text field; `dialog_open`: a dialog is showing; `can_undo`: an Undo toast exists.
pub fn resolve(k: Key, typing: bool, dialog_open: bool, can_undo: bool) -> Option<Action> {
    let m = k.ctrl || k.meta;
    let lower = k.key.to_lowercase();
    if k.alt && !m {
        if let Some(d) = k
            .code
            .strip_prefix("Digit")
            .and_then(|d| d.parse::<u8>().ok())
            .filter(|d| (1..=9).contains(d))
        {
            return Some(Action::Preset(d - 1));
        }
    }
    if k.ctrl && k.alt {
        match k.key {
            "ArrowLeft" => return Some(Action::PresetStep(-1)),
            "ArrowRight" => return Some(Action::PresetStep(1)),
            _ => {}
        }
    }
    if m && !k.alt {
        if lower == "k" {
            return Some(Action::Palette);
        }
        if k.key == "," {
            return Some(Action::Settings);
        }
        if !k.shift && lower == "z" && !typing && can_undo {
            return Some(Action::Undo);
        }
    }
    (k.key == "?" && !m && !typing && !dialog_open).then_some(Action::Help)
}

/// The help dialog's rows: (keys, what) as i18n keys, resolved at draw time. The `?` row and Esc/Tab rows included.
pub const HELP: [(&[&str], &str); 8] = [
    (
        &["shortcuts.ctrl", "K"],
        "shortcuts.open_the_command_palette",
    ),
    (&["shortcuts.ctrl", ","], "shortcuts.open_settings"),
    (
        &["shortcuts.ctrl", "Z"],
        "shortcuts.undo_the_last_delete_or_update",
    ),
    (&["shortcuts.alt", "1-9"], "shortcuts.switch_preset"),
    (
        &["shortcuts.ctrl", "shortcuts.alt", "shortcuts.arrow_keys"],
        "shortcuts.next_preset",
    ),
    (&["?"], "shortcuts.show_this_list"),
    (
        &["shortcuts.esc"],
        "shortcuts.close_a_dialog_or_the_palette",
    ),
    (&["shortcuts.tab"], "shortcuts.move_between_controls"),
];

/// Rows resolved for the current locale: key labels that are i18n keys are translated, literal keys kept.
pub fn help_rows() -> Vec<(Vec<String>, String)> {
    HELP.iter()
        .map(|(keys, what)| {
            (
                keys.iter()
                    .map(|k| {
                        if k.starts_with("shortcuts.") {
                            vx_ui_base::i18n::t(k)
                        } else {
                            (*k).to_owned()
                        }
                    })
                    .collect(),
                vx_ui_base::i18n::t(what),
            )
        })
        .collect()
}

/// Whether a focused control is a text field (shortcuts like `?` and Ctrl+Z leave it alone).
pub fn is_typing(role: &str) -> bool {
    matches!(
        role,
        "input" | "textarea" | "select" | "contenteditable" | "text-input" | "text-area"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: &'static str) -> Key<'static> {
        Key {
            key,
            ..Default::default()
        }
    }

    #[test]
    fn table() {
        assert_eq!(
            resolve(
                Key {
                    alt: true,
                    code: "Digit3",
                    key: "£",
                    ..Default::default()
                },
                false,
                false,
                false
            ),
            Some(Action::Preset(2))
        );
        assert_eq!(
            resolve(
                Key {
                    alt: true,
                    code: "Digit0",
                    ..Default::default()
                },
                false,
                false,
                false
            ),
            None
        );
        assert_eq!(
            resolve(
                Key {
                    ctrl: true,
                    alt: true,
                    key: "ArrowLeft",
                    ..Default::default()
                },
                true,
                false,
                false
            ),
            Some(Action::PresetStep(-1))
        );
        assert_eq!(
            resolve(
                Key {
                    meta: true,
                    ..key("K")
                },
                true,
                false,
                false
            ),
            Some(Action::Palette)
        );
        assert_eq!(
            resolve(
                Key {
                    ctrl: true,
                    ..key(",")
                },
                false,
                false,
                false
            ),
            Some(Action::Settings)
        );
    }

    #[test]
    fn undo_and_help_guards() {
        let z = Key {
            ctrl: true,
            ..key("z")
        };
        assert_eq!(resolve(z, false, false, true), Some(Action::Undo));
        assert_eq!(resolve(z, true, false, true), None); // typing: the field's own undo
        assert_eq!(resolve(z, false, false, false), None); // nothing to undo: key passes through
        assert_eq!(resolve(Key { shift: true, ..z }, false, false, true), None);
        assert_eq!(resolve(key("?"), false, false, false), Some(Action::Help));
        assert_eq!(resolve(key("?"), true, false, false), None);
        assert_eq!(resolve(key("?"), false, true, false), None);
    }

    #[test]
    fn help_dialog_lists_every_global_shortcut_in_order() {
        vx_ui_base::i18n::set_locale("en");
        let rows = help_rows();
        assert_eq!(rows.len(), 8);
        assert_eq!(
            rows[0],
            (
                vec!["Ctrl".to_string(), "K".to_string()],
                "Open the command palette".to_string()
            )
        );
        assert_eq!(rows[5].0, vec!["?".to_string()]);
        assert_eq!(rows[6].0, vec!["Esc".to_string()]);
        assert!(rows
            .iter()
            .all(|(k, w)| !k.is_empty() && !w.is_empty() && !w.starts_with("shortcuts.")));
        assert!(is_typing("input") && !is_typing("button"));
    }
}
