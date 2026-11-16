//! Headless models of the chrome pieces the shell draws around a page: the skyline, the drawn title bar, the top bar's
//! crumb and hairline, the rail's compact slide and tooltips, the look chip, the alive layer's switch and the rail's
//! redraw rule for game and task events. Plain data and rules; the Slint shell only draws what these say.

use crate::motion::{alive_flags, AliveFlags};
use serde_json::Value;

// ---- skyline.js: an instance's own shape, from its id ----

pub const SKY_WIDTH: i32 = 480;
pub const SKY_HEIGHT: i32 = 72;
const COLUMN: i32 = 10;
const BLOCK: i32 = 6;

/// FNV-1a over the code points.
pub fn hash(text: &str) -> u32 {
    let mut x: u32 = 2166136261;
    for ch in text.chars() {
        x = (x ^ ch as u32).wrapping_mul(16777619);
    }
    x
}

/// mulberry32 as a closure-free iterator state.
pub struct Random(u32);

impl Random {
    pub fn from(seed: u32) -> Self {
        Self(seed)
    }
    pub fn sample(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4294967296.0
    }
}

fn ridge(r: &mut Random, low: i32, high: i32) -> Vec<i32> {
    let mut heights = Vec::new();
    let mut level = low + (r.sample() * f64::from(high - low + 1)).floor() as i32;
    let mut hold = 0;
    for _ in 0..=(SKY_WIDTH / COLUMN) {
        hold -= 1;
        if hold < 0 {
            // JS Math.round rounds halves up
            let step = ((r.sample() - 0.5) * 4.0 + 0.5).floor() as i32;
            level = (level + step).clamp(low, high);
            hold = (r.sample() * 4.0).floor() as i32;
        }
        heights.push(level);
    }
    heights
}

fn path_of(heights: &[i32]) -> String {
    let mut s = format!("M0 {SKY_HEIGHT}");
    for (i, n) in heights.iter().enumerate() {
        s += &format!("V{}H{}", SKY_HEIGHT - n * BLOCK, (i as i32 + 1) * COLUMN);
    }
    s + &format!("V{SKY_HEIGHT}Z")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skyline {
    pub far: String,
    pub near: String,
    /// The small light's top-left corner (4 x 4); it takes the accent only while the instance runs.
    pub light: (i32, i32),
}

pub fn skyline_shape(id: &str) -> Skyline {
    let mut r = Random::from(hash(id));
    let far = ridge(&mut r, 3, 8);
    let near = ridge(&mut r, 1, 5);
    let column = 8 + (r.sample() * (near.len() as f64 - 16.0)).floor() as i32;
    Skyline {
        far: path_of(&far),
        light: (
            column * COLUMN + 3,
            SKY_HEIGHT - near[column as usize] * BLOCK - BLOCK,
        ),
        near: path_of(&near),
    }
}

// ---- titlebar.js: the drawn title bar ----

pub const MIN_W: f64 = 900.0;
pub const MIN_H: f64 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    East,
    South,
    SouthEast,
}

