//! What a U6 page shows, as plain data (no window): the controllers build a `Snap` on a worker thread, `u6view` draws it.

pub const CARD_H: f32 = 142.0;
pub const CARD_MIN_W: f32 = 336.0;
pub const GAP: f32 = 12.0;
pub const ROW_H: f32 = 76.0;
pub const HEADER_H: f32 = 36.0;
pub const NOTE_H: f32 = 44.0;
/// The tab row of a Horizon page: the 38 px strip with 6 px above and 24 below.
pub const TABS_H: f32 = 68.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActSpec {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub kind: String,
    pub enabled: bool,
    pub busy: bool,
    pub progress: f32,
    pub a11y: String,
}

impl ActSpec {
    pub fn new(id: &str, label: &str, kind: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: kind.into(),
            enabled: true,
            progress: -1.0,
            ..Self::default()
        }
    }
    pub fn icon(mut self, i: &str) -> Self {
        self.icon = i.into();
        self
    }
    pub fn off(mut self) -> Self {
        self.enabled = false;
        self
    }
    pub fn a11y(mut self, a: &str) -> Self {
        self.a11y = a.into();
        self
    }
}

/// What XMCL's Discover draws beyond the shared results: the filter state, the categories and the two top rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XdSpec {
    pub source: String,
    pub curseforge: bool,
    /// "CurseForge is not configured" while the build has no API key, else "".
    pub cf_note: String,
    pub loader: String,
    pub loaders_on: bool,
    pub sort_label: String,
    pub mc_label: String,
    pub category: String,
    /// (slug, name)
    pub cats: Vec<(String, String)>,
    pub trend: Vec<CardSpec>,
    pub latest: Vec<CardSpec>,
    pub latest_mc: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CardSpec {
    pub key: String,
    pub title: String,
    pub meta: String,
    pub summary: String,
    pub tags: Vec<(String, String)>,
    pub age: String,
    pub icon_url: String,
    pub incompatible: bool,
    pub acts: Vec<ActSpec>,
    /// `data-prefetch` of the JS card: the spec the hover sends after 120 ms.
    pub prefetch: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowSpec {
    pub id: String,
    /// row | header | note
    pub kind: String,
    pub title: String,
    pub sub: String,
    pub desc: String,
    pub mono: String,
    pub badges: Vec<(String, String)>,
    pub acts: Vec<ActSpec>,
    pub toggle: String,
    pub toggle_label: String,
    pub selectable: bool,
    pub selected: bool,
    /// A picture key the host resolves (a data URL or a path), or empty.
    pub thumb: String,
    /// The one-letter tile drawn when a row has no picture (a native Horizon mod or shader), or empty.
    pub letter: String,
    /// An icon name drawn instead of the letter on the pictureless tile (shader packs), or empty.
    pub glyph: String,
    pub rank: String,
    /// 0 = a plain list row; 1 = first row of a card (the Horizon pages); 2 = a later row of the same card.
    pub card: u8,
    /// 0 = the page's full width; 1 = main column and 2 = side column of a split (`.inst-split`, side at 820 px and up).
    pub col: u8,
    /// `tabs` rows: (id, label, count); `rank` is the chosen id.
    pub tabs: Vec<(String, String, u32)>,
    /// A progress bar under the text (0..1).
    pub progress: Option<f32>,
    /// A row drawn as its own inset tile (the VortexMC Horizon Overview's instances).
    pub tile: bool,
    /// The buttons are one choice: a segmented control beside the text, the `primary` one chosen (VortexMC layout).
    pub segments: bool,
}

impl RowSpec {
    pub fn header(t: &str) -> Self {
        Self {
            kind: "header".into(),
            title: t.into(),
            ..Self::default()
        }
    }
    pub fn note(t: &str) -> Self {
        Self {
            kind: "note".into(),
            title: t.into(),
            ..Self::default()
        }
    }
    pub fn row(id: &str, title: &str) -> Self {
        Self {
            kind: "row".into(),
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }
    pub fn height(&self) -> f32 {
        match self.kind.as_str() {
            "header" => HEADER_H,
            "note" => NOTE_H,
            "tabs" => TABS_H,
            _ if crate::skin::prism_on() => 25.0, // a Prism table row
            _ => ROW_H,
        }
    }
    /// The build log: all lines in one selectable, scrolling box (`.native-log`).
    pub fn log(lines: &[String]) -> Self {
        Self {
            kind: "log".into(),
            mono: lines.join("\n"),
            ..Self::default()
        }
    }
    /// A tab strip inside the page (the web puts it under the plate); choosing one sends `row.tab` with the id.
    pub fn tabs(tabs: Vec<(String, String, u32)>, current: &str) -> Self {
        Self {
            kind: "tabs".into(),
            tabs,
            rank: current.into(),
            ..Self::default()
        }
    }
    /// Setup track: `badges` are (done | now | todo, label).
    pub fn track(steps: Vec<(String, String)>) -> Self {
        Self {
            kind: "track".into(),
            badges: steps,
            ..Self::default()
        }
    }
}

/// Group `rows` into one card: the first row starts it (and is its head), the rest belong to it.
pub fn card(mut rows: Vec<RowSpec>) -> Vec<RowSpec> {
    for (i, r) in rows.iter_mut().enumerate() {
        r.card = if i == 0 { 1 } else { 2 };
    }
    rows
}

/// Where a card row sits: in its card, and (log lines) in its run of log lines.
#[derive(Clone, Copy, Default)]
pub struct Pos {
    pub first: bool,
    pub last: bool,
}

/// Positions of every row, plus the gap that follows a card's last row.
pub fn positions(rows: &[RowSpec]) -> Vec<Pos> {
    (0..rows.len())
        .map(|i| {
            let r = &rows[i];
            let next = rows.get(i + 1);
            Pos {
                first: r.card == 1,
                last: r.card != 0 && next.is_none_or(|n| n.card != 2),
            }
        })
        .collect()
}

pub const CARD_PAD: f32 = 16.0;
pub const CARD_GAP: f32 = 12.0;
/// Prism's tighter cards (u6.slint mirrors these numbers).
pub fn card_pad() -> f32 {
    if crate::skin::prism_on() {
        8.0
    } else {
        CARD_PAD
    }
}
pub fn card_gap() -> f32 {
    if crate::skin::prism_on() {
        6.0
    } else {
        CARD_GAP
    }
}
pub const TILE_PAD: f32 = 10.0;
pub const LOG_H: f32 = 16.0;
pub const LOG_BOX: f32 = 280.0;
pub const BTN_H: f32 = 28.0;

/// Lines `text` takes in `width` px at `px` font size (average glyph 0.56 em; a long word may break early).
pub fn text_lines(text: &str, width: f32, px: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let per = (width / (px * 0.56)).floor().max(8.0) as usize;
    text.split('\n')
        .map(|l| l.chars().count().div_ceil(per).max(1))
        .sum::<usize>() as f32
}

/// Whether the row's buttons sit on their own lines under the text (more than one with words).
pub fn acts_below(r: &RowSpec, first: bool, iw: f32) -> bool {
    let words = r.acts.iter().filter(|a| !a.label.is_empty()).count();
    r.card != 0
        && !r.segments
        && r.kind == "row"
        && words > 1
        && (!first || r.acts.iter().map(|a| est_act(a) + 8.0).sum::<f32>() > iw * 0.5)
}

fn est_act(a: &ActSpec) -> f32 {
    a.label.chars().count() as f32 * 7.0 + 28.0 + if a.icon.is_empty() { 0.0 } else { 22.0 }
}

impl RowSpec {
    /// Height at page width `w` of a card row; `first`/`last` say where it sits in its card; `btn_rows(acts, width)` is how
    /// many lines the buttons wrap to. Plain rows keep the fixed list height.
    pub fn height_at(&self, w: f32, pos: Pos, btn_rows: &dyn Fn(&[ActSpec], f32) -> usize) -> f32 {
        let (first, last) = (pos.first, pos.last);
        if self.card == 0 {
            return self.height();
        }
        let iw = (w - 2.0 * card_pad()).max(80.0);
        // the side column's text is the small size, the rest of the page body size
        let prism = crate::skin::prism_on();
        let px = if prism || self.col == 2 { 13.0 } else { 14.0 };
        let k = if prism { 0.88 } else { 1.0 }; // Prism's lines are shorter
        let content = match self.kind.as_str() {
            // the box scrolls inside: at most LOG_BOX tall
            "log" => (LOG_H * (self.mono.matches('\n').count() as f32 + 1.0) + 16.0).min(LOG_BOX),
            // the VortexMC layout gives a header with buttons the buttons' height, so they stay off the rows below
            "header" if !self.acts.is_empty() && crate::u6host::unified() => BTN_H,
            "header" => 20.0,
            "note" => 18.0 * k * text_lines(&self.title, iw, px),
            "track" => 28.0,
            _ => {
                let below = acts_below(self, first, iw);
                let side = if below {
                    0.0
                } else {
                    self.acts.iter().map(|a| est_act(a) + 8.0).sum::<f32>()
                };
                let tw = (iw - side - if self.tile { 2.0 * TILE_PAD } else { 0.0 }).max(80.0);
                // buttons with a tick box and its hint under them (the "try again" rows) have no title line
                let tick = !self.toggle.is_empty() && self.title.is_empty();
                // a row that is only its buttons (the build card's last row) has no title line either
                let bare = below
                    && self.badges.is_empty()
                    && [&self.title, &self.mono, &self.desc, &self.sub]
                        .iter()
                        .all(|t| t.is_empty());
                let mut h = if tick || bare {
                    0.0
                } else if self.id == "plate" {
                    30.0 * k
                } else if first {
                    26.0 * k
                } else if !prism && !self.badges.is_empty() {
                    22.0 // a badge is taller than the title line
                } else {
                    20.0 * k
                };
                // 3 px between the title and each text line under it (u6.slint spacing)
                if !tick {
                    h += 3.0
                        * [&self.mono, &self.desc, &self.sub]
                            .iter()
                            .filter(|t| !t.is_empty())
                            .count() as f32;
                }
                h += 16.0 * text_lines(&self.mono, tw, 12.0);
                h += 18.0 * k * text_lines(&self.desc, tw, px);
                if tick {
                    h += 22.0 + 16.0 * text_lines(&self.sub, iw - 30.0, 13.0);
                } else {
                    h += 18.0 * k * text_lines(&self.sub, tw, px);
                }
                if below {
                    h += 8.0 + btn_rows(&self.acts, iw) as f32 * (BTN_H + 8.0) - 8.0
                        + if tick { 8.0 } else { 0.0 };
                }
                if self.progress.is_some() {
                    h += 14.0;
                }
                h.max(if self.acts.is_empty() { 0.0 } else { BTN_H })
                    // a Horizon instance on the VortexMC Overview is its own tile (u6.slint `inst`)
                    + if self.tile { 2.0 * TILE_PAD } else { 0.0 }
            }
        };
        content + if first { card_pad() } else { card_gap() } + if last { card_pad() } else { 0.0 }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoticeSpec {
    pub kind: String,
    pub title: String,
    pub body: String,
    /// An action button on the notice (Horizon's sign-in gate): its id and label, or empty.
    pub act_id: String,
    pub act_label: String,
}

/// Everything a page shows except the windowed list contents.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snap {
    /// XMCL's ModpackMarket panel (left filters, Trending, Latest Minecraft Version); None under every other layout.
    pub xd: Option<XdSpec>,
    pub page: String,
    pub heading: String,
    pub subheading: String,
    pub toolbar: Vec<ActSpec>,
    /// (id, text, count)
    pub tabs: Vec<(String, String, u32)>,
    pub tab: String,
    pub back_label: String,
    pub back_sub: String,
    pub field: Option<(String, String)>,
    pub field_action: String,
    pub target: Option<(String, String, String)>,
    pub filters: Vec<ActSpec>,
    pub chips: Vec<(String, String)>,
    pub notices: Vec<NoticeSpec>,
    pub note: String,
    pub count_text: String,
    pub meter: Option<(f32, String)>,
    pub kind_chips: Vec<ActSpec>,
    pub kind_pressed: String,
    /// loading | ready | empty | error
    pub state: String,
    pub state_icon: String,
    pub state_title: String,
    pub state_body: String,
    pub state_retry: String,
    pub cards: Vec<CardSpec>,
    pub rows: Vec<RowSpec>,
    pub more_label: String,
    pub selected_text: String,
    pub selection_acts: Vec<ActSpec>,
    pub drop_hint: String,
    pub dimmed: bool,
}

/// How many cards sit side by side in `width`.
pub fn columns(width: f32) -> usize {
    (((width + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(1)
}

// ---- builders: controller state -> Snap ----

use super::discover::{Body, Discover, MainAction, TargetView};
use super::packs::{Action, Packs, Tab};
use super::port::s;
use super::trash::{ItemsPanel, ItemsView, WorldsPanel, WorldsView};
use crate::i18n::{t, t_with};
use crate::kit::play::{instance_label, loader_name, Inst};
use serde_json::{json, Value};

fn tags_of(v: &[super::content::Tag]) -> Vec<(String, String)> {
    v.iter()
        .map(|x| (x.kind.to_string(), x.text.clone()))
        .collect()
}

/// Discover. `progress(task)` is the task's 0..1 progress for a card that is installing.
pub fn discover_snap(
    d: &Discover,
    now: i64,
    offset: i64,
    progress: &dyn Fn(&str) -> Option<f64>,
) -> Snap {
    let mut sn = Snap {
        page: "discover".into(),
        ..Snap::default()
    };
    sn.tabs = d
        .tabs()
        .into_iter()
        .map(|(id, l)| (id.to_string(), l, 0))
        .collect();
    sn.tab = d.ui.kind.clone();
    sn.field = Some((t("discover_filters.search_2"), t("discover_filters.search")));
    sn.target = Some(match d.target_view() {
        TargetView::Note { title, sub } => (title, sub, String::new()),
        TargetView::Picker {
            eyebrow, name, sub, ..
        } => (eyebrow, name, sub),
    });
    let fv = d.filter_view();
    let u = &d.ui;
    let worlds = u.kind == "world";
    if worlds {
        sn.target = None;
    }
    let any = |v: &str, empty: String| if v.is_empty() { empty } else { v.to_string() };
    let btn = |id: &str, label: String, enabled: bool| {
        let mut a = ActSpec::new(id, &label, "");
        a.enabled = enabled;
        a
    };
    sn.filters = vec![btn(
        "mc",
        format!(
            "{}: {}",
            t("common.minecraft"),
            any(&u.mc, t("discover_filters.any_version"))
        ),
        !fv.locked,
    )];
    let horizon = u.kind == "horizon";
    if d.unified {
        sn.heading = t("common.discover");
        if matches!(u.kind.as_str(), "mod" | "modpack" | "horizon") {
            let pill = |id: &str, label: String| ActSpec::new(id, &label, "");
            sn.kind_chips = vec![pill("", t("discover_filters.any_loader"))];
            sn.kind_chips.extend(
                super::discover::LOADERS
                    .iter()
                    .map(|l| pill(l, loader_name(l))),
            );
            if !d.horizon.is_empty() {
                sn.kind_chips.push(pill("horizon", t("common.horizon")));
            }
            sn.kind_pressed = if horizon {
                "horizon".into()
            } else {
                u.loader.clone()
            };
        }
    }
    if fv.uses_loader && !d.unified {
        sn.filters.push(btn(
            "loader",
            format!(
                "{}: {}",
                t("discover_filters.loader"),
                any(&u.loader, t("discover_filters.any_loader"))
            ),
            !fv.locked,
        ));
    }
    sn.filters.push(btn(
        "category",
        format!(
            "{}: {}",
            t("discover_filters.category"),
            if u.category.is_empty() {
                t("discover_filters.all_categories")
            } else {
                d.category_label(&u.category)
            }
        ),
        true,
    ));
    sn.filters.push(btn(
        "sources",
        format!(
            "{}: {}",
            t("discover_filters.source"),
            if u.sources == "all" {
                t("discover_filters.all")
            } else {
                super::content::source_label(&u.sources)
            }
        ),
        true,
    ));
    if worlds {
        sn.filters.retain(|a| a.id != "sources");
    }
    let sorts = sorts_of(&u.kind);
    sn.filters.push(btn(
        "sort",
        format!(
            "{}: {}",
            t("discover_filters.sort_by"),
            sorts
                .iter()
                .find(|x| x.0 == u.sort)
                .or(sorts.first().filter(|_| horizon))
                .map_or(String::new(), |x| x.1.clone())
        ),
        true,
    ));
    sn.filters.push(btn(
        "incompat",
        format!(
            "{}{}",
            if u.incompat { "✓ " } else { "" },
            t("discover_filters.show_incompatible_results")
        ),
        true,
    ));
    if horizon {
        // Horizon's registry has no Minecraft version, source or "incompatible" filters, but it has types
        sn.filters
            .retain(|a| !["mc", "sources", "incompat"].contains(&a.id.as_str()));
        let kind = super::hz::discover::kinds()
            .into_iter()
            .find(|x| x.0 == u.hz_kind)
            .map_or(String::new(), |x| x.1);
        sn.filters.insert(
            0,
            btn(
                "hz_kind",
                format!("{}: {kind}", t("discover_filters.content_type")),
                true,
            ),
        );
    }
    if !fv.lock_hint.is_empty() {
        sn.note = fv.lock_hint.clone();
    }
    sn.chips = d
        .chips()
        .into_iter()
        .map(|c| (c.key.to_string(), c.label))
        .collect();
    sn.notices = d
        .notices()
        .into_iter()
        .map(|n| NoticeSpec {
            kind: n.kind.into(),
            title: n.title.unwrap_or_default(),
            body: n.body,
            ..NoticeSpec::default()
        })
        .collect();
    sn.count_text = d.count_text();
    sn.dimmed = d.dimmed;
    match &d.body {
        Body::Loading => sn.state = "loading".into(),
        Body::Empty { title, body } => {
            sn.state = "empty".into();
            sn.state_icon = "search".into();
            sn.state_title = title.clone();
            sn.state_body = body.clone();
        }
        Body::Failed {
            offline,
            title,
            body,
        } => {
            sn.state = "error".into();
            sn.state_icon = if *offline {
                "wifi-off"
            } else {
                "triangle-alert"
            }
            .into();
            sn.state_title = title.clone();
            sn.state_body = body.clone();
            sn.state_retry = t(if d.worlds_browser_only() {
                "discover.worlds_browse_curseforge"
            } else {
                "common.try_again"
            });
        }
        Body::Cards => sn.state = "ready".into(),
    }
    if matches!(d.body, Body::Cards | Body::Empty { .. }) {
        for hit in &d.hits {
            sn.cards.push(card_spec(d, hit, now, offset, progress));
        }
    }
    if d.xmcl || d.leather {
        let any = |v: &str, empty: String| if v.is_empty() { empty } else { v.to_string() };
        sn.xd = Some(XdSpec {
            source: if worlds {
                "curseforge".into()
            } else {
                u.sources.clone()
            },
            curseforge: d.curseforge,
            cf_note: fv
                .curseforge_missing
                .as_ref()
                .map(|m| m.0.clone())
                .unwrap_or_default(),
            loader: u.loader.clone(),
            loaders_on: fv.uses_loader && !fv.locked,
            sort_label: super::discover::sorts()
                .into_iter()
                .find(|x| x.0 == u.sort)
                .map_or(String::new(), |x| x.1),
            mc_label: any(&u.mc, t("discover_filters.any_version")),
            category: u.category.clone(),
            cats: d.categories.clone(),
            trend: d
                .trend
                .iter()
                .filter(|_| !worlds)
                .map(|h| card_spec(d, h, now, offset, progress))
                .collect(),
            latest: d
                .latest
                .iter()
                .filter(|_| !worlds)
                .map(|h| card_spec(d, h, now, offset, progress))
                .collect(),
            latest_mc: d.releases.first().cloned().unwrap_or_default(),
        });
    }
    if d.has_more {
        sn.more_label = t("discover.load_more");
    }
    sn
}

/// Horizon's registry sorts differently from Modrinth and CurseForge.
fn sorts_of(kind: &str) -> Vec<(&'static str, String)> {
    if kind == "horizon" {
        super::hz::discover::sorts()
    } else {
        super::discover::sorts()
    }
}

/// One hit as a card: its picture, texts and the main action's button.
fn card_spec(
    d: &Discover,
    hit: &Value,
    now: i64,
    offset: i64,
    progress: &dyn Fn(&str) -> Option<f64>,
) -> CardSpec {
    let from_horizon = s(hit, "source") == "horizon";
    let c = d.card(hit, now, offset);
    let mut acts = vec![];
    match d.main_action(hit, progress) {
        MainAction::OpenOnCurseforge => acts.push({
            let mut a = ActSpec::new("open_page", &t("discover.open_on_curseforge"), "secondary")
                .icon("external-link");
            if s(hit, "page").is_empty() {
                a = a.off();
            }
            a
        }),
        MainAction::Installing { progress } => {
            let mut a = ActSpec::new("installing", &t("discover.installing"), "secondary");
            a.busy = true;
            a.progress = progress.map_or(-1.0, |p| p as f32);
            acts.push(a);
        }
        MainAction::Installed => acts.push(
            ActSpec::new("installed", &t("common.installed"), "ghost")
                .icon("check")
                .off(),
        ),
        MainAction::Install { disabled, label } => {
            let mut a = ActSpec::new("install", &t("common.install"), "secondary").a11y(&label);
            if let Some(why) = disabled {
                a = a.off().a11y(&format!("{label}. {why}"));
            }
            if d.unified {
                a.kind = "primary".into();
                a = a.icon("download");
            }
            acts.push(a);
        }
    }
    if hit["manual"] != json!(true) && s(hit, "kind") != "world" {
        // the "..." menu of the card: Versions (Details for Horizon), View online (discover/results.js `more`)
        let title = s(hit, "title");
        acts.push(
            ActSpec::new("more", "", "ghost")
                .icon("ellipsis")
                .a11y(&t_with("discover.more_for", &[("title", title)])),
        );
    }
    if from_horizon {
        // Horizon's own card (official, signed, version, licence), with this page's buttons
        let browse = d.browse().cloned().unwrap_or(Value::Null);
        let mut card = super::hz::discover::Page::new(browse, "").card(hit, now);
        card.key = c.key;
        card.incompatible = c.incompatible;
        card.tags.extend(
            c.tags
                .iter()
                .filter(|x| x.kind == "warn")
                .map(|x| (x.kind.to_string(), x.text.clone())),
        );
        card.acts = acts;
        return card;
    }
    CardSpec {
        key: c.key,
        title: c.title,
        meta: c.meta,
        summary: c.summary,
        tags: tags_of(&c.tags),
        age: c.age,
        icon_url: if super::content::icon_cacheable(&c.icon_url) {
            c.icon_url
        } else {
            String::new()
        },
        incompatible: c.incompatible,
        acts,
        prefetch: c.prefetch.unwrap_or_default(),
    }
}

/// The option lists the filter and target buttons open: (id, label, current).
pub fn discover_options(d: &Discover, which: &str) -> (String, Vec<(String, String, bool)>) {
    let u = &d.ui;
    match which {
        "target" => {
            let TargetView::Picker { menu, .. } = d.target_view() else {
                return (String::new(), vec![]);
            };
            (
                t("discover_filters.install_to"),
                menu.into_iter()
                    .map(|m| {
                        (
                            m.id,
                            if m.meta.is_empty() {
                                m.label
                            } else {
                                format!("{} · {}", m.label, m.meta)
                            },
                            m.checked,
                        )
                    })
                    .collect(),
            )
        }
        "mc" => {
            let mut v = vec![(
                String::new(),
                t("discover_filters.any_version"),
                u.mc.is_empty(),
            )];
            v.extend(
                d.filter_view()
                    .releases
                    .into_iter()
                    .map(|r| (r.clone(), r.clone(), r == u.mc)),
            );
            (t("common.minecraft_version"), v)
        }
        "loader" => (
            t("common.mod_loader"),
            [("", t("discover_filters.any_loader"))]
                .into_iter()
                .map(|(i, l)| (i.to_string(), l, u.loader.is_empty()))
                .chain(
                    crate::kit::play::LOADER_OPTIONS
                        .iter()
                        .filter(|o| !o.0.is_empty())
                        .map(|o| (o.0.to_string(), t(o.1), u.loader == o.0)),
                )
                .collect(),
        ),
        "hz_kind" => (
            t("discover_filters.content_type"),
            super::hz::discover::kinds()
                .into_iter()
                .map(|(id, l)| (id.to_string(), l, u.hz_kind == id))
                .collect(),
        ),
        "category" => {
            let mut v = vec![(
                String::new(),
                t("discover_filters.all_categories"),
                u.category.is_empty(),
            )];
            v.extend(
                d.categories
                    .iter()
                    .map(|(slug, name)| (slug.clone(), name.clone(), *slug == u.category)),
            );
            (t("discover_filters.category"), v)
        }
        "sources" => (
            t("discover_filters.source"),
            vec![
                (
                    "all".to_string(),
                    t("discover_filters.all"),
                    u.sources == "all",
                ),
                (
                    "modrinth".to_string(),
                    t("common.modrinth"),
                    u.sources == "modrinth",
                ),
                (
                    "curseforge".to_string(),
                    t("common.curseforge"),
                    u.sources == "curseforge",
                ),
            ],
        ),
        "sort" => (
            t("discover_filters.sort_by"),
            sorts_of(&u.kind)
                .into_iter()
                .map(|(id, l)| (id.to_string(), l, u.sort == id))
                .collect(),
        ),
        _ => (String::new(), vec![]),
    }
}

// ---- Packs ----

fn pack_row(
    p: &Value,
    view: &Value,
    packs: &Packs,
    edit: bool,
    extra: Vec<ActSpec>,
    toggle: &str,
    rank: Option<usize>,
) -> RowSpec {
    let b = super::packs::pack_badges(p, view);
    let update = packs.update_for(s(p, "id")).or_else(|| {
        (s(view, "type") == "horizon")
            .then(|| p.get("update").cloned().filter(|u| !u.is_null()))
            .flatten()
    });
    let mut acts = extra;
    if let Some(u) = &update {
        acts.push(
            ActSpec::new(
                "update",
                &t_with(
                    "instance_mods_row.update_to_version",
                    &[("version", s(u, "version"))],
                ),
                "secondary",
            )
            .icon("refresh-cw"),
        );
        if !edit {
            acts.last_mut().unwrap().enabled = false;
        }
    }
    if super::packs::can_switch(p, s(view, "type") != "horizon") {
        let mut a = ActSpec::new("versions", "", "secondary")
            .icon("layers")
            .a11y(&t_with(
                "instance_mods_row.change_version_of_title",
                &[("title", s(p, "title"))],
            ));
        a.enabled = edit;
        acts.push(a);
    }
    let mut rm = ActSpec::new("remove", "", "secondary")
        .icon("trash-2")
        .a11y(&t_with(
            "instance_mods_row.remove_title",
            &[("title", s(p, "title"))],
        ));
    rm.enabled = edit;
    acts.push(rm);
    RowSpec {
        kind: "row".into(),
        id: s(p, "id").into(),
        title: s(p, "title").into(),
        desc: s(p, "description").into(),
        sub: super::packs::pack_sub(p),
        badges: b
            .iter()
            .map(|x| (x.kind.to_string(), x.text.clone()))
            .collect(),
        acts,
        toggle: toggle.into(),
        toggle_label: if toggle == "on" {
            t_with("packs.is_on", &[("title", s(p, "title"))])
        } else {
            t_with("packs.is_off", &[("title", s(p, "title"))])
        },
        thumb: if p["icon"] == json!(true) {
            format!("pack:{}", s(p, "id"))
        } else {
            String::new()
        },
        rank: rank.map_or(String::new(), |r| r.to_string()),
        ..RowSpec::default()
    }
}

pub fn packs_snap(p: &Packs, filter: &str, preset_name_hint: bool) -> Snap {
    let _ = preset_name_hint;
    let inst = &p.0.instance;
    let mut sn = Snap {
        page: "packs".into(),
        ..Snap::default()
    };
    sn.heading = s(inst, "name").into();
    sn.back_label = t_with("packs.back_to", &[("name", s(inst, "name"))]);
    sn.back_sub = instance_label(&Inst::from_value(inst));
    sn.note = p.stop_game_note().unwrap_or_default();
    let tab = p.tab();
    let Some(v) = p.view() else {
        sn.state = "loading".into();
        return sn;
    };
    let edit = p.can_edit();
    sn.tabs = vec![
        (
            "resource".into(),
            t("packs.resource_packs"),
            super::port::arr(&v, "resource").len() as u32,
        ),
        (
            "shader".into(),
            t("packs.shader_packs"),
            super::port::arr(&v, "shader").len() as u32,
        ),
    ];
    sn.tab = if tab == Tab::Shader {
        "shader"
    } else {
        "resource"
    }
    .into();
    sn.tabs_label_fix();
    sn.drop_hint = String::new();
    sn.state = "ready".into();
    let mut rows = vec![];
    let (title, count, head);
    if tab == Tab::Resource {
        let rv = p.resource_view(filter);
        title = t("packs.resource_packs");
        count = rv.count.clone();
        head = p.head(title.clone(), count.clone(), Tab::Resource);
        if rv.empty {
            sn.state = "empty".into();
            sn.state_icon = "image".into();
            sn.state_title = t("packs.empty_resource_title");
            sn.state_body = t("packs.empty_resource_body");
        } else {
            rows.push(RowSpec::header(&t("packs.on_list")));
            rows.push(RowSpec::note(&t(if rv.on.is_empty() {
                "packs.none_on"
            } else {
                "packs.order_hint"
            })));
            let n = rv.on.len();
            for (i, pk) in rv.on.iter().enumerate() {
                let mut up = ActSpec::new("up", "", "secondary")
                    .icon("chevron-up")
                    .a11y(&t_with("packs.raise", &[("title", s(pk, "title"))]));
                up.enabled = edit && i > 0;
                let mut down = ActSpec::new("down", "", "secondary")
                    .icon("chevron-down")
                    .a11y(&t_with("packs.lower", &[("title", s(pk, "title"))]));
                down.enabled = edit && i + 1 < n;
                rows.push(pack_row(pk, &v, p, edit, vec![up, down], "on", Some(i + 1)));
            }
            if !rv.on.is_empty() || !rv.off.is_empty() {
                rows.push(RowSpec::header(&t("packs.available")));
                if rv.no_match {
                    rows.push(RowSpec::note(&t("packs.no_match")));
                }
                for pk in &rv.off {
                    let mut r = pack_row(pk, &v, p, edit, vec![], "off", None);
                    if !pk["problem"].as_str().unwrap_or("").is_empty() {
                        r.toggle = String::new();
                    }
                    rows.push(r);
                }
            }
            sn.drop_hint = t("packs.drop_hint");
        }
        if rv.show_filter {
            sn.field = Some((t("packs.filter"), t("packs.filter")));
        }
    } else {
        let sv = p.shader_view();
        title = t("packs.shader_packs");
        count = sv.count.clone();
        head = p.head(title.clone(), count.clone(), Tab::Shader);
        if let Some(b) = &sv.engine_banner {
            sn.notices.push(NoticeSpec {
                kind: "warning".into(),
                title: b.title.clone(),
                body: b.body.clone(),
                ..NoticeSpec::default()
            });
            for a in &b.actions {
                match a {
                    Action::OpenInstance(_) => sn.toolbar.push(ActSpec::new(
                        "open_instance",
                        &t("packs.open_instance"),
                        "secondary",
                    )),
                    Action::OpenPage(_) => sn.toolbar.push(
                        ActSpec::new("open_optifine", &t("packs.open_optifine"), "secondary")
                            .icon("external-link"),
                    ),
                    Action::InstallIris {
                        label,
                        busy,
                        disabled,
                    } => {
                        let mut x =
                            ActSpec::new("install_engine", label, "primary").icon("download");
                        x.busy = *busy;
                        x.enabled = !*disabled;
                        sn.toolbar.push(x);
                    }
                }
            }
        }
        if let Some(e) = &sv.elsewhere {
            sn.notices.push(NoticeSpec {
                kind: "info".into(),
                title: String::new(),
                body: e.clone(),
                ..NoticeSpec::default()
            });
        }
        if let Some(h) = &sv.horizon_note {
            rows.push(RowSpec::note(h));
        }
        if sv.empty {
            sn.state = "empty".into();
            sn.state_icon = "sparkles".into();
            sn.state_title = t("packs.empty_shader_title");
            sn.state_body = sv.empty_body.clone();
        } else {
            if let Some(a) = &sv.active {
                let mut off = ActSpec::new("off", &t("packs.turn_off"), "secondary");
                off.enabled = edit;
                let mut r = pack_row(a, &v, p, edit, vec![off], "", None);
                r.sub = format!("{} · {}", t("packs.in_use"), r.sub);
                rows.push(r);
            }
            for pk in &sv.rows {
                if pk["active"] == json!(true) {
                    continue;
                }
                let mut use_ = ActSpec::new("use", &t("packs.use"), "secondary");
                use_.enabled =
                    edit && sv.engine_ok && pk["problem"].as_str().unwrap_or("").is_empty();
                rows.push(pack_row(pk, &v, p, edit, vec![use_], "", None));
            }
            sn.drop_hint = sv.drop_hint.clone();
        }
        if let Some(pr) = &sv.presets {
            rows.push(RowSpec::header(&t("packs.presets")));
            rows.push(RowSpec::note(&t("packs.presets_hint")));
            for pre in &pr.list {
                let mut apply = ActSpec::new("apply", &t("packs.apply"), "secondary");
                apply.enabled = edit;
                let mut del = ActSpec::new("delete_preset", "", "secondary")
                    .icon("trash-2")
                    .a11y(&t_with("packs.delete_preset", &[("name", s(pre, "name"))]));
                del.enabled = edit;
                let mut r = RowSpec::row(s(pre, "id"), s(pre, "name"));
                r.sub = format!(
                    "{} · {}",
                    s(pre, "pack"),
                    crate::kit::format::time_ago(
                        pre["time"].as_i64().unwrap_or(0),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs() as i64),
                        0
                    )
                );
                r.acts = vec![apply, del];
                rows.push(r);
            }
            if let Some(prev) = &pr.previous {
                let mut r = RowSpec::row("restore", prev);
                let mut back =
                    ActSpec::new("restore_preset", &t("packs.go_back"), "ghost").icon("rotate-ccw");
                back.enabled = edit;
                r.acts = vec![back];
                rows.push(r);
            }
            rows.push(RowSpec::note(&pr.hint));
            sn.field = Some((t("packs.preset_name"), t("packs.preset_name")));
            sn.field_action = t("packs.save_preset");
            if !pr.can_save {
                sn.field_action = String::new();
            }
        }
    }
    sn.heading = String::new();
    sn.subheading = format!("{title} · {count}");
    sn.toolbar.extend(head.update_all.iter().map(|l| {
        let mut a = ActSpec::new("update_all", l, "primary").icon("download");
        a.enabled = edit;
        a
    }));
    let mut add = ActSpec::new("add_file", &t("packs.add_file"), "secondary").icon("upload");
    add.enabled = edit;
    sn.toolbar.push(add);
    sn.toolbar
        .push(ActSpec::new("browse", &t("packs.browse"), "secondary").icon("compass"));
    if let Some((label, _)) = &head.last {
        let mut u = ActSpec::new("undo_last", &t("common.undo"), "ghost")
            .icon("rotate-ccw")
            .a11y(label);
        u.enabled = edit;
        sn.toolbar.push(u);
        sn.count_text = label.clone();
    }
    sn.rows = rows;
    sn
}

impl Snap {
    fn tabs_label_fix(&mut self) {}
}

// ---- Trash ----

pub fn trash_snap(
    tab: &str,
    items: &mut ItemsPanel,
    worlds: &WorldsPanel,
    now: i64,
    offset: i64,
) -> Snap {
    let mut sn = Snap {
        page: "trash".into(),
        heading: t("common.trash"),
        subheading: t("trash.deleted_items_wait_here_then_are"),
        ..Snap::default()
    };
    sn.tabs = vec![
        ("items".into(), t("trash.all_items"), 0),
        ("worlds".into(), t("instance.worlds"), 0),
    ];
    sn.tab = tab.into();
    sn.toolbar
        .push(ActSpec::new("settings", &t("common.settings"), "ghost").icon("settings"));
    if tab == "items" {
        let mut e = ActSpec::new("empty", &t("trash.empty_trash"), "danger-quiet").icon("trash-2");
        e.enabled = items.empty_enabled();
        sn.toolbar.push(e);
        match items.view(now, offset) {
            None => sn.state = "loading".into(),
            Some(ItemsView::Empty { title, body }) => {
                sn.state = "empty".into();
                sn.state_icon = "trash-2".into();
                sn.state_title = title;
                sn.state_body = body;
            }
            Some(ItemsView::List {
                summary,
                used,
                chips,
                rows,
                none,
            }) => {
                sn.state = "ready".into();
                sn.meter = Some((used.clamp(0.0, 1.0) as f32, summary));
                sn.field = Some((t("trash.search"), t("trash.search")));
                sn.kind_chips = chips
                    .iter()
                    .map(|(id, l, _)| ActSpec::new(id, l, ""))
                    .collect();
                sn.kind_pressed = chips
                    .iter()
                    .find(|c| c.2)
                    .map(|c| c.0.clone())
                    .unwrap_or_default();
                for r in rows {
                    let mut row = RowSpec::row(&r.id, &r.label);
                    row.mono = r.original;
                    row.sub = r.line;
                    row.badges = vec![(String::new(), r.kind)];
                    if r.soon {
                        row.badges.push(("warn".into(), t("trash.leaving_soon")));
                    }
                    row.acts = vec![
                        ActSpec::new("restore", &t("common.restore"), "secondary")
                            .icon("rotate-ccw"),
                        ActSpec::new("purge", "", "secondary")
                            .icon("trash-2")
                            .a11y(&t_with(
                                "trash.delete_label_for_good",
                                &[("label", &row.title)],
                            )),
                    ];
                    sn.rows.push(row);
                }
                if let Some(n) = none {
                    sn.rows.push(RowSpec::note(&n));
                }
            }
        }
    } else {
        let mut e = ActSpec::new("empty", &t("world_trash.empty"), "danger-quiet").icon("trash-2");
        e.enabled = worlds.empty_enabled();
        sn.toolbar.push(e);
        match worlds.view(now, offset) {
            None => sn.state = "loading".into(),
            Some(WorldsView::Empty { title, body }) => {
                sn.state = "empty".into();
                sn.state_icon = "globe".into();
                sn.state_title = title;
                sn.state_body = body;
            }
            Some(WorldsView::List {
                summary,
                used,
                over,
                rows,
                selected,
            }) => {
                sn.state = "ready".into();
                sn.meter = Some((used as f32, summary));
                if let Some((title, body, free)) = over {
                    sn.notices.push(NoticeSpec {
                        kind: "warning".into(),
                        title,
                        body,
                        ..NoticeSpec::default()
                    });
                    sn.toolbar.push(ActSpec::new("free_up", &free, "secondary"));
                }
                if let Some(sel) = selected {
                    sn.selected_text = sel;
                    sn.selection_acts = vec![
                        ActSpec::new(
                            "restore_selected",
                            &t("world_trash.restore_selected"),
                            "secondary",
                        )
                        .icon("rotate-ccw"),
                        ActSpec::new(
                            "purge_selected",
                            &t("world_trash.delete_selected"),
                            "danger-quiet",
                        )
                        .icon("trash-2"),
                        ActSpec::new(
                            "clear_selection",
                            &t("worlds_move.clear_selection"),
                            "ghost",
                        )
                        .icon("x"),
                    ];
                }
                for r in rows {
                    let mut row = RowSpec::row(&r.id, &r.title);
                    row.selectable = true;
                    row.selected = r.selected;
                    row.toggle_label = t_with("world_trash.select_title", &[("title", &r.title)]);
                    row.sub = r.meta;
                    row.badges = vec![(if r.soon { "warn" } else { "" }.into(), r.left)];
                    if r.reason == "replace" {
                        row.badges.push(("info".into(), t("world_trash.replaced")));
                    } else if r.reason == "move" {
                        row.badges
                            .push(("info".into(), t("world_trash.moved_away")));
                    }
                    row.acts = vec![
                        ActSpec::new("restore", &t("common.restore"), "secondary")
                            .icon("rotate-ccw"),
                        ActSpec::new("purge", "", "secondary")
                            .icon("trash-2")
                            .a11y(&t_with(
                                "world_trash.delete_title_for_good",
                                &[("title", &row.title)],
                            )),
                    ];
                    sn.rows.push(row);
                }
            }
        }
    }
    sn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::discover::{Memory, Mount, Route};
    use crate::pages::port::testkit::*;
    use std::sync::Arc;

    fn rows3() -> Vec<RowSpec> {
        let mut main = card(vec![RowSpec::header("Builds"), RowSpec::note("one note")]);
        main.iter_mut().for_each(|r| r.col = 1);
        let mut side = card(vec![RowSpec::header("Limits"), RowSpec::row("a", "A")]);
        side.iter_mut().for_each(|r| r.col = 2);
        [vec![RowSpec::note("top")], main, side].concat()
    }

    #[test]
    fn a_split_puts_the_side_card_beside_the_main_one_only_when_wide() {
        let none = |_: &[ActSpec], _: f32| 1usize;
        let rows = rows3();
        let (wide, _) = layout(&rows, 1000.0, &none);
        assert_eq!(wide[1].y, wide[3].y, "both columns start together");
        assert_eq!(wide[3].x, 1000.0 - SIDE_W);
        assert!(wide[1].w + SPLIT_GAP + wide[3].w <= 1000.0);
        let (narrow, total) = layout(&rows, 700.0, &none);
        assert!(narrow[3].y > narrow[2].y, "stacked");
        assert_eq!(narrow[3].x, 0.0);
        assert!(total >= narrow[4].y + narrow[4].h);
    }

    #[test]
    fn card_rows_follow_their_content_and_the_log_box_is_capped() {
        let none = |_: &[ActSpec], _: f32| 1usize;
        let p = Pos {
            first: false,
            last: true,
        };
        let mut note = RowSpec::note(&"word ".repeat(80));
        note.card = 2;
        let one = RowSpec::note("short");
        let mut one = one;
        one.card = 2;
        assert!(note.height_at(500.0, p, &none) > one.height_at(500.0, p, &none) + 30.0);
        let lines: Vec<String> = (0..5000).map(|i| format!("line {i}")).collect();
        let mut log = RowSpec::log(&lines);
        log.card = 2;
        assert_eq!(
            log.height_at(500.0, p, &none),
            LOG_BOX + CARD_GAP + CARD_PAD
        );
        // plain list rows keep the fixed height
        assert_eq!(RowSpec::row("x", "t").height_at(500.0, p, &none), ROW_H);
    }

    #[test]
    fn a_row_of_buttons_alone_takes_only_their_height() {
        let two = |title: &str| {
            let mut r = RowSpec::row("b", title);
            r.card = 2;
            r.acts = ["Update", "Folder"]
                .map(|l| ActSpec {
                    label: l.into(),
                    ..ActSpec::default()
                })
                .into();
            r
        };
        let p = Pos {
            first: false,
            last: false,
        };
        let one_line = |_: &[ActSpec], _: f32| 1usize;
        assert_eq!(
            two("").height_at(500.0, p, &one_line),
            8.0 + BTN_H + card_gap()
        );
        assert!(
            two("Mods").height_at(500.0, p, &one_line)
                >= two("").height_at(500.0, p, &one_line) + 20.0
        );
    }

    #[test]
    fn two_labelled_buttons_go_under_the_text_of_a_card_row() {
        let mut r = RowSpec::row("profile", "Profile");
        r.card = 2;
        r.acts = vec![
            ActSpec::new("a", "Performance", ""),
            ActSpec::new("b", "Dev", ""),
        ];
        assert!(acts_below(&r, false, 600.0));
        r.acts.truncate(1);
        assert!(!acts_below(&r, false, 600.0));
    }

    #[test]
    fn discover_worlds_shows_web_downloads_and_falls_back_without_curseforge() {
        let api = FakeApi::new();
        api.ok("list_instances", json!({"instances":[]}));
        api.ok("list_versions", json!({"versions":[]}));
        let mount = |cf| {
            let Mount::Page(d) = Discover::mount(
                &api,
                &mut Memory::default(),
                &Route {
                    unified: true,
                    ..Route::default()
                },
                None,
                cf,
            )
            .unwrap() else {
                panic!("expected Discover page")
            };
            d
        };
        let mut d = mount(true);
        assert!(discover_snap(&d, 0, 0, &|_| None)
            .tabs
            .iter()
            .any(|t| t.0 == "world"));
        d.ui.sources = "modrinth".into();
        d.set_kind("world");
        d.set_query("castle");
        let (token, method, args) = d.begin_call(true);
        assert_eq!(method, "search_content");
        assert_eq!(args[0]["kind"], "world");
        assert_eq!(args[0]["query"], "castle");
        assert_eq!(args[0]["sources"], json!(["curseforge"]));
        assert_eq!(args[0]["loader"], "");
        let hit = json!({"source":"curseforge","id":"p1","title":"Castle","kind":"world",
            "page":"https://www.curseforge.com/minecraft/worlds/castle"});
        assert!(!d.can_install(&hit));
        d.apply(token, true, Ok(json!({"hits":[hit]})));
        let sn = discover_snap(&d, 0, 0, &|_| None);
        assert_eq!(sn.tab, "world");
        assert_eq!(sn.state, "ready");
        assert!(sn.target.is_none() && sn.filters.iter().all(|a| a.id != "sources"));
        assert_eq!(
            sn.cards[0]
                .acts
                .iter()
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>(),
            ["open_page"]
        );
        assert!(sn.cards[0].prefetch.is_empty());

        let mut no_cf = mount(false);
        no_cf.set_kind("world");
        let (token, _) = no_cf.begin(true);
        no_cf.apply(token, true, Ok(json!({"hits":[]})));
        let sn = discover_snap(&no_cf, 0, 0, &|_| None);
        assert!(no_cf.worlds_browser_only());
        assert_eq!(sn.state, "error");
        assert_eq!(sn.state_retry, t("discover.worlds_browse_curseforge"));
        assert!(vx_content::content::types::page_host_ok(&json!(
            super::super::discover::WORLDS_PAGE
        )));
    }

    #[test]
    fn discover_snapshot_has_cards_filters_and_actions() {
        crate::i18n::set_locale("en");
        let a = FakeApi::new();
        a.ok("list_instances", json!({"instances":[{"id":"a1","name":"Alpha","type":"java","mc_version":"1.21.1","loader":"fabric","loader_version":"0.16"}]}));
        a.ok(
            "list_versions",
            json!({"versions":[{"id":"1.21.1","type":"release"}]}),
        );
        a.ok(
            "list_installed_content",
            json!([{"source":"modrinth","project_id":"p1","present":true}]),
        );
        let mut mem = Memory::default();
        let Mount::Page(mut d) =
            Discover::mount(&a, &mut mem, &Route::default(), None, true).unwrap()
        else {
            panic!()
        };
        d.refresh_installed(&a);
        let (tk, _) = d.begin(true);
        d.apply(tk, true, Ok(json!({"hits":[
            {"source":"modrinth","id":"p1","title":"Sodium","kind":"mod","author":"jelly","downloads":1000,"icon":"https://cdn.modrinth.com/a.png","page":"https://x","updated":"2026-01-01T00:00:00Z"},
            {"source":"curseforge","id":"p2","title":"Closed","kind":"mod","manual":true,"page":"https://y"}],"has_more":true,"stale":false,"errors":[],"total":2})));
        let sn = discover_snap(&d, 1_800_000_000, 0, &|_| None);
        assert_eq!(
            (sn.state.as_str(), sn.cards.len(), sn.tabs.len()),
            ("ready", 2, 6)
        );
        assert_eq!(sn.cards[0].acts[0].id, "installed");
        assert_eq!(
            sn.cards[1]
                .acts
                .iter()
                .map(|a| a.id.as_str())
                .collect::<Vec<_>>(),
            ["open_page"]
        );
        assert_eq!(sn.cards[0].icon_url, "https://cdn.modrinth.com/a.png");
        assert!(!sn.filters[0].enabled, "Minecraft follows the instance");
        assert!(sn.more_label == t("discover.load_more") && sn.count_text.contains('2'));
        let (title, opts) = discover_options(&d, "target");
        assert!(!title.is_empty() && opts.len() == 2 && opts[1].2);
        assert_eq!(discover_options(&d, "sort").1.len(), 4);
    }

    #[test]
    fn trash_snapshot_marks_leaving_soon() {
        crate::i18n::set_locale("en");
        let a = FakeApi::new();
        a.ok("list_trash", json!({"items":[{"id":"a","label":"Lithium","kind":"mod","original":"/x","size":1,"trashed_at":0,"expires_at":86400}],"stats":{"size":1,"max_bytes":10,"keep_days":7}}));
        a.ok("list_world_trash", json!({"items":[{"id":"w","world_name":"W","instance_exists":true,"instance_name":"A","size":1,"deleted_at":0,"seconds_left":100.0,"reason":"move"}],"stats":{"size":1,"max_bytes":10,"keep_days":14,"over_by":5,"early":["w"]}}));
        let (mut it, mut w) = (ItemsPanel::default(), WorldsPanel::default());
        it.load(&a).unwrap();
        w.load(&a).unwrap();
        let sn = trash_snap("items", &mut it, &w, 0, 0);
        assert_eq!(sn.rows.len(), 1);
        assert!(sn.rows[0].badges.iter().any(|b| b.0 == "warn"));
        assert!(sn.field.is_some() && sn.meter.is_some() && sn.toolbar.len() == 2);
        let sn = trash_snap("worlds", &mut it, &w, 0, 0);
        assert!(
            sn.rows[0].selectable
                && sn.notices.len() == 1
                && sn.toolbar.iter().any(|a| a.id == "free_up")
        );
        w.pick("w", true);
        let sn = trash_snap("worlds", &mut it, &w, 0, 0);
        assert_eq!(sn.selection_acts.len(), 3);
    }

    #[test]
    fn packs_snapshot_orders_on_list_and_gates_buttons() {
        crate::i18n::set_locale("en");
        let (api, ui, tasks) = (
            Arc::new(FakeApi::new()),
            Arc::new(FakeUi::default()),
            Arc::new(FakeTasks::done()),
        );
        api.ok(
            "get_instance",
            json!({"id":"i1","name":"Alpha","mc_version":"1.21.1","loader":"fabric"}),
        );
        let pack = |id: &str, on: bool| json!({"id":id,"title":id,"enabled":on,"version":"1","size":10,"tracked":false,"source":"manual","prov":{"state":"manual"},"icon":false,"active":false,"description":"","file":id});
        api.ok("packs_view", json!({"resource":[pack("a",true),pack("b",true),pack("c",false)],"shader":[],"history":[{"id":"h","label":"Removed X","time":0}],"presets":[],"previous":"","active":"","active_listed":true,"type":"java","mc_version":"1.21.1","format":34,"engine":{"state":"ready","engine":"iris","offer":""}}));
        let crate::pages::packs::Mounted::Page(p) = Packs::mount(api, ui, tasks, "i1", None) else {
            panic!()
        };
        p.load().unwrap();
        let sn = packs_snap(&p, "", false);
        let titles: Vec<_> = sn
            .rows
            .iter()
            .map(|r| (r.kind.as_str(), r.title.as_str()))
            .collect();
        assert_eq!(titles[0].0, "header");
        assert_eq!(sn.rows.iter().filter(|r| r.kind == "row").count(), 3);
        let first = sn.rows.iter().find(|r| r.id == "a").unwrap();
        assert!(
            !first.acts.iter().find(|a| a.id == "up").unwrap().enabled,
            "the first cannot go up"
        );
        assert_eq!(first.rank, "1");
        assert!(sn.toolbar.iter().any(|a| a.id == "undo_last"));
        p.set_running(true);
        let sn = packs_snap(&p, "", false);
        assert!(
            !sn.note.is_empty()
                && !sn
                    .toolbar
                    .iter()
                    .find(|a| a.id == "add_file")
                    .unwrap()
                    .enabled
        );
    }
}

/// Where a row is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    pub x: f32,
    pub w: f32,
    pub y: f32,
    pub h: f32,
}

pub const SPLIT_MIN: f32 = 820.0;
pub const SIDE_W: f32 = 312.0;
pub const SPLIT_GAP: f32 = 16.0;

/// Rows top to bottom in a page `w` wide; a split puts the side column beside the main one when `w` allows, else it stacks.
/// Returns each row's place and the total height.
pub fn layout(
    rows: &[RowSpec],
    w: f32,
    btn_rows: &dyn Fn(&[ActSpec], f32) -> usize,
) -> (Vec<Lay>, f32) {
    let wide = w >= SPLIT_MIN;
    let pos = positions(rows);
    let (mut my, mut sy, mut top) = (0.0f32, 0.0f32, None::<f32>);
    let mut out = Vec::with_capacity(rows.len());
    for (r, p) in rows.iter().zip(&pos) {
        let col = if wide { r.col } else { 0 };
        if col == 0 {
            if top.take().is_some() {
                my = my.max(sy);
            }
        } else if top.is_none() {
            top = Some(my);
            sy = my;
        }
        let (x, cw) = match col {
            1 => (0.0, w - SIDE_W - SPLIT_GAP),
            2 => (w - SIDE_W, SIDE_W),
            _ => (0.0, w),
        };
        let h = r.height_at(cw, *p, btn_rows);
        let slot = h + if p.last { card_gap() } else { 0.0 };
        let y = if col == 2 { &mut sy } else { &mut my };
        out.push(Lay { x, w: cw, y: *y, h });
        *y += slot;
    }
    (out, my.max(sy))
}
