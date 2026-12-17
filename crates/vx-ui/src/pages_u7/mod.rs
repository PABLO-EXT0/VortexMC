//! U7 glue: Settings, Security, Design and Theme Lab on the Slint window. All decisions (rows, enable rules, calls,
//! wording) come from `crate::u7`; this module owns the UI-thread state, runs the `Act`s the models answer with, loads each
//! subpage's data on worker threads and writes `SData`. It lives on U5's controller (`Ctl`): same dialog, toast and
//! bridge plumbing, one extra field (`u7`).

use crate::pages_u5::{act, model, now_s, offset, ss, with_ctl, Ctl, FieldEv};
use crate::shell::ui::{IData, IField, IGroup, SData, SHit, SNav, TabInfo};
use crate::theme_editor::ThemeEditor;
use crate::u7::{
    self, design, lab, sections, security, settings, updates, Act, Call, Done, Ev, Fld,
};
use serde_json::{json, Map, Value};
use slint::{Color, ComponentHandle, Model, ModelRc};

/// The four scene thumbnails of the Vortex Wallpapers card, cut to its 16:9 tile and rounded in their own alpha: the
/// software renderer rounds no Image, so the corners must be transparent in the picture. Built once per UI thread.
fn scene_thumbs() -> ModelRc<slint::Image> {
    thread_local! {
        static THUMBS: ModelRc<slint::Image> = model(vec![
            thumb(include_bytes!("../../assets/scenes/01-thumb.jpg")),
            thumb(include_bytes!("../../assets/scenes/02-thumb.jpg")),
            thumb(include_bytes!("../../assets/scenes/03-thumb.jpg")),
            thumb(include_bytes!("../../assets/scenes/04-thumb.jpg")),
        ]);
    }
    THUMBS.with(Clone::clone)
}

fn thumb(bytes: &[u8]) -> slint::Image {
    // the tile's Theme.radius (12 px) at a ~200 px tile, in the 288 px source
    const RADIUS: f32 = 17.0;
    let Ok(src) = image::load_from_memory(bytes) else {
        return slint::Image::default();
    };
    let src = src.to_rgba8();
    let (w, h) = (src.width(), src.width() * 9 / 16);
    let mut img = image::imageops::crop_imm(&src, 0, (src.height() - h) / 2, w, h).to_image();
    for (x, y, p) in img.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let dx = (RADIUS - fx).max(fx - (w as f32 - RADIUS)).max(0.0);
        let dy = (RADIUS - fy).max(fy - (h as f32 - RADIUS)).max(0.0);
        if dx > 0.0 && dy > 0.0 {
            let cover = (RADIUS - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            p.0[3] = (255.0 * cover) as u8;
        }
    }
    crate::ui_u4::rgba_image(img.as_raw(), w as usize, h as usize)
}

/// The rows the Vortex Wallpapers card shows instead of the list (see `render_u7`).
const WALL_ROWS: [&str; 6] = [
    "wallpaper",
    "wallpaper-daily",
    "wallpaper-next",
    "wallpaper-off",
    "bg-file",
    "bg-custom",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    Settings,
    Security,
    Design,
    Themelab,
}

pub(crate) struct Page {
    pub kind: Kind,
    pub section: &'static str,
    /// Prism's page tabs (Java: general | installs; Minecraft: general): the one on show, "" for the page's first.
    pub ptab: &'static str,
    pub env: settings::Env,
    pub sec: security::State,
    pub look: design::Look,
    pub lab: lab::Lab,
    /// The rows on screen (events name a row by key and index; this resolves the id behind the index).
    pub flds: Vec<Fld>,
    pub head: Vec<Fld>,
    pub hits: Vec<sections::Hit>,
    pub search: String,
    pub editor: Option<ThemeEditor>,
    pub subs: Vec<vx_core::events::Subscription>,
    pub dirty: bool,
    pub java_done: usize,
    pub editor_rows: Vec<Fld>,
}

fn tok(c: &Ctl) -> impl Fn(&str) -> String + '_ {
    move |name: &str| {
        c.core
            .theme
            .lock()
            .unwrap()
            .text(name)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "-".into())
    }
}

/// XMCL draws a green glyph before every Settings row's title: by what the row is about (key or label), the gear otherwise.
fn xmcl_icon(f: &Fld) -> String {
    let k = format!("{} {}", f.key, f.label).to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| k.contains(x));
    match f.kind {
        "switch" | "select" | "text" | "number" | "slider" | "choice" | "radio" => {}
        _ => return String::new(),
    }
    if has(&["language", "locale"]) {
        "globe"
    } else if has(&["folder", "directory", "path", "storage", "location"]) {
        "folder"
    } else if has(&["memory", "java", "gpu", "ram", "cpu", "thread"]) {
        "cpu"
    } else if has(&[
        "theme", "color", "colour", "font", "look", "accent", "contrast",
    ]) {
        "palette"
    } else if has(&["download", "mirror", "bandwidth"]) {
        "download"
    } else if has(&["notif", "sound", "toast"]) {
        "bell"
    } else if has(&["update", "refresh", "sync"]) {
        "refresh-cw"
    } else if has(&["screen", "window", "display", "tray", "motion", "zoom"]) {
        "monitor"
    } else if has(&["cache", "backup", "disk"]) {
        "hard-drive"
    } else {
        "settings"
    }
    .into()
}

pub(crate) fn to_ifield(f: &Fld) -> IField {
    let colors: Vec<Color> = f.swatch.iter().map(|h| hex_color(h)).collect();
    IField {
        key: ss(&f.key),
        kind: ss(f.kind),
        label: ss(&f.label),
        hint: ss(&f.hint),
        text: ss(&f.text),
        placeholder: ss(&f.placeholder),
        on: f.on,
        value: f.value,
        options: model(f.options.iter().map(|o| ss(o)).collect()),
        current: f.current,
        enabled: f.enabled,
        error: ss(&f.error),
        danger: f.danger,
        primary: f.primary,
        icon: ss(&if f.icon.is_empty() && crate::layout_xmcl::on() {
            xmcl_icon(f)
        } else {
            f.icon.clone()
        }),
        swatch: model(colors),
        flags: model(f.flags.clone()),
        icons: model(f.icons.iter().map(|i| ss(i)).collect()),
        keys: model(f.ids.iter().map(|i| ss(i)).collect()),
        variants: model(f.descs.iter().map(|i| ss(i)).collect()),
    }
}

/// The rows cut into cards: a `head` row opens a card, the rows before the first one share an untitled card.
fn cards(rows: &[Fld]) -> Vec<IGroup> {
    let mut out: Vec<(String, Vec<IField>)> = vec![];
    let mut prev_button = false;
    for f in rows {
        if f.kind == "head" {
            out.push((f.label.clone(), vec![]));
            prev_button = false;
        } else {
            if out.is_empty() {
                out.push((String::new(), vec![]));
            }
            let list = &mut out.last_mut().unwrap().1;
            if f.kind == "token" && f.hint.is_empty() && !f.key.starts_with("lab-") {
                // the Design gallery shows its colours as tiles, four to a row
                let ratio = f.text.split('\u{b7}').nth(1).unwrap_or("").trim();
                let last_is_tiles = list.last().is_some_and(|l| l.kind.as_str() == "tiles");
                let mut row = if last_is_tiles {
                    list.pop().unwrap()
                } else {
                    IField {
                        kind: ss("tiles"),
                        key: ss(&f.key),
                        enabled: true,
                        ..Default::default()
                    }
                };
                row.options = push_to(row.options.clone(), ss(&f.label));
                row.variants = push_to(row.variants.clone(), ss(ratio));
                let c = f
                    .swatch
                    .first()
                    .map_or(slint::Color::from_argb_u8(0, 0, 0, 0), |h| hex_color(h));
                row.swatch = push_to(row.swatch.clone(), c);
                list.push(row);
                prev_button = false;
                continue;
            }
            if f.kind == "button" {
                // buttons that follow one another share a row (the JS puts them in one `.row`)
                let variant = if f.danger {
                    "danger-quiet"
                } else if f.primary {
                    "primary"
                } else {
                    "secondary"
                };
                if prev_button {
                    let last = list.pop().unwrap();
                    list.push(add_button(last, f, variant));
                } else {
                    let row = IField {
                        kind: ss("buttons"),
                        key: ss(&f.key),
                        enabled: true,
                        ..Default::default()
                    };
                    list.push(add_button(row, f, variant));
                }
                prev_button = true;
            } else {
                list.push(to_ifield(f));
                prev_button = false;
            }
        }
    }
    out.into_iter()
        .filter(|(t, f)| !f.is_empty() || t.is_empty()) // a title with nothing under it (a card whose rows moved elsewhere) is dropped
        .map(|(t, f)| IGroup {
            title: ss(&t),
            fields: model(f),
        })
        .collect()
}

