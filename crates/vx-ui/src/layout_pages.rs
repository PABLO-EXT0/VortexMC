//! What the layouts add around the pages (js/layouts/*): Crit's and Leather's rail instances, header history, modal routes,
//! page names and settings pages, Leather's dock and Horizon rows, XMCL's "more" tabs and Create Game, and the key tables of
//! the layouts' widgets. Pure: values in, values out; `shell_layout` and the pages draw them. Layout-independent pages are
//! in `pages/` (Decisions.md 22).

use serde_json::Value;

// ---- keys -------------------------------------------------------------------------------------------------------------

/// The key tables of the layouts' widgets (layouts/critlayout/kit.js, prismlayout/{main,instance,kit,...}.js).
pub mod keys {
    #[derive(Clone, Copy, Default, PartialEq, Debug)]
    pub struct Mods {
        pub ctrl: bool,
        pub shift: bool,
        pub alt: bool,
    }

    impl Mods {
        pub const NONE: Mods = Mods {
            ctrl: false,
            shift: false,
            alt: false,
        };
        pub const CTRL: Mods = Mods {
            ctrl: true,
            ..Mods::NONE
        };
        pub const SHIFT: Mods = Mods {
            shift: true,
            ..Mods::NONE
        };
    }

    /// Crit's segmented control (kit.js `segmented`): Left/Right move and wrap; the moved-to item is chosen.
    pub fn seg_step(key: &str, at: usize, len: usize) -> Option<usize> {
        if len == 0 {
            return None;
        }
        match key {
            "ArrowRight" => Some((at + 1) % len),
            "ArrowLeft" => Some((at + len - 1) % len),
            _ => None,
        }
    }

    /// Prism's vertical tab list (instance.js): Down/Up/Home/End, no wrap, nothing past the ends.
    pub fn tab_list(key: &str, at: usize, len: usize) -> Option<usize> {
        let to = match key {
            "ArrowDown" => at as i64 + 1,
            "ArrowUp" => at as i64 - 1,
            "Home" => 0,
            "End" => len as i64 - 1,
            _ => return None,
        };
        (to >= 0 && (to as usize) < len).then_some(to as usize)
    }

    /// Up/Down in a pick list (addinstance.js, browse.js): one step, none past the ends.
    pub fn up_down(key: &str, at: Option<usize>, len: usize) -> Option<usize> {
        let at = at.map(|a| a as i64).unwrap_or(-1);
        let to = match key {
            "ArrowDown" => at + 1,
            "ArrowUp" => at - 1,
            _ => return None,
        };
        (to >= 0 && (to as usize) < len).then_some(to as usize)
    }

    /// Enter in a field or list that has one default action (browse, gpages, state, misc, kit).
    pub fn is_enter(key: &str) -> bool {
        key == "Enter"
    }

    /// `ContextMenu`, or Shift+F10 (not plain F10): opens the menu at the keyboard's row.
    pub fn is_menu(key: &str, m: Mods) -> bool {
        key == "ContextMenu" || (key == "F10" && m.shift)
    }

    /// Prism's table / list box (kit.js `list`): what a key does to the selection.
    #[derive(Debug, PartialEq)]
    pub enum ListKey {
        /// Select this row (`range`: extend with Shift).
        Move {
            to: usize,
            range: bool,
        },
        Activate(usize),
        SelectAll,
        Menu,
    }

    pub fn list_key(
        key: &str,
        m: Mods,
        at: Option<usize>,
        len: usize,
        multi: bool,
        has_menu: bool,
    ) -> Option<ListKey> {
        if len > 0 {
            let a = at.map(|a| a as i64).unwrap_or(-1);
            let to = match key {
                "ArrowDown" => Some(a + 1),
                "ArrowUp" => Some(a - 1),
                "Home" => Some(0),
                "End" => Some(len as i64 - 1),
                "PageDown" => Some(a + 10),
                "PageUp" => Some(a - 10),
                _ => None,
            };
            if let Some(to) = to {
                return Some(ListKey::Move {
                    to: to.clamp(0, len as i64 - 1) as usize,
                    range: m.shift,
                });
            }
        }
        if key == "Enter" {
            return at.map(ListKey::Activate);
        }
        if multi && m.ctrl && key.eq_ignore_ascii_case("a") {
            return Some(ListKey::SelectAll);
        }
        (has_menu && is_menu(key, m)).then_some(ListKey::Menu)
    }

    /// Prism's instance grid, arrows and Home/End (main.js `step`): the tiles are `(left, top)`; Up/Down go to the nearest
    /// row above or below and, in it, the tile closest in `left`.
    pub fn grid_step(tiles: &[(f32, f32)], at: Option<usize>, key: &str) -> Option<usize> {
        if tiles.is_empty() {
            return None;
        }
        let Some(at) = at else { return Some(0) };
        match key {
            "ArrowLeft" => return at.checked_sub(1),
            "ArrowRight" => return (at + 1 < tiles.len()).then_some(at + 1),
            "Home" => return Some(0),
            "End" => return Some(tiles.len() - 1),
            _ => {}
        }
        let down = key == "ArrowDown";
        if !down && key != "ArrowUp" {
            return None;
        }
        let from = tiles[at];
        let rows: Vec<usize> = (0..tiles.len())
            .filter(|&i| {
                if down {
                    tiles[i].1 > from.1 + 1.0
                } else {
                    tiles[i].1 < from.1 - 1.0
                }
            })
            .collect();
        let edge = rows.iter().map(|&i| tiles[i].1).fold(
            if down { f32::MAX } else { f32::MIN },
            |a, b| if down { a.min(b) } else { a.max(b) },
        );
        rows.into_iter()
            .filter(|&i| (tiles[i].1 - edge).abs() < 2.0)
            .min_by(|&a, &b| {
                (tiles[a].0 - from.0)
                    .abs()
                    .total_cmp(&(tiles[b].0 - from.0).abs())
            })
    }