/// Where a resize grip drag asks the window to go (`window_resize(w, h)`), clamped to the minimum size of the shell.
pub fn grip_size(side: Grip, start: (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
    let w = if side == Grip::South {
        start.0
    } else {
        start.0 + dx
    };
    let h = if side == Grip::East {
        start.1
    } else {
        start.1 + dy
    };
    (w.max(MIN_W), h.max(MIN_H))
}

/// One grip call at a time: while a call is out the newest wanted size waits (the JS `busy` flag).
#[derive(Default)]
pub struct GripSender {
    busy: bool,
    wanted: Option<(f64, f64)>,
}

impl GripSender {
    pub fn want(&mut self, size: (f64, f64)) -> Option<(f64, f64)> {
        self.wanted = Some(size);
        self.send()
    }
    pub fn send(&mut self) -> Option<(f64, f64)> {
        if self.busy {
            return None;
        }
        let s = self.wanted.take()?;
        self.busy = true;
        Some(s)
    }
    /// The call returned: send the newest waiting size, if any.
    pub fn done(&mut self) -> Option<(f64, f64)> {
        self.busy = false;
        self.send()
    }
}

/// The title bar is drawn only when `ui.title_bar` is on (the window opens frameless, so it applies on restart).
pub fn titlebar_on(ui: &Value) -> bool {
    ui["title_bar"].as_bool().unwrap_or(false)
}

/// (aria-label key, icon) of the maximize button.
pub fn max_button(maximized: bool) -> (&'static str, &'static str) {
    if maximized {
        ("shell.restore_window", "copy")
    } else {
        ("shell.maximize_window", "square")
    }
}

/// The three window buttons and the double-click on the drag area: `window_action(name)`.
pub const WINDOW_ACTIONS: [&str; 3] = ["minimize", "maximize", "close"];

// ---- topbar.js ----

#[derive(Debug, PartialEq)]
pub struct Crumb {
    /// (label, path) of the parent page, shown as a link with a chevron; None hides the crumb.
    pub parent: Option<(String, String)>,
    pub title: String,
}

/// `routes`: (id, label, path, parent id).
pub fn crumb(routes: &[(&str, &str, &str, Option<&str>)], current: Option<&str>) -> Crumb {
    let me = routes.iter().find(|r| Some(r.0) == current);
    let parent = me
        .and_then(|m| m.3)
        .and_then(|p| routes.iter().find(|r| r.0 == p));
    Crumb {
        parent: parent.map(|p| (p.1.to_owned(), format!("#{}", p.2))),
        title: me.map(|m| m.1.to_owned()).unwrap_or_default(),
    }
}

/// The hairline shows only once the page has scrolled under the bar.
pub fn bar_edge(scroll_top: f64) -> bool {
    scroll_top > 0.0
}

// ---- rail.js: compact slide ----

pub const SLIDE_MS: u32 = 220;

#[derive(Debug, Clone, PartialEq)]
pub enum RailSlide {
    /// Nothing to do (already in that state).
    None,
    /// Commit at once: reduced motion, or a layout whose nav is not the side rail.
    Instant,
    /// Collapse: the rail stays `before` wide over the page while it slides `gone` px left, content slides the other way.
    Collapse { gone: f64 },
    /// Expand: the rail grew by `grown`; it slides in from `-grown`, the page from `-grown`.
    Expand { grown: f64 },
}

pub fn rail_slide(
    currently_compact: bool,
    next: bool,
    quiet: bool,
    before: f64,
    after: f64,
) -> RailSlide {
    if next == currently_compact {
        return RailSlide::None;
    }
    if quiet {
        return RailSlide::Instant;
    }
    if next {
        let gone = before - after;
        if gone <= 0.0 {
            RailSlide::Instant
        } else {
            RailSlide::Collapse { gone }
        }
    } else {
        let grown = after - before;
        if grown <= 0.0 {
            RailSlide::Instant
        } else {
            RailSlide::Expand { grown }
        }
    }
}

/// The rail toggle's label key.
pub fn rail_toggle_label(compact: bool) -> &'static str {
    if compact {
        "shell.expand_the_rail"
    } else {
        "shell.collapse_the_rail"
    }
}

// ---- sidebar.js: the nav rail ----

/// The pill marks the item of the current page, or of its parent for a child page.
pub fn nav_current<'a>(current_id: Option<&'a str>, parent_id: Option<&'a str>) -> Option<&'a str> {
    parent_id.or(current_id)
}

/// A tooltip names an icon only where its label is gone: compact rail, icon-only layout, top tabs with icons.
pub fn rail_tip_needed(label_drawn: bool, label_width: f64, label_opacity: f64) -> bool {
    !label_drawn || label_width == 0.0 || label_opacity < 0.1
}

#[derive(Debug, PartialEq)]
pub enum TipSide {
    Right,
    Below,
}

pub fn rail_tip_side(nav_is_top: bool) -> TipSide {
    if nav_is_top {
        TipSide::Below
    } else {
        TipSide::Right
    }
}

