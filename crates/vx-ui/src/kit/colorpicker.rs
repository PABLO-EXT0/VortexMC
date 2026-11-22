//! components/colorpicker.js: saturation/brightness field for the current hue, a hue strip, a hex field, recent
//! colours. HSV <-> hex maths, the field's pointer and keyboard moves (Shift = bigger steps), the hex field's
//! validation, the commit points (release, Enter, arrow key-up, a recent chip) and the bounded recent list.

use super::shortcuts::Key;

pub const RECENT_MAX: usize = 8;
pub const DEFAULT_HEX: &str = "#f7a830";
pub const FIELD_W: f64 = 232.0;
pub const FIELD_H: f64 = 152.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

/// `^#?([0-9a-f]{6})$` (case-insensitive): the 6 digits.
pub fn parse_hex(s: &str) -> Option<&str> {
    let d = s.strip_prefix('#').unwrap_or(s);
    (d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit())).then_some(d)
}

pub fn hex_to_hsv(hex: &str) -> Hsv {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = (
        f64::from(n >> 16) / 255.0,
        f64::from((n >> 8) & 255) / 255.0,
        f64::from(n & 255) / 255.0,
    );
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let hue = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    Hsv {
        h: (hue * 60.0 + 360.0) % 360.0,
        s: if max == 0.0 { 0.0 } else { d / max },
        v: max,
    }
}

pub fn hsv_to_hex(c: Hsv) -> String {
    let f = |n: f64| {
        let k = (n + c.h / 60.0) % 6.0;
        c.v - c.v * c.s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    format!(
        "#{}",
        [f(5.0), f(3.0), f(1.0)]
            .iter()
            .map(|x| format!("{:02x}", (x * 255.0).round() as u8))
            .collect::<String>()
    )
}

/// Recent colours, newest first, valid hex only, at most 8 (a per-viewer convenience: the picker works without them).
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Recent(pub Vec<String>);

impl Recent {
    pub fn load(json: &str) -> Self {
        let v: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(json)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|x| x.as_str().map(String::from))
            .filter(|c| parse_hex(c).is_some())
            .take(RECENT_MAX)
            .collect();
        Self(v)
    }
    pub fn remember(&mut self, hex: &str) {
        self.0.retain(|c| c != hex);
        self.0.insert(0, hex.into());
        self.0.truncate(RECENT_MAX);
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_else(|_| "[]".into())
    }
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// The colour moved (preview).
    Input(String),
    /// A choice settled (release, Enter, arrow key-up, hex change, recent chip).
    Change(String),
}

pub struct Picker {
    pub hsv: Hsv,
    pub hex_text: String,
    pub hex_invalid: bool,
    pub recent: Recent,
    dragging: bool,
}

impl Picker {
    pub fn new(value: &str, recent: Recent) -> Self {
        let hsv = hex_to_hsv(if parse_hex(value).is_some() {
            value
        } else {
            DEFAULT_HEX
        });
        Self {
            hsv,
            hex_text: hsv_to_hex(hsv),
            hex_invalid: false,
            recent,
            dragging: false,
        }
    }

    pub fn color(&self) -> String {
        hsv_to_hex(self.hsv)
    }

    /// The pure-hue colour behind the field.
    pub fn hue_color(&self) -> String {
        hsv_to_hex(Hsv {
            h: self.hsv.h,
            s: 1.0,
            v: 1.0,
        })
    }

    /// Thumb position inside a field of this size.
    pub fn thumb(&self, w: f64, h: f64) -> (f64, f64) {
        (
            self.hsv.s * if w > 0.0 { w } else { FIELD_W },
            (1.0 - self.hsv.v) * if h > 0.0 { h } else { FIELD_H },
        )
    }

    pub fn aria_now(&self) -> u32 {
        (self.hsv.s * 100.0).round() as u32
    }

    pub fn aria_text(&self) -> (u32, u32) {
        (self.aria_now(), (self.hsv.v * 100.0).round() as u32)
    }

    fn sync_text(&mut self, typing_hex: bool) -> String {
        let c = self.color();
        if !typing_hex {
            self.hex_text = c.clone();
        }
        self.hex_invalid = false;
        c
    }

    fn commit(&mut self) -> Event {
        let c = self.sync_text(false);
        self.recent.remember(&c);
        Event::Change(c)
    }

