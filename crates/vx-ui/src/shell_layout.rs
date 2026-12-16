//! Fills the Slint `LayoutTheme` global (ui/layouts.slint) from the token table and `layouts::chrome`: this is what
//! "switch layout live" is. Also the glass textures (`glass.rs`) and a headless renderer for the golden screenshots.
//! Nothing here is per frame: `paint_chrome` runs when the look, the layout, the page or the window size changes.

use crate::glass::{self, Pixels};
use crate::layouts::{self, Chrome, NavItem};
use crate::shell::ui::{AppWindow, LayoutTheme, NavEntry};
use crate::theme::Theme;
use serde_json::Value;
use slint::{
    ComponentHandle, Image, ModelRc, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel,
};
use std::cell::RefCell;
use std::time::Duration;

thread_local! {
    /// Golden renders and tests draw the final colours at once.
    static INSTANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[derive(Default)]
struct State {
    route: String,
    title: String,
    layout: String,
    /// (look key, size) the textures were made for.
    tex_key: String,
    tex: Option<(Image, Image, i32)>,
    /// A decoded wallpaper, when the player chose one (set by the host after loading `bg_image`).
    wallpaper: Option<Pixels>,
    wallpaper_gen: u64,
    wallpaper_name: String,
    /// The window's first paint is not a change of picture, so it never fades.
    synced: bool,
    /// A change is fading: the cover is up and `fade` lands the latest pick (`fade_ui`: its ui and size) under it.
    fading: bool,
    fade: Timer,
    fade_ui: Option<(Value, (usize, usize))>,
    backgrounds_dir: Option<std::path::PathBuf>,
    os_reduced_transparency: bool,
    /// `list_instances` for Crit's rail, the user's pick (Home's own) and the active profile (Skins opens for it).
    instances: Vec<Value>,
    pick: Option<String>,
    history: Option<crate::layout_pages::History>,
    /// The page behind Crit's modal routes: closing the modal goes back to it.
    behind: crate::layout_pages::Behind,
    active_profile: Option<String>,
    /// The active account for the bar's chip: (kind name, name).
    chip: (String, String),
    rail_instant: bool,
    last_rail_w: f32,
}

/// The current page for the selected item and the bar title.
pub fn set_route(route_id: &str, title: &str) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.route = route_id.into();
        s.title = title.into();
    });
}

/// A page that names itself (an instance's name) replaces the route's title in the bar, now and on every later paint.
pub fn set_title(win: &AppWindow, title: &str) {
    STATE.with(|s| s.borrow_mut().title = title.into());
    win.global::<LayoutTheme>().set_title(title.into());
}

/// The instances Crit's rail lists (re-drawn only when what it shows changed: `layout_pages::rail_signature`).
pub fn set_instances(list: Vec<Value>) -> bool {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let changed = crate::layout_pages::rail_signature(&list)
            != crate::layout_pages::rail_signature(&s.instances);
        s.instances = list;
        changed
    })
}

/// The rail's instances and Home's pick (Crit's General page edits the current one).
pub fn instances() -> Vec<Value> {
    STATE.with(|s| s.borrow().instances.clone())
}

pub fn pick() -> Option<String> {
    STATE.with(|s| s.borrow().pick.clone())
}

/// An instance setting saved elsewhere: keep the copy the rail and Crit's General page read in step.
pub fn patch_instance(id: &str, patch: &Value) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(i) = s.instances.iter_mut().find(|i| i["id"] == id) else {
            return;
        };
        for (k, v) in patch.as_object().into_iter().flatten() {
            i[k] = v.clone();
        }
    });
}

/// A page change: the header's history takes the hash (`layout_pages::History`); returns nothing, `paint_chrome` reads it.
pub fn visited(hash: &str) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let layout = s.layout.clone();
        s.behind.note(&layout, hash);
        match s.history.as_mut() {
            Some(h) => h.visit(hash),
            None => s.history = Some(crate::layout_pages::History::new(hash)),
        }
    });
}

/// Prism has no Home (its main window is the instance list): Home's hash opens the instances instead.
pub fn prism_landing(hash: &str) -> String {
    let path = hash.trim_start_matches('#').split('?').next().unwrap_or("");
    if matches!(path, "" | "/" | "/home") {
        "#/instances".into()
    } else {
        hash.into()
    }
}

/// The VortexMC layout manages an instance's content on its own page: the packs page and a Horizon instance's mods page
/// are its Content tab there.
pub fn unified_landing(hash: &str) -> String {
    if let Some(rest) = hash.strip_prefix("#/horizon?instance=") {
        if !rest.is_empty() {
            return format!("#/instance?id={rest}&tab=mods");
        }
    }
    if let Some(q) = hash.strip_prefix("#/packs?") {
        let part = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k));
        if let Some(id) = part("id=") {
            let tab = if part("tab=") == Some("shader") {
                "shaderpacks"
            } else {
                "resourcepacks"
            };
            return format!("#/instance?id={id}&tab={tab}");
        }
    }
    hash.into()
}

/// Where a link really goes in the layout on screen.
pub fn landing(hash: &str) -> String {
    if STATE.with(|s| s.borrow().layout == "prismlayout") {
        prism_landing(hash)
    } else if crate::u6host::unified() {
        unified_landing(hash)
    } else {
        hash.into()
    }
}