/// Vertical centre of a side tooltip against its item.
pub fn rail_tip_top(item_top: f64, item_h: f64, tip_h: f64) -> f64 {
    (item_top + (item_h - tip_h) / 2.0).round()
}

// ---- presetchip.js ----

#[derive(Debug, PartialEq)]
pub struct Chip {
    pub name: String,
    pub changed: bool,
}

/// The chip names the bound look, else the current preset, else the theme the player picked (or "custom look").
pub fn chip(bound: Option<&str>, current: Option<(&str, bool)>, theme_name: &str) -> Chip {
    Chip {
        name: bound
            .map(String::from)
            .or_else(|| current.map(|c| c.0.to_owned()))
            .unwrap_or_else(|| theme_name.to_owned()),
        changed: current.map(|c| c.1).unwrap_or(false),
    }
}

#[derive(Debug, PartialEq)]
pub struct ChipRow {
    pub key: String,
    pub label: String,
    pub checked: bool,
    /// "Alt+1".."Alt+9" for the first nine.
    pub hint: Option<usize>,
}

/// Menu rows: every preset as a radio, then (when a look is bound) "Return to default", then "Manage presets".
pub fn chip_menu(presets: &[(&str, &str)], preset_id: &str, bound: bool) -> (Vec<ChipRow>, bool) {
    let rows = presets
        .iter()
        .enumerate()
        .map(|(i, (id, name))| ChipRow {
            key: format!("preset-{id}"),
            label: (*name).into(),
            checked: *id == preset_id,
            hint: (i < 9).then_some(i + 1),
        })
        .collect();
    (rows, bound)
}

/// "Manage presets" goes here.
pub const MANAGE_PRESETS: &str = "#/settings?focus=presets";

// ---- alive/index.js ----

/// `html[data-fx]` after a settings or media change.
pub fn fx_attr(
    ui: &Value,
    os_reduced_motion: bool,
    fine_pointer: bool,
) -> (&'static str, AliveFlags) {
    let f = alive_flags(ui, os_reduced_motion, fine_pointer);
    (if f.fx { "on" } else { "off" }, f)
}

// ---- critlayout/rail.js and xmcllayout/index.js: when the instance list redraws ----

/// The `game` event always redraws the rail's instance list; a `task` event only when it finished
/// (`state` or `status` is "done"), because that is when an instance appears, is deleted or was played.
pub fn rail_redraws_on_game() -> bool {
    true
}

