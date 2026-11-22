//! components/controls.js + inputs.js + glide.js: the logic of form controls. Number stepper (fit to min/max/step,
//! blank zero, hold-to-repeat, PageUp/Down), text input (clear button, Esc clears first), tabs (arrow/Home/End over
//! enabled tabs, count badges), segmented/radio groups, slider, form-field note precedence, glide (ink/tile/pill)
//! geometry. Drawing is in ui/kit.slint; these are what the widgets call.

use super::shortcuts::Key;

pub const REPEAT_WAIT_MS: u64 = 400;
pub const REPEAT_EVERY_MS: u64 = 70;
pub const INK_BASE: f32 = 100.0;

/// The stepper's value model.
#[derive(Debug, Clone, PartialEq)]
pub struct Stepper {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub snap: bool,
    pub blank: bool,
    pub disabled: bool,
    value: f64,
    pub text: String,
    pub invalid: bool,
    /// Hold-to-repeat state: (direction, next fire time).
    hold: Option<(f64, u64)>,
}

fn round6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

impl Stepper {
    pub fn new(value: f64, min: f64, max: f64, step: f64) -> Self {
        let mut s = Self {
            min,
            max,
            step,
            snap: true,
            blank: false,
            disabled: false,
            value,
            text: String::new(),
            invalid: false,
            hold: None,
        };
        s.value = s.fit(value, value);
        s.text = s.shown(s.value);
        s
    }

    /// Keep inside min..max and on the step; a non-number keeps `fallback`.
    pub fn fit(&self, v: f64, fallback: f64) -> f64 {
        if !v.is_finite() {
            return fallback;
        }
        let base = if self.min.is_finite() { self.min } else { 0.0 };
        let stepped = if self.snap {
            ((v - base) / self.step).round() * self.step + base
        } else {
            v
        };
        round6(stepped).clamp(self.min, self.max)
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    fn shown(&self, v: f64) -> String {
        if self.blank && v == 0.0 {
            String::new()
        } else if v.fract() == 0.0 {
            format!("{}", v as i64)
        } else {
            format!("{v}")
        }
    }

    pub fn minus_disabled(&self) -> bool {
        self.disabled || self.value <= self.min
    }

    pub fn plus_disabled(&self) -> bool {
        self.disabled || self.value >= self.max
    }

    /// Set a value; returns Some(new) when it changed (the caller commits it).
    pub fn set(&mut self, v: f64) -> Option<f64> {
        let next = self.fit(v, self.value);
        self.text = self.shown(next);
        self.invalid = false;
        if next != self.value {
            self.value = next;
            Some(next)
        } else {
            None
        }
    }

    /// The field text changed while typing: flag it when it is not a number.
    pub fn typing(&mut self, text: &str) {
        self.text = text.into();
        self.invalid = !text.trim().is_empty() && text.trim().parse::<f64>().is_err();
    }

    /// Change (Enter / blur): commit what was typed (empty = 0, a non-number reverts).
    pub fn commit_text(&mut self) -> Option<f64> {
        let t = self.text.trim();
        let v = if t.is_empty() {
            0.0
        } else {
            t.parse::<f64>().unwrap_or(f64::NAN)
        };
        self.set(v)
    }

    pub fn key(&mut self, k: &Key) -> Option<f64> {
        let d = match k.key {
            "ArrowUp" => self.step,
            "ArrowDown" => -self.step,
            "PageUp" => self.step * 10.0,
            "PageDown" => -self.step * 10.0,
            "Home" if self.min.is_finite() => return self.set(self.min),
            "End" if self.max.is_finite() => return self.set(self.max),
            _ => return None,
        };
        self.set(self.value + d)
    }

    /// Pointer down on −/+ : one step now, repeating after 400 ms every 70 ms. Disabled buttons ignore it.
    pub fn press(&mut self, dir: f64, now: u64) -> Option<f64> {
        if (dir < 0.0 && self.minus_disabled()) || (dir > 0.0 && self.plus_disabled()) {
            return None;
        }
        self.hold = Some((dir, now + REPEAT_WAIT_MS));
        self.set(self.value + dir * self.step)
    }

    /// Enter or Space on the focused -/+ button: one step, no repeat (inputs.js keydown on the buttons).
    pub fn activate(&mut self, dir: f64) -> Option<f64> {
        if (dir < 0.0 && self.minus_disabled()) || (dir > 0.0 && self.plus_disabled()) {
            return None;
        }
        self.set(self.value + dir * self.step)
    }

    pub fn release(&mut self) {
        self.hold = None;
    }

    pub fn deadline(&self) -> Option<u64> {
        self.hold.map(|h| h.1)
    }

    /// Timer fired: the repeats due at `now`.
    pub fn tick(&mut self, now: u64) -> Option<f64> {
        let (dir, at) = self.hold?;
        if now < at {
            return None;
        }
        self.hold = Some((dir, now + REPEAT_EVERY_MS));
        let r = self.set(self.value + dir * self.step);
        if r.is_none() {
            self.hold = None; // hit the end: stop repeating
        }
        r
    }
}

/// Text input: the clear button shows only with text; Esc with text clears it and stops there.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TextInput {
    pub value: String,
    pub clearable: bool,
    pub float: bool,
    pub invalid: bool,
}