/// Where closing a Crit modal goes: the last page that was not one.
pub fn behind() -> String {
    STATE.with(|s| {
        let s = s.borrow();
        // Prism has no Home window to fall back to: closing a page of the "VortexMC" menu shows the instance list
        match s.behind.get() {
            "#/" | "" if s.layout == "prismlayout" => "#/instances".into(),
            b => b.to_string(),
        }
    })
}

/// The hash a header arrow goes to (`-1` back, `1` forward).
pub fn history_target(step: i32) -> Option<String> {
    STATE.with(|s| {
        let s = s.borrow();
        let h = s.history.as_ref()?;
        (if step < 0 { h.back() } else { h.forward() }).map(String::from)
    })
}

/// The profile Skins opens for, and the chip's account (`accounts` is the store's `accounts` value).
pub fn set_accounts(accounts: &Value) {
    let active = accounts["active"].as_str().map(String::from);
    let acc = accounts["accounts"].as_array().and_then(|a| {
        a.iter()
            .find(|x| Some(x["id"].as_str().unwrap_or("")) == active.as_deref())
    });
    let chip = match acc {
        Some(a) => (
            crate::pages::login::account_type_name(a),
            a["name"].as_str().unwrap_or("").to_string(),
        ),
        None => (
            crate::i18n::t("accountmenu.account"),
            crate::i18n::t("accountmenu.no_account"),
        ),
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.active_profile = active;
        s.chip = chip;
    });
}

/// Home's pick, as the rail rings it.
pub fn set_pick(id: &str) {
    STATE.with(|s| s.borrow_mut().pick = Some(id.into()));
}

/// A decoded wallpaper (or None to go back to the built-in gradient): the textures are remade on the next paint.
pub fn set_wallpaper(p: Option<Pixels>) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.wallpaper = p;
        s.wallpaper_gen += 1;
    });
}

/// Where the backend stores chosen backgrounds (`<data>/backgrounds/<name>`).
pub fn set_backgrounds_dir(p: std::path::PathBuf) {
    STATE.with(|s| s.borrow_mut().backgrounds_dir = Some(p));
}

/// The stored backgrounds folder, once the shell has set it.
pub fn backgrounds_dir() -> Option<std::path::PathBuf> {
    STATE.with(|s| s.borrow().backgrounds_dir.clone())
}

/// A name the backend would store: 16 hex digits and an image extension. Anything else is never opened.
pub fn background_name_ok(name: &str) -> bool {
    name.split_once('.').is_some_and(|(stem, ext)| {
        stem.len() == 16
            && stem.bytes().all(|c| c.is_ascii_hexdigit())
            && ["png", "jpg", "webp", "gif"].contains(&ext)
    })
}

/// The longest side a decoded wallpaper keeps: the textures are at most half the window, so more is waste.
const WALLPAPER_MAX: usize = 1600;

/// Decode a stored background and keep it small. A name the backend would not store (anything but 16 hex digits and an image
/// extension) is never opened.
fn load_wallpaper(dir: &std::path::Path, name: &str) -> Option<Pixels> {
    let ok = background_name_ok(name);
    if !ok {
        return None;
    }
    let buf = Image::load_from_path(&dir.join(name)).ok()?.to_rgba8()?;
    let mut p = Pixels {
        w: buf.width() as usize,
        h: buf.height() as usize,
        data: buf.as_bytes().to_vec(),
    };
    while p.w.max(p.h) > WALLPAPER_MAX {
        p = glass::half(&p);
    }
    Some(p)
}

/// The picture of `ui.bg_image` follows the setting: loaded when it changes, dropped when it is cleared. With `fade_ms`
/// the change first covers the window; `fade_done` lands the picture once the cover is full.
fn sync_wallpaper(win: &AppWindow, ui: &Value, size: (usize, usize), fade_ms: Option<u64>) {
    let scene = crate::scenes::selected(ui, vx_core::config::local_day());
    let name = scene.map(|i| format!("builtin:{i}")).unwrap_or_else(|| {
        if crate::scenes::custom_active(ui) {
            ui["bg_image"].as_str().unwrap_or("").to_string()
        } else {
            String::new()
        }
    });
    let g = win.global::<LayoutTheme>();
    let first = STATE.with(|s| !std::mem::replace(&mut s.borrow_mut().synced, true));
    let (same, fading) = STATE.with(|s| {
        let s = s.borrow();
        (s.wallpaper_name == name, s.fading)
    });
    if same {
        // back on the picture on show: a fade under way is dropped
        if fading {
            STATE.with(|s| cancel_fade(&mut s.borrow_mut()));
            win.set_wallpaper_cover(false);
        }
        return;
    }
    if let (Some(ms), false) = (fade_ms, first) {
        let was = STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.fade_ui = Some((ui.clone(), size));
            std::mem::replace(&mut s.fading, true)
        });
        if !was {
            let weak = win.as_weak();
            STATE.with(|s| {
                s.borrow().fade.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(ms),
                    move || fade_done(&weak),
                )
            });
        }
        win.set_wallpaper_cover(true);
        return;
    }
    // the old picture lets go before the new one decodes; nothing is drawn in between
    g.set_backdrop(Image::default());
    g.set_glass(Image::default());
    win.set_wallpaper_cover(false);
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        cancel_fade(&mut s);
        s.wallpaper = None;
        s.tex = None;
        s.tex_key.clear();
        s.wallpaper = match (&s.backgrounds_dir, name.is_empty()) {
            _ if scene.is_some() => scene.and_then(crate::scenes::decode),
            (Some(dir), false) => load_wallpaper(dir, &name),
            _ => None,
        };
        s.wallpaper_name = name;
        s.wallpaper_gen += 1;
    });
}