pub fn rail_redraws_on_task(task: &Value) -> bool {
    task["state"] == "done" || task["status"] == "done"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn skyline_is_stable_per_id_and_differs_between_ids() {
        let a = skyline_shape("one");
        assert_eq!(a, skyline_shape("one"));
        assert_ne!(a, skyline_shape("two"));
        assert!(a.far.starts_with("M0 72V") && a.far.ends_with("V72Z"));
        assert!(a.light.0 >= 83 && a.light.0 < SKY_WIDTH && a.light.1 > 0 && a.light.1 <= 72);
        // The same constants as the JS: FNV-1a of "" is its offset basis.
        assert_eq!(hash(""), 2166136261);
        let mut r = Random::from(1);
        let v = r.sample();
        assert!((0.0..1.0).contains(&v));
    }

    #[test]
    fn grips_clamp_and_send_one_call_at_a_time() {
        assert_eq!(
            grip_size(Grip::East, (1000.0, 700.0), 50.0, 99.0),
            (1050.0, 700.0)
        );
        assert_eq!(
            grip_size(Grip::South, (1000.0, 700.0), 50.0, -400.0),
            (1000.0, 600.0)
        );
        assert_eq!(
            grip_size(Grip::SouthEast, (1000.0, 700.0), -500.0, 10.0),
            (900.0, 710.0)
        );
        let mut s = GripSender::default();
        assert_eq!(s.want((1.0, 1.0)), Some((1.0, 1.0)));
        assert_eq!(s.want((2.0, 2.0)), None);
        assert_eq!(s.want((3.0, 3.0)), None);
        assert_eq!(s.done(), Some((3.0, 3.0)));
        assert_eq!(s.done(), None);
    }

    #[test]
    fn titlebar_switch_and_buttons() {
        assert!(titlebar_on(&json!({"title_bar": true})) && !titlebar_on(&json!({})));
        assert_eq!(max_button(true), ("shell.restore_window", "copy"));
        assert_eq!(max_button(false).1, "square");
        assert_eq!(WINDOW_ACTIONS, ["minimize", "maximize", "close"]);
    }

    #[test]
    fn topbar_crumb_and_hairline() {
        let routes = [
            ("settings", "Settings", "/settings", None),
            ("java", "Java", "/java", Some("settings")),
        ];
        assert_eq!(
            crumb(&routes, Some("java")).parent,
            Some(("Settings".into(), "#/settings".into()))
        );
        let c = crumb(&routes, Some("settings"));
        assert!(c.parent.is_none() && c.title == "Settings");
        assert_eq!(crumb(&routes, None).title, "");
        assert!(!bar_edge(0.0) && bar_edge(1.0));
    }

    #[test]
    fn rail_slides_only_when_the_width_changes_and_motion_is_on() {
        assert_eq!(
            rail_slide(false, false, false, 200.0, 200.0),
            RailSlide::None
        );
        assert_eq!(
            rail_slide(false, true, true, 200.0, 64.0),
            RailSlide::Instant
        );
        assert_eq!(
            rail_slide(false, true, false, 200.0, 64.0),
            RailSlide::Collapse { gone: 136.0 }
        );
        assert_eq!(
            rail_slide(true, false, false, 64.0, 200.0),
            RailSlide::Expand { grown: 136.0 }
        );
        assert_eq!(
            rail_slide(false, true, false, 64.0, 64.0),
            RailSlide::Instant
        );
        assert_eq!(rail_toggle_label(true), "shell.expand_the_rail");
    }

    #[test]
    fn nav_pill_tips_and_chip() {
        assert_eq!(
            nav_current(Some("java"), Some("settings")),
            Some("settings")
        );
        assert_eq!(nav_current(Some("home"), None), Some("home"));
        assert!(
            rail_tip_needed(false, 50.0, 1.0)
                && rail_tip_needed(true, 0.0, 1.0)
                && rail_tip_needed(true, 50.0, 0.05)
        );
        assert!(!rail_tip_needed(true, 50.0, 1.0));
        assert_eq!(rail_tip_side(true), TipSide::Below);
        assert_eq!(rail_tip_top(100.0, 40.0, 20.0), 110.0);
        assert_eq!(
            chip(Some("Bound"), Some(("P", true)), "T"),
            Chip {
                name: "Bound".into(),
                changed: true
            }
        );
        assert_eq!(chip(None, None, "Custom").name, "Custom");
        let (rows, bound) = chip_menu(&[("a", "A"), ("b", "B")], "b", true);
        assert!(bound && rows[1].checked && rows[0].hint == Some(1) && rows[1].key == "preset-b");
        let ten: Vec<(String, String)> = (0..10).map(|i| (i.to_string(), i.to_string())).collect();
        let refs: Vec<(&str, &str)> = ten.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(chip_menu(&refs, "", false).0[9].hint, None);
    }

    #[test]
    fn alive_switch_and_rail_redraw_rule() {
        assert_eq!(fx_attr(&json!({}), false, true).0, "on");
        assert_eq!(fx_attr(&json!({"lite": true}), false, true).0, "off");
        assert_eq!(fx_attr(&json!({}), true, true).0, "off");
        assert_eq!(fx_attr(&json!({}), false, false).0, "off");
        assert!(rail_redraws_on_game());
        assert!(
            rail_redraws_on_task(&json!({"state": "done"}))
                && rail_redraws_on_task(&json!({"status": "done"}))
        );
        assert!(!rail_redraws_on_task(&json!({"state": "running"})));
    }
}
