//! The gallery dev screen (U2): fills the `IconSet` global, builds the models of the live widgets from the headless kit
//! logic and routes their callbacks back into it. Static states are written in `ui/gallery.slint`. Reach it with
//! `VORTEXMC_UI_GALLERY=1`.

use crate::kit::colorpicker::{self, Picker, Recent};
use crate::kit::controls::{Stepper, Tab, Tabs};
use crate::kit::menu::{Entry, Item, Menu, Outcome, Role};
use crate::kit::palette::{self, Out, PItem, Palette, Run};
use crate::kit::shortcuts::Key;
use crate::kit::stat;
use crate::kit::vlist::VList;
use crate::shell::ui::{
    AppWindow, GalleryData, IconSet, MenuRow, PaletteLine, Sfx, Swatch, TabInfo, VRow,
};
use slint::{ComponentHandle, Image, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

fn svg_image(svg: Option<String>) -> Image {
    svg.and_then(|s| Image::load_from_svg_data(s.as_bytes()).ok())
        .unwrap_or_default()
}

fn nearest(size: f32) -> u32 {
    if size <= 18.0 {
        16
    } else if size <= 22.0 {
        20
    } else {
        24
    }
}

/// The progress ring (ui.js progressRing): a track and an arc of `p` of the circle, stroked black (tinted by the widget).
fn ring_svg(p: f32, size: f32) -> String {
    let c = 2.0 * std::f32::consts::PI * 16.0;
    let off = c * (1.0 - p.clamp(0.0, 1.0));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 40 40\"><circle cx=\"20\" cy=\"20\" r=\"16\" fill=\"none\" stroke=\"#000\" stroke-width=\"4\" stroke-linecap=\"round\" stroke-dasharray=\"{c}\" stroke-dashoffset=\"{off}\" transform=\"rotate(-90 20 20)\"/></svg>"
    )
}