/// Drops a fade under way: its timer stops and the latest pick is not landed.
fn cancel_fade(s: &mut State) {
    if s.fading {
        s.fade.stop();
    }
    s.fading = false;
    s.fade_ui = None;
}

/// The cover is full: the latest pick lands under it, its textures are made, then the cover lifts.
fn fade_done(win: &slint::Weak<AppWindow>) {
    let Some(win) = win.upgrade() else { return };
    let Some((ui, size)) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.fading = false;
        s.fade_ui.take()
    }) else {
        return;
    };
    sync_wallpaper(&win, &ui, size, None);
    let g = win.global::<LayoutTheme>();
    if let Some((backdrop, glass, scale)) = textures(size.0, size.1, &ui) {
        g.set_tex_scale(scale);
        g.set_backdrop(backdrop);
        g.set_glass(glass);
    }
    win.set_wallpaper_cover(false);
}

/// The cover's time for a picture change (`None`: it lands at once). The swap waits a few frames past the cover's own
/// time, so the cover is full before the picture changes.
fn fade_ms(on_glass: bool, d2: f64, lite: bool, still: bool) -> Option<u64> {
    (on_glass && d2 > 0.0 && !lite && !still).then_some(d2 as u64 + 50)
}

pub fn set_os_reduced_transparency(on: bool) {
    STATE.with(|s| s.borrow_mut().os_reduced_transparency = on);
}

fn color(t: &Theme, name: &str, fb: slint::Color) -> slint::Color {
    t.color(name)
        .map(|c| {
            let [r, g, b, a] = c.to_u8();
            slint::Color::from_argb_u8(a, r, g, b)
        })
        .unwrap_or(fb)
}

fn len(t: &Theme, name: &str, fb: f32) -> f32 {
    t.px(name).map(|v| v as f32).unwrap_or(fb)
}

fn image_of(p: &Pixels) -> Image {
    let mut buf = SharedPixelBuffer::<slint::Rgba8Pixel>::new(p.w as u32, p.h as u32);
    buf.make_mut_bytes().copy_from_slice(&p.data);
    Image::from_rgba8(buf)
}

fn icon(name: &str, color: &str) -> Image {
    crate::icons::svg(name, 20, color)
        .and_then(|s| Image::load_from_svg_data(s.as_bytes()).ok())
        .unwrap_or_default()
}

fn entries(items: &[NavItem], route: &str, plain: &str, on: &str) -> Vec<NavEntry> {
    let sel = layouts::selected(items, &[], route).map(|i| i.id.clone());
    items
        .iter()
        .map(|i| {
            let selected = sel.as_deref() == Some(i.id.as_str());
            NavEntry {
                id: SharedString::from(i.id.as_str()),
                label: crate::i18n::t(&i.label_key).into(),
                icon: icon(&i.icon, if selected { on } else { plain }),
                selected,
            }
        })
        .collect()
}

fn hex(c: slint::Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
}

/// Make (or reuse) the glass textures for this look and size.
fn textures(win_w: usize, win_h: usize, ui: &Value) -> Option<(Image, Image, i32)> {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let key = format!(
            "{win_w}x{win_h}|{}|{}|{}",
            s.wallpaper_gen,
            s.os_reduced_transparency,
            [
                "theme",
                "accent",
                "colors",
                "tint_hue",
                "tint_strength",
                "warmth",
                "border_strength",
                "surface_style",
                "glass_blur",
                "glass_opacity",
                "glass_sat",
                "glass_intensity",
                "bg_blur",
                "bg_dim",
                "lite",
                "reduced_transparency",
            ]
            .iter()
            .map(|k| ui[k].to_string())
            .collect::<Vec<_>>()
            .join(",")
        );
        if s.tex_key != key {
            let tex = glass::render(
                ui,
                win_w,
                win_h,
                s.wallpaper.as_ref(),
                s.os_reduced_transparency,
            );
            // Clone Slint handles on page changes, never the underlying pixel arrays.
            s.tex = Some((
                image_of(&tex.backdrop),
                tex.glass.as_ref().map(image_of).unwrap_or_default(),
                tex.scale as i32,
            ));
            s.tex_key = key;
        }
        s.tex.clone()
    })
}

/// Write everything the chrome draws. `win` size is read from the window (logical pixels).
pub fn paint_chrome(win: &AppWindow, t: &Theme) {
    let ui = t.ui().clone();
    let size = win.window().size().to_logical(win.window().scale_factor());
    paint_chrome_sized(win, t, &ui, size.width as usize, size.height as usize);
}

