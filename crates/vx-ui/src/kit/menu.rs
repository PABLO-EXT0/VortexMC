//! components/menu.js + menu_items.js + listbox.js + select.js: the state machine of every list that floats (menu,
//! select's option list, listbox, context menu). Items, search filter, active row, arrows / Home / End / Enter /
//! Space / Right / Left / Tab, typeahead (600 ms buffer), submenus and what closes what. Drawing is the widget's.

use super::shortcuts::Key;

pub const SEARCH_FROM: usize = 10;
pub const STAGGER_MAX: usize = 8;
pub const TYPE_RESET_MS: u64 = 600;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub key: String,
    pub label: String,
    pub meta: String,
    pub icon: String,
    /// A look preview left of the label (body, side strip, accent as `#rrggbb`).
    pub swatch: Option<Box<[String; 3]>>,
    pub hint: String,
    pub badge: String,
    pub checked: Option<bool>,
    pub radio: bool,
    pub selected: bool,
    pub disabled: bool,
    pub danger: bool,
    pub keywords: Vec<String>,
    pub items: Option<Vec<Entry>>,
    pub keep_open: bool,
}

impl Item {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Separator,
    Group { label: String, badge: String },
    Item(Item),
}

impl Entry {
    pub fn is_action(&self) -> bool {
        matches!(self, Entry::Item(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Menu,
    Listbox,
}

/// ARIA-equivalent role of a row (accessible role name for the widget).
pub fn role_of(it: &Item, list: Role) -> &'static str {
    if list == Role::Listbox {
        "option"
    } else if it.radio {
        "menuitemradio"
    } else if it.checked.is_some() {
        "menuitemcheckbox"
    } else {
        "menuitem"
    }
}

/// Text split around the first case-insensitive match of `query`: (before, hit, after). No match: whole text.
pub fn marked(text: &str, query: &str) -> (String, String, String) {
    if query.is_empty() {
        return (text.into(), String::new(), String::new());
    }
    let (lt, lq) = (text.to_lowercase(), query.to_lowercase());
    // lowercase can change byte length for a few scripts: only trust a match where the lengths agree.
    match lt.find(&lq) {
        Some(at)
            if lt.len() == text.len()
                && text.is_char_boundary(at)
                && text.is_char_boundary(at + lq.len()) =>
        {
            (
                text[..at].into(),
                text[at..at + lq.len()].into(),
                text[at + lq.len()..].into(),
            )
        }
        _ => (text.into(), String::new(), String::new()),
    }
}

/// Items matching the query; group headers and separators stay only where an item under them is left.
pub fn filter_items(items: &[Entry], query: &str) -> Vec<Entry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return items.to_vec();
    }
    let hit = |it: &Item| {
        std::iter::once(&it.label)
            .chain(std::iter::once(&it.meta))
            .chain(it.keywords.iter())
            .any(|v| v.to_lowercase().contains(&q))
    };
    let (mut out, mut group): (Vec<Entry>, Option<Entry>) = (vec![], None);
    for e in items {
        match e {
            Entry::Group { .. } => group = Some(e.clone()),
            Entry::Separator => {}
            Entry::Item(it) if hit(it) => {
                if let Some(g) = group.take() {
                    out.push(g);
                }
                out.push(e.clone());
            }
            Entry::Item(_) => {}
        }
    }
    out
}

/// The next enabled item after `from` whose label starts with `buffer`; `from` is the current index, or -1.
pub fn typeahead(items: &[&Item], buffer: &str, from: isize) -> Option<usize> {
    let n = items.len() as isize;
    (1..=n)
        .map(|k| (from + k).rem_euclid(n.max(1)) as usize)
        .find(|&i| !items[i].disabled && items[i].label.to_lowercase().starts_with(buffer))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Select,
    Escape,
    Tab,
    Back,
    Outside,
    Toggle,
    Child,
}

