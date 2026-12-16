//! The Instances page (pages/instances.js): list, filters, sort, view, cards, Play, menus, New and Import.

use super::{model, ss, Ctl};
use crate::kit::play::{self, Inst};
use crate::kit::tasks::parse_tasks;
use crate::models::{put, sync};
use crate::shell::ui::{ICard, ICardRow, IData, IFilter};
use crate::u5::{card, instances, query};
use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc};

pub(crate) struct List {
    pub list: Vec<Value>,
    pub broken: Vec<String>,
    pub ui: instances::State,
}

pub(crate) const CARD_MIN: f32 = 288.0;
pub(crate) const GAP: f32 = 16.0;
pub(crate) const PAD: f32 = 24.0;

/// Rows of cards updated card by card, so a running game's clock repaints one card.
fn card_rows(old: ModelRc<ICardRow>, new: Vec<ICardRow>) -> ModelRc<ICardRow> {
    sync(
        old,
        new,
        |o, n| put(o.cards.clone(), n.cards.iter().collect()) == o.cards,
        |_, _| true,
    )
}

/// The VortexMC card: its narrowest width and the height of its picture.
const CINEMA_MIN: f32 = 300.0;
const CINEMA_PICTURE: u32 = 148;

/// The software renderer does not clip images to rounded rectangles. Cut the
/// uploaded square icon's corners before passing it to the glass layout.
pub(super) fn rounded_icon(px: &[u8], w: usize, h: usize) -> slint::Image {
    if w == 0 || h == 0 || px.len() != w * h * 4 {
        return slint::Image::default();
    }
    let mut out = px.to_vec();
    let r = w.min(h) as f32 * 0.25;
    for y in 0..h {
        for x in 0..w {
            let dx = (r - x as f32 - 0.5)
                .max(x as f32 + 0.5 - (w as f32 - r))
                .max(0.0);
            let dy = (r - y as f32 - 0.5)
                .max(y as f32 + 0.5 - (h as f32 - r))
                .max(0.0);
            let coverage = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            let a = &mut out[(y * w + x) * 4 + 3];
            *a = (*a as f32 * coverage).round() as u8;
        }
    }
    crate::ui_u4::rgba_image(&out, w, h)
}

/// The card's look: `glass` picks the glass style, and `corner` is the card's corner in logical pixels.
#[derive(Clone, Copy)]
struct CardLook {
    glass: bool,
    corner: f32,
}

/// A card's picture and icon. Both are cached: the list redraws every second while a game runs, and a card whose images
/// did not change keeps its element. The picture is cut to the look's corner.
fn cinema_art(
    cache: &mut std::collections::HashMap<String, slint::Image>,
    c: &mut ICard,
    i: &Value,
    width: f32,
    scale: f32,
    picture: bool,
    look: CardLook,
) {
    let CardLook { glass, corner } = look;
    use crate::kit::instance_icon::{face, Face};
    let image = |i: &image::RgbaImage| {
        slint::Image::from_rgba8(
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                i,
                i.width(),
                i.height(),
            ),
        )
    };
    // a resized window leaves sizes behind
    if cache.len() > 64 {
        cache.clear();
    }
    if picture {
        let loader = if i["type"] == "horizon" {
            "horizon"
        } else {
            i["loader"].as_str().unwrap_or("")
        };
        let (w, h) = (
            (width * scale).round() as u32,
            (CINEMA_PICTURE as f32 * scale).round() as u32,
        );
        let r = corner * scale;
        let key = format!("art:{loader}:{w}x{h}:{r}");
        if !cache.contains_key(&key) {
            if let Some(i) = crate::home_art::card(loader, w, h, r) {
                cache.insert(key.clone(), image(&i));
            }
        }
        c.art = cache.get(&key).cloned().unwrap_or_default();
    }
    let data = i["icon_data"]
        .as_str()
        .and_then(|s| s.split_once(','))
        .map_or("", |(_, d)| d);
    match face(i["icon"].as_str().unwrap_or(""), !data.is_empty()) {
        Face::Custom => {
            use std::hash::{Hash, Hasher};
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            data.hash(&mut hash);
            let key = format!("icon:{}:{}:{glass}", c.key, hash.finish());
            if !cache.contains_key(&key) {
                if let Some(t) = crate::ui_u4::decode_b64_png(data) {
                    let icon = if glass {
                        rounded_icon(&t.data, t.w, t.h)
                    } else {
                        crate::ui_u4::rgba_image(&t.data, t.w, t.h)
                    };
                    cache.insert(key.clone(), icon);
                }
            }
            if let Some(p) = cache.get(&key) {
                (c.icon_pic, c.has_icon_pic) = (p.clone(), true);
            }
        }
        Face::Block(k) => c.block = ss(&k),
        Face::Glyph(g) => c.icon_glyph = ss(g),
    }
}

