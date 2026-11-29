//! Draws the U6 pages: a `Snap` (everything a page shows, as plain data made by the controllers on a worker thread) is
//! turned into the models of `U6Data`. Only the rows near the view become Slint models (windowing here, uniform card
//! rows in a grid and variable list rows by offsets), pictures are decoded at display size into a byte-bounded cache and
//! looked up while drawing, so RSS follows what is on screen, not the length of the result list.

use crate::imgcache::{fit, shrink, Entry, ImageCache, Pixels, DEFAULT_BUDGET};
use crate::models::{equal, put, sync};
pub use crate::pages::snap::*;
use crate::shell::ui::{
    AppWindow, TabInfo, U6Act, U6ActRow, U6Block, U6Card, U6Data, U6Filt, U6Notice, U6Row, U6Tag,
};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use std::cell::RefCell;
use std::collections::HashMap;

pub const OVERSCAN_ROWS: usize = 1;
/// Pictures are decoded for a 48 px box at up to 2x scale.
pub const ICON_PX: u32 = 96;

fn act_slint(a: &ActSpec) -> U6Act {
    U6Act {
        id: a.id.as_str().into(),
        label: a.label.as_str().into(),
        icon: a.icon.as_str().into(),
        kind: a.kind.as_str().into(),
        enabled: a.enabled,
        busy: a.busy,
        progress: a.progress,
        a11y: a.a11y.as_str().into(),
    }
}

/// A button's width before it is laid out: the label at ~7 px a character (small text), the icon and the padding.
fn est_width(a: &ActSpec) -> f32 {
    a.label.chars().count() as f32 * 7.0 + 28.0 + if a.icon.is_empty() { 0.0 } else { 22.0 }
}

/// Rows of buttons that fit `width` (greedy, 8 px gaps); a button wider than the row gets a row of its own. Unknown width (0): one row.
pub fn wrap(acts: &[ActSpec], width: f32) -> Vec<Vec<&ActSpec>> {
    let mut rows: Vec<Vec<&ActSpec>> = vec![];
    let mut used = 0.0;
    for a in acts {
        let w = est_width(a);
        match rows.last_mut() {
            Some(r) if width <= 0.0 || used + 8.0 + w <= width => {
                r.push(a);
                used += 8.0 + w;
            }
            _ => {
                rows.push(vec![a]);
                used = w;
            }
        }
    }
    rows
}

fn act_rows(acts: &[ActSpec], width: f32) -> ModelRc<U6ActRow> {
    model(
        wrap(acts, width)
            .into_iter()
            .map(|r| U6ActRow {
                items: model(r.into_iter().map(act_slint).collect()),
            })
            .collect(),
    )
}

/// Pictures: decoded off the UI thread into the bounded cache.
pub struct Icons {
    pub cache: ImageCache,
}

thread_local! {
    /// The pictures on screen: one `Image` per key, so an unchanged row compares equal and its pixels are copied once.
    /// Kept on the UI thread: an `Image` cannot sit in the host's shared state.
    static SHOWN: RefCell<HashMap<String, Image>> = RefCell::default();
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            cache: ImageCache::new(DEFAULT_BUDGET),
        }
    }
}

/// Decode a file at display size (never kept at full size).
pub fn decode_file(path: &std::path::Path) -> Option<Pixels> {
    decode_bytes(&std::fs::read(path).ok()?)
}

/// A picture already in memory (a pack's thumbnail): nothing is written to disk to read it.
pub fn decode_bytes(bytes: &[u8]) -> Option<Pixels> {
    // the `image` crate sniffs the real format: a cached .png that holds webp or jpeg decodes instead of failing noisily
    let buf = image::load_from_memory(bytes).ok()?.to_rgba8();
    let src = Pixels {
        w: buf.width(),
        h: buf.height(),
        rgba: buf.into_raw(),
    };
    let (w, h) = fit(src.w, src.h, ICON_PX);
    Some(shrink(&src, w, h))
}