pub fn paint_chrome_sized(win: &AppWindow, t: &Theme, ui: &Value, w: usize, h: usize) {
    let ch: Chrome = layouts::chrome(ui, t);
    let g = win.global::<LayoutTheme>();
    let (route, title, switched) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let switched = s.layout != ch.layout;
        s.layout = ch.layout.into();
        // `paint` and `paint_chrome` both run before one render: a switch seen by the first call must still make the rail
        // jump (not slide) when the second runs. Only a width change inside one layout (the compact toggle) slides.
        if switched {
            s.rail_instant = true;
        } else if (s.last_rail_w - ch.rail_w as f32).abs() > 0.5 {
            s.rail_instant = false;
        }
        s.last_rail_w = ch.rail_w as f32;
        (s.route.clone(), s.title.clone(), s.rail_instant)
    });
    let d = slint::Color::from_rgb_u8(0, 0, 0);
    let text2 = hex(color(t, "--text-2", d));
    let on = hex(color(t, "--accent-text", d));
    // Layout never animates; only the compact rail slides (rail.js). A layout switch is instant.
    let mo = crate::motion::tokens(t, false);
    g.set_dur_rail(if switched { 0 } else { mo.d4 as i64 });
    g.set_dur_2(mo.d2 as i64);
    g.set_dur_3(if INSTANT.with(|i| i.get()) {
        0
    } else {
        mo.d3 as i64
    });
    g.set_layout(ch.layout.into());
    paint_skin(win, t, ui, ch.layout, &route, (w as f32, h as f32));
    g.set_rail(ch.rail);
    g.set_rail_w(ch.rail_w as f32);
    g.set_top_h(ch.top_h as f32);
    g.set_status_h(ch.status_h as f32);
    g.set_item_h(ch.item_h as f32);
    g.set_labels(ch.labels);
    g.set_bar_full(ch.bar_full);
    g.set_brand_in_bar(ch.brand_in_bar);
    g.set_brand_in_rail(ch.brand_in_rail);
    g.set_title_in_bar(ch.title_in_bar);
    g.set_title(title.clone().into());
    // topbar.js: a page under another one shows the parent as a link and a chevron before its own title
    let parent = crate::routes::by_id(&route)
        .and_then(|r| r.parent)
        .and_then(crate::routes::by_id);
    g.set_crumb(parent.map(|p| p.label()).unwrap_or_default().into());
    g.set_crumb_route(parent.map_or("", |p| p.id).into());
    g.set_nav_label(crate::i18n::t("shell.main_nav").into());
    g.set_brand_name(crate::i18n::t("shell.app_name").into());
    let mut all = ch.items.clone();
    all.extend(ch.foot.clone());
    let sel_all = entries(&all, &route, &text2, &on);
    g.set_has_tab(sel_all[..ch.items.len()].iter().any(|e| e.selected));
    g.set_account_in_tabs(ch.items.iter().any(|item| item.id == "accounts"));
    g.set_items(ModelRc::new(VecModel::from(
        sel_all[..ch.items.len()].to_vec(),
    )));
    g.set_foot(ModelRc::new(VecModel::from(
        sel_all[ch.items.len()..].to_vec(),
    )));
    let rail_inst = if ch.layout == "critlayout" {
        STATE.with(|s| {
            let s = s.borrow();
            crate::layout_pages::rail_instances(&s.instances, s.pick.as_deref())
        })
    } else {
        vec![]
    };
    let (can_back, can_fwd) = STATE.with(|s| {
        s.borrow()
            .history
            .as_ref()
            .map_or((false, false), |h| (h.can_back(), h.can_forward()))
    });
    STATE.with(|s| {
        let s = s.borrow();
        crate::layout_xmcl::paint(win, ch.layout == "xmcllayout", &route, &title, &s.instances);
        crate::layout_crit::paint(
            win,
            ch.layout == "critlayout",
            &route,
            &s.instances,
            s.pick.as_deref(),
            &s.chip.1,
            crate::layout_pages::behind_key(s.behind.get()),
        );
    });
    g.set_history_on(ch.layout == "critlayout");
    g.set_can_back(can_back);
    g.set_can_forward(can_fwd);
    g.set_back_label(crate::i18n::t("common.back").into());
    g.set_forward_label(crate::i18n::t("critlayout.forward").into());
    g.set_arrow_back(icon("chevron-left", &text2));
    g.set_arrow_forward(icon("chevron-right", &text2));
    let chip = STATE.with(|s| s.borrow().chip.clone());
    g.set_chip_on(matches!(
        ch.layout,
        "critlayout" | "leatherlayout" | "prismlayout"
    ));
    g.set_search_label(crate::i18n::t("palette.search_pages_instances_and_actions").into());
    g.set_bell_label(crate::i18n::t("notify.notifications").into());
    g.set_tasks_label(crate::i18n::t("common.downloads").into());
    g.set_refresh_label(crate::i18n::t("common.refresh_page").into());
    g.set_chip_label(format!("{}: {}", crate::i18n::t("accountmenu.account"), chip.1).into());
    g.set_chip_type(
        if ch.layout == "critlayout" {
            chip.0.to_uppercase()
        } else {
            chip.0
        }
        .into(),
    );
    let chip_name = chip.1.clone();
    g.set_chip_name(chip.1.into());
    g.set_chip_face(icon("user", &text2));
    g.set_chip_initial(
        chip_name
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default()
            .into(),
    );
    // presetchip.js: the current look's name
    let pid = ui["preset_id"].as_str().unwrap_or("");
    g.set_preset_name(
        crate::presets::find_preset(ui, pid, &|k| crate::i18n::t(k))
            .map(|r| r.name)
            .unwrap_or_default()
            .into(),
    );
    g.set_search_hint(crate::i18n::t("shell.search").into());
    g.set_preset_label(crate::i18n::t("appearance.presets").into());
    g.set_instances_label(crate::i18n::t("common.instances").into());
    g.set_rail_instances(ModelRc::new(VecModel::from(
        rail_inst
            .into_iter()
            .map(|i| NavEntry {
                id: SharedString::from(i.id.as_str()),
                label: i.name.as_str().into(),
                icon: icon(
                    match crate::kit::instance_icon::face(&i.icon, i.has_data) {
                        crate::kit::instance_icon::Face::Glyph(g) => g,
                        _ => "box",
                    },
                    if i.current { &on } else { &text2 },
                ),
                selected: i.current,
            })
            .collect::<Vec<_>>(),
    )));
    g.set_brand_mark(
        Image::load_from_svg_data(include_str!("../assets/web/assets/mark.svg").as_bytes())
            .unwrap_or_default(),
    );
    g.set_bg(color(t, "--bg", d));
    g.set_surface_1(color(t, "--surface-1", d));
    g.set_rail_fill(color(t, ch.rail_fill, d));
    g.set_bar_fill(color(t, ch.bar_fill, d));
    g.set_surface_2(color(t, "--surface-2", d));
    g.set_surface_3(color(t, "--surface-3", d));
    g.set_border(color(t, "--border", d));
    g.set_text_1(color(t, "--text-1", d));
    g.set_text_2(color(t, "--text-2", d));
    g.set_text_3(color(t, "--text-3", d));
    g.set_accent(color(t, "--accent", d));
    g.set_accent_text(color(t, "--accent-text", d));
    g.set_accent_soft(color(
        t,
        "--accent-soft",
        slint::Color::from_argb_u8(31, 247, 168, 48),
    ));
    let base = win.global::<crate::shell::ui::Theme>();
    g.set_font_sans(base.get_font_sans());
    g.set_font_display(base.get_font_display());
    g.set_radius(len(t, "--radius", 12.0));
    g.set_fs_sm(len(t, "--fs-sm", 13.0));
    g.set_fs_md(len(t, "--fs-md", 14.0));
    g.set_fs_xl(len(t, "--fs-xl", 20.0));
    let glass_on = t.attr("glass") == Some("on");
    let fade = fade_ms(
        ch.layout == "vortex" && glass_on && !switched && !INSTANT.with(|i| i.get()),
        mo.d2,
        t.attr("lite") == Some("on"),
        ui["motion_mode"] == "motionless",
    );
    sync_wallpaper(win, ui, (w, h), fade);
    g.set_glass_on(glass_on);
    let has_picture = STATE.with(|s| s.borrow().wallpaper.is_some());
    // backdrop.css draws the three accent glows behind every solid look too (not AMOLED or high contrast): the default layout shows them
    let glow = ch.layout == "vortex"
        && !matches!(crate::colorcore::theme_of(ui), "amoled" | "high-contrast");
    let backdrop_on = glass_on || has_picture || glow;
    g.set_backdrop_on(backdrop_on);
    if glass_on {
        g.set_glass_tint(color(
            t,
            "--glass-fill-1",
            slint::Color::from_argb_u8(180, 12, 21, 27),
        ));
        g.set_glass_edge(color(
            t,
            "--glass-border",
            slint::Color::from_argb_u8(26, 255, 255, 255),
        ));
        g.set_sheen(color(
            t,
            "--glass-sheen",
            slint::Color::from_argb_u8(18, 255, 255, 255),
        ));
    }
    if backdrop_on {
        if let Some((backdrop, glass, scale)) = textures(w, h, ui) {
            g.set_tex_scale(scale);
            g.set_backdrop(backdrop);
            g.set_glass(if glass_on { glass } else { Image::default() });
        }
    } else {
        // free both buffers: a solid look with no picture costs nothing
        g.set_backdrop(Image::default());
        g.set_glass(Image::default());
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.tex = None;
            s.tex_key.clear();
        });
    }
    let allowed = glass::Sheen::allowed(
        glass_on,
        t.attr("transparency") == Some("reduced"),
        t.attr("lite") == Some("on"),
        t.attr("motion") == Some("reduced"),
        false,
    );
    g.set_sheen_on(allowed);
}