    /// Pointer at (x, y) inside a field w x h (clamped).
    pub fn pointer(&mut self, x: f64, y: f64, w: f64, h: f64) -> Event {
        self.hsv.s = (x / w).clamp(0.0, 1.0);
        self.hsv.v = (1.0 - y / h).clamp(0.0, 1.0);
        Event::Input(self.sync_text(false))
    }

    pub fn press(&mut self, x: f64, y: f64, w: f64, h: f64) -> Event {
        self.dragging = true;
        self.pointer(x, y, w, h)
    }

    pub fn drag(&mut self, x: f64, y: f64, w: f64, h: f64) -> Option<Event> {
        self.dragging.then(|| self.pointer(x, y, w, h))
    }

    pub fn release(&mut self) -> Event {
        self.dragging = false;
        self.commit()
    }

    /// Arrow keys move the field (Shift = 0.1, else 0.02); Enter commits. Returns Input for a move, Change for Enter.
    pub fn field_key(&mut self, k: &Key) -> Option<Event> {
        let d = if k.shift { 0.1 } else { 0.02 };
        let (ds, dv) = match k.key {
            "ArrowLeft" => (-d, 0.0),
            "ArrowRight" => (d, 0.0),
            "ArrowUp" => (0.0, d),
            "ArrowDown" => (0.0, -d),
            "Enter" => return Some(self.commit()),
            _ => return None,
        };
        self.hsv.s = (self.hsv.s + ds).clamp(0.0, 1.0);
        self.hsv.v = (self.hsv.v + dv).clamp(0.0, 1.0);
        Some(Event::Input(self.sync_text(false)))
    }

    /// Key released on the field: an arrow key settles the choice.
    pub fn field_key_up(&mut self, key: &str) -> Option<Event> {
        key.starts_with("Arrow").then(|| self.commit())
    }

    /// The hue strip moved (0..359).
    pub fn hue(&mut self, h: f64) -> Event {
        self.hsv.h = h;
        Event::Input(self.sync_text(false))
    }

    pub fn hue_done(&mut self) -> Event {
        self.commit()
    }

    /// The hex field is being typed in.
    pub fn hex_input(&mut self, text: &str) -> Option<Event> {
        self.hex_text = text.into();
        match parse_hex(text.trim()) {
            Some(d) => {
                self.hsv = hex_to_hsv(&format!("#{d}"));
                self.hex_invalid = false;
                Some(Event::Input(self.color()))
            }
            None => {
                self.hex_invalid = true;
                None
            }
        }
    }

    /// The hex field lost focus / Enter: a valid code commits, an invalid one is repainted from the current colour.
    pub fn hex_change(&mut self) -> Option<Event> {
        if parse_hex(self.hex_text.trim()).is_some() {
            Some(self.commit())
        } else {
            self.sync_text(false);
            None
        }
    }

    pub fn pick_recent(&mut self, hex: &str) -> Event {
        self.hsv = hex_to_hsv(hex);
        self.commit()
    }