fn to_image(p: &Pixels) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &p.rgba, p.w, p.h,
    ))
}

/// The picture for `key`: the one from the last draw (`old`), else made from the cache; a key not fetched yet is `missing`.
fn picture(
    icons: &mut Icons,
    old: &HashMap<String, Image>,
    key: &str,
    missing: &mut Vec<String>,
) -> Option<Image> {
    if let Some(i) = SHOWN.with_borrow(|s| s.get(key).cloned()) {
        return Some(i);
    }
    let made = match icons.cache.get(key) {
        Some(Entry::Ready(p)) => old.get(key).cloned().unwrap_or_else(|| to_image(p)),
        Some(Entry::Failed) => return None,
        None => {
            missing.push(key.into());
            return None;
        }
    };
    SHOWN.with_borrow_mut(|s| s.insert(key.into(), made.clone()));
    Some(made)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn tag_list(v: &[(String, String)]) -> Vec<U6Tag> {
    v.iter()
        .map(|(k, t)| U6Tag {
            kind: k.as_str().into(),
            text: t.as_str().into(),
        })
        .collect()
}

fn tags(v: &[(String, String)]) -> ModelRc<U6Tag> {
    model(tag_list(v))
}

fn same_card(a: &U6Card, b: &U6Card) -> bool {
    equal(&a.tags, &b.tags, |x, y| x == y)
        && equal(&a.acts, &b.acts, |x, y| x == y)
        && U6Card {
            tags: a.tags.clone(),
            acts: a.acts.clone(),
            ..b.clone()
        } == *a
}

fn same_act_row(a: &U6ActRow, b: &U6ActRow) -> bool {
    equal(&a.items, &b.items, |x, y| x == y)
}

fn same_row(a: &U6Row, b: &U6Row) -> bool {
    equal(&a.badges, &b.badges, |x, y| x == y)
        && equal(&a.acts, &b.acts, |x, y| x == y)
        && equal(&a.tabs, &b.tabs, |x, y| x == y)
        && equal(&a.act_rows, &b.act_rows, same_act_row)
        && U6Row {
            badges: a.badges.clone(),
            acts: a.acts.clone(),
            tabs: a.tabs.clone(),
            act_rows: a.act_rows.clone(),
            ..b.clone()
        } == *a
}

fn sync_cards(old: ModelRc<U6Card>, new: Vec<U6Card>) -> ModelRc<U6Card> {
    sync(old, new, same_card, |a, b| a.key == b.key)
}

/// The kept button rows when they say the same thing.
fn keep_rows(old: ModelRc<U6ActRow>, new: ModelRc<U6ActRow>) -> ModelRc<U6ActRow> {
    if equal(&old, &new, same_act_row) {
        old
    } else {
        new
    }
}

/// A pictureless row's tile colour: one of eight, picked from its title so a name keeps its colour.
pub(crate) fn tile_tint(title: &str) -> slint::Color {
    const C: [(u8, u8, u8); 8] = [
        (240, 176, 64),
        (92, 168, 240),
        (96, 196, 120),
        (180, 140, 240),
        (232, 104, 104),
        (64, 184, 168),
        (232, 132, 76),
        (216, 104, 160),
    ];
    let h = title
        .bytes()
        .fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
    let (r, g, b) = C[h % C.len()];
    slint::Color::from_rgb_u8(r, g, b)
}

fn glyph(title: &str) -> SharedString {
    title
        .chars()
        .next()
        .map_or("?".to_string(), |c| c.to_uppercase().collect())
        .into()
}

/// One card with its picture looked up (a miss is queued in `missing`) and its box `(x, y, w, h)`.
fn card_of(
    spec: &CardSpec,
    icons: &mut Icons,
    old: &HashMap<String, Image>,
    missing: &mut Vec<String>,
    (x, y, w, h): (f32, f32, f32, f32),
) -> U6Card {
    let pic = (!spec.icon_url.is_empty())
        .then(|| picture(icons, old, &spec.icon_url, missing))
        .flatten();
    // Leather's card: "by author" on its own line, the download count (number only) under the summary
    let (meta, age) = if crate::skin::leather_on() {
        let mut p = spec.meta.split(" \u{b7} ");
        let by = p.next().unwrap_or("").to_string();
        let n = p
            .next()
            .and_then(|x| x.split_whitespace().next())
            .unwrap_or("")
            .to_string();
        (by, n)
    } else {
        (spec.meta.clone(), spec.age.clone())
    };
    U6Card {
        key: spec.key.as_str().into(),
        title: spec.title.as_str().into(),
        meta: meta.as_str().into(),
        summary: spec.summary.as_str().into(),
        tags: tags(&spec.tags),
        age: age.as_str().into(),
        has_icon: pic.is_some(),
        icon: pic.unwrap_or_default(),
        glyph: glyph(&spec.title),
        acts: model(spec.acts.iter().map(act_slint).collect()),
        incompatible: spec.incompatible,
        prefetch: spec.prefetch.as_str().into(),
        x,
        y,
        w,
        h,
    }
}

pub struct Window {
    pub trend: Vec<U6Card>,
    pub latest: Vec<U6Card>,
    pub cards: Vec<U6Card>,
    pub cards_total: f32,
    pub rows: Vec<U6Row>,
    pub rows_total: f32,
    /// Picture keys wanted but not in the cache yet.
    pub missing: Vec<String>,
}

/// The slice of the lists at `scroll` in a `w` x `h` view.
pub fn window(snap: &Snap, scroll: f32, w: f32, h: f32, icons: &mut Icons) -> Window {
    let mut missing = vec![];
    let old = SHOWN.take();
    // Leather: cards 3 across (2 below 640 px) and 206 px high (Reference/Addons.png)
    let leather = crate::skin::leather_on();
    // Prism: one column of 58 px rows (the resource browser's list)
    let prism = crate::skin::prism_on();
    let cols = if prism {
        1
    } else if leather {
        ((w + GAP) / (300.0 + GAP)).floor().clamp(1.0, 3.0) as usize
    } else {
        columns(w)
    };
    let cw = ((w - GAP * (cols as f32 - 1.0)) / cols as f32).max(100.0);
    let gap = if prism { 0.0 } else { GAP };
    let grid_rows = snap.cards.len().div_ceil(cols);
    let card_h = if prism {
        58.0
    } else if leather {
        206.0
    } else {
        CARD_H
    };
    let step = card_h + gap;
    let first = ((scroll / step).floor() as usize).saturating_sub(OVERSCAN_ROWS);
    let last = (((scroll + h) / step).ceil() as usize + OVERSCAN_ROWS).min(grid_rows);
    let mut cards = vec![];
    for gr in first..last {
        for c in 0..cols {
            let Some(spec) = snap.cards.get(gr * cols + c) else {
                break;
            };
            cards.push(card_of(
                spec,
                icons,
                &old,
                &mut missing,
                (c as f32 * (cw + GAP), gr as f32 * step, cw, card_h),
            ));
        }
    }
    let (trend, latest) = snap.xd.as_ref().map_or((vec![], vec![]), |x| {
        let mut one = |v: &[CardSpec]| {
            v.iter()
                .map(|c| card_of(c, icons, &old, &mut missing, (0.0, 0.0, 0.0, 0.0)))
                .collect::<Vec<_>>()
        };
        (one(&x.trend), one(&x.latest))
    });
    // variable-height rows; a split page (Horizon) has columns, so its rows are not sorted by y
    let btn_rows = |a: &[ActSpec], w: f32| wrap(a, w).len();
    let pos = positions(&snap.rows);
    let (lay, y) = layout(&snap.rows, w, &btn_rows);
    let (lo, hi) = ((scroll - 300.0).max(0.0), scroll + h + 300.0);
    let shown: Vec<usize> = (0..snap.rows.len())
        .filter(|&i| lay[i].y + lay[i].h >= lo && lay[i].y <= hi)
        .collect();
    let mut rows = vec![];
    for &i in &shown {
        let r = &snap.rows[i];
        let pic = (!r.thumb.is_empty())
            .then(|| picture(icons, &old, &r.thumb, &mut missing))
            .flatten();
        rows.push(U6Row {
            id: r.id.as_str().into(),
            kind: r.kind.as_str().into(),
            title: r.title.as_str().into(),
            sub: r.sub.as_str().into(),
            desc: r.desc.as_str().into(),
            mono: r.mono.as_str().into(),
            badges: tags(&r.badges),
            acts: model(r.acts.iter().map(act_slint).collect()),
            toggle: r.toggle.as_str().into(),
            toggle_label: r.toggle_label.as_str().into(),
            selectable: r.selectable,
            selected: r.selected,
            tile: r.tile,
            segments: r.segments,
            has_thumb: pic.is_some(),
            thumb: pic.unwrap_or_default(),
            letter: r.letter.as_str().into(),
            glyph: r.glyph.as_str().into(),
            tint: tile_tint(&r.title),
            rank: r.rank.as_str().into(),
            tabs: model(
                r.tabs
                    .iter()
                    .map(|(id, text, n)| TabInfo {
                        id: id.as_str().into(),
                        text: text.as_str().into(),
                        disabled: false,
                        count: *n as i32,
                        alert: false,
                    })
                    .collect(),
            ),
            progress: r.progress.unwrap_or(-1.0),
            card: match (r.card, pos[i].first, pos[i].last) {
                (0, ..) => 0,
                (_, true, true) => 4,
                (_, true, false) => 1,
                (_, false, true) => 3,
                _ => 2,
            },
            below: acts_below(r, pos[i].first, lay[i].w - 2.0 * card_pad()),
            act_rows: act_rows(&r.acts, lay[i].w - 2.0 * card_pad()),
            x: lay[i].x,
            w: lay[i].w,
            y: lay[i].y,
            h: lay[i].h,
        });
    }
    Window {
        trend,
        latest,
        cards,
        cards_total: grid_rows as f32 * step,
        rows,
        rows_total: y,
        missing,
    }
}

/// Write a snapshot and its window into the `U6Data` global. Models are updated in place (`models::sync`): a scroll or a
/// picture arriving repaints only what it changed.
pub fn apply(
    win: &AppWindow,
    snap: &Snap,
    scroll: f32,
    w: f32,
    h: f32,
    icons: &mut Icons,
) -> Vec<String> {
    let d = win.global::<U6Data>();
    let win_ = window(snap, scroll, w, h, icons);
    d.set_page(snap.page.as_str().into());
    d.set_heading(snap.heading.as_str().into());
    d.set_subheading(snap.subheading.as_str().into());
    d.set_toolbar(put(
        d.get_toolbar(),
        snap.toolbar.iter().map(act_slint).collect(),
    ));
    d.set_tabs(put(
        d.get_tabs(),
        snap.tabs
            .iter()
            .map(|(id, text, n)| TabInfo {
                id: id.as_str().into(),
                text: text.as_str().into(),
                disabled: false,
                count: *n as i32,
                alert: false,
            })
            .collect(),
    ));
    d.set_tab(snap.tab.as_str().into());
    d.set_back_label(snap.back_label.as_str().into());
    d.set_back_sub(snap.back_sub.as_str().into());
    d.set_field_show(snap.field.is_some());
    if let Some((label, placeholder)) = &snap.field {
        d.set_field_label(label.as_str().into());
        d.set_field_placeholder(placeholder.as_str().into());
    }
    d.set_field_action(snap.field_action.as_str().into());
    d.set_target_show(snap.target.is_some());
    if let Some((e, n, s)) = &snap.target {
        d.set_target_eyebrow(e.as_str().into());
        d.set_target_name(n.as_str().into());
        d.set_target_sub(s.as_str().into());
    }
    // Discover: Sort stands beside the Filters toggle (discover.css `.disc-context-end`), not among the filters
    let (sort, rest): (Vec<_>, Vec<_>) = snap.filters.iter().cloned().partition(|a| a.id == "sort");
    d.set_sort_label(
        sort.first()
            .map_or("", |a| {
                a.label.split_once(": ").map_or(a.label.as_str(), |x| x.1)
            })
            .into(),
    );
    d.set_filters_label(crate::i18n::t("discover.filters").into());
    d.set_dimmed(snap.dimmed);
    d.set_filter_count(snap.chips.len() as i32);
    d.set_filters(put(d.get_filters(), rest.iter().map(act_slint).collect()));
    d.set_filter_rows(keep_rows(d.get_filter_rows(), act_rows(&rest, w)));
    d.set_filt_title(crate::i18n::t("discover.filters").into());
    d.set_filt_panel(put(
        d.get_filt_panel(),
        rest.iter()
            .map(|a| {
                // "Minecraft: 26.3" is a select (heading, value); the incompatible switch carries its state as a tick
                let toggle = a.id == "incompat";
                let (heading, value) = if toggle {
                    (a.label.trim_start_matches("✓ ").to_string(), String::new())
                } else {
                    a.label
                        .split_once(": ")
                        .map_or((a.label.clone(), String::new()), |(h, v)| {
                            (h.into(), v.into())
                        })
                };
                U6Filt {
                    id: a.id.as_str().into(),
                    kind: if toggle { "toggle" } else { "select" }.into(),
                    heading: heading.into(),
                    value: value.into(),
                    on: a.label.starts_with("✓ "),
                    enabled: a.enabled,
                }
            })
            .collect(),
    ));
    d.set_chips(put(d.get_chips(), tag_list(&snap.chips)));
    d.set_notices(put(
        d.get_notices(),
        snap.notices
            .iter()
            .map(|n| U6Notice {
                kind: n.kind.as_str().into(),
                title: n.title.as_str().into(),
                body: n.body.as_str().into(),
                act_id: n.act_id.as_str().into(),
                act_label: n.act_label.as_str().into(),
            })
            .collect(),
    ));
    d.set_note(snap.note.as_str().into());
    d.set_count_text(snap.count_text.as_str().into());
    d.set_meter(snap.meter.as_ref().map_or(-1.0, |m| m.0));
    d.set_meter_text(snap.meter.as_ref().map_or("", |m| m.1.as_str()).into());
    d.set_kind_chips(put(
        d.get_kind_chips(),
        snap.kind_chips.iter().map(act_slint).collect(),
    ));
    d.set_kind_rows(keep_rows(d.get_kind_rows(), act_rows(&snap.kind_chips, w)));
    d.set_kind_pressed(snap.kind_pressed.as_str().into());
    // Discover draws the same chips as one segmented row
    let loaders = if snap.page == "discover" {
        snap.kind_chips.as_slice()
    } else {
        &[]
    };
    d.set_loader_title(crate::i18n::t("discover_filters.loader").into());
    d.set_loaders(put(
        d.get_loaders(),
        loaders
            .iter()
            .map(|a| TabInfo {
                id: a.id.as_str().into(),
                text: a.label.as_str().into(),
                disabled: false,
                count: 0,
                alert: false,
            })
            .collect(),
    ));
    d.set_state(snap.state.as_str().into());
    d.set_state_icon(snap.state_icon.as_str().into());
    d.set_state_title(snap.state_title.as_str().into());
    d.set_state_body(snap.state_body.as_str().into());
    d.set_state_retry(snap.state_retry.as_str().into());
    d.set_xd_on(snap.xd.is_some());
    if let Some(x) = &snap.xd {
        d.set_xd_source(x.source.as_str().into());
        d.set_xd_cf(x.curseforge);
        d.set_xd_cf_note(x.cf_note.as_str().into());
        d.set_xd_loader(x.loader.as_str().into());
        d.set_xd_loaders_on(x.loaders_on);
        d.set_xd_sort_label(x.sort_label.as_str().into());
        d.set_xd_mc_label(x.mc_label.as_str().into());
        d.set_xd_category(x.category.as_str().into());
        d.set_xd_latest_mc(x.latest_mc.as_str().into());
        d.set_xd_cats(put(
            d.get_xd_cats(),
            x.cats
                .iter()
                .map(|(slug, name)| {
                    let mut a =
                        ActSpec::new(slug, name, if *slug == x.category { "on" } else { "" });
                    a.enabled = true;
                    act_slint(&a)
                })
                .collect(),
        ));
    }
    d.set_xd_trend(sync_cards(d.get_xd_trend(), win_.trend));
    d.set_xd_latest(sync_cards(d.get_xd_latest(), win_.latest));
    d.set_cards(sync_cards(d.get_cards(), win_.cards));
    d.set_rows(sync(d.get_rows(), win_.rows, same_row, |a, b| {
        a.id == b.id && a.kind == b.kind
    }));
    d.set_cards_total(win_.cards_total);
    d.set_rows_total(win_.rows_total);
    d.set_more_label(snap.more_label.as_str().into());
    d.set_selected_text(snap.selected_text.as_str().into());
    d.set_selection_acts(put(
        d.get_selection_acts(),
        snap.selection_acts.iter().map(act_slint).collect(),
    ));
    d.set_drop_hint(snap.drop_hint.as_str().into());
    win.set_u6_visible(!snap.page.is_empty());
    win_.missing
}

/// A dialog form into the dialog properties.
pub fn apply_form(win: &AppWindow, form: Option<&dyn crate::pages::dialogs::Form>) {
    let d = win.global::<U6Data>();
    let Some(f) = form else {
        d.set_dlg_open(false);
        import_page(win, None);
        return;
    };
    let page = if crate::layout_crit::on() {
        f.import_page()
    } else {
        None
    };
    let paged = page.is_some();
    import_page(win, page);
    let word = String::new();
    d.set_dlg_title(f.title().into());
    d.set_dlg_shape(f.shape().into());
    d.set_dlg_content_h(content_height(&f.blocks()));
    d.set_dlg_blocks(model(
        f.blocks()
            .iter()
            .map(|b| U6Block {
                kind: b.kind.into(),
                title: b.title.as_str().into(),
                text: b.text.as_str().into(),
                checked: b.checked,
                enabled: b.enabled,
                id: b.id.as_str().into(),
                initial: b.initial.as_str().into(),
                value: b.value,
                note: b.note.as_str().into(),
                btn: b.btn.as_str().into(),
                letter: glyph(&b.title),
                tint: tile_tint(&b.title),
                ..Default::default()
            })
            .collect(),
    ));
    d.set_dlg_buttons(model(
        f.buttons()
            .iter()
            .map(|a| U6Act {
                id: a.id.as_str().into(),
                label: a.label.as_str().into(),
                icon: a.icon.into(),
                kind: a.kind.into(),
                enabled: a.enabled,
                busy: false,
                progress: -1.0,
                a11y: SharedString::default(),
            })
            .collect(),
    ));
    d.set_dlg_options(model(
        f.options().into_iter().map(SharedString::from).collect(),
    ));
    d.set_dlg_selected(f.selected() as i32);
    d.set_dlg_word(word.into());
    d.set_dlg_close_label(crate::i18n::t("common.close").into());
    d.set_dlg_open(!paged);
}

/// Crit's Import page (`CritData.import-open`) in place of the wizard's first screen; `None` hands the screen back to the dialog.
fn import_page(win: &AppWindow, page: Option<crate::pages::dialogs::ImportPage>) {
    use crate::shell::ui::{CritData, CritImpGroup, CritImpRow, LayoutTheme};
    let g = win.global::<CritData>();
    g.set_import_open(page.is_some());
    win.global::<LayoutTheme>()
        .set_title_over(if page.is_some() {
            crate::i18n::t("instances.import").into()
        } else {
            SharedString::default()
        });
    let Some(p) = page else { return };
    g.set_imp_state(p.state.into());
    g.set_imp_groups(model(
        p.groups
            .iter()
            .map(|gr| CritImpGroup {
                title: crate::i18n::t("critlayout.found.other")
                    .replace("{launcher}", &gr.launcher)
                    .replace("{count}", &gr.rows.len().to_string())
                    .to_uppercase()
                    .into(),
                rows: model(
                    gr.rows
                        .iter()
                        .map(|r| CritImpRow {
                            id: r.id.as_str().into(),
                            name: r.name.as_str().into(),
                            line: r.line.as_str().into(),
                            enabled: !r.disabled,
                        })
                        .collect(),
                ),
            })
            .collect(),
    ));
}

/// The pictures of the open dialog's rows, from the cache; returns the links not fetched yet.
pub fn dialog_pictures(
    win: &AppWindow,
    blocks: &[crate::pages::dialogs::Blk],
    icons: &mut Icons,
) -> Vec<String> {
    let rows = win.global::<U6Data>().get_dlg_blocks();
    let mut missing = vec![];
    for (i, b) in blocks.iter().enumerate() {
        if b.icon.is_empty() {
            continue;
        }
        match icons.cache.get(&b.icon) {
            Some(Entry::Ready(p)) => {
                if let Some(mut row) = rows.row_data(i) {
                    row.icon = to_image(p);
                    row.has_icon = true;
                    rows.set_row_data(i, row);
                }
            }
            Some(Entry::Failed) => {}
            None => missing.push(b.icon.clone()),
        }
    }
    missing
}

/// Only the buttons of the open dialog (typing must not rebuild the fields).
pub fn apply_buttons(win: &AppWindow, f: &dyn crate::pages::dialogs::Form) {
    let d = win.global::<U6Data>();
    d.set_dlg_buttons(model(
        f.buttons()
            .iter()
            .map(|a| U6Act {
                id: a.id.as_str().into(),
                label: a.label.as_str().into(),
                icon: a.icon.into(),
                kind: a.kind.into(),
                enabled: a.enabled,
                busy: false,
                progress: -1.0,
                a11y: SharedString::default(),
            })
            .collect(),
    ));
}

/// A generous height for a dialog body (px): wrapped lines are counted at a narrow guess, so the list can scroll to its
/// end; a little too tall only leaves blank room at the bottom.
fn content_height(blocks: &[crate::pages::dialogs::Blk]) -> f32 {
    let lines = |t: &str, per: usize| {
        t.split('\n')
            .map(|l| l.chars().count().div_ceil(per).max(1))
            .sum::<usize>() as f32
    };
    blocks
        .iter()
        .map(|b| {
            12.0 + match b.kind {
                "text" | "dim" | "warn" => 21.0 * lines(&b.text, 44),
                "mono" => 19.0 * lines(&b.text, 36),
                "banner-info" | "banner-success" | "banner-warning" | "banner-danger" => {
                    32.0 + 21.0 * lines(&b.text, 40)
                }
                "area" => 350.0,
                "version" => 120.0,
                _ => 64.0 + 21.0 * lines(&b.text, 44),
            }
        })
        .sum()
}

#[cfg(test)]
mod wrap_tests {
    use super::*;

    fn acts(labels: &[&str]) -> Vec<ActSpec> {
        labels.iter().map(|l| ActSpec::new("x", l, "")).collect()
    }

    #[test]
    fn buttons_wrap_instead_of_running_off_the_page() {
        let a = acts(&[
            "Minecraft: Any version",
            "Loader: Any loader",
            "Category: All categories",
            "Source: All",
            "Sort by: Relevance",
            "Show incompatible results",
        ]);
        assert_eq!(wrap(&a, 0.0).len(), 1, "unknown width: one row");
        let rows = wrap(&a, 760.0);
        assert!(rows.len() > 1 && rows.iter().map(Vec::len).sum::<usize>() == a.len());
        assert_eq!(
            wrap(&acts(&["a very long label indeed"]), 50.0).len(),
            1,
            "too wide still shown"
        );
    }
}