    /// What a key does on the focused instance tile (main.js, view keydown).
    #[derive(Debug, PartialEq)]
    pub enum TileKey {
        Refresh,
        Activate,
        Rename,
        Remove,
        Menu,
    }

    pub fn tile_key(key: &str, m: Mods, has_current: bool) -> Option<TileKey> {
        if key == "F5" {
            return Some(TileKey::Refresh);
        }
        if !has_current {
            return None;
        }
        match key {
            "Enter" => Some(TileKey::Activate),
            "F2" => Some(TileKey::Rename),
            "Delete" | "Backspace" if !m.ctrl => Some(TileKey::Remove),
            _ if is_menu(key, m) => Some(TileKey::Menu),
            _ => None,
        }
    }

    /// Type a name to jump to it: letters join a buffer that resets after `TYPE_RESET_MS` of silence.
    pub const TYPE_RESET_MS: u64 = 800;

    #[derive(Default)]
    pub struct TypeAhead {
        buf: String,
        at: u64,
    }

    impl TypeAhead {
        /// A printable key (not Space, not with Ctrl/Alt): the buffer to match names against.
        pub fn push(&mut self, key: &str, m: Mods, now_ms: u64) -> Option<&str> {
            let mut c = key.chars();
            let (Some(ch), None) = (c.next(), c.next()) else {
                return None;
            };
            if m.ctrl || m.alt || ch == ' ' {
                return None;
            }
            if now_ms.saturating_sub(self.at) > TYPE_RESET_MS {
                self.buf.clear();
            }
            self.buf.extend(ch.to_lowercase());
            self.at = now_ms;
            Some(&self.buf)
        }
    }

    /// The first name that starts with what was typed.
    pub fn type_ahead_hit(names: &[&str], typed: &str) -> Option<usize> {
        names
            .iter()
            .position(|n| n.to_lowercase().starts_with(typed))
    }

    /// Prism's window-wide chords (main.js `onKey`): Ctrl+Shift+P palette, Ctrl+K kill, Ctrl+I edit, Ctrl+G group and
    /// Ctrl+1..9 the account.
    #[derive(Debug, PartialEq)]
    pub enum Chord {
        Palette,
        Kill,
        Edit,
        Group,
        Account(usize),
    }

    pub fn chord(
        key: &str,
        m: Mods,
        typing: bool,
        dialog_open: bool,
        has_current: bool,
    ) -> Option<Chord> {
        if !m.ctrl || m.alt || typing || dialog_open {
            return None;
        }
        let k = key.to_lowercase();
        if m.shift {
            return (k == "p").then_some(Chord::Palette);
        }
        match k.as_str() {
            "k" => Some(Chord::Kill),
            "i" if has_current => Some(Chord::Edit),
            "g" if has_current => Some(Chord::Group),
            d if d.len() == 1 && ('1'..='9').contains(&d.chars().next().unwrap()) => {
                Some(Chord::Account(d.parse::<usize>().unwrap() - 1))
            }
            _ => None,
        }
    }

    /// The log page's find box (logpage.js): Enter and F3 find the next hit, with Shift the previous; Ctrl+F focuses it.
    #[derive(Debug, PartialEq)]
    pub enum Find {
        Next(i32),
        Focus,
    }

    pub fn find_key(key: &str, m: Mods, in_box: bool) -> Option<Find> {
        let dir = if m.shift { -1 } else { 1 };
        match key {
            "Enter" if in_box => Some(Find::Next(dir)),
            "F3" => Some(Find::Next(dir)),
            k if m.ctrl && k.eq_ignore_ascii_case("f") => Some(Find::Focus),
            _ => None,
        }
    }

    /// The screenshots grid (misc.js): Delete removes the picked, Ctrl+A picks all, Ctrl+C copies one, Enter views one.
    #[derive(Debug, PartialEq)]
    pub enum ShotKey {
        Remove,
        SelectAll,
        Copy,
        View,
    }

    pub fn shot_key(key: &str, m: Mods, picked: usize) -> Option<ShotKey> {
        match key {
            "Delete" if picked > 0 => Some(ShotKey::Remove),
            "Enter" if picked == 1 => Some(ShotKey::View),
            k if m.ctrl && k.eq_ignore_ascii_case("a") => Some(ShotKey::SelectAll),
            k if m.ctrl && k.eq_ignore_ascii_case("c") && picked == 1 => Some(ShotKey::Copy),
            _ => None,
        }
    }

    /// Crit's side tooltip (kit.js `sideTip`): to the right of the control, to the left when there is no room, never
    /// below. Returns `(left, top)`.
    pub fn side_tip(r: (f32, f32, f32, f32), tip: (f32, f32), win: (f32, f32)) -> (f32, f32) {
        let (rl, rt, rr, rb) = r;
        let left = if rr + 8.0 + tip.0 <= win.0 - 8.0 {
            rr + 8.0
        } else {
            (rl - 8.0 - tip.0).max(8.0)
        };
        let top = (rt + (rb - rt) / 2.0 - tip.1 / 2.0)
            .min(win.1 - tip.1 - 8.0)
            .max(8.0);
        (left.round(), top.round())
    }
}

// ---- Crit and Leather ---------------------------------------------------------------------------------------------------

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// The instances the rail lists (rail.js `SHOWN`); the rest stay on the Instances page.
pub const SHOWN: usize = 8;

/// The "current instance" (current.js): Home's own pick, else the last played, else the first.
pub fn current_of<'a>(list: &'a [Value], pick: Option<&str>) -> Option<&'a Value> {
    list.iter()
        .find(|i| pick.is_some_and(|p| s(i, "id") == p))
        .or_else(|| {
            list.iter()
                .find(|i| i["last_played"].as_f64().unwrap_or(0.0) > 0.0)
        })
        .or_else(|| list.first())
}