impl CloseReason {
    /// Focus goes back to the trigger for these.
    pub fn restores_focus(self) -> bool {
        matches!(self, Self::Escape | Self::Select | Self::Tab | Self::Back)
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    None,
    /// An item was chosen (id); a menu that is not `keep_open` has closed all the way up.
    Chose(String),
    /// A keep-open checkable row flipped.
    Toggled(String, bool),
    Closed(CloseReason),
}

pub struct Menu {
    pub role: Role,
    pub label: String,
    items: Vec<Entry>,
    pub query: String,
    pub has_search: bool,
    shown: Vec<Entry>,
    /// Indices into `shown` of the actionable rows.
    rows: Vec<usize>,
    pub active: Option<usize>,
    child: Option<Box<Menu>>,
    child_row: Option<usize>,
    typed: String,
    typed_at: u64,
    pub open: bool,
    pub is_child: bool,
    /// Ring (keyboard focus indicator) shown: false after pointer moves.
    pub keyboard: bool,
}

impl Menu {
    pub fn new(
        items: Vec<Entry>,
        role: Role,
        label: &str,
        search: Option<bool>,
        keyboard: bool,
    ) -> Self {
        let has_search =
            search.unwrap_or_else(|| items.iter().filter(|e| e.is_action()).count() > SEARCH_FROM);
        let mut m = Self {
            role,
            label: label.into(),
            shown: vec![],
            rows: vec![],
            items,
            query: String::new(),
            has_search,
            active: None,
            child: None,
            child_row: None,
            typed: String::new(),
            typed_at: 0,
            open: true,
            is_child: false,
            keyboard,
        };
        m.draw();
        // Start on the selected row (listbox) or the checked radio; else the first enabled row.
        let start = m.rows.iter().position(|&i| match (&m.shown[i], role) {
            (Entry::Item(it), Role::Listbox) => it.selected,
            (Entry::Item(it), _) => it.checked == Some(true) && it.radio,
            _ => false,
        });
        match start {
            Some(i) => m.active = Some(i),
            None => m.edge(true),
        }
        m
    }

    /// Whether the rows carry a check mark column.
    pub fn show_marks(&self) -> bool {
        self.role == Role::Listbox
            || self
                .items
                .iter()
                .any(|e| matches!(e, Entry::Item(it) if it.checked.is_some() || it.radio))
    }

    pub fn shown(&self) -> &[Entry] {
        &self.shown
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn row(&self, i: usize) -> Option<&Item> {
        match self.shown.get(*self.rows.get(i)?)? {
            Entry::Item(it) => Some(it),
            _ => None,
        }
    }

    fn row_mut(&mut self, i: usize) -> Option<&mut Item> {
        let at = *self.rows.get(i)?;
        match self.shown.get_mut(at)? {
            Entry::Item(it) => Some(it),
            _ => None,
        }
    }

    pub fn active_item(&self) -> Option<&Item> {
        self.row(self.active?)
    }

    /// The deepest open submenu (it owns the keyboard).
    pub fn leaf(&self) -> &Menu {
        self.child.as_deref().map_or(self, |c| c.leaf())
    }

    /// Index into `shown()` of the active row.
    pub fn active_shown(&self) -> Option<usize> {
        self.rows.get(self.active?).copied()
    }

    /// Row index (for `hover`/`choose`) of the `shown()` entry `i`; None for a separator or group.
    pub fn row_of_shown(&self, i: usize) -> Option<usize> {
        self.rows.iter().position(|&r| r == i)
    }

    pub fn leaf_mut(&mut self) -> &mut Menu {
        if self.child.is_some() {
            self.child.as_deref_mut().unwrap().leaf_mut()
        } else {
            self
        }
    }

    pub fn child(&self) -> Option<&Menu> {
        self.child.as_deref()
    }

    /// Row stagger index (first eight rows arrive one after another), None beyond.
    pub fn stagger(&self, row: usize) -> Option<usize> {
        (row < STAGGER_MAX).then_some(row)
    }

    fn draw(&mut self) {
        self.shown = filter_items(&self.items, &self.query);
        self.rows = self
            .shown
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_action())
            .map(|(i, _)| i)
            .collect();
    }

    pub fn set_items(&mut self, items: Vec<Entry>) {
        self.items = items;
        self.draw();
        self.active = None;
    }

    pub fn set_query(&mut self, q: &str) {
        self.query = q.into();
        self.draw();
        self.active = None;
        self.edge(true);
    }

    fn enabled(&self, i: usize) -> bool {
        self.row(i).is_some_and(|r| !r.disabled)
    }