impl TextInput {
    pub fn clear_visible(&self) -> bool {
        self.clearable && !self.value.is_empty()
    }
    /// Esc: true when it cleared the field (the key is consumed; otherwise it passes on, e.g. to close a dialog).
    pub fn escape(&mut self) -> bool {
        if self.clearable && !self.value.is_empty() {
            self.value.clear();
            true
        } else {
            false
        }
    }
    /// Float label rises with focus or a value.
    pub fn label_raised(&self, focused: bool) -> bool {
        self.float && (focused || !self.value.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: String,
    pub text: String,
    pub disabled: bool,
    pub count: Option<u32>,
    pub alert: bool,
}

/// tabs(): role=tablist, roving tabindex, arrows wrap over enabled tabs, Home/End, choosing reports a direction.
pub struct Tabs {
    pub items: Vec<Tab>,
    pub current: String,
}

impl Tabs {
    pub fn new(items: Vec<Tab>, value: &str) -> Self {
        Self {
            items,
            current: value.into(),
        }
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|t| t.id == id)
    }

    /// Tab id the key moves focus to (and chooses): arrows wrap, Home/End. None when the key is not a tab key.
    pub fn key(&self, k: &str, focused: &str) -> Option<String> {
        let step: isize = match k {
            "ArrowRight" => 1,
            "ArrowLeft" => -1,
            "Home" | "End" => 0,
            _ => return None,
        };
        let enabled: Vec<&Tab> = self.items.iter().filter(|t| !t.disabled).collect();
        if enabled.is_empty() {
            return None;
        }
        let at = enabled
            .iter()
            .position(|t| t.id == focused)
            .map_or(-1, |p| p as isize);
        let n = enabled.len() as isize;
        let to = match k {
            "Home" => 0,
            "End" => n - 1,
            _ => (at + step).rem_euclid(n),
        };
        Some(enabled[to as usize].id.clone())
    }

    /// Choose a tab: the direction (+1 right, -1 left; +1 when same) and whether it changed. Disabled tabs refuse.
    pub fn choose(&mut self, id: &str) -> Option<(i8, bool)> {
        let to = self.index(id)?;
        if self.items[to].disabled {
            return None;
        }
        let from = self.index(&self.current).unwrap_or(to);
        let dir = match to.cmp(&from) {
            std::cmp::Ordering::Less => -1,
            _ => 1,
        };
        let changed = id != self.current;
        self.current = id.into();
        Some((dir, changed))
    }

    pub fn tab_index(&self, id: &str) -> i32 {
        if id == self.current {
            0
        } else {
            -1
        }
    }

    /// A count that arrives later; 0/None removes it.
    pub fn set_count(&mut self, id: &str, count: Option<u32>, alert: bool) {
        if let Some(t) = self.items.iter_mut().find(|t| t.id == id) {
            t.count = count.filter(|&c| c > 0);
            t.alert = alert && t.count.is_some();
        }
    }
}

/// Scroll offset that keeps the chosen tab in sight in a row wider than its box.
pub fn reveal(scroll: f32, view_w: f32, tab_left: f32, tab_w: f32) -> f32 {
    let right = tab_left + tab_w;
    if tab_left < scroll {
        tab_left
    } else if right > scroll + view_w {
        right - view_w
    } else {
        scroll
    }
}

/// Radio group (segmented / radioGroup / choiceCards): arrows move over enabled options and choose, wrapping.
pub fn radio_next(options: &[(&str, bool)], current: &str, key: &str) -> Option<String> {
    let dir: isize = match key {
        "ArrowRight" | "ArrowDown" => 1,
        "ArrowLeft" | "ArrowUp" => -1,
        _ => return None,
    };
    let enabled: Vec<&str> = options.iter().filter(|o| !o.1).map(|o| o.0).collect();
    if enabled.is_empty() {
        return None;
    }
    let at = enabled
        .iter()
        .position(|v| *v == current)
        .map_or(if dir > 0 { -1 } else { 0 }, |p| p as isize);
    Some(enabled[(at + dir).rem_euclid(enabled.len() as isize) as usize].to_owned())
}

/// Slider: fraction of the track for the fill (0..1), and the value from a pointer fraction snapped to `step`.
pub fn slider_fraction(v: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        0.0
    } else {
        ((v - min) / (max - min)).clamp(0.0, 1.0)
    }
}