/// Navigation from a rail or tab click: `route id` -> the route's path.
pub fn install(win: &AppWindow, go: impl Fn(String) + 'static) {
    let go = std::rc::Rc::new(go);
    let rail_go = go.clone();
    win.global::<crate::shell::ui::XM>()
        .on_rail(move |a| match a.as_str() {
            "back" => {
                if let Some(h) = history_target(-1) {
                    rail_go(h);
                }
            }
            "add" => crate::pages_u5::bar_act("new-instance"),
            a => {
                if let Some(h) = crate::layout_xmcl::href(a) {
                    rail_go(h);
                }
            }
        });
    win.global::<crate::shell::ui::XM>()
        .on_bar(|id| crate::pages_u5::bar_act(id.as_str()));
    win.global::<LayoutTheme>().on_preset_menu(|x, y, w, h| {
        crate::pages_u5::with_ctl(|c| c.preset_menu((x, y, w, h)));
    });
    win.global::<LayoutTheme>().on_navigate(move |id| {
        let href = if id == "skins" {
            crate::layout_pages::skins_href(
                STATE.with(|s| s.borrow().active_profile.clone()).as_deref(),
            )
        } else {
            layouts::href_for_in(&STATE.with(|s| s.borrow().layout.clone()), &id)
        };
        go(href)
    });
}