/// Redraw the sheet's cards. With the same cards in the same order their rows are updated in place, so a search box
/// among them keeps the focus (`put_fields`).
fn put_groups(old: ModelRc<IGroup>, new: Vec<IGroup>) -> ModelRc<IGroup> {
    use slint::Model;
    let same_cards =
        old.row_count() == new.len() && old.iter().zip(&new).all(|(a, b)| a.title == b.title);
    if !same_cards {
        return model(new);
    }
    for (i, mut g) in new.into_iter().enumerate() {
        let Some(had) = old.row_data(i) else { continue };
        let rows = g.fields.iter().collect();
        g.fields = crate::pages_u5::dialogs::put_fields(had.fields.clone(), rows);
        if g.fields != had.fields {
            old.set_row_data(i, g);
        }
    }
    old
}

/// Prism's page list, then VortexMC's sections under their own heading.
pub(crate) fn prism_nav(cur: &str, groups: &[sections::Group]) -> Vec<SNav> {
    let mut nav: Vec<SNav> = u7::prismset::PAGES
        .iter()
        .map(|(id, label, icon)| SNav {
            id: ss(id),
            label: ss(&u7::tr(label)),
            icon: ss(icon),
            group: ss(""),
            on: *id == cur,
        })
        .collect();
    let heading = u7::tr("prismlayout.vortex_group");
    // a VortexMC section named like a Prism page says whose it is
    let prism_names: Vec<String> = nav.iter().map(|n| n.label.to_string()).collect();
    let mut first = true;
    for d in groups.iter().flat_map(|g| g.items.iter()) {
        if u7::prismset::VORTEX.contains(&d.id) {
            let label = if prism_names.contains(&d.label) {
                u7::tw("prismlayout.vortex_named", &[("name", &d.label)])
            } else {
                d.label.clone()
            };
            nav.push(SNav {
                id: ss(d.id),
                label: ss(&label),
                icon: ss(d.icon),
                group: ss(if first { heading.as_str() } else { "" }),
                on: d.id == cur,
            });
            first = false;
        }
    }
    nav
}

fn push_to<T: Clone + 'static>(m: slint::ModelRc<T>, v: T) -> slint::ModelRc<T> {
    let mut all: Vec<T> = m.iter().collect();
    all.push(v);
    model(all)
}

/// One more button on a `buttons` row.
fn add_button(mut row: IField, f: &Fld, variant: &str) -> IField {
    row.options = push_to(row.options.clone(), ss(&f.label));
    row.keys = push_to(row.keys.clone(), ss(&f.key));
    row.icons = push_to(row.icons.clone(), ss(&f.icon));
    row.variants = push_to(row.variants.clone(), ss(variant));
    row.flags = push_to(row.flags.clone(), f.enabled);
    row
}

pub(crate) fn hex_color(h: &str) -> Color {
    let h = h.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0x808080);
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// What a slint event means for a row: the id behind a chosen index, the real value behind a slider fraction.
fn to_ev(f: &Fld, ev: &FieldEv) -> Option<Ev> {
    Some(match ev {
        FieldEv::Toggle(on) => Ev::Toggle(*on),
        FieldEv::Commit(v) => Ev::Text(v.clone()),
        FieldEv::Edit(v) => {
            if matches!(f.key.as_str(), "audit-search" | "te-name") {
                Ev::Text(v.clone())
            } else {
                return None;
            }
        }
        FieldEv::Press => Ev::Press,
        FieldEv::Slide(frac) => Ev::Slide(f.slide_value(*frac)),
        FieldEv::Choose(i) => {
            let i = usize::try_from(*i).ok()?;
            let id = if f.kind == "swatches" {
                f.options.get(i)?
            } else {
                f.ids.get(i)?
            };
            Ev::Choose(id.clone())
        }
    })
}

fn seed() -> u64 {
    (now_s() * 1000.0) as u64
}

impl Ctl {
    fn pg(&mut self) -> Option<&mut Page> {
        self.u7.as_mut()
    }

    fn base_env(&self) -> settings::Env {
        let st = self.core.store.get();
        settings::Env {
            ui: st.ui().clone(),
            config: st.config.clone().unwrap_or(json!({})),
            info: st.info.clone().unwrap_or(json!({})),
            now: now_s() as i64,
            offset: offset(),
            instances: crate::shell_layout::instances(),
            pick: crate::shell_layout::pick(),
            system_mb: vx_core::osutil::total_memory_mb().unwrap_or(0),
            ..Default::default()
        }
    }

    /// Refresh what the sheets read from the config after a change.
    fn sync_env(&mut self) {
        let base = self.base_env();
        if let Some(p) = self.pg() {
            p.env.ui = base.ui;
            p.env.config = base.config;
            p.env.info = base.info;
            p.env.now = base.now;
            p.env.offset = base.offset;
            p.env.instances = base.instances;
            p.env.pick = base.pick;
            p.env.system_mb = base.system_mb;
        }
    }

    pub fn u7_unmount(&mut self) {
        let Some(p) = self.u7.take() else { return };
        for s in p.subs {
            s.unsubscribe();
        }
        if p.dirty {
            let ui = self.core.store.get().ui().clone();
            self.repaint(&ui);
        }
        if let Some(w) = self.ui() {
            let d = w.global::<SData>();
            d.set_fields(model(vec![]));
            d.set_head_fields(model(vec![]));
            // nothing of a closed page stays held: rows, cards and the token swatches go with it
            d.set_groups(model(vec![]));
            d.set_groups_l(model(vec![]));
            d.set_groups_r(model(vec![]));
            d.set_groups_b(model(vec![]));
            // Prism's Accounts page is the only page that follows Settings in the same dialog: it keeps the page list
            let prism = w.global::<crate::shell::ui::Skin>().get_prism();
            d.set_nav(model(if prism {
                prism_nav("accounts", &sections::groups())
            } else {
                vec![]
            }));
            if prism {
                d.set_title(ss(&u7::tr("routes.accounts")));
            }
            d.set_hits(model(vec![]));
        }
    }