    /// An external set (theme reload): ignored unless a valid hex.
    pub fn set(&mut self, hex: &str) {
        if parse_hex(hex).is_some() {
            self.hsv = hex_to_hsv(hex);
            self.sync_text(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str, shift: bool) -> Key<'_> {
        Key {
            key: k,
            shift,
            ..Default::default()
        }
    }

    #[test]
    fn hex_round_trips() {
        for hex in [
            "#f7a830", "#000000", "#ffffff", "#123456", "#ff0000", "#00ff00", "#0000ff", "#808080",
        ] {
            assert_eq!(hsv_to_hex(hex_to_hsv(hex)), hex, "{hex}");
        }
        let red = hex_to_hsv("#ff0000");
        assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
        assert!((hex_to_hsv("#00ff00").h - 120.0).abs() < 1e-9);
        assert!((hex_to_hsv("#0000ff").h - 240.0).abs() < 1e-9);
        assert_eq!(hex_to_hsv("#000000").s, 0.0);
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#AbCdEf"), Some("AbCdEf"));
        assert_eq!(parse_hex("abcdef"), Some("abcdef"));
        for bad in ["", "#abc", "#abcdeg", "#abcdef0", "##abcdef", " abcdef"] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn pointer_clamps_and_previews_then_release_commits() {
        let mut p = Picker::new("#ff0000", Recent::default());
        assert_eq!(
            p.press(116.0, 76.0, 232.0, 152.0),
            Event::Input("#804040".into())
        );
        assert!(
            matches!(p.drag(-50.0, 500.0, 232.0, 152.0), Some(Event::Input(c)) if c == "#000000")
        );
        assert_eq!((p.hsv.s, p.hsv.v), (0.0, 0.0));
        assert_eq!(p.release(), Event::Change("#000000".into()));
        assert_eq!(p.recent.0, ["#000000"]);
        assert!(p.drag(1.0, 1.0, 10.0, 10.0).is_none());
    }

    #[test]
    fn field_keys_step_small_and_big_and_enter_commits() {
        let mut p = Picker::new("#808080", Recent::default());
        p.hsv = Hsv {
            h: 0.0,
            s: 0.5,
            v: 0.5,
        };
        p.field_key(&key("ArrowRight", false));
        assert!((p.hsv.s - 0.52).abs() < 1e-9);
        p.field_key(&key("ArrowUp", true));
        assert!((p.hsv.v - 0.6).abs() < 1e-9);
        p.field_key(&key("ArrowLeft", true));
        p.field_key(&key("ArrowDown", false));
        assert!((p.hsv.s - 0.42).abs() < 1e-9 && (p.hsv.v - 0.58).abs() < 1e-9);
        assert!(p.field_key(&key("x", false)).is_none());
        assert!(matches!(
            p.field_key(&key("Enter", false)),
            Some(Event::Change(_))
        ));
        assert!(matches!(
            p.field_key_up("ArrowLeft"),
            Some(Event::Change(_))
        ));
        assert!(p.field_key_up("Shift").is_none());
        p.hsv.s = 0.99;
        p.field_key(&key("ArrowRight", true));
        assert_eq!(p.hsv.s, 1.0);
    }

    #[test]
    fn hex_field_validates_while_typing() {
        let mut p = Picker::new("#000000", Recent::default());
        assert!(p.hex_input("#12").is_none() && p.hex_invalid);
        assert_eq!(
            p.hex_input("  #00ff00 "),
            Some(Event::Input("#00ff00".into()))
        );
        assert!(!p.hex_invalid);
        assert!(matches!(p.hex_change(), Some(Event::Change(c)) if c == "#00ff00"));
        p.hex_input("zz");
        assert!(p.hex_change().is_none());
        assert_eq!((p.hex_text.as_str(), p.hex_invalid), ("#00ff00", false));
    }

    #[test]
    fn hue_and_recent_chip() {
        let mut p = Picker::new("#ff0000", Recent::default());
        assert_eq!(p.hue(120.0), Event::Input("#00ff00".into()));
        assert_eq!(p.hue_done(), Event::Change("#00ff00".into()));
        assert_eq!(p.hue_color(), "#00ff00");
        assert_eq!(p.pick_recent("#0000ff"), Event::Change("#0000ff".into()));
        assert_eq!(p.recent.0, ["#0000ff", "#00ff00"]);
    }

    #[test]
    fn invalid_start_falls_back_to_the_default_accent() {
        assert_eq!(
            Picker::new("nonsense", Recent::default()).color(),
            DEFAULT_HEX
        );
        let mut p = Picker::new("#ff0000", Recent::default());
        p.set("bad");
        assert_eq!(p.color(), "#ff0000");
        p.set("#0000ff");
        assert_eq!(p.color(), "#0000ff");
    }

    #[test]
    fn recent_is_bounded_deduped_and_filtered_on_load() {
        let mut r = Recent::default();
        for i in 0..10 {
            r.remember(&format!("#00000{i}"));
        }
        assert_eq!(r.0.len(), RECENT_MAX);
        assert_eq!(r.0[0], "#000009");
        r.remember("#000005");
        assert_eq!(r.0[0], "#000005");
        assert_eq!(r.0.iter().filter(|c| *c == "#000005").count(), 1);
        let l = Recent::load(r##"["#aabbcc", "nope", 5, "#112233"]"##);
        assert_eq!(l.0, ["#aabbcc", "#112233"]);
        assert!(Recent::load("{{").0.is_empty());
        assert_eq!(Recent::load(&r.to_json()), r);
    }

    #[test]
    fn thumb_and_aria() {
        let p = Picker::new("#ff0000", Recent::default());
        assert_eq!(p.thumb(100.0, 100.0), (100.0, 0.0));
        assert_eq!(p.thumb(0.0, 0.0), (FIELD_W, 0.0));
        assert_eq!(p.aria_text(), (100, 100));
    }
}