impl Ctl {
    pub fn mount_instances(&mut self) {
        let ui = self.ui_config();
        self.list = Some(List {
            list: vec![],
            broken: vec![],
            ui: instances::State::from_ui(&ui),
        });
        if let Some(w) = self.ui() {
            w.global::<IData>().set_page(ss("instances"));
        }
        self.render_instances();
        self.refresh_instances();
    }

    pub(crate) fn refresh_instances(&mut self) {
        self.run(instances::list_instances(), |c, r| match r {
            Ok(v) => {
                let list = v["instances"].as_array().cloned().unwrap_or_default();
                let broken = v["broken"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                // The last known health answer for the cards; instances never checked arrive later through the 'health' event.
                let ids: Vec<Value> = list.iter().map(|i| i["id"].clone()).collect();
                if !ids.is_empty() {
                    c.run(
                        crate::u5::call("health_summaries", vec![Value::Array(ids)]),
                        |c, r| {
                            if let Ok(found) = r {
                                let found = found.as_object().cloned().unwrap_or_default();
                                c.core.store.set(|s| {
                                    let mut health = s.health.clone();
                                    for (k, v) in &found {
                                        if !v.is_null() {
                                            health.insert(k.clone(), v.clone());
                                        }
                                    }
                                    crate::store::AppState {
                                        health,
                                        ..s.clone()
                                    }
                                });
                            }
                        },
                    );
                }
                if let Some(l) = c.list.as_mut() {
                    l.list = list;
                    l.broken = broken;
                }
                c.render_instances();
                c.start_card_clock();
            }
            Err(e) => c.toast_error(&e.message),
        });
    }

    /// A running game's clock moves every second: redraw only while one runs.
    fn start_card_clock(&mut self) {
        let weak = self.win.clone();
        self.poll_timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_millis(1000),
            move || {
                if weak.upgrade().is_some() {
                    super::with_ctl(|c| {
                        let any = c.list.as_ref().is_some_and(|l| {
                            l.list
                                .iter()
                                .any(|i| c.running(i["id"].as_str().unwrap_or("")))
                        });
                        if any {
                            c.render_instances();
                        }
                    });
                }
            },
        );
    }