#[derive(Clone, Debug, PartialEq)]
pub struct RailInstance {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub has_data: bool,
    pub current: bool,
}

/// Crit's rail instances: at most `SHOWN`, the current one ringed.
pub fn rail_instances(list: &[Value], pick: Option<&str>) -> Vec<RailInstance> {
    let cur = current_of(list, pick).map(|i| s(i, "id").to_string());
    list.iter()
        .take(SHOWN)
        .map(|i| RailInstance {
            id: s(i, "id").into(),
            name: s(i, "name").into(),
            icon: s(i, "icon").into(),
            has_data: !s(i, "icon_data").is_empty(),
            current: cur.as_deref() == Some(s(i, "id")),
        })
        .collect()
}

/// The rail is rebuilt only when this changes (it flashed when rebuilt on every page change or game event).
pub fn rail_signature(list: &[Value]) -> String {
    list.iter()
        .take(SHOWN)
        .map(|i| {
            format!(
                "{}\u{0}{}\u{0}{}\u{0}{}",
                s(i, "id"),
                s(i, "name"),
                s(i, "icon"),
                s(i, "icon_data").len()
            )
        })
        .collect::<Vec<_>>()
        .join("\u{1}")
}

/// Skins opens for the active profile, offline or not; none when there is no profile yet.
pub fn skins_href(active: Option<&str>) -> String {
    match active.filter(|a| !a.is_empty()) {
        Some(id) => format!("#/skin?id={}", crate::router::percent_encode(id)),
        None => "#/skin".into(),
    }
}

/// The header's back and forward (header.js `history_`): the browser does not say whether a step exists, so the visited
/// hashes are kept.
pub struct History {
    stack: Vec<String>,
    pos: usize,
}

impl History {
    pub fn new(first: &str) -> Self {
        History {
            stack: vec![first.into()],
            pos: 0,
        }
    }
    /// A navigation happened (hashchange).
    pub fn visit(&mut self, now: &str) {
        if self.pos > 0 && self.stack[self.pos - 1] == now {
            self.pos -= 1;
        } else if self.stack.get(self.pos + 1).is_some_and(|h| h == now) {
            self.pos += 1;
        } else if self.stack[self.pos] != now {
            self.stack.truncate(self.pos + 1);
            self.stack.push(now.into());
            self.pos += 1;
        }
    }
    pub fn can_back(&self) -> bool {
        self.pos > 0
    }
    pub fn can_forward(&self) -> bool {
        self.pos + 1 < self.stack.len()
    }
    /// Back or forward: the hash to go to.
    pub fn back(&self) -> Option<&str> {
        self.can_back().then(|| self.stack[self.pos - 1].as_str())
    }
    pub fn forward(&self) -> Option<&str> {
        self.can_forward()
            .then(|| self.stack[self.pos + 1].as_str())
    }
}

/// How the Crit family names a page in its bar and rail (index.js `swapPages`): Discover is "Addons", Skin is "Skins", and
/// Servers is a page of its own. `None`: the route's own label.
pub fn page_label_key(layout: &str, route_id: &str) -> Option<&'static str> {
    if !matches!(layout, "critlayout" | "leatherlayout") {
        return None;
    }
    match route_id {
        "discover" => Some("critlayout.addons"),
        "skin" => Some("skinlib.skins"),
        "servers" => Some("critlayout.servers"),
        _ => None,
    }
}

/// Pages Crit draws as modals over the page behind (modalroutes.js).
#[derive(Debug, PartialEq)]
pub struct ModalSpec {
    pub size: &'static str,
    pub icon: &'static str,
    pub title_key: &'static str,
    pub sub_key: Option<&'static str>,
    /// The rail item the modal opens from (focus goes back to it).
    pub from: &'static str,
}

pub fn modal_spec(layout: &str, route_id: &str) -> Option<ModalSpec> {
    if layout == "prismlayout" {
        // Prism shows every page but its instance view as a window with a title strip and Close (chrome.js hostbar)
        if matches!(route_id, "" | "instances" | "instance") {
            return None;
        }
        let r = crate::routes::ROUTES.iter().find(|r| r.id == route_id)?;
        // Settings and Accounts are Prism's centred dialog (Settings.png) over the dimmed main window
        let dialog = matches!(route_id, "settings" | "accounts");
        return Some(ModalSpec {
            size: if dialog { "pdialog" } else { "host" },
            icon: "",
            title_key: r.label_key,
            sub_key: None,
            from: r.id,
        });
    }
    if !matches!(layout, "critlayout" | "leatherlayout") {
        return None;
    }
    match route_id {
        "settings" => Some(ModalSpec {
            size: "settings",
            icon: "settings",
            title_key: "common.settings",
            sub_key: None,
            from: "settings",
        }),
        // Crit has no instance page: an instance's Console, Screenshots, Health, Settings, Worlds and Mods are modals over
        // the page behind (critlayout/modals.js, addons_modal.js); the title is the instance's name
        "instance" => Some(ModalSpec {
            size: "wide",
            icon: "box",
            title_key: "common.instances",
            sub_key: None,
            from: "instances",
        }),
        // Leather draws Accounts itself over Home (ui/layout_leather_pages.slint): no frame from the shell
        "accounts" if layout == "leatherlayout" => Some(ModalSpec {
            size: "leather",
            icon: "user",
            title_key: "routes.accounts",
            sub_key: None,
            from: "accounts",
        }),
        "accounts" => Some(ModalSpec {
            size: "md",
            icon: "user",
            title_key: "routes.accounts",
            sub_key: Some("critlayout.accounts_sub"),
            from: "accounts",
        }),
        _ => None,
    }
}