/// A click on a header arrow.
pub fn install_history(win: &AppWindow, go: impl Fn(String) + 'static) {
    let go = std::rc::Rc::new(go);
    let back = go.clone();
    win.global::<crate::shell::ui::Skin>()
        .on_modal_close(move || back(behind()));
    win.global::<LayoutTheme>().on_history_step(move |step| {
        if let Some(h) = history_target(step) {
            go(h);
        }
    });
}

/// A click on one of Crit's rail instances: it becomes the current one (`then` repaints and tells Home).
pub fn install_pick(win: &AppWindow, then: impl Fn(String) + 'static) {
    win.global::<LayoutTheme>().on_pick_instance(move |id| {
        set_pick(&id);
        then(id.to_string());
    });
}

// ---- headless rendering (golden screenshots) -------------------------------------------------------------------------

mod headless {
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, WindowAdapter};
    use std::rc::Rc;

    thread_local! {
        pub static WINDOW: Rc<MinimalSoftwareWindow> = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        static START: std::time::Instant = std::time::Instant::now();
        /// `Some` once a test froze the clock: animations and timers then see only what `Headless::advance` adds.
        pub static CLOCK: std::cell::Cell<Option<std::time::Duration>> = const { std::cell::Cell::new(None) };
    }

    pub fn now() -> std::time::Duration {
        CLOCK
            .with(|c| c.get())
            .unwrap_or_else(|| START.with(|s| s.elapsed()))
    }

    pub struct P;
    impl Platform for P {
        fn duration_since_start(&self) -> std::time::Duration {
            now()
        }
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(WINDOW.with(|w| w.clone()))
        }
    }
}

/// A window with no display, kept alive so layouts and themes can be switched on it live (golden tests, RSS runs).
/// One thread for the life of the process (a Slint rule), in a process with no window-system backend.
pub struct Headless {
    win: AppWindow,
    /// logical size
    w: u32,
    h: u32,
    scale: f32,
    /// One buffer for every frame, like the real window's: after the first frame only the dirty regions are drawn, so a
    /// stale repaint (a widget that does not invalidate itself) shows up as a difference from `show_full`.
    buf: std::cell::RefCell<Vec<slint::platform::software_renderer::PremultipliedRgbaColor>>,
    full: std::cell::Cell<bool>,
}

impl Headless {
    pub fn new(w: u32, h: u32) -> Result<Self, String> {
        // Slint keeps the platform per thread, so each test thread must set its own
        thread_local! { static SET: std::sync::Once = const { std::sync::Once::new() }; }
        SET.with(|s| {
            s.call_once(|| {
                let _ = slint::platform::set_platform(Box::new(headless::P));
            })
        });
        INSTANT.with(|i| i.set(true));
        headless::CLOCK.with(|c| c.set(None));
        let win = AppWindow::new().map_err(|e| e.to_string())?;
        win.window().set_size(slint::PhysicalSize::new(w, h));
        Ok(Headless {
            win,
            w,
            h,
            scale: 1.0,
            buf: Default::default(),
            full: Default::default(),
        })
    }