    pub fn render_instances(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(l) = self.list.as_ref() else { return };
        let st = self.core.store.get();
        let (games, health) = (&st.games, &st.health);
        let view: String = l.ui.view.clone();
        let running = |i: &Value| {
            play::is_active(&play::game_state(
                games
                    .get(i["id"].as_str().unwrap_or(""))
                    .and_then(|g| g["state"].as_str()),
                &Inst::from_value(i),
            ))
        };
        let counts = query::filter_counts(&l.list, health, &running);
        let (chips, cur) = instances::offered(&counts, &l.ui.filter);
        let mut ui_state = instances::State {
            q: l.ui.q.clone(),
            filter: cur.clone(),
            sort: l.ui.sort.clone(),
            view: view.clone(),
        };
        let shown = ui_state.shown(&l.list, health, &running);
        let d = w.global::<IData>();
        d.set_list_title(ss(&crate::i18n::t("common.instances")));
        d.set_count(ss(&instances::count_line(shown.len(), l.list.len())));
        d.set_many(instances::many(l.list.len()));
        d.set_search_label(ss(&instances::search_label()));
        d.set_import_label(ss(&instances::import_label()));
        d.set_new_label(ss(&instances::new_label()));
        d.set_filter_label(ss(&instances::filter_group_label()));
        let sorts = instances::sort_options();
        d.set_sort_options(put(
            d.get_sort_options(),
            sorts.iter().map(|s| ss(&s.1)).collect(),
        ));
        d.set_sort_index(sorts.iter().position(|s| s.0 == l.ui.sort).unwrap_or(0) as i32);
        d.set_view_options(put(
            d.get_view_options(),
            vec![
                ss(&crate::i18n::t("instances.view_grid")),
                ss(&crate::i18n::t("instances.view_list")),
            ],
        ));
        d.set_view_index(i32::from(view == "list"));
        d.set_chips_visible(!instances::chips_hidden(&chips));
        d.set_chips(put(
            d.get_chips(),
            chips
                .iter()
                .map(|c| IFilter {
                    id: ss(&c.0),
                    label: ss(&c.1),
                    on: c.2,
                })
                .collect(),
        ));
        let body = instances::body_for(l.list.len(), shown.len());
        d.set_empty(false);
        d.set_no_match(false);
        match &body {
            instances::Body::Empty { title, body } => {
                d.set_empty(true);
                d.set_empty_title(ss(title));
                d.set_empty_body(ss(body));
            }
            instances::Body::NoMatch {
                title,
                body,
                action,
            } => {
                d.set_no_match(true);
                d.set_empty_title(ss(title));
                d.set_empty_body(ss(body));
                d.set_clear_label(ss(action));
            }
            instances::Body::Cards => {}
        }
        match instances::broken_notice(&l.broken) {
            Some((t, b)) => {
                d.set_notice_title(ss(&t));
                d.set_notice_body(ss(&b));
            }
            None => d.set_notice_title(ss("")),
        }
        // cards, in rows of as many as fit; the list view is one column
        let tasks = parse_tasks(&st.tasks);
        let now = super::now_s();
        let cards: Vec<ICard> = shown
            .iter()
            .map(|i| {
                let id = i["id"].as_str().unwrap_or("");
                let inst = Inst::from_value(i);
                let gs = games.get(id);
                let gstate = gs.and_then(|g| g["state"].as_str());
                let started = gs.and_then(|g| g["started"].as_f64()).unwrap_or(0.0);
                let worst = health
                    .get(id)
                    .and_then(|h| h["worst"].as_str())
                    .unwrap_or("");
                let status = play::instance_status(&inst, gstate, started, worst, &tasks);
                let state = play::game_state(gstate, &inst);
                let pv = play::play_view(
                    &inst,
                    &state,
                    worst,
                    true,
                    &crate::i18n::t("common.play"),
                    &crate::u5::health::sev(worst)
                        .map(|s| s.0)
                        .unwrap_or_default(),
                );
                let sky = crate::chrome_parts::skyline_shape(id);
                // Leather's row: "26.2 · Fabric 0.20.1" and the outline on the current instance
                let loader = if i["type"] == "horizon" {
                    crate::i18n::t("common.horizon")
                } else if inst.loader.is_empty() {
                    String::new()
                } else {
                    format!(
                        "{} {}",
                        play::loader_name(&inst.loader),
                        inst.loader_version
                    )
                    .trim()
                    .to_string()
                };
                ICard {
                    ver: ss(&[inst.mc_version.clone(), loader]
                        .into_iter()
                        .filter(|p| !p.is_empty())
                        .collect::<Vec<_>>()
                        .join(" \u{b7} ")),
                    cur: crate::layout_pages::current_of(&l.list, None)
                        .is_some_and(|c| c["id"] == i["id"]),
                    key: ss(id),
                    name: ss(&inst.name),
                    sub: ss(&card::sub_line(i, instances::twin(&l.list, i))),
                    mark: ss(&card::type_mark(i)),
                    status_kind: ss(status.kind),
                    status_label: ss(&status.label),
                    status_id: ss(status.id),
                    sky_far: ss(&sky.far),
                    sky_near: ss(&sky.near),
                    sky_lx: sky.light.0,
                    sky_ly: sky.light.1,
                    meta: ss(&card::meta_line(i, &status, now)),
                    progress: status.progress.map_or(-1.0, |p| p as f32),
                    play_label: ss(&pv.label),
                    play_icon: ss(pv.icon),
                    play_primary: pv.primary,
                    play_enabled: pv.phase != play::Phase::Preparing,
                    glyph: ss(i["icon"]
                        .as_str()
                        .filter(|s| !s.is_empty() && *s != "custom")
                        .unwrap_or("")),
                    crit_sub: ss(&crate::layout_crit::card_sub(i)),
                    crit_meta: ss(&crate::layout_crit::row_meta(i)),
                    played: ss(&crate::layout_crit::played(i)),
                    ..Default::default()
                }
            })
            .collect();
        // Prism has one view (tiles, instances.slint): a saved "list" view of another layout must not leave it empty
        if w.global::<crate::shell::ui::Skin>().get_prism() {
            self.render_tiles(&cards);
            let _ = &mut ui_state;
            return;
        }
        if crate::layout_crit::on() {
            // Crit: a 980 px column, two cards when 718 px fit, a dashed create card after the last one
            let avail = (self.width - 56.0).clamp(CARD_MIN, 980.0);
            let list = view == "list";
            let cols = if list || avail < 718.0 { 1 } else { 2 };
            let cw = (avail - 14.0 * (cols as f32 - 1.0)) / cols as f32;
            let mut cards = cards;
            if !list {
                cards.push(ICard {
                    key: ss(crate::layout_crit::CREATE_KEY),
                    ..Default::default()
                });
                w.global::<crate::shell::ui::CritData>()
                    .set_dash(crate::layout_crit::dashed(cw, 150.0));
            }
            d.set_card_width(cw);
            d.set_card_height(if list { 72.0 } else { 174.0 });
            let rows: Vec<ICardRow> = cards
                .chunks(cols)
                .map(|c| ICardRow {
                    cards: model(c.to_vec()),
                })
                .collect();
            d.set_card_rows(card_rows(d.get_card_rows(), rows));
            return;
        }
        let leather = crate::layouts::layout_of(st.ui()) == "leatherlayout";
        let avail = if leather {
            (self.width.min(980.0 + PAD * 2.0) - PAD * 2.0).max(CARD_MIN)
        } else {
            (self.width.min(1100.0) - PAD * 2.0).max(CARD_MIN)
        };
        let cols = if view == "list" {
            1
        } else {
            (((avail + GAP) / (CARD_MIN + GAP)).floor() as usize).max(1)
        };
        let cw = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
        let mut cards = cards;
        let (mut cols, mut cw) = (cols, cw);
        let mut height = if view == "list" { 72.0 } else { 176.0 };
        if crate::u6host::unified() {
            // the Cinema cards are wider, with their loader's picture and the instance's icon
            if view != "list" {
                cols = (((avail + GAP) / (CINEMA_MIN + GAP)).floor() as usize).max(1);
                cw = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
                height = CINEMA_PICTURE as f32 + 76.0;
            } else {
                height = 68.0;
            }
            let scale = w.window().scale_factor();
            // the glass card has the theme's card corner; the solid look keeps its 14 px
            let glass = w
                .global::<crate::shell::ui::LayoutTheme>()
                .get_vortex_glass();
            let corner = if glass {
                w.global::<crate::shell::ui::Theme>().get_radius_card()
            } else {
                14.0
            };
            for (c, i) in cards.iter_mut().zip(&shown) {
                cinema_art(
                    &mut self.card_art,
                    c,
                    i,
                    cw,
                    scale,
                    view != "list",
                    CardLook { glass, corner },
                );
            }
        }
        d.set_card_width(cw);
        d.set_card_height(height);
        let rows: Vec<ICardRow> = cards
            .chunks(cols)
            .map(|c| ICardRow {
                cards: model(c.to_vec()),
            })
            .collect();
        d.set_card_rows(card_rows(d.get_card_rows(), rows));
        let _ = &mut ui_state;
    }