pub fn slider_value(frac: f64, min: f64, max: f64, step: f64) -> f64 {
    let raw = min + frac.clamp(0.0, 1.0) * (max - min);
    round6(((raw - min) / step).round() * step + min).clamp(min, max)
}

/// Keyboard on a slider (what a native range does): arrows ±step, PageUp/Down ±10 steps, Home/End.
pub fn slider_key(key: &str, v: f64, min: f64, max: f64, step: f64) -> Option<f64> {
    let n = match key {
        "ArrowRight" | "ArrowUp" => v + step,
        "ArrowLeft" | "ArrowDown" => v - step,
        "PageUp" => v + step * 10.0,
        "PageDown" => v - step * 10.0,
        "Home" => min,
        "End" => max,
        _ => return None,
    };
    Some(round6(n).clamp(min, max))
}

/// formField: error beats ok beats hint; an error also marks the control invalid.
#[derive(Debug, PartialEq, Eq)]
pub enum Note<'a> {
    Error(&'a str),
    Ok(&'a str),
    Hint(&'a str),
    None,
}

pub fn field_note<'a>(hint: &'a str, error: &'a str, ok: &'a str) -> Note<'a> {
    if !error.is_empty() {
        Note::Error(error)
    } else if !ok.is_empty() {
        Note::Ok(ok)
    } else if !hint.is_empty() {
        Note::Hint(hint)
    } else {
        Note::None
    }
}

/// glide: geometry of the light under the chosen item relative to its host.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GlideKind {
    Tile,
    Ink,
    Pill,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Ink only: scale of the fixed 100 px base.
    pub scale: f32,
    /// First placement or after a resize: jump, never animate.
    pub still: bool,
    pub hidden: bool,
}