fn hex_color(h: &str) -> slint::Color {
    let d = h.trim_start_matches('#');
    let n = u32::from_str_radix(d, 16).unwrap_or(0);
    slint::Color::from_rgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn menu_items() -> Vec<Entry> {
    let mut sub = Item::new("more", "More actions");
    sub.items = Some(vec![
        Entry::Item(Item::new("a", "Sub action A")),
        Entry::Item(Item::new("b", "Sub action B")),
    ]);
    let mut open = Item::new("open", "Open folder");
    open.icon = "folder".into();
    open.hint = "Ctrl+O".into();
    let mut chk = Item::new("check", "Show hidden");
    chk.checked = Some(true);
    chk.keep_open = true;
    let mut meta = Item::new("meta", "Fabric loader");
    meta.meta = "Recommended for 1.21".into();
    let mut off = Item::new("off", "Disabled item");
    off.disabled = true;
    let mut del = Item::new("del", "Delete");
    del.danger = true;
    del.icon = "trash-2".into();
    vec![
        Entry::Group {
            label: "Instance".into(),
            badge: String::new(),
        },
        Entry::Item(open),
        Entry::Item(chk),
        Entry::Item(meta),
        Entry::Separator,
        Entry::Item(sub),
        Entry::Item(off),
        Entry::Item(del),
    ]
}

fn select_items(current: &str) -> Vec<Entry> {
    ["", "fabric", "quilt", "forge", "neoforge"]
        .iter()
        .map(|id| {
            let mut it = Item::new(id, &crate::kit::play::loader_name(id));
            it.selected = *id == current;
            Entry::Item(it)
        })
        .collect()
}

fn rows_of(m: &Menu) -> Vec<MenuRow> {
    let leaf = m.leaf();
    let cur = leaf.active_shown();
    let marks = leaf.show_marks();
    leaf.shown()
        .iter()
        .enumerate()
        .map(|(i, e)| match e {
            Entry::Separator => MenuRow {
                kind: "sep".into(),
                ..blank()
            },
            Entry::Group { label, .. } => MenuRow {
                kind: "group".into(),
                label: label.as_str().into(),
                ..blank()
            },
            Entry::Item(it) => MenuRow {
                kind: "item".into(),
                label: it.label.as_str().into(),
                meta: it.meta.as_str().into(),
                icon: it.icon.as_str().into(),
                hint: it.hint.as_str().into(),
                badge: it.badge.as_str().into(),
                mark: marks,
                checked: it.checked == Some(true) || it.selected,
                current: cur == Some(i),
                disabled: it.disabled,
                danger: it.danger,
                more: it.items.is_some(),
                swatch: Default::default(),
            },
        })
        .collect()
}

fn blank() -> MenuRow {
    MenuRow {
        kind: "".into(),
        label: "".into(),
        meta: "".into(),
        icon: "".into(),
        hint: "".into(),
        badge: "".into(),
        mark: false,
        checked: false,
        current: false,
        disabled: false,
        danger: false,
        more: false,
        swatch: Default::default(),
    }
}

fn lines_of(p: &Palette) -> Vec<PaletteLine> {
    let shown = p.shown();
    p.lines()
        .into_iter()
        .map(|l| match l {
            palette::Line::Group(g) => PaletteLine {
                kind: "group".into(),
                label: g.as_str().into(),
                hint: "".into(),
                icon: "".into(),
                current: false,
            },
            palette::Line::Item(n) => PaletteLine {
                kind: "item".into(),
                label: shown[n].label.as_str().into(),
                hint: shown[n].hint.as_str().into(),
                icon: shown[n].icon.as_str().into(),
                current: n == p.at,
            },
        })
        .collect()
}

const VROWS: usize = 5000;

struct State {
    started: Instant,
    menu: Menu,
    select_open: bool,
    select_value: String,
    palette: Palette,
    tabs: Tabs,
    stepper: Stepper,
    picker: Picker,
    odo: u64,
    hold: Timer,
    vlist: VList,
}

fn now(s: &State) -> u64 {
    s.started.elapsed().as_millis() as u64
}

fn gallery_palette_items() -> Vec<PItem> {
    let mut items = palette::page_items(crate::routes::ROUTES, &[]);
    items.extend(palette::action_items(true, false));
    items
}

/// Install the icon callbacks and the live widgets' data. Call once after creating the window.
pub fn install(win: &AppWindow) {
    let icons = win.global::<IconSet>();
    icons.on_icon(|name: SharedString, size: f32| {
        svg_image(crate::icons::svg(&name, nearest(size), "#000000"))
    });
    icons.on_block(|key: SharedString, size: f32| crate::icons::block_image(&key, size));
    icons.on_glyph(|id: SharedString, _: f32| {
        svg_image(Some(crate::icons::glyph_svg(&id, "#000000")))
    });
    icons.on_ring(|p: f32, size: f32| svg_image(Some(ring_svg(p, size))));

    let state = Rc::new(RefCell::new(State {
        started: Instant::now(),
        menu: Menu::new(menu_items(), Role::Menu, "Actions", None, true),
        select_open: false,
        select_value: String::new(),
        palette: Palette::new(gallery_palette_items(), vec![]),
        tabs: Tabs::new(
            ["Overview", "Mods", "Worlds", "Settings"]
                .iter()
                .enumerate()
                .map(|(i, t)| Tab {
                    id: t.to_lowercase(),
                    text: (*t).into(),
                    disabled: i == 3,
                    count: if i == 1 { Some(12) } else { None },
                    alert: false,
                })
                .collect(),
            "overview",
        ),
        stepper: Stepper::new(4.0, 1.0, 16.0, 1.0),
        picker: Picker::new(colorpicker::DEFAULT_HEX, Recent::default()),
        odo: 1204,
        hold: Timer::default(),
        vlist: {
            let mut v = VList::new(56.0);
            v.set_items((0..VROWS).map(|i| format!("row-{i}")).collect());
            v
        },
    }));

    let g = win.global::<GalleryData>();
    let weak = win.as_weak();

    // One refresh pushes every live model; callbacks mutate the kit state and call it.
    let refresh: Rc<dyn Fn()> = {
        let (state, weak) = (state.clone(), weak.clone());
        Rc::new(move || {
            let Some(win) = weak.upgrade() else { return };
            let s = state.borrow();
            let g = win.global::<GalleryData>();
            g.set_menu_rows(model(rows_of(&s.menu)));
            g.set_select_rows(model(rows_of(&Menu::new(
                select_items(&s.select_value),
                Role::Listbox,
                "Loader",
                Some(false),
                false,
            ))));
            g.set_select_open(s.select_open);
            g.set_select_text(crate::kit::play::loader_name(&s.select_value).into());
            g.set_palette_lines(model(lines_of(&s.palette)));
            g.set_palette_status(s.palette.status().into());
            g.set_tabs(model(
                s.tabs
                    .items
                    .iter()
                    .map(|t| TabInfo {
                        id: t.id.as_str().into(),
                        text: t.text.as_str().into(),
                        disabled: t.disabled,
                        count: t.count.unwrap_or(0) as i32,
                        alert: t.alert,
                    })
                    .collect(),
            ));
            g.set_tab_current(s.tabs.current.as_str().into());
            g.set_stepper_text(s.stepper.text.as_str().into());
            g.set_stepper_minus_disabled(s.stepper.minus_disabled());
            g.set_stepper_plus_disabled(s.stepper.plus_disabled());
            g.set_stepper_invalid(s.stepper.invalid);
            let p = &s.picker;
            g.set_picker_hex(p.hex_text.as_str().into());
            g.set_picker_hue_color(hex_color(&p.hue_color()));
            g.set_picker_color(hex_color(&p.color()));
            g.set_picker_sat(p.hsv.s as f32);
            g.set_picker_val(p.hsv.v as f32);
            g.set_picker_hue((p.hsv.h / 360.0) as f32);
            g.set_picker_hex_invalid(p.hex_invalid);
            g.set_picker_recent(model(
                p.recent
                    .0
                    .iter()
                    .map(|h| Swatch {
                        color: hex_color(h),
                        hex: h.as_str().into(),
                    })
                    .collect(),
            ));
            let text = crate::kit::format::format_number_f(s.odo as f64, 0);
            g.set_odo_chars(model(
                stat::cells(&text)
                    .iter()
                    .map(|c| match c {
                        stat::Cell::Digit(d) => SharedString::from(d.to_string()),
                        stat::Cell::Char(c) => SharedString::from(c.to_string()),
                    })
                    .collect(),
            ));
            g.set_odo_spoken(text.into());
            g.set_vlist_total(s.vlist.total());
            g.set_vlist_note(
                format!("Virtual list: {VROWS} rows, only the window below has widgets").into(),
            );
        })
    };
    refresh();

    macro_rules! on {
        ($setter:ident, |$s:ident $(, $a:ident : $t:ty)*| $body:block) => {{
            let (state, refresh) = (state.clone(), refresh.clone());
            g.$setter(move |$($a: $t),*| {
                {
                    let mut $s = state.borrow_mut();
                    $body
                }
                refresh();
            });
        }};
    }

    on!(on_menu_hover, |s, i: i32| {
        let top = &mut s.menu;
        let leaf = top.leaf_mut();
        if let Some(r) = leaf.row_of_shown(i as usize) {
            leaf.hover(Some(r));
        }
    });
    on!(on_menu_chosen, |s, i: i32| {
        let leaf = s.menu.leaf_mut();
        if let Some(r) = leaf.row_of_shown(i as usize) {
            if let Outcome::Chose(_) = leaf.choose(r) {
                // a chosen row closes the menu; the gallery reopens it so it stays on screen
                s.menu = Menu::new(menu_items(), Role::Menu, "Actions", None, true);
            }
        }
    });
    on!(on_menu_key, |s, k: SharedString| {
        let t = now(&s);
        let o = s.menu.key(
            Key {
                key: &k,
                ..Default::default()
            },
            t,
        );
        if matches!(o, Outcome::Chose(_) | Outcome::Closed(_)) {
            s.menu = Menu::new(menu_items(), Role::Menu, "Actions", None, true);
        }
    });
    on!(on_menu_typed, |s, t: SharedString| {
        s.menu.set_query(&t);
    });
    on!(on_select_open_changed, |s, open: bool| {
        s.select_open = open;
    });
    on!(on_palette_typed, |s, t: SharedString| {
        s.palette.set_query(&t);
    });
    on!(on_palette_hover, |s, i: i32| {
        let n = s
            .palette
            .lines()
            .iter()
            .filter(|l| matches!(l, palette::Line::Item(_)))
            .count();
        let _ = n;
        // line index -> item number
        let item = s
            .palette
            .lines()
            .into_iter()
            .enumerate()
            .filter_map(|(li, l)| {
                if let palette::Line::Item(n) = l {
                    Some((li, n))
                } else {
                    None
                }
            })
            .find(|(li, _)| *li == i as usize)
            .map(|(_, n)| n);
        if let Some(n) = item {
            s.palette.hover(n);
        }
    });
    on!(on_palette_key, |s, k: SharedString| {
        if let Out::Run(item, _) = s.palette.key(&k) {
            let _ = matches!(item.run, Run::Quit);
        }
    });
    on!(on_palette_chosen, |s, i: i32| {
        let item = s
            .palette
            .lines()
            .into_iter()
            .enumerate()
            .filter_map(|(li, l)| {
                if let palette::Line::Item(n) = l {
                    Some((li, n))
                } else {
                    None
                }
            })
            .find(|(li, _)| *li == i as usize)
            .map(|(_, n)| n);
        if let Some(n) = item {
            s.palette.run(n);
        }
    });
    on!(on_tab_chose, |s, id: SharedString| {
        s.tabs.choose(&id);
    });
    on!(on_tab_key, |s, k: SharedString, id: SharedString| {
        if let Some(to) = s.tabs.key(&k, &id) {
            s.tabs.choose(&to);
        }
    });
    on!(on_stepper_typed, |s, t: SharedString| {
        s.stepper.typing(&t);
    });
    on!(on_stepper_committed, |s| {
        s.stepper.commit_text();
    });
    on!(on_stepper_key, |s, k: SharedString| {
        s.stepper.key(&Key {
            key: &k,
            ..Default::default()
        });
    });
    on!(on_stepper_released, |s| {
        s.stepper.release();
        s.hold.stop();
    });
    {
        let (state, refresh) = (state.clone(), refresh.clone());
        g.on_stepper_pressed(move |dir: i32| {
            {
                let mut s = state.borrow_mut();
                let t = now(&s);
                s.stepper.press(f64::from(dir), t);
            }
            refresh();
            // hold-to-repeat: 400 ms wait then every 70 ms (kit::controls::Stepper::tick)
            let (st, rf) = (state.clone(), refresh.clone());
            state.borrow().hold.start(
                TimerMode::Repeated,
                std::time::Duration::from_millis(35),
                move || {
                    {
                        let mut s = st.borrow_mut();
                        let t = now(&s);
                        s.stepper.tick(t);
                    }
                    rf();
                },
            );
        });
    }
    on!(on_picker_pointer, |s,
                            x: f32,
                            y: f32,
                            w: f32,
                            h: f32,
                            press: bool| {
        let (x, y, w, h) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
        if press {
            s.picker.press(x, y, w, h);
        } else {
            s.picker.drag(x, y, w, h);
        }
    });
    on!(on_picker_released, |s| {
        s.picker.release();
    });
    on!(on_picker_key, |s, k: SharedString, shift: bool| {
        s.picker.field_key(&Key {
            key: &k,
            shift,
            ..Default::default()
        });
    });
    on!(on_picker_key_up, |s, k: SharedString| {
        s.picker.field_key_up(&k);
    });
    on!(on_picker_hue_moved, |s, h: f32| {
        s.picker.hue(f64::from(h) * 359.0);
    });
    on!(on_picker_hue_done, |s| {
        s.picker.hue_done();
    });
    on!(on_picker_hex_edited, |s, t: SharedString| {
        s.picker.hex_input(&t);
    });
    on!(on_picker_hex_committed, |s| {
        s.picker.hex_change();
    });
    on!(on_picker_recent_picked, |s, i: i32| {
        let hex = s.picker.recent.0.get(i as usize).cloned();
        if let Some(h) = hex {
            s.picker.pick_recent(&h);
        }
    });
    {
        // The window of rows near the view: widgets exist only for these, whatever the list length.
        let (state, weak) = (state.clone(), weak.clone());
        g.on_vlist_scrolled(move |offset: f32, view: f32| {
            let Some(win) = weak.upgrade() else { return };
            let s = state.borrow();
            let (first, last) = s.vlist.window(offset.max(0.0), view);
            let mut y = s.vlist.gaps((first, first)).0;
            let rows: Vec<VRow> = (first..last)
                .map(|i| {
                    let r = VRow {
                        y,
                        h: 56.0,
                        title: format!("World number {i}").into(),
                        meta: format!("Survival · row {i} of {VROWS}").into(),
                    };
                    y += 56.0;
                    r
                })
                .collect();
            win.global::<GalleryData>().set_vlist_rows(model(rows));
        });
    }
    g.invoke_vlist_scrolled(0.0, 260.0);
    on!(on_bump_odometer, |s| {
        s.odo = (s.odo * 7 + 13) % 99_999;
    });
}

/// Whether the gallery was asked for (env var, the `--gallery` argument is mapped to it by the shell).
pub fn wanted() -> bool {
    std::env::var("VORTEXMC_UI_GALLERY").is_ok_and(|v| v != "0")
}

/// Wire the `Sfx` global to the sound engine: `ui` returns the current `config.ui` (settings gate, volume, Lite mute).
pub fn install_sound(win: &AppWindow, ui: impl Fn() -> serde_json::Value + 'static) {
    let player = RefCell::new(crate::kit::sound::Player::default());
    let started = Instant::now();
    win.global::<Sfx>().on_cue(move |name: SharedString| {
        let now = started.elapsed().as_millis() as u64;
        if let Some(samples) = player.borrow_mut().cue(&name, &ui(), now) {
            crate::kit::sound::play_async(samples);
        }
    });
}