/// The page behind a modal route: the last route that is not one (`trackBehind`), "#/" at first.
pub struct Behind(String);

impl Default for Behind {
    fn default() -> Self {
        Behind("#/".into())
    }
}

impl Behind {
    pub fn note(&mut self, layout: &str, hash: &str) {
        let path = hash.trim_start_matches('#').split('?').next().unwrap_or("");
        let id = crate::routes::find(path).map(|r| r.id).unwrap_or("");
        if modal_spec(layout, id).is_none() {
            self.0 = if hash.is_empty() {
                "#/".into()
            } else {
                hash.into()
            };
        }
    }
    pub fn get(&self) -> &str {
        &self.0
    }
}

/// Which page a Crit modal is drawn over: the part of the behind hash `CritData.behind` switches on.
pub fn behind_key(hash: &str) -> &'static str {
    let path = hash.trim_start_matches('#').split('?').next().unwrap_or("");
    match crate::routes::find(path).map(|r| r.id) {
        Some("home") => "home",
        Some("instances") => "instances",
        Some("skin") => "skin",
        Some("servers") => "servers",
        Some("discover") => "discover",
        _ => "other",
    }
}

/// Old settings section ids (links from Home, notifications, the search) and the Crit page that holds them now
/// (settings_groups.js `ALIAS`).
pub fn settings_alias(section: &str) -> &str {
    match section {
        "launcher" | "java" => "general",
        "appearance" => "themes",
        "layout" | "home" | "motion" => "personalization",
        "about" => "credits",
        other => other,
    }
}

/// Crit's Settings pages in order: (id, label key, icon, hint key), then the VortexMC sections that stay as they are.
pub const CRIT_SETTINGS: [(&str, &str, &str, &str); 4] = [
    (
        "general",
        "critlayout.general",
        "wrench",
        "critlayout.general_hint",
    ),
    (
        "personalization",
        "critlayout.personalization",
        "sun",
        "critlayout.personalization_hint",
    ),
    (
        "themes",
        "critlayout.themes",
        "palette",
        "critlayout.themes_hint",
    ),
    (
        "credits",
        "critlayout.credits",
        "heart",
        "critlayout.credits_hint",
    ),
];
pub const CRIT_SETTINGS_TAIL: [&str; 4] = ["downloads", "storage", "security", "updates"];

/// Which of the VortexMC sections each Crit page joins (settings_groups.js: every control stays; only the grouping is Crit's).
pub fn crit_settings_sections(page: &str) -> &'static [&'static str] {
    match page {
        "general" => &["launcher", "java"],
        "personalization" => &["layout", "home", "motion"],
        "themes" => &["appearance"],
        "credits" => &["about"],
        _ => &[],
    }
}

/// The dot and word under an instance's name (status.js): `(status id, kind, label)` come from `instance_status`; this is
/// the dataset the line draws, and nothing is redrawn when the label is the same.
pub fn status_changed(prev_label: &str, label: &str) -> bool {
    prev_label != label
}

/// Leather's dock, under the name: "1.21.1 • Fabric" (home.js `sub`).
pub fn dock_sub(i: &Value, loader_name: &dyn Fn(&str) -> String) -> String {
    use crate::i18n::t;
    let kind = if s(i, "type") == "horizon" {
        t("common.horizon")
    } else if !s(i, "loader").is_empty() {
        loader_name(s(i, "loader"))
    } else {
        t("instance_card.vanilla")
    };
    format!("{} \u{2022} {}", s(i, "mc_version"), kind)
}

/// Leather's Horizon page lists the mods of every Horizon instance (horizon.js `modsCard`).
pub fn horizon_rows(list: &[Value]) -> Vec<&Value> {
    list.iter().filter(|i| s(i, "type") == "horizon").collect()
}

/// Leather's first-run dock has no instance: New instance and Import modpack instead of the Launch split.
pub fn dock_is_first_run(list: &[Value]) -> bool {
    current_of(list, None).is_none()
}

// ---- XMCL -----------------------------------------------------------------------------------------------------------------

/// XMCL Home's "more from VortexMC" pieces become tabs when there is more than one (home.js): `(id, label)`; the first is
/// shown. A piece without a name of its own gets `xmcllayout.more`.
pub fn xmcl_more_tabs(labels: &[Option<String>]) -> Option<Vec<(String, String)>> {
    (labels.len() > 1).then(|| {
        labels
            .iter()
            .enumerate()
            .map(|(i, l)| {
                (
                    i.to_string(),
                    l.clone()
                        .unwrap_or_else(|| crate::i18n::t("xmcllayout.more")),
                )
            })
            .collect()
    })
}

/// XMCL's Create Game dialog (create.js): the New instance dialog with a different header and footer, plus two exits that
/// close it and open the other importers.
#[derive(Debug, PartialEq)]
pub struct CreateGame {
    pub title_key: &'static str,
    pub header_action: (&'static str, &'static str),
    pub footer_action: (&'static str, &'static str),
}

pub fn create_game() -> CreateGame {
    CreateGame {
        title_key: "xmcllayout.create_game",
        header_action: ("import-launcher", "xmcllayout.import_other_launcher"),
        footer_action: ("import-modpack", "xmcllayout.import_modpack"),
    }
}

/// The New instance dialog is XMCL's Create Game when it has both radio groups (`type` and `loader`).
pub fn is_create_game(radio_groups: &[&str]) -> bool {
    ["type", "loader"].iter().all(|g| radio_groups.contains(g))
}

// ---- Prism --------------------------------------------------------------------------------------------------------------