    fn step(&mut self, dir: isize) {
        let n = self.rows.len() as isize;
        if n == 0 {
            return;
        }
        let mut i = self.active.map_or(-1, |a| a as isize);
        for _ in 0..n {
            i = (i + dir).rem_euclid(n);
            if self.enabled(i as usize) {
                break;
            }
        }
        self.active = Some(i as usize);
        self.keyboard = true;
    }

    fn edge(&mut self, first: bool) {
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        if !first {
            order.reverse();
        }
        if let Some(i) = order.into_iter().find(|&i| self.enabled(i)) {
            self.active = Some(i);
        }
    }

    /// Pointer over a row: it becomes current without the focus ring; a row with a submenu opens it.
    pub fn hover(&mut self, i: Option<usize>) {
        self.keyboard = false;
        if self.child.is_some() && i.is_none() {
            return; // leaving toward the submenu keeps the row
        }
        self.active = i;
        match i.and_then(|i| self.row(i).cloned()) {
            Some(r) if r.items.is_some() && !r.disabled => self.open_child(i.unwrap()),
            _ => self.close_child(),
        }
    }

    fn open_child(&mut self, i: usize) {
        if self.child_row == Some(i) {
            return;
        }
        self.close_child();
        if let Some(Item {
            items: Some(sub),
            label,
            ..
        }) = self.row(i).cloned()
        {
            let mut c = Menu::new(sub, Role::Menu, &label, None, self.keyboard);
            c.is_child = true;
            self.child = Some(Box::new(c));
            self.child_row = Some(i);
        }
    }

    fn close_child(&mut self) {
        self.child = None;
        self.child_row = None;
    }

    /// Row i chosen (click or Enter): a submenu row opens it; checkable keep-open rows flip; the rest close everything.
    pub fn choose(&mut self, i: usize) -> Outcome {
        let Some(r) = self.row(i).cloned() else {
            return Outcome::None;
        };
        if r.disabled {
            return Outcome::None;
        }
        if r.items.is_some() {
            self.active = Some(i);
            self.open_child(i);
            return Outcome::None;
        }
        if r.checked.is_some() && r.keep_open {
            let on = !r.checked.unwrap_or(false);
            if let Some(m) = self.row_mut(i) {
                m.checked = Some(on);
            }
            return Outcome::Toggled(r.id, on);
        }
        self.open = false;
        Outcome::Chose(r.id)
    }

    /// One key event. `now` is a millisecond clock for the typeahead buffer.
    pub fn key(&mut self, k: Key, now: u64) -> Outcome {
        if let Some(c) = self.child.as_mut() {
            // The submenu owns the keyboard; Left/Esc close only it.
            match c.key(k, now) {
                Outcome::Closed(CloseReason::Back) | Outcome::Closed(CloseReason::Escape) => {
                    self.close_child();
                    return Outcome::None;
                }
                Outcome::Chose(id) => {
                    self.open = false;
                    return Outcome::Chose(id);
                }
                Outcome::Closed(r) => {
                    self.open = false;
                    return Outcome::Closed(r);
                }
                o => return o,
            }
        }
        let search = self.has_search;
        match k.key {
            "ArrowDown" => self.step(1),
            "ArrowUp" => self.step(-1),
            "Home" if !search => {
                self.edge(true);
                self.keyboard = true
            }
            "End" if !search => {
                self.edge(false);
                self.keyboard = true
            }
            "Enter" => {
                if let Some(a) = self.active {
                    let o = self.choose(a);
                    return self.finish(o);
                }
            }
            " " if !search => {
                if let Some(a) = self.active {
                    let o = self.choose(a);
                    return self.finish(o);
                }
            }
            "ArrowRight" => {
                if let Some(a) = self
                    .active
                    .filter(|&a| self.row(a).is_some_and(|r| r.items.is_some()))
                {
                    self.open_child(a);
                    if let Some(c) = self.child.as_mut() {
                        c.keyboard = true;
                    }
                }
            }
            "ArrowLeft" if self.is_child => {
                self.open = false;
                return Outcome::Closed(CloseReason::Back);
            }
            "Tab" => {
                self.open = false;
                return Outcome::Closed(CloseReason::Tab);
            }
            "Escape" => {
                self.open = false;
                return Outcome::Closed(CloseReason::Escape);
            }
            s if !search && s.chars().count() == 1 && !k.ctrl && !k.meta && !k.alt => {
                let fresh = now.saturating_sub(self.typed_at) > TYPE_RESET_MS;
                if fresh {
                    self.typed.clear();
                }
                self.typed.push_str(&s.to_lowercase());
                self.typed_at = now;
                let items: Vec<&Item> = (0..self.rows.len()).filter_map(|i| self.row(i)).collect();
                let from = self.active.map_or(-1, |a| a as isize);
                let from = if self.typed.chars().count() > 1 {
                    from - 1
                } else {
                    from
                };
                if let Some(i) = typeahead(&items, &self.typed, from) {
                    self.active = Some(i);
                    self.keyboard = true;
                }
            }
            _ => {}
        }
        Outcome::None
    }