    /// Another logical window size and display scale (tests/layout.rs); the next `show` lays out at them.
    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        use slint::platform::WindowEvent::ScaleFactorChanged;
        (self.w, self.h, self.scale) = (w, h, scale);
        self.win.window().dispatch_event(ScaleFactorChanged {
            scale_factor: scale,
        });
    }

    /// Like `show`, but the whole window is drawn (a size change invalidates everything): the reference for what the
    /// partial redraw of `show` must equal.
    pub fn show_full(&self, ui: &Value, route: &str) -> Pixels {
        self.full.set(true);
        let p = self.show(ui, route);
        self.full.set(false);
        p
    }

    /// Switch to `ui` (the look, the layout, the rail) on the route and draw it.
    pub fn show(&self, ui: &Value, route: &str) -> Pixels {
        let mut t = Theme::new();
        t.apply(ui);
        self.win.show().expect("show");
        crate::shell::paint(&self.win, &t);
        set_route(
            route,
            &crate::routes::by_id(route)
                .map(|r| r.label())
                .unwrap_or_default(),
        );
        paint_chrome_sized(&self.win, &t, ui, self.w as usize, self.h as usize);
        self.frame()
    }

    /// Draw what is due now, without writing anything: a frame in the middle of an animation `show` started.
    pub fn frame(&self) -> Pixels {
        use slint::platform::software_renderer::PremultipliedRgbaColor;
        let phys = |v: u32| (v as f32 * self.scale).round() as u32;
        let (pw, ph) = (phys(self.w), phys(self.h));
        let (w, h) = (pw as usize, ph as usize);
        let mut buf = self.buf.borrow_mut();
        buf.resize(w * h, PremultipliedRgbaColor::default());
        headless::WINDOW.with(|mw| {
            if self.full.get() {
                mw.set_size(slint::PhysicalSize::new(pw + 1, ph));
            }
            mw.set_size(slint::PhysicalSize::new(pw, ph));
            slint::platform::update_timers_and_animations();
            mw.request_redraw();
            let drew = mw.draw_if_needed(|r| {
                r.render(&mut buf, w);
            });
            tracing::debug!("headless draw: {drew}");
        });
        let mut out = Pixels::new(w, h);
        for (i, p) in buf.iter().enumerate() {
            out.data[i * 4] = p.red;
            out.data[i * 4 + 1] = p.green;
            out.data[i * 4 + 2] = p.blue;
        }
        out
    }

    /// Stop the animation clock: from here only `advance` moves it, so a frame in the middle of an animation is the same
    /// on any machine (real sleeps make a slow debug render skip past the middle).
    pub fn freeze(&self) {
        headless::CLOCK.with(|c| c.set(Some(headless::now())));
    }

    /// Move a frozen clock on; the next `frame` runs the animations and timers due by then.
    pub fn advance(&self, ms: u64) {
        headless::CLOCK.with(|c| {
            if let Some(t) = c.get() {
                c.set(Some(t + std::time::Duration::from_millis(ms)));
            }
        });
    }

    pub fn window(&self) -> &AppWindow {
        &self.win
    }
}

/// One shot: a fresh window rendered once.
pub fn render_headless(ui: &Value, w: u32, h: u32, route: &str) -> Result<Pixels, String> {
    Ok(Headless::new(w, h)?.show(ui, route))
}