    pub fn mount_u7(&mut self, route: &str, query: &std::collections::BTreeMap<String, String>) {
        let kind = match route {
            "settings" => Kind::Settings,
            "security" => Kind::Security,
            "design" => Kind::Design,
            _ => Kind::Themelab,
        };
        let st = self.core.store.get();
        let ui = st.ui().clone();
        let section = match kind {
            Kind::Settings
                if self
                    .ui()
                    .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_prism())
                    && !query.contains_key("focus")
                    && query.get("section").is_none_or(|v| {
                        u7::prismset::pick(v).is_some() || sections::ids().contains(&v.as_str())
                    }) =>
            {
                let want = query
                    .get("section")
                    .map(String::as_str)
                    .unwrap_or("p-general");
                u7::prismset::pick(want)
                    .or_else(|| sections::ids().into_iter().find(|i| *i == want))
                    .unwrap_or("p-general")
            }
            Kind::Settings => {
                // Crit opens on General (the launcher section), not on the first section of the shared list
                let crit = self
                    .ui()
                    .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_crit());
                let sec = query.get("section").map(String::as_str);
                sections::pick(
                    query.get("focus").map(String::as_str),
                    if crit && sec.is_none() {
                        Some("launcher")
                    } else {
                        sec
                    },
                )
            }
            Kind::Design => design::pick(query.get("tab").map(String::as_str)),
            _ => "",
        };
        let env = self.base_env();
        self.u7 = Some(Page {
            kind,
            section,
            env,
            sec: Default::default(),
            look: design::Look {
                theme: s_of(&ui, "theme"),
                compact: ui["nav_compact"].as_bool().unwrap_or(false),
                surface: if s_of(&ui, "surface_style").is_empty() {
                    "auto".into()
                } else {
                    s_of(&ui, "surface_style")
                },
            },
            lab: Default::default(),
            flds: vec![],
            head: vec![],
            hits: vec![],
            search: String::new(),
            editor: None,
            subs: vec![],
            dirty: false,
            java_done: 0,
            editor_rows: vec![],
            ptab: "",
        });
        if let Some(w) = self.ui() {
            w.global::<IData>().set_page(ss(route));
        }
        self.u7_subscribe();
        match kind {
            Kind::Settings => {
                self.load_integrations();
                self.load_section(section);
            }
            Kind::Security => self.load_security(),
            _ => {}
        }
        self.render_u7();
    }

    fn u7_subscribe(&mut self) {
        let mut subs = vec![];
        let ev = |name: &'static str,
                  subs: &mut Vec<vx_core::events::Subscription>,
                  bridge: &crate::bridge::Bridge| {
            subs.push(bridge.on(name, move |d| {
                let d = d.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctl(|c| c.u7_event(name, d));
                });
            }));
        };
        for name in [
            "update",
            "update_result",
            "presence",
            "trash",
            "world_trash",
            "accounts",
        ] {
            ev(name, &mut subs, &self.core.bridge);
        }
        if let Some(p) = self.pg() {
            p.subs = subs;
        }
    }

    fn u7_event(&mut self, name: &str, d: Value) {
        let Some(p) = self.pg() else { return };
        match name {
            "update" => p.env.update.status = Some(d),
            "update_result" => p.env.update.outcome = Some(d),
            "presence" => {
                if let Some(i) = p.env.integ.as_mut() {
                    i["discord"] = d;
                }
            }
            "trash" => p.env.trash = Some(d),
            "world_trash" => p.env.wtrash = Some(d),
            "accounts" => {
                if p.kind == Kind::Security {
                    self.load_security();
                }
                return;
            }
            _ => {}
        }
        self.render_u7();
    }

    // ---- loading ----

    pub(crate) fn refresh_settings_data(&mut self) {
        if let Some(section) = self.pg().map(|p| p.section) {
            self.load_integrations();
            self.load_section(section);
        }
    }

    fn load_integrations(&mut self) {
        for call in settings::page_calls() {
            self.load_one(call);
        }
    }

    pub fn load_section(&mut self, id: &str) {
        for call in settings::load_calls(id) {
            if call.name == "get_storage_usage" {
                self.load_usage();
            } else {
                self.load_one(call);
            }
        }
    }

    /// Run one of the page's load calls and put its answer where the sheet reads it.
    fn load_one(&mut self, call: Call) {
        let name = call.name;
        self.run(call, move |c, r| {
            c.loaded(name, r);
            c.render_u7();
        });
    }

    fn loaded(&mut self, name: &str, r: Result<Value, crate::bridge::ApiError>) {
        if let (Err(e), "get_integrations") = (&r, name) {
            self.toast_error(&e.message);
        }
        let Some(p) = self.pg() else { return };
        let fail = |e: crate::bridge::ApiError| e.message;
        match name {
            "get_integrations" => match r {
                Ok(i) => {
                    p.env.update.status = Some(i["update"].clone());
                    p.env.integ = Some(i);
                }
                Err(_) => {
                    p.env.integ.get_or_insert(json!({"tray": {"supported": false, "active": false}, "discord": {"configured": false, "state": "off", "message": ""}}));
                }
            },
            "get_cursor_support" => {
                p.env.cursor_supported = r
                    .map(|v| v["supported"].as_bool().unwrap_or(false))
                    .unwrap_or(false)
            }
            "list_java" => {
                p.env.java = Some(
                    r.map(|v| v.as_array().cloned().unwrap_or_default())
                        .map_err(fail),
                )
            }
            "list_trash" => {
                if let Ok(v) = r {
                    p.env.trash = Some(v["stats"].clone());
                }
            }
            "list_world_trash" => {
                if let Ok(v) = r {
                    p.env.wtrash = Some(v["stats"].clone());
                }
            }
            "get_paths" => p.env.paths = Some(r.map_err(fail)),
            "get_data_folder" => p.env.folder = Some(r.map_err(fail)),
            _ => {}
        }
    }

    fn load_usage(&mut self) {
        if let Some(p) = self.pg() {
            p.env.usage = None;
            p.env.usage_busy = true;
        }
        self.render_u7();
        self.run(u7_call("get_storage_usage", vec![]), |c, r| {
            if let Some(p) = c.pg() {
                p.env.usage = Some(r.map_err(|e| e.message));
                p.env.usage_busy = false;
            }
            c.render_u7();
        });
    }

    fn load_security(&mut self) {
        self.run(security::status_call(), |c, r| {
            if let Some(p) = c.pg() {
                p.sec.status = Some(r.map_err(|e| e.message));
            }
            c.render_u7();
        });
        self.run(security::audit_call(), |c, r| {
            if let Some(p) = c.pg() {
                p.sec.audit = Some(
                    r.map(|v| v.as_array().cloned().unwrap_or_default())
                        .map_err(|e| e.message),
                );
            }
            c.render_u7();
        });
    }

    fn reload_page(&mut self) {
        let Some(p) = self.pg() else { return };
        let (kind, section) = (p.kind, p.section);
        match kind {
            Kind::Security => self.load_security(),
            Kind::Settings => {
                if section == "storage" {
                    self.load_usage();
                }
                self.load_section(section);
                self.load_integrations();
            }
            _ => {}
        }
    }

    // ---- drawing ----

    /// Tasks changed (an install, Java): the progress line and the Java list follow.
    pub fn u7_redraw(&mut self) {
        let tasks = self.core.store.get().tasks.clone();
        let done = tasks
            .values()
            .filter(|t| {
                t["name"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("Installing Java"))
                    && t["finished"].as_bool().unwrap_or(false)
            })
            .count();
        let progress = tasks
            .values()
            .find(|t| t["name"] == updates::TASK_NAME && !t["finished"].as_bool().unwrap_or(false))
            .map(|t| t["progress"].as_f64());
        let mut reload_java = false;
        if let Some(p) = self.pg() {
            if p.env.update.progress.is_some() || progress.is_some() {
                p.env.update.progress =
                    progress.or(if p.env.update.busy { Some(None) } else { None });
            }
            if done > p.java_done && p.java_done != usize::MAX {
                reload_java = p.java_done != 0 || p.section == "java" || p.section == "p-java";
                p.java_done = done;
            }
        }
        if reload_java {
            self.load_section("java");
        }
        self.render_u7();
    }

    pub fn render_u7(&mut self) {
        self.sync_env();
        let Some(w) = self.ui() else { return };
        let crit = w.global::<crate::shell::ui::Skin>().get_crit();
        let prism = w.global::<crate::shell::ui::Skin>().get_prism();
        let (rows, head, title, hint, nav, tabs, tab, has_search, searching, hits, preview) = {
            let t = tok(self);
            let Some(p) = self.u7.as_ref() else { return };
            let mut tabs = vec![];
            let (mut head, mut nav, mut title, mut hint) =
                (vec![], vec![], String::new(), String::new());
            let rows = match p.kind {
                Kind::Settings if crit => {
                    // Crit's grouping (settings_groups.js): General, Personalization, Themes, Credits, then the sections that
                    // stay; every control stays, only the pages hold them differently
                    use crate::layout_pages::{
                        crit_settings_sections, settings_alias, CRIT_SETTINGS, CRIT_SETTINGS_TAIL,
                    };
                    let cur = settings_alias(p.section);
                    let groups = sections::groups();
                    for (id, label, icon, _) in CRIT_SETTINGS {
                        nav.push(SNav {
                            id: ss(id),
                            label: ss(&u7::tr(label)),
                            icon: ss(icon),
                            group: ss(""),
                            on: id == cur,
                        });
                    }
                    for d in groups.iter().flat_map(|g| g.items.iter()) {
                        if CRIT_SETTINGS_TAIL.contains(&d.id) {
                            nav.push(SNav {
                                id: ss(d.id),
                                label: ss(&d.label),
                                icon: ss(d.icon),
                                group: ss(""),
                                on: d.id == cur,
                            });
                        }
                    }
                    let page = CRIT_SETTINGS.iter().find(|c| c.0 == cur);
                    let members = crit_settings_sections(cur);
                    if let Some(c) = page {
                        title = u7::tr(c.1);
                        hint = u7::tr(c.3);
                    } else if let Some(d) = groups
                        .iter()
                        .flat_map(|g| g.items.iter())
                        .find(|d| d.id == p.section)
                    {
                        title = d.label.clone();
                        hint = d.hint.clone();
                    }
                    if members.is_empty() {
                        settings::build(p.section, &p.env)
                    } else {
                        // General starts with the main installation's own settings (Settings.png), drawn by CritSettings
                        let mut v = if cur == "general" {
                            settings::crit_general(&p.env)
                        } else {
                            vec![]
                        };
                        v.extend(members.iter().flat_map(|m| settings::build(m, &p.env)));
                        v
                    }
                }
                Kind::Settings if prism => {
                    let groups = sections::groups();
                    nav = prism_nav(p.section, &groups);
                    title = nav
                        .iter()
                        .find(|x| x.on)
                        .map(|x| x.label.to_string())
                        .unwrap_or_default();
                    for (id, key, live) in u7::prismset::tabs(p.section) {
                        tabs.push(TabInfo {
                            id: ss(id),
                            text: ss(&u7::tr(key)),
                            disabled: !live,
                            count: 0,
                            alert: false,
                        });
                    }
                    u7::prismset::build_tab(p.section, p.ptab, &p.env)
                        .unwrap_or_else(|| settings::build(p.section, &p.env))
                }
                Kind::Settings => {
                    let groups = sections::groups();
                    for g in &groups {
                        for (i, d) in g.items.iter().enumerate() {
                            nav.push(SNav {
                                id: ss(d.id),
                                label: ss(&d.label),
                                icon: ss(d.icon),
                                group: ss(if i == 0 { &g.title } else { "" }),
                                on: d.id == p.section,
                            });
                        }
                    }
                    let d = groups
                        .iter()
                        .flat_map(|g| g.items.iter())
                        .find(|d| d.id == p.section);
                    title = d.map(|d| d.label.clone()).unwrap_or_default();
                    hint = d.map(|d| d.hint.clone()).unwrap_or_default();
                    settings::build(p.section, &p.env)
                }
                Kind::Security => {
                    title = u7::tr("common.security_privacy");
                    hint = u7::tr("settings.nav_security_hint");
                    security::rows(&p.sec, p.env.now, p.env.offset)
                }
                Kind::Design => {
                    head = design::header(&p.look);
                    for (id, key) in design::TABS {
                        tabs.push(TabInfo {
                            id: ss(id),
                            text: ss(&u7::tr(key)),
                            disabled: false,
                            count: 0,
                            alert: false,
                        });
                    }
                    design::tab(p.section, &t)
                }
                Kind::Themelab => {
                    let ui = p.env.ui.clone();
                    let mut v = lab::rows(&p.lab, &ui, &t);
                    // the transfer rows sit under their heading, before the token table
                    let at = v
                        .iter()
                        .position(|f| f.label == u7::tr("lab.transfer"))
                        .map_or(v.len(), |i| i + 2);
                    let mut tr_rows = settings::build("appearance", &p.env);
                    let from = tr_rows
                        .iter()
                        .position(|f| f.key == "theme-name")
                        .unwrap_or(0);
                    let to = tr_rows
                        .iter()
                        .position(|f| f.key == "bg-remove" || f.key == "bg-file")
                        .unwrap_or(tr_rows.len());
                    let share: Vec<Fld> = tr_rows.drain(from..to).collect();
                    for (k, f) in share.into_iter().enumerate() {
                        v.insert(at + k, f);
                    }
                    v
                }
            };
            let searching = p.kind == Kind::Settings && !p.search.trim().is_empty();
            let hits: Vec<SHit> = p
                .hits
                .iter()
                .map(|h| SHit {
                    title: ss(&h.title),
                    line: ss(&h.line),
                })
                .collect();
            let (mut all_head, all_rows) = (head, rows);
            (
                all_rows,
                std::mem::take(&mut all_head),
                title,
                hint,
                nav,
                tabs,
                match u7::prismset::tab_now(p.section, p.ptab) {
                    t if prism && p.kind == Kind::Settings && !t.is_empty() => t,
                    _ => p.section,
                },
                p.kind == Kind::Settings,
                searching,
                hits,
                matches!(p.section, "appearance" | "layout"),
            )
        };
        let d = w.global::<SData>();
        d.set_title(ss(&title));
        d.set_hint(ss(&hint));
        d.set_nav(model(nav));
        d.set_nav_label(ss(&u7::tr("settings.sections")));
        d.set_menu_title(ss(&u7::tr("xmcllayout.global_setting")));
        d.set_has_search(has_search);
        d.set_search_label(ss(&u7::tr("settings.search")));
        d.set_searching(searching);
        d.set_hits(model(hits));
        d.set_no_hits(ss(&sections::no_hits(
            self.u7.as_ref().map_or("", |p| p.search.as_str()),
        )));
        d.set_has_tabs(!tabs.is_empty());
        d.set_tabs(model(tabs));
        d.set_tab(ss(tab));
        d.set_tabs_label(ss(&u7::tr("design.gallery_sections")));
        d.set_preview(preview);
        d.set_preview_label(ss(&u7::tr("settings.preview_label")));
        d.set_preview_hint(ss(&u7::tr("settings.preview_hint")));
        d.set_head_fields(model(head.iter().map(to_ifield).collect()));
        d.set_fields(model(rows.iter().map(to_ifield).collect()));
        // the leading Crit General rows are laid out by CritSettings itself, not as cards
        let own = rows.iter().take_while(|f| f.key.starts_with("cg-")).count();
        // Vortex glass: the scene picker and its buttons move out of the list into the Wallpapers card above it
        let card = w
            .global::<crate::shell::ui::LayoutTheme>()
            .get_vortex_glass()
            && self
                .u7
                .as_ref()
                .is_some_and(|p| p.kind == Kind::Settings && p.section == "appearance")
            && rows.iter().any(|f| f.key == "wallpaper");
        let (mut wall, list): (Vec<Fld>, Vec<Fld>) = rows[own..]
            .iter()
            .cloned()
            .partition(|f| card && WALL_ROWS.contains(&f.key.as_str()));
        for f in wall.iter_mut().filter(|f| f.key == "bg-file") {
            f.label = u7::tr("settings_background.upload");
        }
        let wall_field = |key: &str| {
            wall.iter()
                .find(|f| f.key == key)
                .map(to_ifield)
                .unwrap_or_default()
        };
        d.set_wallpaper_scenes(wall_field("wallpaper"));
        d.set_wallpaper_thumbs(scene_thumbs());
        d.set_wallpaper_daily(wall_field("wallpaper-daily"));
        d.set_wallpaper_upload(wall_field("bg-file"));
        d.set_wallpaper_custom(wall_field("bg-custom"));
        d.set_wallpaper_next(wall_field("wallpaper-next"));
        d.set_wallpaper_off(wall_field("wallpaper-off"));
        let scene = if card {
            self.u7
                .as_ref()
                .and_then(|p| crate::scenes::selected(&p.env.ui, vx_core::config::local_day()))
        } else {
            None
        };
        let count = crate::scenes::NAMES.len().to_string();
        d.set_wallpaper_title(ss(&u7::tr("settings_background.scenes")));
        d.set_wallpaper_count(ss(&if card {
            u7::tw("settings_background.count", &[("n", count.as_str())])
        } else {
            String::new()
        }));
        // no scene on show (a custom picture or the theme background): the footer names that background instead
        let custom = self
            .u7
            .as_ref()
            .is_some_and(|p| !p.env.ui["bg_image"].as_str().unwrap_or_default().is_empty());
        d.set_wallpaper_today(ss(&match scene {
            Some(i) => u7::tw(
                "settings_background.today",
                &[("scene", crate::scenes::NAMES[i])],
            ),
            None if !card => String::new(),
            None if custom => u7::tr("settings_background.now_custom"),
            None => u7::tr("settings_background.now_theme"),
        }));
        let all = cards(&list);
        let security = self.u7.as_ref().is_some_and(|p| p.kind == Kind::Security);
        let (top, left, right, bottom) = if security {
            // security.css: the verdict across the top, protections beside privacy and your data, the audit log under both
            let (mut top, mut left, mut right, mut bottom) = (vec![], vec![], vec![], vec![]);
            let (prot, privacy, data) = (
                u7::tr("security.protections"),
                u7::tr("security.privacy"),
                u7::tr("security_data.your_data"),
            );
            for g in all {
                let t = g.title.to_string();
                if t.is_empty() {
                    top.push(g);
                } else if t == prot {
                    left.push(g);
                } else if t == privacy || t == data {
                    right.push(g);
                } else {
                    bottom.push(g);
                }
            }
            (top, left, right, bottom)
        } else {
            (all, vec![], vec![], vec![])
        };
        d.set_groups(put_groups(d.get_groups(), top));
        d.set_groups_l(put_groups(d.get_groups_l(), left));
        d.set_groups_r(put_groups(d.get_groups_r(), right));
        d.set_groups_b(put_groups(d.get_groups_b(), bottom));
        if let Some(p) = self.pg() {
            p.flds = rows;
            p.head = head;
        }
    }

    // ---- events from the sheet ----

    pub fn u7_nav(&mut self, id: &str) {
        let prism = self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_prism());
        // Prism's Accounts page is a route of its own (the table); leaving it, or entering it, changes the route
        if prism && (id == "accounts" || self.u7.is_none()) {
            let h = if id == "accounts" {
                "#/accounts".to_string()
            } else {
                format!("#/settings?section={id}")
            };
            self.navigate(&h);
            return;
        }
        let crit = self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_crit());
        let Some(p) = self.pg() else { return };
        if p.kind == Kind::Settings {
            // a Crit page is its first section plus the ones that join it
            let members = crate::layout_pages::crit_settings_sections(id);
            let target = if crit {
                members.first().copied().unwrap_or(id)
            } else {
                id
            };
            let found = u7::prismset::pick(target)
                .filter(|_| prism)
                .or_else(|| sections::ids().into_iter().find(|s| *s == target));
            if let Some(s) = found {
                p.section = s;
                p.ptab = "";
                p.search.clear();
                p.hits.clear();
                self.load_section(s);
                if crit {
                    for m in members.iter().skip(1) {
                        self.load_section(m);
                    }
                }
            }
        }
        self.render_u7();
    }

    pub fn u7_tab(&mut self, id: &str) {
        if let Some(p) = self.pg() {
            if p.kind == Kind::Settings {
                p.ptab = u7::prismset::tab_pick(id);
            } else {
                p.section = design::pick(Some(id));
            }
        }
        self.render_u7();
    }

    pub fn u7_search(&mut self, text: &str) {
        let hits = {
            let Some(p) = self.u7.as_ref() else { return };
            if p.kind != Kind::Settings {
                return;
            }
            let groups = sections::groups();
            let labels: Vec<(&'static str, String)> = groups
                .iter()
                .flat_map(|g| g.items.iter().map(|d| (d.id, d.label.clone())))
                .collect();
            let pages: Vec<(&'static str, String, Vec<Fld>)> = labels
                .into_iter()
                .map(|(id, l)| (id, l, settings::build(id, &p.env)))
                .collect();
            sections::search(&pages, text)
        };
        if let Some(p) = self.pg() {
            p.search = text.to_string();
            p.hits = hits;
        }
        self.render_u7();
    }

    pub fn u7_hit(&mut self, i: i32) {
        let Some(h) = self
            .u7
            .as_ref()
            .and_then(|p| p.hits.get(i as usize).cloned())
        else {
            return;
        };
        if let Some(p) = self.pg() {
            p.search.clear();
            p.hits.clear();
        }
        self.u7_nav(h.section);
        self.load_section(h.section);
    }

    pub fn u7_field(&mut self, scope: &str, key: &str, ev: FieldEv) {
        let acts = {
            let Some(p) = self.u7.as_ref() else { return };
            let list = if scope == "u7h" { &p.head } else { &p.flds };
            let Some(f) = list.iter().find(|f| f.key == key) else {
                return;
            };
            let Some(e) = to_ev(f, &ev) else { return };
            let ui = &p.env.ui;
            match p.kind {
                Kind::Settings => settings::on_event(p.section, key, &e, &p.env, Some(f)),
                Kind::Security => security::on_event(key, &e),
                Kind::Design => design::on_event(key, &e, &p.look),
                Kind::Themelab => {
                    let a = lab::on_event(key, &e, &p.lab, ui);
                    if a.is_empty() {
                        settings::on_event("appearance", key, &e, &p.env, Some(f))
                    } else {
                        a
                    }
                }
            }
        };
        // audit filters redraw from the page's own state
        if matches!(key, "audit-search" | "audit-action") {
            if let Some(p) = self.pg() {
                match &ev {
                    FieldEv::Edit(v) | FieldEv::Commit(v) if key == "audit-search" => {
                        p.sec.query = v.trim().to_lowercase()
                    }
                    FieldEv::Choose(i) if key == "audit-action" => {
                        p.sec.action = p
                            .flds
                            .iter()
                            .find(|f| f.key == key)
                            .and_then(|f| f.ids.get(*i as usize).cloned())
                            .unwrap_or_default();
                    }
                    _ => {}
                }
            }
        }
        if let Some(p) = self.pg() {
            if let Ev::Text(v) = to_ev_text(&ev) {
                if key == "theme-name" {
                    p.env.theme_name = v;
                }
            }
        }
        self.run_acts(acts);
    }

    pub fn run_acts(&mut self, acts: Vec<Act>) {
        for a in acts {
            self.run_act(a);
        }
    }

    fn run_act(&mut self, a: Act) {
        match a {
            Act::Ui(patch) => {
                self.commit_ui(Value::Object(patch));
                if let Some(p) = self.pg() {
                    p.dirty = false;
                }
                let ui = self.core.store.get().ui().clone();
                self.repaint(&ui);
                self.sync_env();
                if let Some(p) = self.pg() {
                    p.look.compact = p.env.ui["nav_compact"].as_bool().unwrap_or(false);
                }
            }
            Act::Config(patch, refresh) => {
                let core = self.core.clone();
                self.run_global(u7_call("set_config", vec![patch]), move |c, r| match r {
                    Ok(cfg) => {
                        core.adopt_config(cfg);
                        if refresh {
                            c.reload_page();
                        }
                        c.render_u7();
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
            Act::Run(call) => self.fire(call),
            Act::RunThen(call, done) => self.run_then(call, done),
            Act::Go(h) => self.navigate(&h),
            Act::Dialog(spec) => self.open_spec(spec),
            Act::Toast(kind, text) => self.toast(kind, &text, None),
            Act::Reload => self.reload_page(),
            Act::Redraw => self.render_u7(),
            Act::File(kind, path) => self.read_file(kind, path),
            Act::Pick(kind) => {
                let what = match kind {
                    settings::FileKind::Background => "background",
                    _ => "theme",
                };
                let call = u7_call("pick_appearance_file", vec![json!(what)]);
                self.run(call, move |c, r| match r {
                    Ok(v) => {
                        if let Some(path) = v.as_str() {
                            c.read_file(kind, path.to_string());
                        }
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
            Act::Main(id) => {
                if let Some(w) = self.ui() {
                    w.global::<crate::shell::ui::LayoutTheme>()
                        .invoke_pick_instance(id.as_str().into());
                }
                self.sync_env();
                self.render_u7();
            }
            Act::ThemeName(v) => {
                if let Some(p) = self.pg() {
                    p.env.theme_name = v;
                }
            }
            Act::ExportTheme(call) => self.run(call, |c, r| match r {
                Ok(v) => {
                    if let Some(p) = c.pg() {
                        p.env.exported = v["path"].as_str().map(String::from);
                    }
                    c.toast_ok(&u7::tr("settings_theme.theme_exported"));
                    c.render_u7();
                }
                Err(e) => c.toast_error(&e.message),
            }),
            Act::PickLayout(patch) => {
                let core = self.core.clone();
                self.run_global(
                    u7_call("set_config", vec![json!({ "ui": patch })]),
                    move |c, r| match r {
                        Ok(cfg) => {
                            core.adopt_config(cfg);
                            let ui = c.core.store.get().ui().clone();
                            c.repaint(&ui);
                            c.navigate("#/");
                        }
                        Err(e) => c.toast_error(&e.message),
                    },
                );
            }
            Act::SetDraft(d) => {
                if let Some(p) = self.pg() {
                    p.env.draft = Some(d);
                }
                self.render_u7();
            }
            Act::DropDraft => {
                if let Some(p) = self.pg() {
                    p.env.draft = None;
                }
            }
            Act::ApplyDraft(call) => {
                self.keep_source(call, true);
            }
            Act::KeepSource(call) => self.keep_source(call, false),
            Act::Sound(name, vol) => {
                if let Some(samples) = crate::kit::sound::render(name, vol) {
                    crate::kit::sound::play_async(samples);
                }
            }
            Act::JavaMajor(n) => {
                if let Some(p) = self.pg() {
                    p.env.java_major = n;
                }
                self.render_u7();
            }
            Act::JavaPick(id) => {
                if let Some(p) = self.pg() {
                    p.env.java_sel = id;
                }
                self.render_u7();
            }
            Act::Onboarding => self.run(u7_call("restart_onboarding", vec![]), |c, r| match r {
                Ok(v) => crate::ui_u4::onboarding(Some(v)),
                Err(e) => c.toast_error(&e.message),
            }),
            Act::Folder(call) => {
                self.run(call, |c, r| {
                    if let Some(p) = c.pg() {
                        match r {
                            Ok(v) => p.env.folder = Some(Ok(v)),
                            Err(e) => {
                                c.toast_error(&e.message);
                            }
                        }
                    }
                    c.render_u7();
                });
            }
            Act::UpdateCheck => {
                if let Some(p) = self.pg() {
                    p.env.update.busy = true;
                }
                self.render_u7();
                self.run(updates::check_call(), |c, r| {
                    if let Some(p) = c.pg() {
                        p.env.update.busy = false;
                        match r {
                            Ok(s) => p.env.update.status = Some(s),
                            Err(e) => {
                                c.toast_error(&e.message);
                            }
                        }
                    }
                    c.render_u7();
                });
            }
            Act::UpdateInstall => {
                if let Some(p) = self.pg() {
                    p.env.update.busy = true;
                    p.env.update.progress = Some(None);
                }
                self.render_u7();
                self.run_global(updates::install_call(), |c, r| match r {
                    Ok(task) => {
                        let id = task["id"].as_str().unwrap_or("").to_string();
                        c.wait(&id, |c, w| {
                            if w.state == "error" {
                                c.toast_error(&w.error.unwrap_or_else(|| {
                                    u7::tr("settings_updates.the_update_failed")
                                }));
                            }
                            if let Some(p) = c.pg() {
                                p.env.update.busy = false;
                                p.env.update.progress = None;
                            }
                            c.render_u7();
                        });
                    }
                    Err(e) => {
                        c.toast_error(&e.message);
                        if let Some(p) = c.pg() {
                            p.env.update.busy = false;
                            p.env.update.progress = None;
                        }
                        c.render_u7();
                    }
                });
            }
            Act::PreviewDiagnostics => {
                self.run(u7_call("preview_diagnostics", vec![]), |c, r| match r {
                    Ok(p) => c.diagnostics_dialog(p),
                    Err(e) => c.toast_error(&e.message),
                })
            }
            Act::Preview(patch) => {
                let mut ui = self.core.store.get().ui().clone();
                for (k, v) in &patch {
                    ui[k] = v.clone();
                }
                self.repaint(&ui);
                if let Some(p) = self.pg() {
                    p.dirty = true;
                    if let Some(t) = patch.get("theme").and_then(Value::as_str) {
                        p.look.theme = t.into();
                    }
                    if let Some(s) = patch.get("surface_style").and_then(Value::as_str) {
                        p.look.surface = s.into();
                    }
                }
            }
            Act::Editor(id) => self.open_editor(id),
            Act::LabLook(v) => {
                if let Some(p) = self.pg() {
                    p.lab.look = v;
                }
            }
            Act::LabPage(v) => {
                if let Some(p) = self.pg() {
                    p.lab.page = v;
                }
            }
            Act::ShowLog => self.run(u7_call("get_log_tail", vec![json!(200)]), |c, r| match r {
                Ok(v) => {
                    let text = v
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                        .unwrap_or_default();
                    if let Some(p) = c.pg() {
                        p.env.log = Some(if text.is_empty() {
                            u7::tr("settings.empty")
                        } else {
                            text
                        });
                    }
                    c.render_u7();
                }
                Err(e) => c.toast_error(&e.message),
            }),
            Act::ImportThen(call, text) => {
                let core = self.core.clone();
                self.run(call, move |c, r| match r {
                    Ok(cfg) => {
                        core.adopt_config(cfg);
                        let ui = c.core.store.get().ui().clone();
                        c.repaint(&ui);
                        c.toast_ok(&text);
                        c.render_u7();
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
        }
    }

    fn run_then(&mut self, call: Call, done: Done) {
        let core = self.core.clone();
        self.run(call, move |c, r| match r {
            Err(e) => {
                c.toast_error(&e.message);
                if matches!(done, Done::Instance(..)) {
                    c.render_u7();
                }
            }
            Ok(v) => match done {
                Done::Reload => c.reload_page(),
                Done::Instance(id, patch) => {
                    crate::shell_layout::patch_instance(&id, &patch);
                    c.render_u7();
                }
                Done::Nothing => {
                    if let Some(name) = v["name"].as_str() {
                        c.toast_ok(&u7::tw("appearance.exported_file", &[("name", name)]));
                    }
                }
                Done::Toast(t) => c.toast_ok(&t),
                Done::Adopt => {
                    core.adopt_config(v);
                    let ui = c.core.store.get().ui().clone();
                    c.repaint(&ui);
                    c.render_u7();
                }
                Done::Say(f) => {
                    let (kind, text) = f(&v);
                    c.toast(kind, &text, None);
                    c.reload_page();
                }
            },
        });
    }

    /// `keepSource`: adopt the answer, then put the skin source the person chose back on top.
    fn keep_source(&mut self, call: Call, applied_draft: bool) {
        let source = s_of(&self.core.store.get().ui().clone(), "skin_source");
        let core = self.core.clone();
        self.run(call, move |c, r| match r {
            Ok(cfg) => {
                let differs = cfg["ui"]["skin_source"].as_str() != Some(source.as_str());
                core.adopt_config(cfg);
                if differs {
                    c.commit_ui(Value::Object(settings_patch("skin_source", json!(source))));
                }
                if applied_draft {
                    if let Some(p) = c.pg() {
                        p.env.draft = None;
                    }
                }
                c.render_u7();
            }
            Err(e) => c.toast_error(&e.message),
        });
    }

    fn read_file(&mut self, kind: settings::FileKind, path: String) {
        let tok = self.token;
        let _ = tok;
        std::thread::spawn(move || {
            let name = std::path::Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&path)
                .to_string();
            let unreadable = |e: std::io::Error| {
                u7::tw(
                    "settings_theme.cannot_read",
                    &[("name", &name), ("error", &e.to_string())],
                )
            };
            let r = std::fs::metadata(&path).map_err(unreadable).and_then(|m| {
                let limit = if matches!(kind, settings::FileKind::Background) {
                    settings::MAX_BG_BYTES
                } else {
                    settings::MAX_SKIN_BYTES.max(4 << 20)
                };
                if m.len() > limit * 2 {
                    let max = crate::kit::format::format_bytes(limit as f64, true);
                    return Err(u7::tw(
                        "dropzone.too_big",
                        &[("name", &name), ("max", &max)],
                    ));
                }
                std::fs::read(&path)
                    .map(|b| (m.len(), b))
                    .map_err(unreadable)
            });
            let _ = slint::invoke_from_event_loop(move || {
                with_ctl(|c| {
                    let (size, bytes) = match r {
                        Ok((s, b)) => (s, Ok(b)),
                        Err(e) => (0, Err(e)),
                    };
                    let env = c.u7.as_ref().map(|p| p.env.clone()).unwrap_or_default();
                    let acts = settings::file_loaded(&kind, &name, size, bytes, &env);
                    c.run_acts(acts);
                });
            });
        });
    }

    /// `commit` shows the look at once: apply it to the tokens and the window.
    pub fn repaint(&self, ui: &Value) {
        let Some(w) = self.ui() else { return };
        {
            let mut th = self.core.theme.lock().unwrap();
            th.apply(ui);
        }
        crate::shell::paint(&w, &self.core.theme.lock().unwrap());
    }

    // ---- dialogs ----

    fn open_spec(&mut self, spec: u7::DialogSpec) {
        use std::cell::RefCell;
        use std::rc::Rc;
        let text = Rc::new(RefCell::new(spec.input.clone().unwrap_or_default()));
        let has_input = spec.input.is_some();
        let fields = if has_input {
            let mut f = crate::pages_u5::field("text", "name", "");
            f.text = ss(&spec.input.clone().unwrap_or_default());
            f.placeholder = ss(&spec.title);
            vec![f]
        } else {
            vec![]
        }
        .into_iter()
        .collect::<Vec<_>>();
        let buttons = vec![
            act("cancel", "", &u7::tr("common.cancel"), true, false),
            if spec.danger {
                act("yes", "", &spec.confirm, true, true)
            } else {
                act("yes", "primary", &spec.confirm, true, false)
            },
        ];
        let (t2, ok) = (text.clone(), spec.ok.clone());
        let t3 = text.clone();
        self.open_dialog(
            &spec.title,
            "modal",
            &spec.body,
            fields,
            buttons,
            move |c, id| {
                if id != "yes" {
                    c.dialog_close();
                    return;
                }
                let value = t2.borrow().trim().to_string();
                if has_input && value.is_empty() {
                    return; // a name is needed: the dialog stays
                }
                c.dialog_close();
                c.run_acts(ok(&value));
            },
            Some(Box::new(move |_, _, ev| {
                if let FieldEv::Edit(v) | FieldEv::Commit(v) = ev {
                    *t3.borrow_mut() = v;
                }
            })),
        );
    }

    fn diagnostics_dialog(&mut self, p: Value) {
        let rows = security::diagnostics_rows(&p);
        let fields: Vec<IField> = rows.iter().map(to_ifield).collect();
        let handle = p["handle"].clone();
        let buttons = vec![
            act("cancel", "", &u7::tr("common.cancel"), true, false),
            act(
                "save",
                "primary",
                &u7::tr("security_data.save_the_zip"),
                true,
                false,
            ),
        ];
        self.open_dialog(
            &u7::tr("security_data.export_diagnostics"),
            "modal",
            "",
            vec![],
            buttons,
            move |c, id| {
                if id != "save" {
                    c.dialog_close();
                    return;
                }
                c.dialog_buttons(vec![
                    act("cancel", "", &u7::tr("common.cancel"), true, false),
                    act(
                        "save",
                        "primary",
                        &u7::tr("security_data.save_the_zip"),
                        false,
                        false,
                    ),
                ]);
                c.run(security::save_call(&handle), |c, r| match r {
                    Ok(v) => {
                        c.dialog_close();
                        let name = v["name"].as_str().unwrap_or("").to_string();
                        c.toast(
                            "success",
                            &u7::tw("security_data.saved_name", &[("name", &name)]),
                            Some((
                                u7::tr("common.show"),
                                Box::new(|c: &mut Ctl| {
                                    c.fire(u7_call("open_folder", vec![json!("exports")]))
                                }),
                            )),
                        );
                        c.reload_page();
                    }
                    Err(e) => {
                        c.dialog_buttons(vec![
                            act("cancel", "", &u7::tr("common.cancel"), true, false),
                            act(
                                "save",
                                "primary",
                                &u7::tr("security_data.save_the_zip"),
                                true,
                                false,
                            ),
                        ]);
                        c.toast_error(&e.message);
                    }
                });
            },
            None,
        );
        if let Some(w) = self.ui() {
            w.global::<IData>().set_dialog_fields(model(fields));
        }
    }

    fn open_editor(&mut self, id: Option<String>) {
        let ui = self.core.store.get().ui().clone();
        let record = id.and_then(|i| lab::record_of(&ui, &i));
        let ed = ThemeEditor::open(&ui, record, &u7::tr("settings_theme.my_theme"));
        let rows = lab::editor_rows(&ed);
        let has_new = ed.record.is_some();
        if let Some(p) = self.pg() {
            p.editor = Some(ed);
            p.editor_rows = rows.clone();
        }
        let mut buttons = vec![
            act("reset", "", &u7::tr("appearance.reset"), true, false),
            act("close", "", &u7::tr("common.close"), true, false),
        ];
        if has_new {
            buttons.push(act(
                "save_new",
                "",
                &u7::tr("appearance.save_as_new"),
                true,
                false,
            ));
        }
        buttons.push(act("save", "primary", &u7::tr("common.save"), true, false));
        self.open_dialog(
            &u7::tr("appearance.edit_theme"),
            "modal",
            "",
            rows.iter().map(to_ifield).collect(),
            buttons,
            |c, id| c.editor_act(id),
            Some(Box::new(|c, key, ev| c.editor_field(key, ev))),
        );
        if let Some(d) = self.dlg.as_mut() {
            d.on_close = Some(Box::new(|c| c.editor_cancel()));
        }
    }

    fn editor_fields(&mut self) {
        let Some(rows) = self
            .u7
            .as_ref()
            .and_then(|p| p.editor.as_ref())
            .map(lab::editor_rows)
        else {
            return;
        };
        let ifields: Vec<IField> = rows.iter().map(to_ifield).collect();
        if let Some(p) = self.pg() {
            p.flds_editor_set(rows);
        }
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_dialog_fields(crate::pages_u5::dialogs::put_fields(
                d.get_dialog_fields(),
                ifields,
            ));
        }
    }

    fn editor_field(&mut self, key: &str, ev: FieldEv) {
        let fld = self
            .u7
            .as_ref()
            .and_then(|p| p.editor_rows.iter().find(|f| f.key == key).cloned());
        let Some(f) = fld else { return };
        let Some(e) = to_ev(&f, &ev) else { return };
        let r = {
            let Some(ed) = self.u7.as_mut().and_then(|p| p.editor.as_mut()) else {
                return;
            };
            lab::editor_event(ed, key, &e, None)
        };
        match r {
            Ok(Some(patch)) => {
                self.run_act(Act::Preview(patch));
                self.editor_fields();
            }
            Ok(None) => {
                if key == "te-name" {
                    return;
                }
                self.editor_fields();
            }
            Err(m) => self.toast_error(&m),
        }
    }

    fn editor_cancel(&mut self) {
        if let Some(ed) = self.pg().and_then(|p| p.editor.take()) {
            self.run_act(Act::Preview(ed.cancel()));
            if let Some(p) = self.pg() {
                p.dirty = false;
            }
            let ui = self.core.store.get().ui().clone();
            self.repaint(&ui);
        }
    }

    fn editor_act(&mut self, id: &str) {
        match id {
            "close" => self.dialog_close(),
            "reset" => {
                let patch = self.pg().and_then(|p| p.editor.as_mut()).map(|e| e.reset());
                if let Some(patch) = patch {
                    self.run_act(Act::Preview(patch));
                    self.editor_fields();
                }
            }
            "save" | "save_new" => {
                let ui = self.core.store.get().ui().clone();
                let res = self
                    .u7
                    .as_ref()
                    .and_then(|p| p.editor.as_ref())
                    .map(|e| e.save(&ui, id == "save_new", seed()));
                match res {
                    Some(Ok(patch)) => {
                        let name = self
                            .u7
                            .as_mut()
                            .and_then(|p| p.editor.take())
                            .map(|e| e.name)
                            .unwrap_or_default();
                        self.dialog_close();
                        self.run_act(Act::Ui(patch));
                        self.toast_ok(&u7::tw("appearance.theme_saved", &[("name", name.trim())]));
                        self.render_u7();
                    }
                    Some(Err(e)) if e == "name_plain" => {
                        self.toast_error(&u7::tr("appearance.name_plain"))
                    }
                    Some(Err(_)) => {} // the guard line already says why Save is not possible
                    None => {}
                }
            }
            _ => {}
        }
    }
}

impl Page {
    fn flds_editor_set(&mut self, rows: Vec<Fld>) {
        self.editor_rows = rows;
    }
}

fn s_of(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn settings_patch(k: &str, v: Value) -> Map<String, Value> {
    u7::patch(&[(k, v)])
}

fn to_ev_text(ev: &FieldEv) -> Ev {
    match ev {
        FieldEv::Edit(v) | FieldEv::Commit(v) => Ev::Text(v.clone()),
        _ => Ev::Press,
    }
}

fn u7_call(name: &'static str, args: Vec<Value>) -> Call {
    u7::Call { name, args }
}

thread_local! {
    static WATCH: std::cell::RefCell<u7::health::Watch> = std::cell::RefCell::new(Default::default());
    static ROUND: slint::Timer = slint::Timer::default();
}

/// `initHealth`: when jobs end, re-check the instances they name and the ones showing an alert.
pub(crate) fn init(core: &std::sync::Arc<crate::core::Core>) {
    let _ = core.bridge.on("task", |t| {
        let t = t.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if WATCH.with(|w| w.borrow_mut().on_task(&t)) {
                ROUND.with(|r| {
                    r.start(
                        slint::TimerMode::SingleShot,
                        std::time::Duration::from_millis(u7::health::ROUND_DELAY_MS),
                        health_round,
                    )
                });
            }
        });
    });
}

fn health_round() {
    let named = WATCH.with(|w| w.borrow_mut().take());
    with_ctl(|c| {
        c.run_global(u7::health::list_call(), move |c, r| {
            let Ok(v) = r else { return };
            let list = v["instances"].as_array().cloned().unwrap_or_default();
            let health = c.core.store.get().health.clone();
            for id in u7::health::recheck_ids(&list, &named, &health) {
                c.fire(u7::health::check_call(&id));
            }
        });
    });
}

/// Wire the page's own callbacks (called by `pages_u5::install`).
pub(crate) fn wire(win: &crate::shell::ui::AppWindow) {
    let d = win.global::<SData>();
    d.on_nav_chose(|id| {
        let id = id.to_string();
        with_ctl(|c| c.u7_nav(&id));
    });
    d.on_search_edited(|v| {
        let v = v.to_string();
        with_ctl(|c| c.u7_search(&v));
    });
    d.on_hit_chose(|i| {
        with_ctl(|c| c.u7_hit(i));
    });
    d.on_tab_chose(|id| {
        let id = id.to_string();
        with_ctl(|c| c.u7_tab(&id));
    });
}

/// Test hooks: put data on the pages without a backend or an event loop, then draw.
#[doc(hidden)]
pub mod testing {
    use super::*;

    pub fn mount(route: &str, query: &[(&str, &str)]) {
        let q: std::collections::BTreeMap<String, String> = query
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        with_ctl(|c| {
            c.mount(route, &q);
        });
    }

    /// Change the page's data and draw it again.
    fn set(f: impl FnOnce(&mut Page)) {
        with_ctl(|c| {
            if let Some(p) = c.u7.as_mut() {
                f(p);
            }
            c.render_u7();
        });
    }

    /// A backend event reaches the page (`update`, `update_result`, `presence`, `trash`, `world_trash`, `accounts`).
    pub fn event(name: &str, data: Value) {
        with_ctl(|c| c.u7_event(name, data));
    }

    pub fn held() -> bool {
        with_ctl(|c| c.u7.is_some()).unwrap_or(false)
    }

    pub fn leave() {
        with_ctl(|c| c.unmount());
    }

    pub fn section() -> String {
        with_ctl(|c| c.u7.as_ref().map(|p| p.section.to_string()))
            .flatten()
            .unwrap_or_default()
    }

    pub fn preview_dirty() -> bool {
        with_ctl(|c| c.u7.as_ref().is_some_and(|p| p.dirty)).unwrap_or(false)
    }

    pub fn page_mut_env(f: impl FnOnce(&mut crate::u7::settings::Env)) {
        set(|p| f(&mut p.env));
    }

    pub fn security(status: Value, audit: Vec<Value>) {
        set(|p| {
            p.sec.status = Some(Ok(status));
            p.sec.audit = Some(Ok(audit));
        });
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;

    #[test]
    fn heads_open_cards_and_neighbouring_buttons_share_a_row() {
        let rows = vec![
            Fld::switch("a", "A", "", false, true),
            Fld::head("One"),
            Fld::button("b1", "B1", ""),
            Fld::button("b2", "B2", ""),
            Fld::kv("k", "K", "v"),
            Fld::head("Two"),
        ];
        let g = cards(&rows);
        assert_eq!(g.len(), 2, "a title with no rows is dropped");
        assert_eq!(g[0].title.as_str(), "");
        assert_eq!(g[1].title.as_str(), "One");
        assert_eq!(g[1].fields.row_count(), 2);
        let buttons = g[1].fields.row_data(0).unwrap();
        assert_eq!(buttons.kind.as_str(), "buttons");
        assert_eq!(buttons.options.row_count(), 2);
        assert_eq!(buttons.keys.row_data(1).unwrap().as_str(), "b2");
    }
}