/// `target` None or zero-width hides it. `placed`: it was placed before (so this move animates unless `still`).
pub fn glide_box(
    kind: GlideKind,
    host: (f32, f32),
    target: Option<(f32, f32, f32, f32)>,
    placed: bool,
    still: bool,
) -> GlideBox {
    match target {
        Some((tx, ty, w, h)) if w > 0.0 => GlideBox {
            x: tx - host.0,
            y: if kind == GlideKind::Pill {
                ty - host.1
            } else {
                0.0
            },
            w,
            h,
            scale: if kind == GlideKind::Ink {
                w / INK_BASE
            } else {
                1.0
            },
            still: still || !placed,
            hidden: false,
        },
        _ => GlideBox {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            scale: 1.0,
            still: true,
            hidden: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(key: &str) -> Key<'_> {
        Key {
            key,
            ..Default::default()
        }
    }

    #[test]
    fn stepper_clamps_and_snaps_to_step_from_min() {
        let mut s = Stepper::new(5.0, 1.0, 10.0, 2.0);
        assert_eq!(s.value(), 5.0);
        assert_eq!(s.set(6.0), Some(7.0)); // 1,3,5,7: 6 rounds to 7 (half up)
        assert_eq!(s.set(100.0), Some(10.0)); // the clamp wins over the grid, like the JS
        assert_eq!(s.set(-4.0), Some(1.0));
        assert!(s.minus_disabled() && !s.plus_disabled());
        assert_eq!(s.set(f64::NAN), None);
        assert_eq!(s.text, "1");
    }

    #[test]
    fn stepper_unsnapped_keeps_typed_value_and_blank_zero() {
        let mut s = Stepper::new(0.0, 0.0, 100.0, 5.0);
        s.snap = false;
        s.blank = true;
        s.set(0.0);
        assert_eq!(s.text, "");
        assert_eq!(s.set(7.0), Some(7.0));
        assert_eq!(s.text, "7");
        s.set(0.0);
        assert_eq!(s.text, "");
        assert_eq!(Stepper::new(0.5, 0.0, 1.0, 0.1).text, "0.5");
    }

    #[test]
    fn stepper_typing_flags_invalid_and_commit_reverts_garbage() {
        let mut s = Stepper::new(4.0, 0.0, 10.0, 1.0);
        s.typing("abc");
        assert!(s.invalid);
        assert_eq!(s.commit_text(), None);
        assert_eq!(s.text, "4");
        assert!(!s.invalid);
        s.typing("");
        assert!(!s.invalid);
        s.typing(" 8 ");
        assert_eq!(s.commit_text(), Some(8.0));
        s.typing("");
        assert_eq!(s.commit_text(), Some(0.0));
    }

    #[test]
    fn stepper_keys() {
        let mut s = Stepper::new(50.0, 0.0, 100.0, 1.0);
        assert_eq!(s.key(&k("ArrowUp")), Some(51.0));
        assert_eq!(s.key(&k("PageDown")), Some(41.0));
        assert_eq!(s.key(&k("Home")), Some(0.0));
        assert_eq!(s.key(&k("End")), Some(100.0));
        assert_eq!(s.key(&k("x")), None);
        let mut u = Stepper::new(5.0, f64::NEG_INFINITY, f64::INFINITY, 1.0);
        assert_eq!(u.key(&k("Home")), None); // no finite min: Home does nothing
        assert_eq!(u.key(&k("ArrowDown")), Some(4.0));
    }

    #[test]
    fn stepper_hold_repeats_after_400ms_every_70() {
        let mut s = Stepper::new(0.0, 0.0, 100.0, 1.0);
        assert_eq!(s.press(1.0, 1000), Some(1.0));
        assert_eq!(s.deadline(), Some(1400));
        assert_eq!(s.tick(1399), None);
        assert_eq!(s.tick(1400), Some(2.0));
        assert_eq!(s.deadline(), Some(1470));
        assert_eq!(s.tick(1470), Some(3.0));
        s.release();
        assert_eq!(s.tick(2000), None);
        assert_eq!(s.deadline(), None);
    }

    #[test]
    fn stepper_hold_stops_at_the_end_and_disabled_ignores() {
        let mut s = Stepper::new(99.0, 0.0, 100.0, 1.0);
        s.press(1.0, 0);
        assert!(s.plus_disabled());
        assert_eq!(s.tick(400), None);
        assert_eq!(s.deadline(), None);
        assert_eq!(s.press(1.0, 500), None);
        let mut d = Stepper::new(5.0, 0.0, 10.0, 1.0);
        d.disabled = true;
        assert_eq!(d.press(1.0, 0), None);
    }

    #[test]
    fn text_input_escape_clears_first() {
        let mut t = TextInput {
            value: "abc".into(),
            clearable: true,
            ..Default::default()
        };
        assert!(t.clear_visible());
        assert!(t.escape() && t.value.is_empty());
        assert!(!t.escape() && !t.clear_visible());
        let mut plain = TextInput {
            value: "x".into(),
            ..Default::default()
        };
        assert!(!plain.escape());
        let f = TextInput {
            float: true,
            ..Default::default()
        };
        assert!(!f.label_raised(false) && f.label_raised(true));
    }

    fn tabs() -> Tabs {
        let t = |id: &str, d| Tab {
            id: id.into(),
            text: id.into(),
            disabled: d,
            count: None,
            alert: false,
        };
        Tabs::new(
            vec![t("a", false), t("b", true), t("c", false), t("d", false)],
            "a",
        )
    }

    #[test]
    fn tabs_arrows_wrap_skip_disabled_home_end() {
        let t = tabs();
        assert_eq!(t.key("ArrowRight", "a").as_deref(), Some("c"));
        assert_eq!(t.key("ArrowRight", "d").as_deref(), Some("a"));
        assert_eq!(t.key("ArrowLeft", "a").as_deref(), Some("d"));
        assert_eq!(t.key("Home", "d").as_deref(), Some("a"));
        assert_eq!(t.key("End", "a").as_deref(), Some("d"));
        assert_eq!(t.key("x", "a"), None);
    }

    #[test]
    fn tabs_choose_direction_roving_index_counts() {
        let mut t = tabs();
        assert_eq!(t.choose("c"), Some((1, true)));
        assert_eq!(t.choose("a"), Some((-1, true)));
        assert_eq!(t.choose("a"), Some((1, false)));
        assert_eq!(t.choose("b"), None);
        assert_eq!((t.tab_index("a"), t.tab_index("c")), (0, -1));
        t.set_count("c", Some(3), true);
        assert_eq!((t.items[2].count, t.items[2].alert), (Some(3), true));
        t.set_count("c", Some(0), true);
        assert_eq!((t.items[2].count, t.items[2].alert), (None, false));
    }

    #[test]
    fn reveal_scrolls_minimum() {
        assert_eq!(reveal(0.0, 300.0, 10.0, 50.0), 0.0);
        assert_eq!(reveal(100.0, 300.0, 40.0, 50.0), 40.0);
        assert_eq!(reveal(0.0, 300.0, 280.0, 60.0), 40.0);
    }

    #[test]
    fn radio_arrows_choose_and_wrap() {
        let o = [("a", false), ("b", true), ("c", false)];
        assert_eq!(radio_next(&o, "a", "ArrowRight").as_deref(), Some("c"));
        assert_eq!(radio_next(&o, "c", "ArrowDown").as_deref(), Some("a"));
        assert_eq!(radio_next(&o, "a", "ArrowUp").as_deref(), Some("c"));
        assert_eq!(radio_next(&o, "zz", "ArrowRight").as_deref(), Some("a"));
        assert_eq!(radio_next(&o, "a", "Enter"), None);
    }

    #[test]
    fn slider_maths_and_keys() {
        assert_eq!(slider_fraction(5.0, 0.0, 10.0), 0.5);
        assert_eq!(slider_fraction(5.0, 5.0, 5.0), 0.0);
        assert_eq!(slider_value(0.33, 0.0, 100.0, 5.0), 35.0);
        assert_eq!(slider_value(2.0, 0.0, 10.0, 1.0), 10.0);
        assert_eq!(slider_key("PageUp", 5.0, 0.0, 100.0, 1.0), Some(15.0));
        assert_eq!(slider_key("ArrowLeft", 0.0, 0.0, 100.0, 1.0), Some(0.0));
        assert_eq!(slider_key("End", 5.0, 0.0, 64.0, 1.0), Some(64.0));
        assert_eq!(slider_key("a", 5.0, 0.0, 64.0, 1.0), None);
    }

    #[test]
    fn field_note_precedence() {
        assert_eq!(field_note("h", "e", "o"), Note::Error("e"));
        assert_eq!(field_note("h", "", "o"), Note::Ok("o"));
        assert_eq!(field_note("h", "", ""), Note::Hint("h"));
        assert_eq!(field_note("", "", ""), Note::None);
    }

    #[test]
    fn glide_geometry() {
        let b = glide_box(
            GlideKind::Ink,
            (10.0, 5.0),
            Some((60.0, 9.0, 50.0, 20.0)),
            false,
            false,
        );
        assert_eq!((b.x, b.scale, b.still, b.hidden), (50.0, 0.5, true, false));
        let b = glide_box(
            GlideKind::Pill,
            (10.0, 5.0),
            Some((60.0, 25.0, 50.0, 20.0)),
            true,
            false,
        );
        assert_eq!((b.x, b.y, b.still), (50.0, 20.0, false));
        assert!(
            glide_box(
                GlideKind::Tile,
                (0.0, 0.0),
                Some((1.0, 1.0, 0.0, 5.0)),
                true,
                false
            )
            .hidden
        );
        assert!(glide_box(GlideKind::Tile, (0.0, 0.0), None, true, false).hidden);
    }

    #[test]
    fn stepper_button_keyboard_activation_steps_once_without_repeat() {
        let mut s = Stepper::new(5.0, 0.0, 6.0, 1.0);
        assert_eq!(s.activate(1.0), Some(6.0));
        assert_eq!(s.deadline(), None);
        assert_eq!(s.activate(1.0), None); // at max
        assert_eq!(s.activate(-1.0), Some(5.0));
    }
}