/// The layout's page-body measures (`skin::skin`) into the `Skin` global. Crit's and Leather's Home is edge to edge (the
/// artwork runs under the bar), so on Home they have no padding and no column.
fn paint_skin(
    win: &AppWindow,
    t: &Theme,
    ui: &Value,
    layout: &str,
    route: &str,
    win_size: (f32, f32),
) {
    let k = crate::skin::skin(layout, t);
    let edge = (matches!(layout, "critlayout" | "leatherlayout") && route == "home")
        || (layout == "leatherlayout" && route == "accounts");
    let g = win.global::<crate::shell::ui::Skin>();
    let modal = crate::layout_pages::modal_spec(layout, route).filter(|m| m.size != "leather");
    if route != "instance" {
        crate::layout_leather::set_addons_view(false);
    }
    win.global::<crate::shell::ui::LeatherData>()
        .set_addons_view(
            matches!(layout, "leatherlayout" | "critlayout")
                && crate::layout_leather::addons_view(route),
        );
    g.set_modal(modal.is_some());
    g.set_modal_wide(modal.as_ref().is_some_and(|m| m.size == "wide"));
    g.set_modal_full(modal.as_ref().is_some_and(|m| m.size == "host"));
    g.set_modal_prism(modal.as_ref().is_some_and(|m| m.size == "pdialog"));
    if let Some(m) = &modal {
        let (mw, mh): (f32, f32) = if m.size == "wide" {
            (1240.0f32.max(win_size.0 - 48.0), win_size.1 - 48.0)
        } else if m.size == "host" {
            (win_size.0, win_size.1)
        } else if m.size == "pdialog" {
            (636.0, 690.0)
        } else if m.size == "settings" {
            (880.0, 640.0)
        } else {
            (700.0, 560.0)
        };
        g.set_modal_w(mw.min(win_size.0 - if m.size == "wide" { 48.0 } else { 32.0 }));
        g.set_modal_h(if m.size == "wide" {
            mh
        } else if m.size == "pdialog" {
            // the area under the toolbar and above the news and status bars, with a margin
            mh.min(win_size.1 - 130.0)
        } else {
            mh.min(win_size.1 - 64.0)
        });
        g.set_modal_title(crate::i18n::t(m.title_key).into());
        g.set_modal_sub(m.sub_key.map(crate::i18n::t).unwrap_or_default().into());
        // Prism's Settings, Accounts and Edit Instance windows have their own Close buttons: no Close in the strip
        let own = k.prism && matches!(route, "instance");
        g.set_modal_close_label(if own {
            "".into()
        } else {
            crate::i18n::t("common.close").into()
        });
    }
    if k.prism {
        // Prism's toolbar (or menu bar) and news bar; rebuilt only when this look is on
        let st = crate::layout_pages::prism::state(ui);
        let buttons = if st["menubar"].as_bool().unwrap_or(false) {
            crate::prism_bars::menubar()
        } else {
            crate::prism_bars::toolbar()
        };
        let b = win.global::<crate::shell::ui::Bodies>();
        b.set_bar_items(ModelRc::new(VecModel::from(
            buttons
                .into_iter()
                .map(|x| crate::shell::ui::BItem {
                    id: x.id.into(),
                    label: x.label.into(),
                    icon: x.icon.into(),
                    menu: x.menu,
                })
                .collect::<Vec<_>>(),
        )));
        b.set_news_line(crate::prism_bars::news_line(&win.get_version()).into());
        let pd = win.global::<crate::shell::ui::PrismData>();
        pd.set_win_close(crate::i18n::t("common.close").into());
        pd.set_ok_label(crate::i18n::t("prismlayout.ok").into());
        pd.set_cancel_label(crate::i18n::t("common.cancel").into());
        pd.set_help_label(crate::i18n::t("prismlayout.help").into());
        let sd = win.global::<crate::shell::ui::SData>();
        let pl: Vec<slint::SharedString> = [
            "add_microsoft",
            "add_offline",
            "refresh",
            "remove",
            "set_default",
            "no_default",
            "manage_skins",
            "move_up",
            "move_down",
            "add_elyby",
            "sign_in_again",
            "sign_out",
            "col_default",
            "col_username",
            "col_type",
            "col_status",
            "status_ready",
            "status_expired",
            "status_offline",
            "no_accounts",
            "offline_title",
            "offline_text",
            "ok",
        ]
        .iter()
        .map(|k| crate::i18n::t(&format!("prismlayout.{k}")).into())
        .chain([
            crate::i18n::t("common.cancel").into(),
            crate::i18n::t("prismlayout.accounts_note").into(),
        ])
        .collect();
        sd.set_pl(ModelRc::new(VecModel::from(pl)));
        if route == "accounts" {
            // the Accounts route is outside the Settings page (SData is not filled there): its page list and title
            sd.set_nav(ModelRc::new(VecModel::from(crate::pages_u7::prism_nav(
                "accounts",
                &crate::u7::sections::groups(),
            ))));
            sd.set_nav_label(crate::i18n::t("settings.sections").into());
            sd.set_title(crate::i18n::t("routes.accounts").into());
        }
        b.set_news_more(crate::i18n::t("prismlayout.more_news").into());
    }
    g.set_win_h(win_size.1);
    g.set_look(k.look.into());
    g.set_page_pad(
        if edge || modal.as_ref().is_some_and(|m| m.size == "pdialog") {
            0.0
        } else if modal.as_ref().is_some_and(|m| m.size != "host") {
            20.0
        } else {
            k.page_pad as f32
        },
    );
    g.set_col_max(if edge || modal.is_some() {
        0.0
    } else {
        k.col_max as f32
    });
    g.set_centred(k.centred);
    g.set_card_r(k.card_r as f32);
    g.set_btn_r(k.btn_r as f32);
    g.set_rule(color(
        t,
        k.rule,
        color(t, "--border", slint::Color::from_rgb_u8(0, 0, 0)),
    ));
    g.set_prism(k.prism);
    g.set_crit(k.crit);
    g.set_xmcl(k.xmcl);
    g.set_leather(k.look == "leatherlayout");
    crate::layout_leather::paint(win, k.look == "leatherlayout", k.look == "critlayout");
    crate::skin::set_prism_on(k.look == "prismlayout");
    // Prism draws square, XMCL (Vuetify) rounder than the theme: every shared card, field and chip reads these three
    let th = win.global::<crate::shell::ui::Theme>();
    let (r, sm, lg) = if k.prism {
        (0.0, 0.0, 0.0)
    } else if k.xmcl {
        (14.0, 10.0, 24.0)
    } else {
        (
            len(t, "--radius", 12.0),
            len(t, "--radius-sm", 8.0),
            len(t, "--radius-lg", 16.0),
        )
    };
    th.set_radius(r);
    th.set_radius_sm(sm);
    th.set_radius_lg(lg);
    g.set_tile_w(k.tile_w as f32);
    g.set_tile_h(k.tile_h as f32);
    g.set_tile_gap(k.tile_gap as f32);
    g.set_group_h(k.group_h as f32);
    g.set_side_w(k.side_w as f32);
    g.set_row_h(k.row_h as f32);
}

#[cfg(test)]
mod landing_tests {
    #[test]
    fn content_links_open_the_instance_page() {
        let f = super::unified_landing;
        assert_eq!(f("#/horizon?instance=a1"), "#/instance?id=a1&tab=mods");
        assert_eq!(f("#/packs?id=a1"), "#/instance?id=a1&tab=resourcepacks");
        assert_eq!(
            f("#/packs?id=a1&tab=shader"),
            "#/instance?id=a1&tab=shaderpacks"
        );
        assert_eq!(f("#/horizon"), "#/horizon");
        assert_eq!(f("#/horizon?tab=server"), "#/horizon?tab=server");
    }
}

#[cfg(test)]
mod fade_tests {
    use super::fade_ms;

    #[test]
    fn a_picture_change_fades_only_on_glass_with_full_motion() {
        assert_eq!(fade_ms(true, 150.0, false, false), Some(200));
        assert_eq!(fade_ms(false, 150.0, false, false), None);
        assert_eq!(fade_ms(true, 0.0, false, false), None);
        assert_eq!(fade_ms(true, 150.0, true, false), None);
        assert_eq!(fade_ms(true, 150.0, false, true), None);
    }
}