    pub fn on_instances_act(&mut self, scope: &str, key: &str, action: &str) -> bool {
        match (scope, action) {
            ("page", "new") => {
                self.open_new_instance();
                true
            }
            ("page", "import") => {
                if crate::layout_crit::on() {
                    // Crit's Import is a page of its own, not a menu (critlayout/import.js)
                    crate::u6host::open_import(None);
                } else {
                    self.open_import_menu();
                }
                true
            }
            ("page", "clear") => {
                if let Some(l) = self.list.as_mut() {
                    l.ui.clear();
                }
                self.render_instances();
                true
            }
            ("card", "open") => {
                self.navigate(&card::instance_hash(key, None));
                true
            }
            ("card", "play") => {
                self.play(key);
                true
            }
            ("card", "menu") => {
                self.open_card_menu(key);
                true
            }
            ("card", "mods") => {
                self.navigate(&card::instance_hash(key, Some("mods")));
                true
            }
            // Leather's row buttons (screenshots, view addons, console, folder, delete)
            ("card", "shots") => {
                self.navigate(&card::instance_hash(key, Some("screenshots")));
                true
            }
            ("card", "addons") => {
                crate::layout_leather::set_addons_view(
                    crate::skin::leather_on() || crate::layout_crit::on(),
                );
                self.navigate(&card::instance_hash(key, Some("mods")));
                true
            }
            ("card", "console") => {
                self.navigate(&card::instance_hash(key, Some("console")));
                true
            }
            ("card", "folder") => {
                self.fire(card::open_instance_folder(key));
                true
            }
            ("card", "delete") => {
                let found = self
                    .list
                    .as_ref()
                    .and_then(|l| l.list.iter().find(|i| i["id"] == key).cloned());
                if let Some(i) = found {
                    self.delete_instance_flow(key, i["name"].as_str().unwrap_or(""));
                }
                true
            }
            _ => false,
        }
    }

    /// The Play / Stop button (play.js `launch`): a block asks first, other failures are a toast.
    pub fn play(&mut self, id: &str) {
        let state = self.game_state(id).unwrap_or_else(|| "idle".into());
        if play::click_action(&state) == "stop_instance" {
            self.fire(crate::kit::calls::stop_instance(id));
        } else {
            self.launch(id, false);
        }
    }

