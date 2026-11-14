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
}