    fn finish(&mut self, o: Outcome) -> Outcome {
        o
    }

    /// Press outside every layer.
    pub fn outside(&mut self) -> Outcome {
        self.open = false;
        Outcome::Closed(CloseReason::Outside)
    }
}

/// select.js: typing on the CLOSED face picks the next option starting with that letter (wrapping, skipping disabled).
pub fn select_type_next(labels: &[(&str, bool)], selected: usize, ch: &str) -> Option<usize> {
    let enabled: Vec<usize> = (0..labels.len()).filter(|&i| !labels[i].1).collect();
    let at = enabled
        .iter()
        .position(|&i| i == selected)
        .map_or(0, |p| p + 1);
    let ch = ch.to_lowercase();
    (0..enabled.len())
        .map(|k| enabled[(at + k) % enabled.len()])
        .find(|&i| labels[i].0.to_lowercase().starts_with(&ch))
}

/// Keys that open a closed select / listbox / menu button: Arrow keys (+ Enter and Space for a select face).
pub fn opens_closed(key: &str, face_accepts_enter: bool) -> bool {
    matches!(key, "ArrowDown" | "ArrowUp") || (face_accepts_enter && matches!(key, "Enter" | " "))
}

/// Context-menu triggers: the context-menu key or Shift+F10.
pub fn is_context_key(k: &Key) -> bool {
    k.key == "ContextMenu" || (k.key == "F10" && k.shift)
}

/// Where the context menu opens for the keyboard: x offset is the middle of the target up to 48 px, y its middle.
pub fn context_anchor(left: f32, top: f32, w: f32, h: f32) -> (f32, f32) {
    (left + (w / 2.0).min(48.0), top + h / 2.0)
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

    fn items(labels: &[&str]) -> Vec<Entry> {
        labels
            .iter()
            .map(|l| Entry::Item(Item::new(l, l)))
            .collect()
    }

    fn menu(labels: &[&str]) -> Menu {
        Menu::new(items(labels), Role::Menu, "m", None, true)
    }

    #[test]
    fn arrows_wrap_and_skip_disabled() {
        let mut v = items(&["a", "b", "c"]);
        if let Entry::Item(it) = &mut v[1] {
            it.disabled = true;
        }
        let mut m = Menu::new(v, Role::Menu, "", None, true);
        assert_eq!(m.active, Some(0));
        m.key(k("ArrowDown"), 0);
        assert_eq!(m.active, Some(2));
        m.key(k("ArrowDown"), 0);
        assert_eq!(m.active, Some(0));
        m.key(k("ArrowUp"), 0);
        assert_eq!(m.active, Some(2));
        m.key(k("Home"), 0);
        assert_eq!(m.active, Some(0));
        m.key(k("End"), 0);
        assert_eq!(m.active, Some(2));
    }

    #[test]
    fn enter_and_space_choose_and_close() {
        let mut m = menu(&["a", "b"]);
        m.key(k("ArrowDown"), 0);
        assert_eq!(m.key(k("Enter"), 0), Outcome::Chose("b".into()));
        assert!(!m.open);
        let mut m = menu(&["a"]);
        assert_eq!(m.key(k(" "), 0), Outcome::Chose("a".into()));
    }

    #[test]
    fn escape_and_tab_close_with_reason() {
        let mut m = menu(&["a"]);
        assert_eq!(m.key(k("Escape"), 0), Outcome::Closed(CloseReason::Escape));
        assert!(CloseReason::Escape.restores_focus() && CloseReason::Tab.restores_focus());
        assert!(!CloseReason::Outside.restores_focus());
        let mut m = menu(&["a"]);
        assert_eq!(m.key(k("Tab"), 0), Outcome::Closed(CloseReason::Tab));
    }

    #[test]
    fn typeahead_buffer_resets_after_600ms() {
        let mut m = menu(&["apple", "apricot", "banana", "blueberry"]);
        m.key(k("b"), 100);
        assert_eq!(m.active, Some(2));
        m.key(k("l"), 300); // "bl" continues from before the current row
        assert_eq!(m.active, Some(3));
        m.key(k("a"), 1500); // buffer was reset: "a" is the next a-word after blueberry
        assert_eq!(m.active, Some(0));
        let mut m = menu(&["apple", "apricot"]);
        m.key(k("a"), 0);
        assert_eq!(m.active, Some(1)); // next after the current one
    }

    #[test]
    fn typeahead_ignored_with_modifiers_and_in_search() {
        let mut m = menu(&["apple", "banana"]);
        m.key(
            Key {
                key: "b",
                ctrl: true,
                ..Default::default()
            },
            0,
        );
        assert_eq!(m.active, Some(0));
        let many: Vec<String> = (0..12).map(|i| format!("item{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let mut m = menu(&refs);
        assert!(m.has_search);
        m.key(k("Home"), 0); // Home goes to the field in a searchable menu
        m.key(k("ArrowDown"), 0);
        m.key(k("Home"), 0);
        assert_eq!(m.active, Some(1));
    }

    #[test]
    fn search_threshold_is_more_than_ten_actions() {
        let ten: Vec<String> = (0..10).map(|i| format!("i{i}")).collect();
        let r: Vec<&str> = ten.iter().map(String::as_str).collect();
        assert!(!menu(&r).has_search);
        assert!(menu(&[&r[..], &["x"]].concat()).has_search);
    }

    #[test]
    fn filter_keeps_group_headers_only_with_hits() {
        let v = vec![
            Entry::Group {
                label: "G1".into(),
                badge: String::new(),
            },
            Entry::Item(Item::new("a", "Alpha")),
            Entry::Separator,
            Entry::Group {
                label: "G2".into(),
                badge: String::new(),
            },
            Entry::Item(Item::new("b", "Beta")),
        ];
        let f = filter_items(&v, "bet");
        assert_eq!(f.len(), 2);
        assert!(matches!(&f[0], Entry::Group { label, .. } if label == "G2"));
        let mut it = Item::new("c", "Zed");
        it.keywords = vec!["omega".into()];
        assert_eq!(filter_items(&[Entry::Item(it)], " OMEG ").len(), 1);
        assert_eq!(filter_items(&v, "").len(), 5);
    }

    #[test]
    fn query_moves_active_to_first_hit_and_empty_is_none() {
        let many: Vec<String> = (0..12).map(|i| format!("item{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let mut m = menu(&refs);
        m.set_query("item7");
        assert_eq!(m.row_count(), 1);
        assert_eq!(m.active_item().unwrap().id, "item7");
        m.set_query("zzz");
        assert_eq!(m.row_count(), 0);
        assert_eq!(m.active, None);
        assert_eq!(m.key(k("Enter"), 0), Outcome::None);
    }

    #[test]
    fn marked_splits_on_first_match_only() {
        assert_eq!(
            marked("Fabric API", "ric"),
            ("Fab".into(), "ric".into(), " API".into())
        );
        assert_eq!(marked("abc", "x"), ("abc".into(), "".into(), "".into()));
        assert_eq!(marked("abc", ""), ("abc".into(), "".into(), "".into()));
        assert_eq!(marked("ÄBC", "äb").1, "ÄB");
    }

    #[test]
    fn submenu_opens_right_closes_left_and_chose_bubbles() {
        let mut parent = Item::new("p", "Parent");
        parent.items = Some(items(&["x", "y"]));
        let mut m = Menu::new(
            vec![Entry::Item(parent), Entry::Item(Item::new("z", "Z"))],
            Role::Menu,
            "",
            None,
            true,
        );
        m.key(k("ArrowRight"), 0);
        assert!(m.child().is_some());
        m.key(k("ArrowDown"), 0);
        assert_eq!(m.leaf().active_item().unwrap().id, "y");
        m.key(k("ArrowLeft"), 0);
        assert!(m.child().is_none());
        assert!(m.open);
        m.key(k("ArrowRight"), 0);
        assert_eq!(m.key(k("Enter"), 0), Outcome::Chose("x".into()));
        assert!(!m.open);
    }

    #[test]
    fn escape_in_submenu_closes_only_it_and_pointer_hover_opens_it() {
        let mut parent = Item::new("p", "Parent");
        parent.items = Some(items(&["x"]));
        let mut m = Menu::new(
            vec![Entry::Item(parent), Entry::Item(Item::new("z", "Z"))],
            Role::Menu,
            "",
            None,
            false,
        );
        m.hover(Some(0));
        assert!(m.child().is_some() && !m.keyboard);
        assert_eq!(m.key(k("Escape"), 0), Outcome::None);
        assert!(m.child().is_none() && m.open);
        m.hover(Some(1));
        assert!(m.child().is_none());
    }

    #[test]
    fn checkable_keep_open_toggles_in_place() {
        let mut it = Item::new("c", "Check");
        it.checked = Some(false);
        it.keep_open = true;
        let mut m = Menu::new(vec![Entry::Item(it)], Role::Menu, "", None, true);
        assert!(m.show_marks());
        assert_eq!(m.key(k("Enter"), 0), Outcome::Toggled("c".into(), true));
        assert!(m.open);
        assert_eq!(m.active_item().unwrap().checked, Some(true));
    }

    #[test]
    fn listbox_starts_on_selected_and_radio_on_checked() {
        let mut v = items(&["a", "b", "c"]);
        if let Entry::Item(it) = &mut v[2] {
            it.selected = true;
        }
        let m = Menu::new(v, Role::Listbox, "", None, false);
        assert_eq!(m.active, Some(2));
        assert!(m.show_marks());
        let mut v = items(&["a", "b"]);
        if let Entry::Item(it) = &mut v[1] {
            it.radio = true;
            it.checked = Some(true);
        }
        assert_eq!(Menu::new(v, Role::Menu, "", None, false).active, Some(1));
    }

    #[test]
    fn roles() {
        let mut it = Item::new("a", "a");
        assert_eq!(role_of(&it, Role::Menu), "menuitem");
        it.checked = Some(false);
        assert_eq!(role_of(&it, Role::Menu), "menuitemcheckbox");
        it.radio = true;
        assert_eq!(role_of(&it, Role::Menu), "menuitemradio");
        assert_eq!(role_of(&it, Role::Listbox), "option");
    }

    #[test]
    fn disabled_row_cannot_be_chosen_and_stagger_caps_at_eight() {
        let mut it = Item::new("a", "a");
        it.disabled = true;
        let mut m = Menu::new(vec![Entry::Item(it)], Role::Menu, "", None, true);
        assert_eq!(m.choose(0), Outcome::None);
        assert_eq!(m.stagger(7), Some(7));
        assert_eq!(m.stagger(8), None);
    }

    #[test]
    fn select_face_typeahead_wraps_and_skips_disabled() {
        let l = [
            ("Alpha", false),
            ("Beta", true),
            ("Bravo", false),
            ("Alto", false),
        ];
        assert_eq!(select_type_next(&l, 0, "b"), Some(2));
        assert_eq!(select_type_next(&l, 2, "a"), Some(3));
        assert_eq!(select_type_next(&l, 3, "a"), Some(0));
        assert_eq!(select_type_next(&l, 0, "q"), None);
        assert!(opens_closed("Enter", true) && !opens_closed("Enter", false));
        assert!(opens_closed("ArrowDown", false));
    }

    #[test]
    fn context_keys() {
        assert!(is_context_key(&k("ContextMenu")));
        assert!(is_context_key(&Key {
            key: "F10",
            shift: true,
            ..Default::default()
        }));
        assert!(!is_context_key(&k("F10")));
        assert_eq!(context_anchor(10.0, 20.0, 200.0, 40.0), (58.0, 40.0));
        assert_eq!(context_anchor(10.0, 20.0, 40.0, 40.0), (30.0, 40.0));
    }
}