/// What only Prism Layout keeps (prismlayout/state.js): instance groups, the collapsed ones and notes, saved as
/// `ui.prismlayout` (the backend's `_prismlayout` checks it), so it travels with the settings file and survives a switch.
pub mod prism {
    use serde_json::{json, Map, Value};

    pub const NAME_MAX: usize = 60;

    /// The state out of the look (`ui.prismlayout`), with the defaults filled in.
    pub fn state(ui: &Value) -> Value {
        let mut o: Map<String, Value> = ui["prismlayout"].as_object().cloned().unwrap_or_default();
        o.entry("groups").or_insert_with(|| json!({}));
        o.entry("collapsed").or_insert_with(|| json!([]));
        o.entry("notes").or_insert_with(|| json!({}));
        Value::Object(o)
    }

    /// The value to commit as `prismlayout` after changing `patch` (`saveState`).
    pub fn saved(ui: &Value, patch: Value) -> Value {
        let mut o = state(ui);
        if let (Some(a), Some(b)) = (o.as_object_mut(), patch.as_object()) {
            for (k, v) in b {
                a.insert(k.clone(), v.clone());
            }
        }
        o
    }

    /// The group an instance is in, or None (Prism's "Ungrouped").
    pub fn group_of(st: &Value, id: &str) -> Option<String> {
        st["groups"].as_object()?.iter().find_map(|(name, ids)| {
            ids.as_array()
                .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id)))
                .then(|| name.clone())
        })
    }

    /// `[(name, ids)]` in the order the view shows them: named groups by name, then the ungrouped instances (name None).
    /// A group whose instances are all gone is not shown; the ungrouped section shows when it has something, or nothing
    /// else exists.
    pub fn groups_of(st: &Value, ids: &[String]) -> Vec<(Option<String>, Vec<String>)> {
        let mut names: Vec<&String> = st["groups"]
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        names.sort_by_key(|n| n.to_lowercase());
        let mut taken = std::collections::HashSet::new();
        let mut named = vec![];
        for n in names {
            let members = st["groups"][n.as_str()]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let list: Vec<String> = ids
                .iter()
                .filter(|i| members.iter().any(|m| m.as_str() == Some(i.as_str())))
                .cloned()
                .collect();
            if !list.is_empty() {
                taken.extend(list.iter().cloned());
                named.push((Some(n.clone()), list));
            }
        }
        let rest: Vec<String> = ids
            .iter()
            .filter(|i| !taken.contains(*i))
            .cloned()
            .collect();
        if !rest.is_empty() || named.is_empty() {
            named.push((None, rest));
        }
        named
    }

    /// "Change Group" accepts a plain name: not `<>{}`, not a URL (`BAD` in state.js; appearance_schema `_BAD_NAME`).
    pub fn group_name_ok(name: &str) -> bool {
        let n = name.trim();
        let l = n.to_lowercase();
        n.chars().count() <= NAME_MAX
            && !n.contains(['<', '>', '{', '}'])
            && !l.contains("://")
            && !l.contains("url(")
    }

    /// Move an instance to a group (empty: out of every group); a group left empty goes away. Returns the new `groups`.
    pub fn move_to(st: &Value, id: &str, group: &str) -> Value {
        let mut g = st["groups"].as_object().cloned().unwrap_or_default();
        for ids in g.values_mut() {
            if let Some(a) = ids.as_array_mut() {
                a.retain(|x| x.as_str() != Some(id));
            }
        }
        let group = group.trim();
        if !group.is_empty() {
            let e = g.entry(group.to_string()).or_insert_with(|| json!([]));
            if let Some(a) = e.as_array_mut() {
                a.push(json!(id));
            }
        }
        g.retain(|_, ids| ids.as_array().is_some_and(|a| !a.is_empty()));
        Value::Object(g)
    }

    /// Prism's dialogs are windows (chrome.js `place`): the remembered size, kept inside the window, centred.
    /// Returns `(x, y, w, h)`.
    pub fn place(
        saved: Option<(f32, f32)>,
        natural: (f32, f32),
        win: (f32, f32),
    ) -> (f32, f32, f32, f32) {
        const MARGIN: f32 = 8.0;
        let (sw, sh) = saved.unwrap_or(natural);
        let w = sw.clamp(280.0, (win.0 - MARGIN * 2.0).max(280.0));
        let h = sh.clamp(160.0, (win.1 - MARGIN * 2.0).max(160.0));
        (
            ((win.0 - w) / 2.0).round(),
            ((win.1 - h) / 2.0).round(),
            w,
            h,
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn state_has_defaults_and_keeps_the_flags() {
            let s = state(&json!({"prismlayout": {"flag": true}}));
            assert_eq!(s["groups"], json!({}));
            assert_eq!(s["collapsed"], json!([]));
            assert_eq!(s["flag"], json!(true));
            assert_eq!(state(&json!({}))["notes"], json!({}));
            assert_eq!(
                saved(
                    &json!({"prismlayout": {"notes": {"a": "x"}}}),
                    json!({"collapsed": [""]})
                )["notes"]["a"],
                "x"
            );
        }

        #[test]
        fn groups_sort_by_name_and_ungrouped_comes_last() {
            let st = json!({"groups": {"beta": ["b", "gone"], "Alpha": ["a"], "empty": ["gone"]}});
            let ids: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
            let g = groups_of(&st, &ids);
            assert_eq!(g.len(), 3, "a group whose instances are gone is not shown");
            assert_eq!(g[0], (Some("Alpha".into()), vec!["a".into()]));
            assert_eq!(g[1].0.as_deref(), Some("beta"));
            assert_eq!(g[2], (None, vec!["c".into()]));
            assert_eq!(group_of(&st, "b").as_deref(), Some("beta"));
            assert_eq!(group_of(&st, "c"), None);
            // everyone grouped: no empty ungrouped section; nobody at all: the ungrouped section stays
            assert_eq!(groups_of(&st, &ids[..2]).len(), 2);
            assert_eq!(groups_of(&json!({}), &[]), vec![(None, vec![])]);
        }

        #[test]
        fn group_names_are_plain() {
            assert!(group_name_ok("Modded") && group_name_ok("") && group_name_ok("  a b "));
            assert!(
                !group_name_ok("<b>")
                    && !group_name_ok("a{b}")
                    && !group_name_ok("http://x")
                    && !group_name_ok("URL(x)")
            );
            assert!(
                group_name_ok(&"x".repeat(NAME_MAX)) && !group_name_ok(&"x".repeat(NAME_MAX + 1))
            );
        }

        #[test]
        fn moving_between_groups_drops_empty_ones() {
            let st = json!({"groups": {"A": ["a"], "B": ["b"]}});
            let g = move_to(&st, "a", "B");
            assert_eq!(g, json!({"B": ["b", "a"]}));
            assert_eq!(move_to(&json!({"groups": g}), "a", ""), json!({"B": ["b"]}));
            assert_eq!(
                move_to(&st, "z", " New "),
                json!({"A": ["a"], "B": ["b"], "New": ["z"]})
            );
        }

        #[test]
        fn dialogs_keep_their_size_inside_the_window() {
            assert_eq!(
                place(None, (400., 300.), (1000., 800.)),
                (300., 250., 400., 300.)
            );
            assert_eq!(
                place(Some((5000., 5000.)), (0., 0.), (1000., 800.)),
                (8., 8., 984., 784.)
            );
            assert_eq!(place(Some((10., 10.)), (0., 0.), (1000., 800.)).2, 280.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::keys::*;
    use super::*;
    use serde_json::json;

    fn m(c: bool, s: bool) -> Mods {
        Mods {
            ctrl: c,
            shift: s,
            alt: false,
        }
    }

    #[test]
    fn segmented_wraps_both_ways() {
        assert_eq!(seg_step("ArrowRight", 2, 3), Some(0));
        assert_eq!(seg_step("ArrowLeft", 0, 3), Some(2));
        assert_eq!(seg_step("Enter", 0, 3), None);
        assert_eq!(seg_step("ArrowRight", 0, 0), None);
    }

    #[test]
    fn tab_list_and_pick_list_stop_at_the_ends() {
        assert_eq!(tab_list("ArrowDown", 0, 3), Some(1));
        assert_eq!(tab_list("ArrowUp", 0, 3), None);
        assert_eq!(tab_list("End", 0, 3), Some(2));
        assert_eq!(tab_list("Home", 2, 3), Some(0));
        assert_eq!(up_down("ArrowDown", None, 2), Some(0));
        assert_eq!(up_down("ArrowDown", Some(1), 2), None);
        assert_eq!(up_down("ArrowUp", Some(1), 2), Some(0));
        assert!(is_enter("Enter") && !is_enter("F5"));
    }

    #[test]
    fn menu_keys_are_context_menu_and_shift_f10() {
        assert!(is_menu("ContextMenu", Mods::NONE));
        assert!(is_menu("F10", Mods::SHIFT));
        assert!(!is_menu("F10", Mods::NONE));
    }

    #[test]
    fn list_keys() {
        let a = |k, mo, at| list_key(k, mo, at, 30, true, true);
        assert_eq!(
            a("ArrowDown", Mods::NONE, Some(3)),
            Some(ListKey::Move {
                to: 4,
                range: false
            })
        );
        assert_eq!(
            a("PageDown", Mods::SHIFT, Some(25)),
            Some(ListKey::Move {
                to: 29,
                range: true
            })
        );
        assert_eq!(
            a("PageUp", Mods::NONE, Some(3)),
            Some(ListKey::Move {
                to: 0,
                range: false
            })
        );
        assert_eq!(
            a("End", Mods::NONE, None),
            Some(ListKey::Move {
                to: 29,
                range: false
            })
        );
        assert_eq!(a("Enter", Mods::NONE, Some(2)), Some(ListKey::Activate(2)));
        assert_eq!(a("Enter", Mods::NONE, None), None);
        assert_eq!(a("a", Mods::CTRL, None), Some(ListKey::SelectAll));
        assert_eq!(list_key("a", Mods::CTRL, None, 3, false, true), None);
        assert_eq!(a("F10", Mods::SHIFT, Some(1)), Some(ListKey::Menu));
        assert_eq!(
            list_key("ContextMenu", Mods::NONE, Some(1), 3, false, false),
            None
        );
    }

    #[test]
    fn grid_walks_across_groups_like_prism() {
        // two rows of three, then a group header's row of one
        let t = [
            (0., 0.),
            (100., 0.),
            (200., 0.),
            (0., 90.),
            (100., 90.),
            (200., 90.),
            (0., 200.),
        ];
        assert_eq!(grid_step(&t, None, "ArrowDown"), Some(0));
        assert_eq!(grid_step(&t, Some(1), "ArrowDown"), Some(4));
        assert_eq!(grid_step(&t, Some(5), "ArrowDown"), Some(6));
        assert_eq!(grid_step(&t, Some(6), "ArrowUp"), Some(3));
        assert_eq!(grid_step(&t, Some(1), "ArrowUp"), None);
        assert_eq!(grid_step(&t, Some(2), "ArrowRight"), Some(3));
        assert_eq!(grid_step(&t, Some(0), "ArrowLeft"), None);
        assert_eq!(grid_step(&t, Some(3), "Home"), Some(0));
        assert_eq!(grid_step(&t, Some(3), "End"), Some(6));
        assert_eq!(grid_step(&[], None, "Home"), None);
    }

    #[test]
    fn tile_keys() {
        assert_eq!(tile_key("F5", Mods::NONE, false), Some(TileKey::Refresh));
        assert_eq!(tile_key("Enter", Mods::NONE, false), None);
        assert_eq!(tile_key("Enter", Mods::NONE, true), Some(TileKey::Activate));
        assert_eq!(tile_key("F2", Mods::NONE, true), Some(TileKey::Rename));
        assert_eq!(tile_key("Delete", Mods::NONE, true), Some(TileKey::Remove));
        assert_eq!(
            tile_key("Backspace", Mods::NONE, true),
            Some(TileKey::Remove)
        );
        assert_eq!(tile_key("Backspace", Mods::CTRL, true), None);
        assert_eq!(tile_key("F10", Mods::SHIFT, true), Some(TileKey::Menu));
        assert_eq!(
            tile_key("ContextMenu", Mods::NONE, true),
            Some(TileKey::Menu)
        );
    }

    #[test]
    fn type_ahead_buffers_and_resets() {
        let mut t = TypeAhead::default();
        assert_eq!(t.push("a", Mods::NONE, 1000), Some("a"));
        assert_eq!(t.push("l", Mods::NONE, 1500), Some("al"));
        assert_eq!(t.push("p", Mods::NONE, 3000), Some("p"));
        assert_eq!(t.push(" ", Mods::NONE, 3001), None);
        assert_eq!(t.push("Enter", Mods::NONE, 3002), None);
        assert_eq!(t.push("k", Mods::CTRL, 3003), None);
        assert_eq!(type_ahead_hit(&["Beta", "Alpha 10"], "al"), Some(1));
        assert_eq!(type_ahead_hit(&["Beta"], "z"), None);
    }

    #[test]
    fn chords() {
        let c = |k, mo, ty, dl, cur| chord(k, mo, ty, dl, cur);
        assert_eq!(
            c("K", m(true, false), false, false, false),
            Some(Chord::Kill)
        );
        assert_eq!(
            c("i", m(true, false), false, false, true),
            Some(Chord::Edit)
        );
        assert_eq!(c("i", m(true, false), false, false, false), None);
        assert_eq!(
            c("g", m(true, false), false, false, true),
            Some(Chord::Group)
        );
        assert_eq!(
            c("3", m(true, false), false, false, false),
            Some(Chord::Account(2))
        );
        assert_eq!(c("0", m(true, false), false, false, false), None);
        assert_eq!(
            c("P", m(true, true), false, false, false),
            Some(Chord::Palette)
        );
        assert_eq!(c("k", m(true, true), false, false, false), None);
        assert_eq!(c("k", Mods::NONE, false, false, false), None);
        assert_eq!(
            c("k", m(true, false), true, false, false),
            None,
            "typing in a field"
        );
        assert_eq!(
            c("k", m(true, false), false, true, false),
            None,
            "a dialog is open"
        );
    }

    #[test]
    fn find_and_shot_keys() {
        assert_eq!(find_key("Enter", Mods::NONE, true), Some(Find::Next(1)));
        assert_eq!(find_key("Enter", Mods::SHIFT, true), Some(Find::Next(-1)));
        assert_eq!(find_key("Enter", Mods::NONE, false), None);
        assert_eq!(find_key("F3", Mods::SHIFT, false), Some(Find::Next(-1)));
        assert_eq!(find_key("f", Mods::CTRL, false), Some(Find::Focus));
        assert_eq!(shot_key("Delete", Mods::NONE, 2), Some(ShotKey::Remove));
        assert_eq!(shot_key("Delete", Mods::NONE, 0), None);
        assert_eq!(shot_key("Enter", Mods::NONE, 1), Some(ShotKey::View));
        assert_eq!(shot_key("Enter", Mods::NONE, 2), None);
        assert_eq!(shot_key("a", Mods::CTRL, 0), Some(ShotKey::SelectAll));
        assert_eq!(shot_key("c", Mods::CTRL, 1), Some(ShotKey::Copy));
        assert_eq!(shot_key("c", Mods::CTRL, 2), None);
    }

    #[test]
    fn side_tip_goes_right_then_left_never_below() {
        let win = (1000., 800.);
        assert_eq!(
            side_tip((10., 100., 90., 140.), (60., 30.), win),
            (98., 105.)
        );
        assert_eq!(
            side_tip((900., 100., 990., 140.), (60., 30.), win),
            (832., 105.)
        );
        assert_eq!(side_tip((10., 0., 90., 20.), (60., 30.), win).1, 8.);
        assert_eq!(side_tip((10., 790., 90., 800.), (60., 30.), win).1, 762.);
    }

    #[test]
    fn current_instance_is_the_pick_then_last_played_then_first() {
        let l = vec![
            json!({"id":"a","last_played":0}),
            json!({"id":"b","last_played":5}),
            json!({"id":"c"}),
        ];
        assert_eq!(current_of(&l, Some("c")).unwrap()["id"], "c");
        assert_eq!(current_of(&l, Some("gone")).unwrap()["id"], "b");
        assert_eq!(current_of(&l, None).unwrap()["id"], "b");
        assert_eq!(current_of(&l[..1], None).unwrap()["id"], "a");
        assert!(current_of(&[], None).is_none());
        assert!(dock_is_first_run(&[]) && !dock_is_first_run(&l));
    }

    #[test]
    fn rail_lists_eight_and_rings_the_current() {
        let l: Vec<Value> = (0..12)
            .map(|n| json!({"id": format!("i{n}"), "name": format!("N{n}"), "icon": "box"}))
            .collect();
        let r = rail_instances(&l, Some("i2"));
        assert_eq!(r.len(), SHOWN);
        assert_eq!(r.iter().filter(|x| x.current).count(), 1);
        assert!(r[2].current);
        // a ninth instance and a name change are told apart; the ninth does not matter
        let mut l2 = l.clone();
        l2[10]["name"] = json!("x");
        assert_eq!(rail_signature(&l), rail_signature(&l2));
        l2[1]["name"] = json!("x");
        assert_ne!(rail_signature(&l), rail_signature(&l2));
    }

    #[test]
    fn skins_opens_for_the_active_profile() {
        assert_eq!(skins_href(None), "#/skin");
        assert_eq!(skins_href(Some("")), "#/skin");
        assert_eq!(skins_href(Some("a b/c")), "#/skin?id=a%20b%2Fc");
    }

    #[test]
    fn history_tracks_back_and_forward() {
        let mut h = History::new("#/");
        assert!(!h.can_back() && !h.can_forward());
        h.visit("#/instances");
        h.visit("#/discover");
        assert!(h.can_back() && !h.can_forward());
        assert_eq!(h.back(), Some("#/instances"));
        h.visit("#/instances"); // went back
        assert!(h.can_forward());
        assert_eq!(h.forward(), Some("#/discover"));
        h.visit("#/discover"); // went forward
        assert!(!h.can_forward());
        h.visit("#/instances");
        h.visit("#/skin"); // a new branch drops the old forward
        assert!(!h.can_forward());
        h.visit("#/skin"); // the same hash twice is not a step
        assert_eq!(h.back(), Some("#/instances"));
    }

    #[test]
    fn crit_names_and_modals() {
        assert_eq!(
            page_label_key("critlayout", "discover"),
            Some("critlayout.addons")
        );
        assert_eq!(
            page_label_key("leatherlayout", "skin"),
            Some("skinlib.skins")
        );
        assert_eq!(page_label_key("vortex", "discover"), None);
        assert_eq!(page_label_key("critlayout", "home"), None);
        assert_eq!(
            modal_spec("critlayout", "settings").unwrap().size,
            "settings"
        );
        assert_eq!(
            modal_spec("critlayout", "accounts").unwrap().sub_key,
            Some("critlayout.accounts_sub")
        );
        assert!(modal_spec("vortex", "settings").is_none());
        assert_eq!(
            modal_spec("prismlayout", "settings").unwrap().size,
            "pdialog"
        );
        assert!(modal_spec("prismlayout", "instances").is_none());
        assert!(modal_spec("prismlayout", "instance").is_none());
        assert!(modal_spec("critlayout", "home").is_none());
        assert_eq!(modal_spec("critlayout", "instance").unwrap().size, "wide");
        assert_eq!(
            modal_spec("leatherlayout", "instance").unwrap().size,
            "wide"
        );
        assert!(modal_spec("critlayout", "instances").is_none());
        let mut b = Behind::default();
        b.note("critlayout", "#/instances");
        b.note("critlayout", "#/settings");
        assert_eq!(b.get(), "#/instances", "a modal route is not remembered");
        b.note("critlayout", "#/skin?id=a");
        assert_eq!(b.get(), "#/skin?id=a");
    }

    #[test]
    fn every_critlayout_key_exists_in_the_locale() {
        let en = crate::i18n::t;
        for (_, l, _, h) in CRIT_SETTINGS {
            assert!(!en(l).starts_with("critlayout."), "{l}");
            assert!(!en(h).starts_with("critlayout."), "{h}");
        }
        for k in [
            "critlayout.addons",
            "critlayout.servers",
            "critlayout.accounts_sub",
            "xmcllayout.create_game",
            "xmcllayout.more",
            "xmcllayout.import_modpack",
            "xmcllayout.import_other_launcher",
        ] {
            assert_ne!(en(k), k, "{k}");
        }
    }

    #[test]
    fn settings_pages_hold_every_old_section_once() {
        let mut seen: Vec<&str> = vec![];
        for (id, ..) in CRIT_SETTINGS {
            seen.extend(crit_settings_sections(id));
        }
        for old in [
            "launcher",
            "java",
            "appearance",
            "layout",
            "home",
            "motion",
            "about",
        ] {
            assert_eq!(seen.iter().filter(|s| **s == old).count(), 1, "{old}");
            let page = settings_alias(old);
            assert!(
                crit_settings_sections(page).contains(&old),
                "{old} -> {page}"
            );
        }
        assert_eq!(settings_alias("security"), "security");
        assert!(CRIT_SETTINGS_TAIL.iter().all(|t| settings_alias(t) == *t));
    }

    #[test]
    fn leather_dock_and_horizon_rows() {
        let name = |l: &str| l.to_uppercase();
        let i = json!({"mc_version":"1.21.1","loader":"fabric","type":"java"});
        assert_eq!(dock_sub(&i, &name), "1.21.1 \u{2022} FABRIC");
        let hz = json!({"mc_version":"1.20","type":"horizon"});
        assert!(dock_sub(&hz, &name).ends_with(&crate::i18n::t("common.horizon")));
        let plain = json!({"mc_version":"1.20","loader":null});
        assert!(dock_sub(&plain, &name).ends_with(&crate::i18n::t("instance_card.vanilla")));
        assert_eq!(horizon_rows(&[i, hz.clone()]), vec![&hz]);
        assert!(status_changed("Ready", "Running") && !status_changed("Ready", "Ready"));
    }

    #[test]
    fn xmcl_more_tabs_and_create_game() {
        assert!(xmcl_more_tabs(&[Some("a".into())]).is_none());
        let t = xmcl_more_tabs(&[Some("Stats".into()), None]).unwrap();
        assert_eq!(t[0], ("0".into(), "Stats".into()));
        assert_eq!(t[1].0, "1");
        assert_eq!(t[1].1, crate::i18n::t("xmcllayout.more"));
        assert!(is_create_game(&["type", "loader", "x"]) && !is_create_game(&["type"]));
        assert_eq!(create_game().footer_action.0, "import-modpack");
    }
}