    pub fn launch(&mut self, id: &str, confirmed: bool) {
        let idc = id.to_string();
        self.run_global(
            crate::kit::calls::launch_instance(id, confirmed, None),
            move |c, r| match r {
                Ok(res) => {
                    if let Some(m) = play::launch_notice(&res) {
                        c.toast_info(&m);
                    }
                }
                Err(e) => match play::launch_failure(&e.code, &e.message) {
                    play::LaunchFail::Blocked => c.launch_anyway_dialog(&idc, &e.details),
                    play::LaunchFail::Toast { message, goto } => {
                        c.toast_error(&message);
                        if let Some(g) = goto {
                            c.navigate(g);
                        }
                    }
                },
            },
        );
    }

    pub fn on_instances_chip(&mut self, id: &str) {
        if let Some(l) = self.list.as_mut() {
            l.ui.filter = id.into();
        }
        self.render_instances();
    }

    pub fn on_instances_choose(&mut self, scope: &str, i: i32) {
        let Some(l) = self.list.as_mut() else { return };
        let patch = if scope == "sort" {
            let v = instances::sort_options()
                .get(i as usize)
                .map_or("recent", |s| s.0);
            l.ui.sort = v.into();
            instances::commit_sort(v)
        } else {
            let v = if i == 1 { "list" } else { "grid" };
            l.ui.view = v.into();
            instances::commit_view(v)
        };
        self.commit_ui(patch);
        self.render_instances();
    }

    pub fn on_instances_search(&mut self, v: &str) {
        if let Some(l) = self.list.as_mut() {
            l.ui.q = v.into();
        }
        let weak = self.win.clone();
        self.search_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(instances::SEARCH_MS),
            move || {
                if weak.upgrade().is_some() {
                    super::with_ctl(|c| c.render_instances());
                }
            },
        );
    }

    /// The card's menu: the menu rows are shown in the dialog host as buttons (the popover layer is the kit's `float`).
    pub(crate) fn open_card_menu_pub(&mut self, id: &str) {
        self.open_card_menu(id);
    }

    fn open_card_menu(&mut self, id: &str) {
        if crate::skin::prism_on() {
            // Prism's own right-click menu; the clicked tile is the selected one
            if self
                .tiles
                .as_ref()
                .is_some_and(|v| v.sel.as_deref() == Some(id))
            {
                let at = self.anchor.unwrap_or((0.0, 0.0, 0.0, 0.0));
                return self.prism_menu("ctx", at);
            }
        }
        let Some(l) = self.list.as_ref() else { return };
        let Some(i) = l.list.iter().find(|i| i["id"] == id).cloned() else {
            return;
        };
        let name = i["name"].as_str().unwrap_or("").to_string();
        let idc = id.to_string();
        let items = card::actions();
        self.menu_dialog(&card::more_label(&name), items, move |c, a| {
            c.card_action(&idc, &i, a)
        });
    }

    fn card_action(&mut self, id: &str, inst: &Value, a: card::Action) {
        match card::effect(&a, id) {
            card::Effect::Go(h) => self.navigate(&h),
            card::Effect::Call(call) => self.fire(call),
            card::Effect::Dialog("rename") => {
                self.rename_dialog(id, inst["name"].as_str().unwrap_or(""))
            }
            card::Effect::Dialog("icon") => {
                self.icon_dialog(id, inst["icon"].as_str().unwrap_or(""))
            }
            card::Effect::Dialog(_) => {
                self.delete_instance_flow(id, inst["name"].as_str().unwrap_or(""))
            }
        }
    }

    fn open_import_menu(&mut self) {
        let items: Vec<_> = instances::import_menu()
            .into_iter()
            .map(|(e, k)| (e, Some(k)))
            .collect();
        self.menu_dialog(
            &instances::import_label(),
            items,
            |c, k| match super::IMPORT.get() {
                // the import flows (wizard, zip, modpack file) are U6's dialogs: the page asks them to open
                Some(open) => open(k),
                None => c.toast_info(&match k {
                    instances::ImportKind::Launcher => {
                        crate::i18n::t("instances.import_from_launcher")
                    }
                    instances::ImportKind::InstanceZip => {
                        crate::i18n::t("instances.import_instance_zip")
                    }
                    instances::ImportKind::Modpack => crate::i18n::t("instances.import_modpack"),
                }),
            },
        );
    }

    /// New instance (pages/instances/new.js): the form dialog.
    pub fn open_new_instance(&mut self) {
        self.new_instance_dialog();
    }
}
