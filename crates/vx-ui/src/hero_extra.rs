//! Home figure extras: which skin the settings pick (hero/stage.js `resolveHeroSkin`), the outside-the-window cursor poll
//! (hero/outside_cursor.js) and whether anyone is looking (hero/activity.js). Pure rules; `ui_u4` owns the timers.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum SkinChoice {
    /// A flat cutout picture (`flat_file`), shown as is.
    Flat(String),
    /// The player's own PNG with an optional cape.
    Custom {
        skin: String,
        cape: Option<String>,
        slim: bool,
    },
    /// The account's skin (or the painted default).
    Account,
}

/// The settings' skin source on top of the account's skin. `readable` says whether a stored file can still be read: a file
/// that went missing falls back to the account, so the figure never disappears.
pub fn skin_choice(ui: &Value, readable: &dyn Fn(&str) -> bool) -> SkinChoice {
    let name = |k: &str| ui[k].as_str().filter(|s| !s.is_empty());
    if ui["skin_source"] == "flat" {
        if let Some(f) = name("flat_file").filter(|f| readable(f)) {
            return SkinChoice::Flat(f.into());
        }
    }
    if ui["skin_source"] == "custom" {
        if let Some(s) = name("skin_file").filter(|f| readable(f)) {
            return SkinChoice::Custom {
                skin: s.into(),
                cape: name("cape_file").filter(|f| readable(f)).map(String::from),
                slim: ui["skin_variant"] == "slim",
            };
        }
    }
    SkinChoice::Account
}

/// Capped at 30 Hz.
pub const POLL_MS: u64 = 33;
/// While the cursor is inside the window the figure follows it by pointer events, so the poll only watches for it leaving.
pub const WATCH_MS: u64 = 250;

/// "Track cursor outside window": only while the setting is on and the backend says it can.
#[derive(Debug, Default)]
pub struct OutsideCursor {
    enabled: bool,
    supported: Option<bool>,
    want: bool,
}

impl OutsideCursor {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Default::default()
        }
    }
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn supported_known(&self) -> bool {
        self.supported.is_some()
    }
    /// The backend's `get_cursor_support` answer (kept: it is asked once).
    pub fn set_supported(&mut self, v: bool) {
        self.supported = Some(v);
    }
    /// The cursor left the window: start polling when the setting and the backend allow it.
    pub fn left(&mut self) -> bool {
        self.want = self.enabled && self.supported == Some(true);
        self.want
    }
    /// The cursor came back (or the page closed): stop.
    pub fn back(&mut self) {
        self.want = false;
    }
    pub fn on(&self) -> bool {
        self.want
    }
}

/// Screen pixels to window-client coordinates: `win` is the window's top-left in the same pixels, `chrome` the title height.
pub fn to_client(p: (f64, f64), ratio: f64, win: (f64, f64), chrome: f64) -> (f64, f64) {
    let r = if ratio > 0.0 { ratio } else { 1.0 };
    (p.0 / r - win.0 / r, p.1 / r - win.1 / r - chrome.max(0.0))
}

/// Is a client point inside a window of this size?
pub fn inside(p: (f64, f64), size: (f64, f64)) -> bool {
    p.0 >= 0.0 && p.1 >= 0.0 && p.0 < size.0 && p.1 < size.1
}

/// "Is anyone looking?" feeds `pages::home::Activity` from the window: a hidden or minimised window stops the figure.
pub fn window_activity(visible: bool, minimized: bool) -> crate::pages::home::Activity {
    crate::pages::home::Activity {
        visible: visible && !minimized,
        focused: true,
        in_view: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn skin_choice_follows_the_source_and_falls_back_when_a_file_is_gone() {
        let all = |_: &str| true;
        let none = |_: &str| false;
        let flat = json!({"skin_source": "flat", "flat_file": "f.png"});
        assert_eq!(skin_choice(&flat, &all), SkinChoice::Flat("f.png".into()));
        assert_eq!(skin_choice(&flat, &none), SkinChoice::Account);
        let custom = json!({"skin_source": "custom", "skin_file": "s.png", "cape_file": "c.png", "skin_variant": "slim"});
        assert_eq!(
            skin_choice(&custom, &all),
            SkinChoice::Custom {
                skin: "s.png".into(),
                cape: Some("c.png".into()),
                slim: true
            }
        );
        assert_eq!(
            skin_choice(&custom, &|f| f == "s.png"),
            SkinChoice::Custom {
                skin: "s.png".into(),
                cape: None,
                slim: true
            }
        );
        assert_eq!(
            skin_choice(&json!({"skin_source": "account"}), &all),
            SkinChoice::Account
        );
        assert_eq!(
            skin_choice(&json!({"skin_source": "custom", "skin_file": ""}), &all),
            SkinChoice::Account
        );
    }

    #[test]
    fn outside_cursor_needs_the_setting_and_the_backend() {
        let mut o = OutsideCursor::new(false);
        o.set_supported(true);
        assert!(!o.left());
        let mut o = OutsideCursor::new(true);
        assert!(!o.left() && !o.supported_known());
        o.set_supported(false);
        assert!(!o.left());
        o.set_supported(true);
        assert!(o.left() && o.on());
        o.back();
        assert!(!o.on());
    }

    #[test]
    fn cursor_maths() {
        assert_eq!(
            to_client((300.0, 400.0), 2.0, (100.0, 100.0), 10.0),
            (100.0, 140.0)
        );
        assert_eq!(to_client((10.0, 10.0), 0.0, (0.0, 0.0), -5.0), (10.0, 10.0));
        assert!(
            inside((0.0, 0.0), (10.0, 10.0))
                && !inside((10.0, 5.0), (10.0, 10.0))
                && !inside((-1.0, 5.0), (10.0, 10.0))
        );
        assert!(window_activity(true, false).active());
        assert!(!window_activity(true, true).seen() && !window_activity(false, false).active());
    }
}
