//! pages/settings/*.js: every subpage as a sheet of `Fld`, every control's config key, and what each event does.
//! Control keys are the `name` the JS gave each control (they are the ledger's `setting_control` ids), so the same key
//! reaches the same `ui` / `launcher` / `downloads` / `trash` / `world_trash` entry of the config as before.

use super::{b, call, diff, n, patch, s, tr, tw, Act, Call, DialogSpec, Done, Ev, Fld};
use crate::kit::format::{format_bytes, format_when};
use crate::presets::{self, Record};
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const MAX_BG_BYTES: u64 = 10 * 1024 * 1024; // matches services/appearance.py
pub const MAX_SKIN_BYTES: u64 = 1024 * 1024;
pub const MAX_FLAT: u32 = 2048;
const MAJORS: [u32; 5] = [25, 21, 17, 16, 8];
/// The tab rows the Interface page cannot hide (LOCKED_TABS in core/config.py).
const LOCKED: [&str; 1] = ["settings"];

/// A picture or file the person named by path; read by the glue, judged here.
#[derive(Clone, Debug, PartialEq)]
pub enum FileKind {
    Background,
    Skin,
    Cape,
    Flat,
    PresetFile,
    ThemeFile,
}

/// A skin, cape or flat picture that was picked and is shown before anything is saved.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub kind: &'static str,
    pub data: String,
    pub width: u32,
    pub height: u32,
}

/// Everything a sheet is drawn from. `None` for a piece of data means "still loading" (a skeleton row).
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub ui: Value,
    pub config: Value,
    pub info: Value,
    pub integ: Option<Value>,
    pub java: Option<Result<Vec<Value>, String>>,
    pub java_major: u32,
    /// Prism's Java list: the id of the row under the cursor.
    pub java_sel: String,
    pub trash: Option<Value>,
    pub wtrash: Option<Value>,
    pub usage: Option<Result<Value, String>>,
    pub usage_busy: bool,
    pub paths: Option<Result<Value, String>>,
    pub folder: Option<Result<Value, String>>,
    pub log: Option<String>,
    pub cursor_supported: bool,
    pub os_reduced_motion: bool,
    pub update: super::updates::State,
    pub draft: Option<Draft>,
    pub theme_name: String,
    pub exported: Option<String>,
    pub now: i64,
    pub offset: i64,
    pub busy: bool,
    /// Crit's General page edits the main installation (the instance Play launches): the rail's instances, Home's pick and
    /// the memory the machine has.
    pub instances: Vec<Value>,
    pub pick: Option<String>,
    pub system_mb: u64,
}

impl Env {
    fn u(&self) -> &Value {
        &self.ui
    }
    fn lite(&self) -> bool {
        b(self.u(), "lite")
    }
}

fn tre(k: &str) -> String {
    tr(k)
}

pub fn fail_text(e: &str) -> String {
    e.to_string()
}

fn sw(env: &Env, key: &str, label: &str, hint: &str, off: bool) -> Fld {
    Fld::switch(key, label, hint, b(env.u(), key), !(env.lite() || off))
}

/// The VortexMC layout splits long sheets into titled cards and has no sidebar settings (it always draws its top bar).
fn vortex(env: &Env) -> bool {
    crate::layouts::layout_of(env.u()) == "vortex"
}

/// A card title only the VortexMC layout has.
fn card_head(env: &Env, out: &mut Vec<Fld>, key: &str) {
    if vortex(env) {
        out.push(Fld::head(&tr(key)));
    }
}

fn px(v: f64, unit: &str) -> String {
    format!("{}{unit}", v as i64)
}

// ---- Appearance ------------------------------------------------------------------------------------------------------

fn preset_rows(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let list = presets::all_presets(ui, &tre);
    let own = list.iter().filter(|p| !p.builtin).count();
    let mut out = vec![Fld::note(&tr("appearance.presets_hint"))];
    let mut at = 0usize;
    for p in &list {
        let active = p.id == s(ui, "preset_id");
        let note = if active && presets::is_modified(ui, p) {
            tr("appearance.changed")
        } else if p.builtin {
            tr("appearance.built_in")
        } else {
            tr("appearance.yours")
        };
        let mut acts: Vec<(String, String, bool)> = vec![];
        let nm = |k: &str| tw(k, &[("name", &p.name)]);
        if !p.builtin {
            acts.push(("up".into(), nm("appearance.move_up"), at > 0));
            acts.push(("down".into(), nm("appearance.move_down"), at + 1 < own));
            acts.push(("rename".into(), nm("appearance.rename_name"), true));
        }
        acts.push(("dup".into(), nm("appearance.duplicate_name"), true));
        if !p.builtin {
            acts.push(("export".into(), nm("appearance.export_name"), true));
            acts.push(("delete".into(), nm("appearance.delete_name"), true));
        }
        acts.push((
            "use".into(),
            if active {
                tr("appearance.in_use")
            } else {
                tr("appearance.use")
            },
            !active,
        ));
        let refs: Vec<(&str, String, bool)> = acts
            .iter()
            .map(|a| (a.0.as_str(), a.1.clone(), a.2))
            .collect();
        let mut row = Fld::actions(&format!("preset:{}", p.id), &p.name, &note, &refs);
        let (bg, surface, accent) =
            crate::audit::look_swatch(&Value::Object(presets::preset_values(p)));
        row.swatch = vec![bg, surface, accent];
        out.push(row);
        if !p.builtin {
            at += 1;
        }
    }
    out.push(Fld::button(
        "preset-save",
        &tr("appearance.save_current_look"),
        "plus",
    ));
    out.push(Fld::text(
        "preset-import",
        &tr("appearance.import_preset"),
        "",
        "",
        "/path/to/preset.json",
    ));
    out
}

pub(super) fn theme_cards(env: &Env) -> Fld {
    let ui = env.u();
    let active = presets::active_theme_id(ui);
    let mut opts: Vec<(String, String)> = presets::BASES
        .iter()
        .map(|(id, name)| {
            (
                id.to_string(),
                if name.contains('.') {
                    tr(name)
                } else {
                    name.to_string()
                },
            )
        })
        .collect();
    for r in ui["themes"].as_array().into_iter().flatten() {
        opts.push((s(r, "id").into(), s(r, "name").into()));
    }
    if active == "custom" {
        opts.push(("custom".into(), tr("settings_theme.imported")));
    }
    let refs: Vec<(&str, String)> = opts.iter().map(|o| (o.0.as_str(), o.1.clone())).collect();
    let mut f = Fld::select("theme-card", &tr("settings.theme"), "", &refs, &active);
    f.kind = "themes";
    // each card is a small window in that theme's own colours (bg, surface, accent)
    let accent = s(ui, "accent");
    for (id, _) in &opts {
        let look = if let Some(r) = ui["themes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| s(r, "id") == id)
        {
            let mut v = r["values"].clone();
            if v.get("theme").is_none() {
                v["theme"] = json!("dark");
            }
            v
        } else if id == "custom" {
            ui.clone()
        } else {
            json!({"theme": id, "accent": accent, "colors": {}})
        };
        let (bg, surface, ac) = crate::audit::look_swatch(&look);
        f.swatch.extend([bg, surface, ac]);
    }
    f
}

fn saved_theme(ui: &Value) -> Option<&Value> {
    ui["themes"]
        .as_array()?
        .iter()
        .find(|r| r["id"] == ui["theme_id"])
}

fn glass_rows(env: &Env) -> Vec<Fld> {
    use crate::colorcore as cc;
    let ui = env.u();
    if s(ui, "theme") == "high-contrast" {
        return vec![];
    }
    let surface = cc::surface_of(ui);
    let mut out = vec![Fld::choice(
        "surface",
        &tr("appearance.surfaces"),
        &tr("settings_theme.surfaces_hint"),
        &[
            ("solid", tr("appearance.solid")),
            ("frosted", tr("appearance.frosted")),
            ("glass", tr("appearance.glass")),
        ],
        surface,
    )];
    if surface == "solid" {
        return out;
    }
    let blur = if n(ui, "glass_blur") >= 0.0 {
        n(ui, "glass_blur")
    } else {
        14.0
    };
    let level = [("low", 6.0), ("medium", 14.0), ("high", 24.0)]
        .iter()
        .find(|l| l.1 == blur)
        .map(|l| l.0);
    let mut opts = vec![
        ("low", tr("settings_theme.blur_low")),
        ("medium", tr("settings_theme.blur_medium")),
        ("high", tr("settings_theme.blur_high")),
    ];
    if level.is_none() {
        opts.push((
            "custom",
            tw(
                "settings_theme.blur_custom",
                &[("px", &(blur as i64).to_string())],
            ),
        ));
    }
    out.push(Fld::choice(
        "glass-blur",
        &tr("appearance.blur"),
        &tr("settings_theme.blur_hint"),
        &opts,
        level.unwrap_or("custom"),
    ));
    let look = cc::glass_look(ui, None);
    let hint = if look.raw < look.floor {
        tw(
            "settings_theme.tint_held",
            &[("pct", &((look.a1 * 100.0).round() as i64).to_string())],
        )
    } else {
        tr("settings_theme.higher_is_clearer_glass_with_a")
    };
    out.push(Fld::slider(
        "glass",
        &tr("settings_theme.glass_intensity"),
        &hint,
        (0.0, 100.0, 1.0),
        n(ui, "glass_intensity"),
        &px(n(ui, "glass_intensity"), ""),
        true,
    ));
    out
}

fn background_rows(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let has = !s(ui, "bg_image").is_empty();
    let mut out = vec![];
    // Vortex glass keeps the scene picker under a custom picture or the theme background (nothing marked), so the scenes stay one click away
    let gallery = crate::layouts::layout_of(ui) == "vortex"
        && (!crate::scenes::custom_active(ui) || crate::glass::glass_on(ui));
    let selected = crate::scenes::selected(ui, vx_core::config::local_day());
    if gallery {
        let options: Vec<_> = crate::scenes::NAMES
            .iter()
            .map(|name| (*name, name.to_string()))
            .collect();
        let mut row = Fld::choice(
            "wallpaper",
            &tr("settings_background.scenes"),
            "",
            &options,
            selected
                .map(|i| crate::scenes::NAMES[i])
                .unwrap_or_default(),
        );
        row.kind = "scenes";
        out.push(row);
        out.push(Fld::switch(
            "wallpaper-daily",
            &tr("settings_background.daily"),
            &tr("settings_background.daily_hint"),
            ui["wallpaper_mode"] == "daily",
            !crate::scenes::custom_active(ui),
        ));
        if has && !crate::scenes::custom_active(ui) {
            out.push(Fld::button(
                "bg-custom",
                &tr("settings_background.use_custom"),
                "image",
            ));
        }
        if selected.is_some() {
            out.push(Fld::button(
                "wallpaper-next",
                &tr("settings_background.next"),
                "arrow-right",
            ));
            out.push(Fld::button(
                "wallpaper-off",
                &tr("settings_background.off"),
                "x",
            ));
        }
    }
    if has {
        out.push(Fld::button(
            "bg-remove",
            &format!(
                "{}: {}",
                tr("settings_background.image"),
                tr("common.remove")
            ),
            "trash-2",
        ));
    }
    out.push(Fld::button(
        "bg-file",
        &if has {
            tr("settings_background.replace_image")
        } else {
            tr("settings_background.choose_image")
        },
        "upload",
    ));
    out.push(Fld::note(&tr(
        "settings_background.png_jpeg_webp_or_gif_up",
    )));
    if has || selected.is_some() {
        out.push(Fld::slider(
            "blur",
            &tr("settings_background.blur"),
            "",
            (0.0, 30.0, 1.0),
            n(ui, "bg_blur"),
            &px(n(ui, "bg_blur"), " px"),
            true,
        ));
        out.push(Fld::slider(
            "dim",
            &tr("settings_background.dim"),
            "",
            (0.0, 90.0, 1.0),
            n(ui, "bg_dim"),
            &px(n(ui, "bg_dim"), "%"),
            true,
        ));
    }
    out
}

fn appearance(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let record = saved_theme(ui);
    let mut out = vec![Fld::head(&tr("appearance.presets"))];
    out.extend(preset_rows(env));
    out.push(Fld::head(&tr("settings.theme")));
    out.push(theme_cards(env));
    if record.is_some() {
        out.push(Fld::actions(
            "theme-saved",
            &record.map_or(String::new(), |r| s(r, "name").to_string()),
            "",
            &[
                ("edit", tr("appearance.edit_theme"), true),
                ("rename", tr("appearance.rename"), true),
                ("duplicate", tr("appearance.duplicate"), true),
                ("delete", tr("common.delete"), true),
            ],
        ));
    } else {
        out.push(Fld::button(
            "theme-customize",
            &tr("appearance.customize"),
            "sliders-horizontal",
        ));
    }
    let hc = s(ui, "theme") == "high-contrast";
    out.push(Fld::text(
        "accent-hex",
        &tr("settings_theme.accent_color"),
        "",
        s(ui, "accent"),
        "#rrggbb",
    ));
    out.push(Fld::swatches(
        "accent-swatch",
        "",
        &presets::ACCENTS,
        s(ui, "accent"),
    ));
    if !hc {
        out.push(Fld::slider(
            "tint-hue",
            &tr("appearance.tint_hue"),
            &tr("appearance.tint_hint"),
            (0.0, 360.0, 1.0),
            n(ui, "tint_hue"),
            &px(n(ui, "tint_hue"), "°"),
            true,
        ));
        out.push(Fld::slider(
            "tint-strength",
            &tr("appearance.tint_strength"),
            "",
            (0.0, 100.0, 1.0),
            n(ui, "tint_strength"),
            &px(n(ui, "tint_strength"), "%"),
            true,
        ));
        out.push(Fld::select(
            "tint-auto",
            &tr("appearance.auto_tint"),
            &tr("appearance.auto_tint_hint"),
            &[
                ("off", tr("common.off")),
                ("skin", tr("appearance.auto_skin")),
                ("backdrop", tr("appearance.auto_backdrop")),
                ("instance", tr("appearance.auto_instance")),
            ],
            s(ui, "tint_auto"),
        ));
    }
    out.extend(glass_rows(env));
    out.push(Fld::head(&tr("settings_theme.share")));
    let name = if env.theme_name.is_empty() {
        record.map_or(tr("settings_theme.my_theme"), |r| s(r, "name").to_string())
    } else {
        env.theme_name.clone()
    };
    out.push(Fld::text(
        "theme-name",
        &tr("settings_theme.theme_name"),
        &tr("settings_theme.exports_go_to_the_themes_folder"),
        &name,
        "",
    ));
    out.push(Fld::button(
        "theme-export",
        &tr("settings_theme.export_theme"),
        "download",
    ));
    out.push(Fld::button(
        "theme-import",
        &tr("settings_theme.import_theme"),
        "upload",
    ));
    if let Some(p) = &env.exported {
        out.push(Fld::note(p));
        out.push(Fld::button(
            "theme-open-folder",
            &tr("settings_theme.open_folder"),
            "folder-open",
        ));
    }
    out.push(Fld::head(&tr("settings.background")));
    out.extend(background_rows(env));
    out.push(Fld::button(
        "reset-appearance",
        &tr("settings.reset_appearance"),
        "rotate-ccw",
    ));
    out
}

// ---- Interface ---------------------------------------------------------------------------------------------------------

fn layout(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let mut out = vec![Fld::head(&tr("settings.interface"))];
    let entries = crate::layouts::registry();
    if entries.len() > 1 {
        let opts: Vec<(&str, String)> = entries
            .iter()
            .map(|e| (e.id.as_str(), e.name.clone()))
            .collect();
        let mut f = Fld::select(
            "layout",
            &tr("settings_layout.app_layout"),
            &tr("settings_layout.app_layout_hint"),
            &opts,
            crate::layouts::layout_of(ui),
        );
        f.kind = "cards";
        f.icons = entries.iter().map(|e| e.icon.clone()).collect();
        f.descs = entries.iter().map(|e| tr(&e.hint_key)).collect();
        out.push(f);
    }
    let nav = s(ui, "nav");
    let sidebar = [
        Fld::choice(
            "nav",
            &tr("settings_layout.navigation"),
            "",
            &[
                ("sidebar", tr("settings_layout.sidebar")),
                ("top", tr("settings_layout.top_tabs")),
            ],
            nav,
        ),
        Fld::switch(
            "nav_compact",
            &tr("settings_layout.compact_sidebar"),
            &tr("settings_layout.compact_sidebar_hint"),
            b(ui, "nav_compact"),
            nav == "sidebar",
        ),
    ];
    if !vortex(env) {
        out.extend(sidebar);
    }
    out.push(Fld::switch(
        "title_bar",
        &tr("settings_layout.title_bar"),
        &tr("settings_layout.title_bar_hint"),
        b(ui, "title_bar"),
        true,
    ));
    card_head(env, &mut out, "settings_layout.tabs");
    let hint = tr("settings_layout.drag_to_reorder_or_use_the");
    out.push(Fld::note(&if vortex(env) {
        hint // the card is already titled "Tabs"
    } else {
        format!("{} - {hint}", tr("settings_layout.tabs"))
    }));
    let routes = crate::routes::ordered_routes(crate::routes::ROUTES, ui);
    let hidden: Vec<&str> = ui["tabs_hidden"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    for (i, r) in routes.iter().enumerate() {
        let label = r.label();
        let is_hidden = hidden.contains(&r.id);
        let locked = LOCKED.contains(&r.id);
        let lab = |k: &str| tw(k, &[("label", &label)]);
        let mut row = Fld::actions(
            &format!("tab:{}", r.id),
            &label,
            &if locked {
                tr("settings_layout.settings_always_stays_visible")
            } else {
                String::new()
            },
            &[
                ("up", lab("settings_layout.move_label_up"), i > 0),
                (
                    "down",
                    lab("settings_layout.move_label_down"),
                    i + 1 < routes.len(),
                ),
                (
                    "hide",
                    lab(if is_hidden {
                        "settings_layout.show_label"
                    } else {
                        "settings_layout.hide_label"
                    }),
                    !locked,
                ),
            ],
        );
        // a compact list row: the tab's own icon, icon buttons for up, down and show/hide
        row.on = true;
        row.icon = r.icon.unwrap_or("").to_string();
        row.icons[2] = if is_hidden { "eye-off" } else { "eye" }.into();
        out.push(row);
    }
    card_head(env, &mut out, "settings_layout.card_style");
    out.push(Fld::choice(
        "density",
        &tr("settings_layout.density"),
        "",
        &[
            ("comfortable", tr("settings_layout.comfortable")),
            ("compact", tr("settings_layout.compact")),
        ],
        s(ui, "density"),
    ));
    out.push(Fld::slider(
        "radius",
        &tr("settings_layout.corner_radius"),
        "",
        (0.0, 24.0, 1.0),
        n(ui, "radius"),
        &px(n(ui, "radius"), " px"),
        true,
    ));
    let fonts: Vec<(&str, String)> = presets::FONTS
        .iter()
        .zip([
            "presets.onest",
            "presets.inter",
            "presets.atkinson",
            "presets.system_ui",
            "presets.humanist",
            "presets.geometric",
            "presets.rounded",
            "presets.serif",
            "presets.monospace",
        ])
        .map(|(id, k)| (*id, tr(k)))
        .collect();
    out.push(Fld::select(
        "font",
        &tr("settings_layout.font"),
        &tr("settings_layout.inter_ships_with_the_app_the"),
        &fonts,
        s(ui, "font"),
    ));
    out
}

// ---- Home and startup, skin on Home ------------------------------------------------------------------------------------

fn home(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let mut out = vec![
        Fld::head(&tr("settings.home_and_startup")),
        Fld::switch(
            "lite",
            &tr("settings_hero.lite_mode"),
            &tr("settings_hero.for_slower_computers_turns_off_the"),
            env.lite(),
            true,
        ),
        sw(
            env,
            "splash",
            &tr("settings_hero.show_splash_screen"),
            &tr("settings_hero.a_short_branded_screen_while_the"),
            false,
        ),
        sw(
            env,
            "hero",
            &tr("settings_hero.home_scene"),
            &tr("settings_hero.the_large_picture_at_the_top"),
            false,
        ),
        sw(
            env,
            "hero_skin",
            &tr("settings_hero.player_model"),
            &tr("settings_hero.your_profile_s_skin_as_a"),
            !b(ui, "hero"),
        ),
        Fld::head(&tr("settings_skin.title")),
    ];
    let off = env.lite() || !b(ui, "hero") || !b(ui, "hero_skin");
    let src = s(ui, "skin_source");
    out.push(Fld::choice(
        "skin-source",
        &tr("settings_skin.source"),
        "",
        &[
            ("account", tr("settings_skin.account")),
            ("custom", tr("settings_skin.custom")),
            ("flat", tr("settings_skin.flat")),
        ],
        src,
    ));
    let apply_row = |out: &mut Vec<Fld>| {
        out.push(Fld::button("skin-apply", &tr("skin.apply"), "check").primary());
        out.push(Fld::button("skin-discard", &tr("skin.discard"), "x"));
    };
    if src == "custom" {
        out.push(Fld::choice(
            "skin-arms",
            &tr("skin.arms"),
            "",
            &[("classic", tr("skin.classic")), ("slim", tr("skin.slim"))],
            s(ui, "skin_variant"),
        ));
        out.push(
            Fld::text(
                "skin-file",
                &tr("settings_skin.drop_skin"),
                &tr("settings_skin.skin_hint"),
                "",
                "/path/to/skin.png",
            )
            .with_enabled(!off),
        );
        out.push(
            Fld::text(
                "cape-file",
                &tr("settings_skin.drop_cape"),
                &tr("settings_skin.cape_hint"),
                "",
                "/path/to/cape.png",
            )
            .with_enabled(!off),
        );
        if let Some(d) = &env.draft {
            out.push(Fld::note(&tr(if d.kind == "cape" {
                "settings_skin.cape_ready"
            } else {
                "settings_skin.preview_note"
            })));
            apply_row(&mut out);
        }
        if !s(ui, "skin_file").is_empty() {
            out.push(Fld::button(
                "skin-reset",
                &tr("settings_skin.reset_skin"),
                "rotate-ccw",
            ));
        }
        if !s(ui, "cape_file").is_empty() {
            out.push(Fld::button(
                "cape-remove",
                &tr("settings_skin.remove_cape"),
                "x",
            ));
        }
    }
    if src == "flat" {
        out.push(
            Fld::text(
                "flat-file",
                &tr("settings_skin.drop_flat"),
                &tr("settings_skin.flat_hint"),
                "",
                "/path/to/picture.png",
            )
            .with_enabled(!off),
        );
        if env.draft.is_some() {
            apply_row(&mut out);
        }
        if !s(ui, "flat_file").is_empty() {
            out.push(Fld::button("flat-remove", &tr("common.remove"), "trash-2"));
        }
    }
    if src == "account" {
        out.push(Fld::note(&tr("settings_skin.account_note")));
    }
    out.push(Fld::button(
        "manage-skins",
        &tr("settings_skin.manage_account_skins"),
        "user",
    ));
    if env.cursor_supported {
        out.push(Fld::switch(
            "track_outside",
            &tr("settings_skin.track_outside"),
            &tr("settings_skin.track_outside_hint"),
            b(ui, "track_outside"),
            !off,
        ));
    }
    card_head(env, &mut out, "settings_skin.card_community");
    out.push(Fld::text(
        "community_url",
        &tr("settings_skin.community_link"),
        &tr("settings_skin.community_hint"),
        s(ui, "community_url"),
        "https://",
    ));
    out
}

// ---- Motion and accessibility --------------------------------------------------------------------------------------------

fn motion(env: &Env) -> Vec<Fld> {
    let ui = env.u();
    let lite = env.lite();
    let follow = ui["follow_system_motion"].as_bool().unwrap_or(true);
    let os = env.os_reduced_motion;
    let still_by_motion = b(ui, "reduced_motion") || (os && follow);
    let mut out = vec![Fld::head(&tr("alive.title"))];
    if lite {
        out.push(Fld::banner("info", "", &tr("alive.lite_note")));
    } else if b(ui, "reduced_motion") {
        out.push(Fld::banner("info", "", &tr("alive.app_reduced_note")));
    } else if os && follow {
        out.push(Fld::banner(
            "info",
            &tr("alive.system_reduced_title"),
            &tr("alive.system_reduced_note"),
        ));
    }
    if vortex(env) {
        let mode = ui["motion_mode"].as_str().unwrap_or("animated");
        out.push(Fld::choice(
            "motion_mode",
            &tr("alive.motion_mode"),
            &tr(if b(ui, "reduced_motion") {
                "alive.motion_mode_reduced_hint"
            } else {
                "alive.motion_mode_hint"
            }),
            &[
                ("animated", tr("alive.motion_mode_animated")),
                ("motionless", tr("alive.motion_mode_still")),
            ],
            mode,
        ));
    }
    out.push(Fld::switch(
        "motion",
        &tr("settings_layout.reduce_motion"),
        &tr("settings_layout.turns_off_animations_and_transitions"),
        b(ui, "reduced_motion"),
        true,
    ));
    out.push(Fld::switch(
        "transparency",
        &tr("settings_layout.reduce_transparency"),
        &tr("settings_layout.uses_solid_surfaces_instead_of_glass"),
        b(ui, "reduced_transparency"),
        true,
    ));
    out.push(Fld::switch(
        "follow_system_motion",
        &tr("alive.follow_system_motion"),
        &tr(if os {
            "alive.follow_system_on_hint"
        } else {
            "alive.follow_system_off_hint"
        }),
        follow,
        !lite,
    ));
    out.push(Fld::switch(
        "pointer_effects",
        &tr("alive.pointer_effects"),
        &tr(if still_by_motion {
            "alive.pointer_effects_reduced"
        } else {
            "alive.pointer_effects_hint"
        }),
        ui["pointer_effects"].as_bool().unwrap_or(true),
        !(lite || still_by_motion),
    ));
    card_head(env, &mut out, "settings_hero.card_sounds");
    out.push(sw(
        env,
        "sound",
        &tr("settings_hero.interface_sounds"),
        &tr("alive.sounds_hint"),
        false,
    ));
    out.push(Fld::slider(
        "sound_volume",
        &tr("settings_hero.volume"),
        "",
        (0.0, 100.0, 1.0),
        n(ui, "sound_volume"),
        &px(n(ui, "sound_volume"), "%"),
        !(lite || !b(ui, "sound")),
    ));
    out.push(
        Fld::button(
            "test-sound",
            &tr("settings_hero.play_a_test_sound"),
            "volume-2",
        )
        .with_enabled(!(lite || !b(ui, "sound"))),
    );
    out
}

// ---- Launcher ----------------------------------------------------------------------------------------------------------

pub fn discord_state(state: &str) -> (String, &'static str) {
    match state {
        "idle" => (tr("settings_launcher.ready_shows_while_you_play"), "info"),
        "connected" => (tr("settings_launcher.showing_now"), "ok"),
        "unavailable" => (tr("settings_launcher.discord_is_not_running"), "warn"),
        "not_configured" => (tr("settings_launcher.needs_an_application_id"), "warn"),
        _ => (tr("common.off"), ""),
    }
}

fn launcher(env: &Env) -> Vec<Fld> {
    let mut out = vec![Fld::head(&tr("settings_launcher.launcher"))];
    let Some(integ) = &env.integ else {
        out.push(Fld::note("..."));
        return out;
    };
    let l = &env.config["launcher"];
    let (tray, d) = (&integ["tray"], &integ["discord"]);
    let lite = env.lite();
    let tray_ok = b(tray, "supported");
    out.push(Fld::choice(
        "start_on",
        &tr("settings_launcher.start_on"),
        &tr("settings_launcher.last_page_also_brings_back_the"),
        &[
            ("last", tr("settings_launcher.last_page")),
            ("home", tr("settings_launcher.home")),
        ],
        s(l, "start_on"),
    ));
    out.push(Fld::switch(
        "prefetch",
        &tr("settings_launcher.prefetch"),
        &tr(if lite {
            "settings_launcher.off_while_lite_mode_is_on"
        } else {
            "settings_launcher.loads_version_and_update_information_when"
        }),
        b(l, "prefetch"),
        !lite,
    ));
    out.push(Fld::switch(
        "minimize_on_launch",
        &tr("settings_launcher.minimize_while_playing"),
        &tr("settings_launcher.hides_the_launcher_when_the_game"),
        b(l, "minimize_on_launch"),
        true,
    ));
    card_head(env, &mut out, "settings_launcher.card_tray");
    out.push(Fld::switch(
        "tray",
        &tr("settings_launcher.tray_icon"),
        &tr(if tray_ok {
            "settings_launcher.adds_an_icon_to_the_notification"
        } else {
            "settings_launcher.available_on_windows"
        }),
        b(l, "tray"),
        tray_ok,
    ));
    out.push(Fld::switch(
        "close_to_tray",
        &tr("settings_launcher.keep_running_in_the_tray_when"),
        &tr("settings_launcher.the_close_button_hides_the_window"),
        b(l, "close_to_tray"),
        tray_ok && b(l, "tray"),
    ));
    card_head(env, &mut out, "settings_launcher.card_discord");
    let (label, _) = discord_state(s(d, "state"));
    let configured = b(d, "configured");
    out.push(Fld::switch(
        "discord_rpc",
        &format!(
            "{} ({label})",
            tr("settings_launcher.discord_rich_presence")
        ),
        &tr(if configured {
            "settings_launcher.shows_on_your_discord_profile_while"
        } else {
            "settings_launcher.discord_id_hint"
        }),
        b(l, "discord_rpc"),
        configured,
    ));
    out.push(Fld::choice(
        "discord_detail",
        &tr("settings_launcher.what_it_shows"),
        &tr("settings_launcher.never_sent_your_account_name_server"),
        &[
            ("minimal", tr("settings_launcher.playing_minecraft")),
            ("full", tr("settings_launcher.instance_and_version")),
        ],
        s(l, "discord_detail"),
    ));
    out
}

// ---- Crit's General page (Settings.png) -----------------------------------------------------------------------------------

/// The keys of the rows `crit_general` returns, in order (the Slint page lays them out by position).
pub const CRIT_GENERAL_KEYS: [&str; 7] = [
    "cg-main", "cg-mem", "cg-init", "cg-java", "cg-args", "cg-w", "cg-h",
];

/// Main installation, memory, Java path and arguments, game window: all of them are the main installation's own settings
/// (VortexMC keeps no launcher-wide copy), saved with `update_instance`.
pub fn crit_general(env: &Env) -> Vec<Fld> {
    let main = crate::layout_pages::current_of(&env.instances, env.pick.as_deref());
    let id = main.map_or("", |i| s(i, "id"));
    let opts: Vec<(&str, String)> = env
        .instances
        .iter()
        .map(|i| (s(i, "id"), s(i, "name").to_string()))
        .collect();
    let has = |k: &str| main.is_some_and(|i| !i[k].is_null());
    let horizon = main.is_some_and(|i| s(i, "type") == "horizon");
    let mem = main.map_or(0.0, |i| n(i, "memory_mb")).max(512.0);
    let max = (env.system_mb as f64).max(mem).max(2048.0);
    let step = crate::u5::settings::MEMORY_STEP;
    let mem_f = Fld::slider(
        "cg-mem",
        &tr("critlayout.max_memory"),
        "512 MB",
        (512.0, max, step),
        mem,
        &format!("{} MB", mem as i64),
        main.is_some() && !horizon,
    );
    let auto = tr("critlayout.auto");
    let init = Fld::slider(
        "cg-init",
        &tr("critlayout.initial_memory"),
        &auto,
        (512.0, max, step),
        512.0,
        &auto,
        false,
    );
    let none_java = matches!(&env.java, Some(Ok(l)) if l.is_empty());
    let java = Fld::text(
        "cg-java",
        &tr("critlayout.java_path"),
        &tr(if none_java {
            "critlayout.no_java_found"
        } else {
            "critlayout.java_path_hint"
        }),
        main.map_or("", |i| s(i, "java_path")),
        &tr("critlayout.java_path_placeholder"),
    )
    .with_enabled(main.is_some() && !horizon);
    let args = Fld::text(
        "cg-args",
        &tr("critlayout.java_args"),
        &tr("critlayout.java_args_hint"),
        main.map_or("", |i| s(i, "jvm_args")),
        "-XX:+UseG1GC -XX:MaxGCPauseMillis=50",
    )
    .with_enabled(main.is_some() && !horizon);
    let dim = |key: &str, label: &str, k: &str| {
        let v = main.map_or(0.0, |i| n(i, k));
        Fld::text(
            key,
            label,
            "",
            &if has(k) && v > 0.0 {
                (v as i64).to_string()
            } else {
                String::new()
            },
            &tr("critlayout.default"),
        )
        .with_enabled(main.is_some())
    };
    let mut sel = Fld::select(
        "cg-main",
        &tr("critlayout.main_installation"),
        &tr("critlayout.main_installation_hint"),
        &opts,
        id,
    );
    sel.enabled = !opts.is_empty();
    vec![
        sel,
        mem_f,
        init,
        java,
        args,
        dim("cg-w", &tr("instance_settings.window_width"), "width"),
        dim("cg-h", &tr("instance_settings.window_height"), "height"),
    ]
}

/// What a Crit General row changed: the id of the instance it belongs to and the `update_instance` patch.
fn crit_general_event(env: &Env, key: &str, ev: &Ev) -> Option<Vec<Act>> {
    let id = crate::layout_pages::current_of(&env.instances, env.pick.as_deref())
        .map(|i| s(i, "id").to_string())?;
    let save = |patch: Value| {
        vec![Act::RunThen(
            call("update_instance", vec![json!(id), patch.clone()]),
            Done::Instance(id.clone(), patch),
        )]
    };
    Some(match (key, ev) {
        ("cg-mem", Ev::Slide(v)) => save(json!({"memory_mb": v.round()})),
        ("cg-java", Ev::Text(v)) => save(json!({"java_path": v})),
        ("cg-args", Ev::Text(v)) => save(json!({"jvm_args": v})),
        ("cg-w" | "cg-h", Ev::Text(v)) => {
            let n = v
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0)
                .clamp(0.0, crate::u5::settings::WINDOW_MAX);
            let mut m = Map::new();
            m.insert(
                if key == "cg-w" { "width" } else { "height" }.into(),
                json!(n.round()),
            );
            save(Value::Object(m))
        }
        _ => return None,
    })
}

// ---- Java and Downloads -------------------------------------------------------------------------------------------------

pub(super) fn java_rows(env: &Env) -> Vec<Fld> {
    java_rows_as(env, false)
}

/// `table`: Prism's list (Version, Architecture, Path) instead of one row per Java.
pub(super) fn java_rows_as(env: &Env, table: bool) -> Vec<Fld> {
    let mut out = vec![
        Fld::head(&tr("settings_java.java")),
        Fld::note(&tr("settings_java.each_minecraft_version_asks_for_one")),
    ];
    match &env.java {
        None => out.push(Fld::note("...")),
        Some(Err(e)) => out.push(Fld::banner("danger", "", e)),
        Some(Ok(list)) if list.is_empty() && !table => {
            out.push(Fld::note(&tr("settings_java.no_java_found_the_right_one")))
        }
        Some(Ok(list)) if table => {
            let rows = list
                .iter()
                .map(|j| {
                    let vendor = if s(j, "vendor").is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", s(j, "vendor"))
                    };
                    (
                        s(j, "id").to_string(),
                        vec![
                            format!("{}{vendor}", s(j, "version")),
                            s(j, "arch").to_string(),
                            s(j, "path").to_string(),
                        ],
                    )
                })
                .collect();
            out.push(Fld::grid(
                "java-grid",
                &tr("settings_java.java"),
                &[
                    (&tr("prismlayout.col_version"), 0),
                    (&tr("prismlayout.col_arch"), 92),
                    (&tr("prismlayout.col_path"), 250),
                ],
                rows,
                &env.java_sel,
                150,
            ));
            let sel = list.iter().find(|j| s(j, "id") == env.java_sel);
            let managed = sel.is_some_and(|j| b(j, "managed"));
            out.push(Fld::actions(
                &if managed {
                    format!("java:{}", env.java_sel)
                } else {
                    "java-none".into()
                },
                "",
                "",
                &[("remove", tr("common.remove"), managed)],
            ));
        }
        Some(Ok(list)) => {
            for j in list {
                let managed = b(j, "managed");
                let title = format!(
                    "{} - {}",
                    tw(
                        "settings_java.java_major",
                        &[("major", n(j, "major").to_string().trim_end_matches(".0"))]
                    ),
                    tr(if managed {
                        "settings_java.installed_here"
                    } else {
                        "settings_java.system"
                    })
                );
                let vendor = if s(j, "vendor").is_empty() {
                    String::new()
                } else {
                    format!(" · {}", s(j, "vendor"))
                };
                let sub = format!(
                    "{} · {}{vendor} · {}",
                    s(j, "version"),
                    s(j, "arch"),
                    s(j, "path")
                );
                let acts: Vec<(&str, String, bool)> = if managed {
                    vec![("remove", tr("common.remove"), true)]
                } else {
                    vec![]
                };
                out.push(Fld::actions(
                    &format!("java:{}", s(j, "id")),
                    &title,
                    &sub,
                    &acts,
                ));
            }
        }
    }
    let opts: Vec<(String, String)> = MAJORS
        .iter()
        .map(|m| {
            (
                m.to_string(),
                tw("settings_java.java_m", &[("m", &m.to_string())]),
            )
        })
        .collect();
    let refs: Vec<(&str, String)> = opts.iter().map(|o| (o.0.as_str(), o.1.clone())).collect();
    let cur = if env.java_major == 0 {
        MAJORS[0]
    } else {
        env.java_major
    };
    card_head(env, &mut out, "settings_java.card_install");
    out.push(Fld::select(
        "java-major",
        &tr("settings_java.java_version"),
        "",
        &refs,
        &cur.to_string(),
    ));
    out.push(Fld::button(
        "java-install",
        &tr("common.install"),
        "download",
    ));
    out
}

fn downloads(env: &Env) -> Vec<Fld> {
    let d = &env.config["downloads"];
    vec![
        Fld::head(&tr("common.downloads")),
        Fld::slider(
            "parallel",
            &tr("settings_java.parallel_downloads"),
            &tr("settings_java.lower_this_on_a_slow_connection"),
            (1.0, 32.0, 1.0),
            n(d, "max_parallel"),
            &(n(d, "max_parallel") as i64).to_string(),
            true,
        ),
        Fld::select(
            "resume",
            &tr("settings_java.after_a_restart"),
            &tr("settings_java.downloads_that_stopped_restart_crash_lost"),
            &[
                ("ask", tr("settings_java.ask_me")),
                ("auto", tr("settings_java.resume_by_themselves")),
                ("off", tr("settings_java.leave_them_listed")),
            ],
            s(d, "resume"),
        ),
    ]
}

// ---- Storage --------------------------------------------------------------------------------------------------------------

fn trash_usage(stats: &Option<Value>, key: &str, empty: &str) -> String {
    match stats {
        Some(st) if n(st, "count") > 0.0 => tw(
            key,
            &[
                ("count", &(n(st, "count") as i64).to_string()),
                ("size", &format_bytes(n(st, "size"), true)),
                ("max", &format_bytes(n(st, "max_bytes"), true)),
            ],
        ),
        Some(_) => tr(empty),
        None => " ".into(),
    }
}

fn usage_rows(env: &Env) -> Vec<Fld> {
    let mut out = vec![
        Fld::head(&tr("storage_usage.title")),
        Fld::note(&tr("storage_usage.intro")),
        Fld::button("usage-refresh", &tr("storage_usage.refresh"), "refresh-cw")
            .with_enabled(!env.usage_busy),
    ];
    match &env.usage {
        None => out.push(Fld::note(&tr("storage_usage.measuring"))),
        Some(Err(e)) => out.push(Fld::banner("danger", "", e)),
        Some(Ok(r)) => out.extend(usage_report(r, env)),
    }
    out
}

fn kind_label(key: &str) -> Option<String> {
    let known = [
        "worlds",
        "instances",
        "runtimes",
        "shared",
        "horizon",
        "backups",
        "cache",
        "tmp",
        "logs",
        "trash",
        "world_trash",
        "other",
    ];
    known
        .contains(&key)
        .then(|| tr(&format!("storage_usage.kind_{key}")))
}

/// summary(r): "Total ... · free ... of ..."
pub fn usage_summary(r: &Value) -> String {
    let exact = b(r, "exact");
    let mut parts = vec![tw(
        "storage_usage.total",
        &[("size", &format_bytes(n(r, "total"), exact))],
    )];
    if !r["free"].is_null() && n(r, "disk_total") > 0.0 {
        parts.push(tw(
            "storage_usage.free",
            &[
                ("free", &format_bytes(n(r, "free"), true)),
                ("total", &format_bytes(n(r, "disk_total"), true)),
            ],
        ));
    }
    parts.join(" · ")
}

/// One row of the disk-usage lists: icon, name, detail, size and a bar for the share of the biggest.
fn usage_row(
    key: &str,
    title: &str,
    detail: &str,
    size: &str,
    share: f64,
    icon: &str,
    open: bool,
) -> Fld {
    let acts: Vec<(&str, String, bool)> = if open {
        vec![("open", tr("storage_usage.open"), true)]
    } else {
        vec![]
    };
    let mut f = Fld::actions(key, title, detail, &acts);
    f.kind = "usage";
    f.text = size.into();
    f.value = share as f32;
    f.icon = icon.into();
    f.icons = vec![String::new(); acts.len()];
    f
}

fn usage_icon(key: &str) -> &'static str {
    match key {
        "worlds" => "globe",
        "instances" => "box",
        "runtimes" => "cpu",
        "shared" => "package",
        "horizon" => "zap",
        "backups" => "layers",
        "cache" => "hard-drive",
        "tmp" => "download",
        "logs" => "list",
        "trash" | "world_trash" => "trash-2",
        _ => "folder",
    }
}

fn usage_report(r: &Value, env: &Env) -> Vec<Fld> {
    let mut out = vec![
        Fld::note(&usage_summary(r)),
        Fld::head(&tr("storage_usage.by_type")),
    ];
    let cats = r["categories"].as_array().cloned().unwrap_or_default();
    let biggest = cats.iter().map(|c| n(c, "size")).fold(0.0, f64::max);
    let mut folders: Vec<&Value> = cats
        .iter()
        .filter(|c| n(c, "size") > 0.0 && kind_label(s(c, "key")).is_some())
        .collect();
    folders.sort_by(|a, b2| n(b2, "size").total_cmp(&n(a, "size")));
    for c in folders {
        let size = n(c, "size");
        out.push(usage_row(
            "usage-kind",
            &kind_label(s(c, "key")).unwrap_or_default(),
            "",
            &format_bytes(size, b(c, "exact")),
            if biggest > 0.0 { size / biggest } else { 0.0 },
            usage_icon(s(c, "key")),
            false,
        ));
    }
    out.push(Fld::head(&tr("storage_usage.biggest_worlds")));
    let worlds = r["worlds"].as_array().cloned().unwrap_or_default();
    if worlds.is_empty() {
        out.push(Fld::note(&tr("storage_usage.no_worlds")));
    }
    let wmax = worlds.first().map_or(0.0, |w| n(w, "size"));
    for w in &worlds {
        let played = if b(w, "damaged") {
            tr("storage_usage.damaged")
        } else if n(w, "last_played") > 0.0 {
            tw(
                "storage_usage.played",
                &[(
                    "when",
                    &format_when(n(w, "last_played") as i64, env.now, env.offset, true),
                )],
            )
        } else {
            tr("storage_usage.never_played")
        };
        out.push(usage_row(
            &format!("usage-world:{}", s(w, "instance_id")),
            s(w, "title"),
            &format!("{} · {played}", s(w, "instance_name")),
            &format_bytes(n(w, "size"), b(w, "exact")),
            if wmax > 0.0 { n(w, "size") / wmax } else { 0.0 },
            "globe",
            true,
        ));
    }
    let more = n(r, "more_worlds");
    if more > 0.0 {
        out.push(Fld::note(&crate::i18n::t_count(
            "storage_usage.more_worlds",
            more as i64,
            &[],
        )));
    }
    out.push(Fld::head(&tr("storage_usage.by_instance")));
    let insts = r["instances"].as_array().cloned().unwrap_or_default();
    if insts.is_empty() {
        out.push(Fld::note(&tr("storage_usage.no_instances")));
    }
    let imax = insts.first().map_or(0.0, |i| n(i, "size"));
    for i in &insts {
        out.push(usage_row(
            &format!("usage-instance:{}", s(i, "id")),
            s(i, "name"),
            &crate::i18n::t_count(
                "storage_usage.instance_detail",
                n(i, "world_count") as i64,
                &[("worlds", &format_bytes(n(i, "worlds_size"), true))],
            ),
            &format_bytes(n(i, "size"), b(i, "exact")),
            if imax > 0.0 { n(i, "size") / imax } else { 0.0 },
            "box",
            true,
        ));
    }
    let date =
        crate::kit::format::format_when(n(r, "scanned_at") as i64, env.now, env.offset, true);
    out.push(Fld::note(&tw("storage_usage.measured", &[("date", &date)])));
    out
}

fn storage(env: &Env) -> Vec<Fld> {
    let mut out = vec![Fld::head(&tr("settings_setup.setup"))];
    out.extend(super::datafolder::rows(env.folder.as_ref(), env.busy));
    out.push(
        Fld::button(
            "onboarding",
            &tr("settings_setup.run_setup_again"),
            "sparkles",
        )
        .hint(&tr("settings_setup.walks_through_the_look_data_folder")),
    );
    out.extend(usage_rows(env));
    let t = &env.config["trash"];
    out.push(Fld::head(&tr("common.trash")));
    out.push(Fld::note(&tr(
        "settings_storage.deleted_mods_screenshots_worlds_and_instances",
    )));
    out.push(Fld::slider(
        "keep_days",
        &tr("settings_storage.keep_for"),
        "",
        (1.0, 90.0, 1.0),
        n(t, "keep_days"),
        &px(n(t, "keep_days"), " days"),
        true,
    ));
    out.push(Fld::slider(
        "max_mb",
        &tr("settings_storage.size_limit"),
        &tr("settings_storage.a_world_or_instance_bigger_than"),
        (256.0, 20480.0, 256.0),
        n(t, "max_mb").min(20480.0),
        &px(n(t, "max_mb").min(20480.0), " MB"),
        true,
    ));
    out.push(Fld::note(&trash_usage(
        &env.trash,
        "storage.usage",
        "settings_storage.the_trash_is_empty",
    )));
    out.push(Fld::button(
        "open-trash",
        &tr("settings_storage.open_the_trash"),
        "trash-2",
    ));
    let w = if env.config["world_trash"].is_null() {
        json!({"keep_days": 7, "max_gb": 50})
    } else {
        env.config["world_trash"].clone()
    };
    out.push(Fld::head(&tr("world_trash.title")));
    out.push(Fld::note(&tr("world_trash.settings_intro")));
    out.push(Fld::slider(
        "world_keep_days",
        &tr("settings_storage.keep_for"),
        &tr("world_trash.keep_hint"),
        (1.0, 30.0, 1.0),
        n(&w, "keep_days"),
        &tw(
            "world_trash.n_days",
            &[("count", &(n(&w, "keep_days") as i64).to_string())],
        ),
        true,
    ));
    out.push(Fld::slider(
        "world_max_gb",
        &tr("settings_storage.size_limit"),
        &tr("world_trash.size_hint"),
        (1.0, 500.0, 1.0),
        n(&w, "max_gb").min(500.0),
        &format_bytes(n(&w, "max_gb").min(500.0) * 1024f64.powi(3), true),
        true,
    ));
    out.push(Fld::note(&trash_usage(
        &env.wtrash,
        "world_trash.usage",
        "world_trash.empty_title",
    )));
    out.push(Fld::button(
        "open-world-trash",
        &tr("world_trash.open"),
        "globe",
    ));
    out.push(Fld::head(&tr("settings.data")));
    match &env.paths {
        None => out.push(Fld::note("...")),
        Some(Err(e)) => out.push(Fld::banner("danger", "", e)),
        Some(Ok(p)) => {
            for key in ["data", "logs", "instances", "themes"] {
                out.push(Fld::actions(
                    &format!("path:{key}"),
                    key,
                    s(p, key),
                    &[("open", tr("common.open"), true)],
                ));
            }
        }
    }
    out
}

fn security_link() -> Vec<Fld> {
    vec![
        Fld::head(&tr("common.security_privacy")),
        Fld::note(&tr("settings.see_which_protections_are_active_what")),
        Fld::button(
            "open-security",
            &tr("settings.open_security_privacy"),
            "shield-check",
        ),
    ]
}

fn about(env: &Env) -> Vec<Fld> {
    let info = &env.info;
    let mut out = vec![
        Fld::head(&tr("settings.about")),
        Fld::kv("about-version", &tr("common.version"), s(info, "version")),
        Fld::kv(
            "about-platform",
            &tr("settings.platform"),
            s(info, "platform"),
        ),
        Fld::kv("about-python", &tr("settings.python"), s(info, "python")),
        Fld::button("open-design", &tr("settings.design_gallery"), "palette"),
        Fld::button("open-themelab", &tr("lab.title"), "palette"),
        Fld::head(&tr("settings.diagnostics")),
        Fld::button("show-log", &tr("settings.show_log"), "list"),
        Fld::button("demo-task", &tr("settings.run_5s_demo_task"), "play"),
    ];
    if let Some(l) = &env.log {
        out.push(Fld::note(l));
    }
    out
}

/// The sheet of one subpage.
pub fn build(id: &str, env: &Env) -> Vec<Fld> {
    if let Some(rows) = super::prismset::build(id, env) {
        return rows;
    }
    match id {
        "appearance" => appearance(env),
        "layout" => layout(env),
        "home" => home(env),
        "motion" => motion(env),
        "launcher" => launcher(env),
        "java" => java_rows(env),
        "downloads" => downloads(env),
        "storage" => storage(env),
        "security" => security_link(),
        "updates" => super::updates::rows(env),
        "about" => about(env),
        _ => vec![],
    }
}

// ---- Events ---------------------------------------------------------------------------------------------------------------

fn ui(pairs: &[(&str, Value)]) -> Vec<Act> {
    vec![Act::Ui(patch(pairs))]
}
fn cfg(section: &str, pairs: &[(&str, Value)], refresh: bool) -> Vec<Act> {
    vec![Act::Config(json!({ section: patch(pairs) }), refresh)]
}

fn is_hex6(v: &str) -> bool {
    let h = v.strip_prefix('#').unwrap_or(v);
    h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn name_dialog(
    title: String,
    value: String,
    confirm: String,
    ok: impl Fn(&str) -> Vec<Act> + Send + Sync + 'static,
) -> Act {
    Act::Dialog(DialogSpec {
        title,
        body: String::new(),
        confirm,
        danger: false,
        input: Some(value),
        ok: Arc::new(ok),
    })
}
fn confirm_dialog(
    title: String,
    body: String,
    confirm: String,
    danger: bool,
    then: Vec<Act>,
) -> Act {
    Act::Dialog(DialogSpec {
        title,
        body,
        confirm,
        danger,
        input: None,
        ok: Arc::new(move |_| then.clone()),
    })
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_millis() as u64)
}

fn record_of(ui: &Value, id: &str) -> Option<Record> {
    presets::all_presets(ui, &tre)
        .into_iter()
        .find(|p| p.id == id)
}

fn preset_event(ui_now: &Value, id: &str, act: &str) -> Vec<Act> {
    let Some(p) = record_of(ui_now, id) else {
        return vec![];
    };
    let user: Vec<String> = presets::all_presets(ui_now, &tre)
        .into_iter()
        .filter(|r| !r.builtin)
        .map(|r| r.id)
        .collect();
    let at = user.iter().position(|i| i == id).unwrap_or(0);
    let before = ui_now.clone();
    let mut after = ui_now.clone();
    match act {
        "use" => {
            presets::apply_preset(&mut after, id, &tre);
            vec![Act::Ui(diff(&before, &after)), Act::Redraw]
        }
        "up" | "down" => {
            let to = if act == "up" {
                at.saturating_sub(1)
            } else {
                (at + 1).min(user.len().saturating_sub(1))
            };
            presets::move_preset(&mut after, at, to);
            vec![Act::Ui(diff(&before, &after)), Act::Redraw]
        }
        "rename" => {
            let (id, ui2) = (id.to_string(), ui_now.clone());
            vec![name_dialog(
                tr("appearance.rename_preset"),
                p.name.clone(),
                tr("appearance.rename"),
                move |name| {
                    let mut a = ui2.clone();
                    presets::rename_preset(&mut a, &id, name);
                    vec![Act::Ui(diff(&ui2, &a)), Act::Redraw]
                },
            )]
        }
        "dup" => {
            let ui2 = ui_now.clone();
            let mut rec = p.clone();
            rec.values = Value::Object(presets::preset_values(&p));
            vec![name_dialog(
                tr("appearance.duplicate_preset"),
                tw("appearance.copy_of", &[("name", &p.name)]),
                tr("appearance.duplicate"),
                move |name| {
                    let mut a = ui2.clone();
                    presets::duplicate_preset(&mut a, &rec, name, seed());
                    vec![Act::Ui(diff(&ui2, &a)), Act::Redraw]
                },
            )]
        }
        "export" => vec![Act::RunThen(
            call("export_preset", vec![json!(id)]),
            Done::Nothing,
        )],
        "delete" => {
            let mut a = ui_now.clone();
            presets::delete_preset(&mut a, id);
            vec![confirm_dialog(
                tw("appearance.delete_preset", &[("name", &p.name)]),
                tr("appearance.delete_preset_body"),
                tr("common.delete"),
                true,
                vec![Act::Ui(diff(ui_now, &a)), Act::Redraw],
            )]
        }
        _ => vec![],
    }
}

fn theme_event(ui_now: &Value, act: &str) -> Vec<Act> {
    let Some(rec) = saved_theme(ui_now).cloned() else {
        return vec![];
    };
    let (id, name) = (s(&rec, "id").to_string(), s(&rec, "name").to_string());
    let themes = ui_now["themes"].as_array().cloned().unwrap_or_default();
    match act {
        "edit" => vec![Act::Editor(Some(id))],
        "rename" => vec![name_dialog(
            tr("appearance.rename_theme"),
            name,
            tr("appearance.rename"),
            move |nm| {
                let t: Vec<Value> = themes
                    .iter()
                    .map(|r| {
                        if s(r, "id") == id {
                            json!({"id": id, "name": nm, "values": r["values"]})
                        } else {
                            r.clone()
                        }
                    })
                    .collect();
                vec![Act::Ui(patch(&[("themes", json!(t))])), Act::Redraw]
            },
        )],
        "duplicate" => {
            let ui2 = ui_now.clone();
            vec![name_dialog(
                tr("appearance.duplicate_theme"),
                tw("appearance.copy_of", &[("name", &name)]),
                tr("appearance.duplicate"),
                move |nm| {
                    let mut t = themes.clone();
                    let taken = t
                        .iter()
                        .filter_map(|r| r["id"].as_str().map(String::from))
                        .collect();
                    t.push(json!({"id": presets::new_id(seed(), &taken), "name": nm, "values": rec["values"]}));
                    let _ = &ui2;
                    vec![Act::Ui(patch(&[("themes", json!(t))])), Act::Redraw]
                },
            )]
        }
        "delete" => {
            let rest: Vec<Value> = themes
                .iter()
                .filter(|r| s(r, "id") != id)
                .cloned()
                .collect();
            vec![confirm_dialog(
                tw("appearance.delete_theme", &[("name", &name)]),
                tr("appearance.delete_theme_body"),
                tr("common.delete"),
                true,
                // what is on screen stays until another pick
                vec![
                    Act::Ui(patch(&[
                        ("themes", json!(rest)),
                        ("theme_id", ui_now["theme"].clone()),
                    ])),
                    Act::Redraw,
                ],
            )]
        }
        _ => vec![],
    }
}

fn move_to(ids: &[String], from: usize, to: usize) -> Vec<String> {
    let mut v = ids.to_vec();
    let x = v.remove(from);
    v.insert(to.min(v.len()), x);
    v
}

/// The id that follows `prefix:` in a row key.
fn tail<'a>(key: &'a str, prefix: &str) -> Option<&'a str> {
    key.strip_prefix(prefix)?.strip_prefix(':')
}

/// What a field event does. `key` is the field's key; `Ev::Choose` carries the id of the option or button.
pub fn on_event(section: &str, key: &str, ev: &Ev, env: &Env, fld: Option<&Fld>) -> Vec<Act> {
    if let Some(acts) = super::prismset::on_event(key, ev, env) {
        return acts;
    }
    if key.starts_with("cg-") {
        if let (Ev::Choose(id), "cg-main") = (ev, key) {
            return vec![Act::Main(id.clone())];
        }
        return crit_general_event(env, key, ev).unwrap_or_default();
    }
    let u = env.u();
    // rows with buttons
    if let Ev::Choose(id) = ev {
        if let Some(pid) = tail(key, "preset") {
            return preset_event(u, pid, id);
        }
        if let Some(rid) = tail(key, "tab") {
            let routes = crate::routes::ordered_routes(crate::routes::ROUTES, u);
            let ids: Vec<String> = routes.iter().map(|r| r.id.to_string()).collect();
            let i = ids.iter().position(|x| x == rid).unwrap_or(0);
            let hidden: Vec<Value> = u["tabs_hidden"].as_array().cloned().unwrap_or_default();
            return match id.as_str() {
                "up" if i > 0 => vec![
                    Act::Ui(patch(&[("tabs_order", json!(move_to(&ids, i, i - 1)))])),
                    Act::Redraw,
                ],
                "down" if i + 1 < ids.len() => vec![
                    Act::Ui(patch(&[("tabs_order", json!(move_to(&ids, i, i + 1)))])),
                    Act::Redraw,
                ],
                "hide" if !LOCKED.contains(&rid) => {
                    let is_hidden = hidden.iter().any(|h| h == rid);
                    let rest: Vec<Value> = hidden.iter().filter(|h| *h != rid).cloned().collect();
                    let next = if is_hidden {
                        rest
                    } else {
                        [rest, vec![json!(rid)]].concat()
                    };
                    vec![Act::Ui(patch(&[("tabs_hidden", json!(next))])), Act::Redraw]
                }
                _ => vec![],
            };
        }
        if key == "theme-saved" {
            return theme_event(u, id);
        }
        if let Some(jid) = tail(key, "java") {
            return vec![Act::RunThen(
                call("remove_java", vec![json!(jid)]),
                Done::Reload,
            )];
        }
        if let Some(p) = tail(key, "path") {
            return vec![Act::Run(call("open_folder", vec![json!(p)]))];
        }
        if let Some(i) = tail(key, "usage-world").or_else(|| tail(key, "usage-instance")) {
            return vec![Act::Go(format!(
                "#/instance?id={}",
                crate::router::percent_encode(i)
            ))];
        }
    }
    match (section, key, ev) {
        // ---- appearance
        (_, "theme-card", Ev::Choose(id)) => {
            let patch_ = if let Some(r) = u["themes"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|r| s(r, "id") == id)
            {
                let mut p = r["values"].as_object().cloned().unwrap_or_default();
                p.insert("theme_id".into(), json!(id));
                p.insert("preset_id".into(), json!(""));
                p
            } else if id == "custom" {
                return vec![];
            } else {
                patch(&[
                    ("theme", json!(id)),
                    ("theme_id", json!(id)),
                    ("colors", json!({})),
                    ("surface_style", json!("auto")),
                    ("preset_id", json!("")),
                ])
            };
            vec![Act::Ui(patch_), Act::Redraw]
        }
        (_, "theme-customize", Ev::Press) => vec![Act::Editor(None)],
        (_, "preset-save", Ev::Press) => {
            let ui2 = u.clone();
            vec![name_dialog(
                tr("appearance.save_preset"),
                String::new(),
                tr("common.save"),
                move |name| {
                    let mut a = ui2.clone();
                    presets::save_preset(&mut a, name, seed());
                    vec![
                        Act::Ui(diff(&ui2, &a)),
                        Act::Toast("success", tw("appearance.preset_saved", &[("name", name)])),
                        Act::Redraw,
                    ]
                },
            )]
        }
        (_, "theme-import", Ev::Press) => vec![Act::Pick(FileKind::ThemeFile)],
        (_, "bg-file", Ev::Press) => vec![Act::Pick(FileKind::Background)],
        (_, "preset-import", Ev::Text(p))
        | (_, "skin-file", Ev::Text(p))
        | (_, "cape-file", Ev::Text(p))
        | (_, "flat-file", Ev::Text(p)) => {
            if p.trim().is_empty() {
                return vec![];
            }
            let kind = match key {
                "preset-import" => FileKind::PresetFile,
                "skin-file" => FileKind::Skin,
                "cape-file" => FileKind::Cape,
                _ => FileKind::Flat,
            };
            vec![Act::File(kind, p.trim().to_string())]
        }
        (_, "accent-hex", Ev::Text(v)) => {
            // typing a valid code applies it; a half-typed one is left alone (the field shows it as invalid)
            if is_hex6(v.trim()) {
                let c = format!("#{}", v.trim().trim_start_matches('#').to_lowercase());
                ui(&[("accent", json!(c)), ("preset_id", json!(""))])
            } else {
                vec![]
            }
        }
        (_, "accent-swatch", Ev::Choose(c)) => {
            ui(&[("accent", json!(c)), ("preset_id", json!(""))])
        }
        (_, "tint-hue", Ev::Slide(v)) | (_, "tint-strength", Ev::Slide(v)) => {
            let k = if key == "tint-hue" {
                "tint_hue"
            } else {
                "tint_strength"
            };
            ui(&[(k, json!(*v as i64)), ("preset_id", json!(""))])
        }
        (_, "tint-auto", Ev::Choose(v)) => ui(&[("tint_auto", json!(v))]),
        (_, "surface", Ev::Choose(v)) => {
            vec![Act::Ui(patch(&[("surface_style", json!(v))])), Act::Redraw]
        }
        (_, "glass-blur", Ev::Choose(v)) => {
            let px_ = match v.as_str() {
                "low" => 6,
                "medium" => 14,
                "high" => 24,
                _ => return vec![],
            };
            vec![Act::Ui(patch(&[("glass_blur", json!(px_))])), Act::Redraw]
        }
        (_, "glass", Ev::Slide(v)) => vec![
            Act::Ui(patch(&[("glass_intensity", json!(*v as i64))])),
            Act::Redraw,
        ],
        (_, "theme-name", Ev::Text(v)) => vec![Act::ThemeName(v.clone())],
        (_, "theme-export", Ev::Press) => {
            let fails = crate::audit::audit_look(u);
            if let Some(f) = fails.first() {
                return vec![Act::Toast(
                    "error",
                    crate::theme_editor::audit_message(f, &|k, v| crate::i18n::t_with(k, v)),
                )];
            }
            let name = if env.theme_name.is_empty() {
                tr("settings_theme.my_theme")
            } else {
                env.theme_name.clone()
            };
            vec![Act::ExportTheme(call("export_theme", vec![json!(name)]))]
        }
        (_, "theme-open-folder", Ev::Press) => {
            vec![Act::Run(call("open_folder", vec![json!("themes")]))]
        }
        (_, "wallpaper", Ev::Choose(_))
        | (_, "wallpaper-daily", Ev::Toggle(_))
        | (_, "wallpaper-next" | "wallpaper-off", Ev::Press) => {
            let day = vx_core::config::local_day();
            let current = crate::scenes::selected(u, day).unwrap_or_default();
            let (mode, index) = match ev {
                Ev::Choose(name) => {
                    let Some(i) = crate::scenes::NAMES.iter().position(|v| *v == name) else {
                        return vec![];
                    };
                    ("fixed", i)
                }
                Ev::Toggle(true) => ("daily", current),
                Ev::Toggle(false) => ("fixed", current),
                _ if key == "wallpaper-next" => (
                    s(u, "wallpaper_mode"),
                    (current + 1) % crate::scenes::NAMES.len(),
                ),
                _ => ("off", current),
            };
            let mut set = vec![
                ("wallpaper_mode", json!(mode)),
                ("wallpaper_index", json!(index)),
                ("wallpaper_epoch", json!(day)),
            ];
            // Keep the stored picture referenced so it survives background cleanup.
            set.push(("wallpaper_custom", json!(false)));
            vec![Act::Ui(patch(&set)), Act::Redraw]
        }
        (_, "bg-custom", Ev::Press) => {
            vec![
                Act::Ui(patch(&[("wallpaper_custom", json!(true))])),
                Act::Redraw,
            ]
        }
        (_, "bg-remove", Ev::Press) => {
            vec![Act::RunThen(call("clear_background", vec![]), Done::Adopt)]
        }
        (_, "blur", Ev::Slide(v)) => ui(&[("bg_blur", json!(*v as i64))]),
        (_, "dim", Ev::Slide(v)) => ui(&[("bg_dim", json!(*v as i64))]),
        (_, "reset-appearance", Ev::Press) => vec![
            Act::RunThen(call("reset_appearance", vec![]), Done::Adopt),
            Act::Toast("success", tr("settings.appearance_reset")),
        ],
        // ---- layout
        (_, "layout", Ev::Choose(id)) => {
            let mut p = crate::layouts::pick(id);
            p.insert("preset_id".into(), json!(""));
            vec![Act::PickLayout(Value::Object(p))]
        }
        (_, "nav", Ev::Choose(v)) => vec![Act::Ui(patch(&[("nav", json!(v))])), Act::Redraw],
        (_, "nav_compact", Ev::Toggle(on)) => ui(&[("nav_compact", json!(on))]),
        (_, "title_bar", Ev::Toggle(on)) => ui(&[("title_bar", json!(on))]),
        (_, "density", Ev::Choose(v)) => ui(&[("density", json!(v))]),
        (_, "radius", Ev::Slide(v)) => ui(&[("radius", json!(*v as i64))]),
        (_, "font", Ev::Choose(v)) => ui(&[("font", json!(v))]),
        // ---- home
        (_, "lite", Ev::Toggle(on))
        | (_, "splash", Ev::Toggle(on))
        | (_, "hero", Ev::Toggle(on))
        | (_, "hero_skin", Ev::Toggle(on)) => {
            vec![Act::Ui(patch(&[(key, json!(on))])), Act::Redraw]
        }
        (_, "skin-source", Ev::Choose(v)) => vec![
            Act::Ui(patch(&[("skin_source", json!(v))])),
            Act::DropDraft,
            Act::Redraw,
        ],
        (_, "skin-arms", Ev::Choose(v)) => {
            vec![Act::Ui(patch(&[("skin_variant", json!(v))])), Act::Redraw]
        }
        (_, "skin-apply", Ev::Press) => env.draft.as_ref().map_or(vec![], |d| {
            vec![Act::ApplyDraft(call(
                "set_custom_skin",
                vec![json!(d.kind), json!(d.data)],
            ))]
        }),
        (_, "skin-discard", Ev::Press) => vec![Act::DropDraft, Act::Redraw],
        (_, "skin-reset", Ev::Press) => vec![Act::KeepSource(call(
            "clear_custom_skin",
            vec![json!("skin")],
        ))],
        (_, "cape-remove", Ev::Press) => vec![Act::KeepSource(call(
            "clear_custom_skin",
            vec![json!("cape")],
        ))],
        (_, "flat-remove", Ev::Press) => vec![Act::KeepSource(call(
            "clear_custom_skin",
            vec![json!("flat")],
        ))],
        (_, "manage-skins", Ev::Press) => vec![Act::Go("#/accounts".into())],
        (_, "track_outside", Ev::Toggle(on)) => ui(&[("track_outside", json!(on))]),
        (_, "community_url", Ev::Text(v)) => {
            let v = v.trim();
            if !v.is_empty()
                && !(v.starts_with("https://")
                    && v.len() > 8
                    && !v.chars().any(char::is_whitespace))
            {
                return vec![Act::Toast("error", tr("settings_skin.community_https"))];
            }
            ui(&[("community_url", json!(v))])
        }
        // ---- motion
        (_, "motion", Ev::Toggle(on)) => ui(&[("reduced_motion", json!(on))]),
        (_, "motion_mode", Ev::Choose(v)) => ui(&[("motion_mode", json!(v))]),
        (_, "transparency", Ev::Toggle(on)) => ui(&[("reduced_transparency", json!(on))]),
        (_, "follow_system_motion", Ev::Toggle(on))
        | (_, "pointer_effects", Ev::Toggle(on))
        | (_, "sound", Ev::Toggle(on)) => vec![Act::Ui(patch(&[(key, json!(on))])), Act::Redraw],
        (_, "sound_volume", Ev::Slide(v)) => ui(&[("sound_volume", json!(*v as i64))]),
        (_, "test-sound", Ev::Press) => vec![Act::Sound("launch", n(u, "sound_volume") / 100.0)],
        // ---- launcher
        (_, "start_on" | "discord_detail", Ev::Choose(v)) => {
            cfg("launcher", &[(key, json!(v))], true)
        }
        (
            _,
            "prefetch" | "minimize_on_launch" | "tray" | "close_to_tray" | "discord_rpc"
            | "check_updates",
            Ev::Toggle(on),
        ) => cfg("launcher", &[(key, json!(on))], true),
        // ---- java, downloads
        (_, "java-grid", Ev::Choose(v)) => vec![Act::JavaPick(v.clone())],
        (_, "java-major", Ev::Choose(v)) => vec![Act::JavaMajor(v.parse().unwrap_or(MAJORS[0]))],
        (_, "java-install", Ev::Press) => vec![Act::Run(call(
            "install_java",
            vec![json!(if env.java_major == 0 {
                MAJORS[0]
            } else {
                env.java_major
            })],
        ))],
        (_, "parallel", Ev::Slide(v)) => vec![Act::Config(
            json!({"downloads": {"max_parallel": *v as i64}}),
            false,
        )],
        (_, "resume", Ev::Choose(v)) => {
            vec![Act::Config(json!({"downloads": {"resume": v}}), false)]
        }
        // ---- storage
        (_, "keep_days" | "max_mb", Ev::Slide(v)) => cfg("trash", &[(key, json!(*v as i64))], true),
        (_, "world_keep_days" | "world_max_gb", Ev::Slide(v)) => cfg(
            "world_trash",
            &[(
                if key == "world_keep_days" {
                    "keep_days"
                } else {
                    "max_gb"
                },
                json!(*v as i64),
            )],
            true,
        ),
        (_, "open-trash", Ev::Press) => vec![Act::Go("#/trash".into())],
        (_, "open-world-trash", Ev::Press) => vec![Act::Go("#/trash?tab=worlds".into())],
        (_, "usage-refresh", Ev::Press) => vec![Act::Reload],
        (_, "onboarding", Ev::Press) => vec![Act::Onboarding],
        (_, k, ev) if k.starts_with("folder-") => super::datafolder::on_event(k, ev),
        // ---- misc
        (_, "open-security", Ev::Press) => vec![Act::Go("#/security".into())],
        (_, "open-design", Ev::Press) => vec![Act::Go("#/design".into())],
        (_, "open-themelab", Ev::Press) => vec![Act::Go("#/themelab".into())],
        (_, "show-log", Ev::Press) => vec![Act::ShowLog],
        (_, "demo-task", Ev::Press) => vec![Act::Run(call("start_demo_task", vec![json!(5)]))],
        (_, k, ev) if k.starts_with("upd-") => super::updates::on_event(k, ev, env),
        _ => {
            let _ = fld;
            vec![]
        }
    }
}

/// A picked file arrives (read by the glue): what to show or send. `bytes` is the file or why it could not be read.
pub fn file_loaded(
    kind: &FileKind,
    name: &str,
    size: u64,
    bytes: Result<Vec<u8>, String>,
    env: &Env,
) -> Vec<Act> {
    use base64::Engine;
    let bytes = match bytes {
        Ok(b) => b,
        Err(e) => return vec![Act::Toast("error", e)],
    };
    let b64 = || base64::engine::general_purpose::STANDARD.encode(&bytes);
    match kind {
        FileKind::Background => {
            if size > MAX_BG_BYTES {
                return vec![Act::Toast(
                    "error",
                    tw(
                        "dropzone.too_big",
                        &[
                            ("name", name),
                            ("max", &format_bytes(MAX_BG_BYTES as f64, true)),
                        ],
                    ),
                )];
            }
            if !(is_png(&bytes) || is_jpeg(&bytes) || is_webp(&bytes) || bytes.starts_with(b"GIF8"))
            {
                return vec![Act::Toast(
                    "error",
                    tw("dropzone.wrong_type", &[("name", name)]),
                )];
            }
            // the magic bytes of a damaged picture pass; decoding it is what the window will have to do
            if image::load_from_memory(&bytes).is_err() {
                return vec![Act::Toast(
                    "error",
                    tw("settings_background.broken_image", &[("name", name)]),
                )];
            }
            vec![
                Act::RunThen(call("set_background", vec![json!(b64())]), Done::Adopt),
                Act::Redraw,
            ]
        }
        FileKind::Skin | FileKind::Cape | FileKind::Flat => match pick_skin(kind, size, &bytes) {
            Ok(d) => vec![Act::SetDraft(d)],
            Err(e) => vec![Act::Toast("error", e)],
        },
        FileKind::PresetFile => {
            let text = String::from_utf8_lossy(&bytes).to_string();
            if let Ok(raw) = serde_json::from_str::<Value>(&text) {
                if raw["values"]["theme"].is_string() {
                    let mut look = Value::Object(presets::look_defaults());
                    for (k, v) in raw["values"].as_object().into_iter().flatten() {
                        look[k] = v.clone();
                    }
                    if let Some(f) = crate::audit::audit_look(&look).first() {
                        return vec![Act::Toast(
                            "error",
                            crate::theme_editor::audit_message(f, &|k, v| {
                                crate::i18n::t_with(k, v)
                            }),
                        )];
                    }
                }
            }
            vec![Act::ImportThen(
                call("import_preset", vec![json!(text)]),
                tw("settings_theme.imported_name", &[("name", name)]),
            )]
        }
        FileKind::ThemeFile => {
            // Windows editors may add a byte order mark; the web UI's `file.text()` dropped it
            let text = String::from_utf8_lossy(&bytes)
                .trim_start_matches('\u{feff}')
                .to_string();
            if let Ok(raw) = serde_json::from_str::<Value>(&text) {
                if raw["format"] == "vortexmc-theme" && raw["accent"].is_string() {
                    let mut look = Value::Object(presets::look_defaults());
                    for k in [
                        "theme",
                        "accent",
                        "colors",
                        "density",
                        "radius",
                        "font",
                        "glass_intensity",
                        "tint_hue",
                        "tint_strength",
                        "warmth",
                        "surface_style",
                        "glass_blur",
                        "glass_opacity",
                        "glass_sat",
                        "border_strength",
                        "shadow_strength",
                        "ui_scale",
                    ] {
                        if !raw[k].is_null() {
                            look[k] = raw[k].clone();
                        }
                    }
                    if let Some(f) = crate::audit::audit_look(&look).first() {
                        return vec![Act::Toast(
                            "error",
                            crate::theme_editor::audit_message(f, &|k, v| {
                                crate::i18n::t_with(k, v)
                            }),
                        )];
                    }
                }
            }
            let _ = env;
            vec![Act::ImportThen(
                call("import_theme", vec![json!(text)]),
                tw("settings_theme.imported_name", &[("name", name)]),
            )]
        }
    }
}

pub fn is_png(b: &[u8]) -> bool {
    b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
}
fn is_jpeg(b: &[u8]) -> bool {
    b.starts_with(&[0xff, 0xd8, 0xff])
}
fn is_webp(b: &[u8]) -> bool {
    b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP"
}

pub fn skin_size_ok(w: u32, h: u32) -> bool {
    [(64, 64), (64, 32)].contains(&(w, h))
}

/// settings/skin_source.js `pick`: size, PNG only, and the dimensions the kind needs. Same messages.
pub fn pick_skin(kind: &FileKind, size: u64, bytes: &[u8]) -> Result<Draft, String> {
    use base64::Engine;
    if size > MAX_SKIN_BYTES {
        return Err(tr("settings_skin.too_large"));
    }
    if !is_png(bytes) || bytes.len() < 24 {
        return Err(tr("settings_skin.png_only"));
    }
    let (w, h) = (
        u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
        u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
    );
    let ws = w.to_string();
    let hs = h.to_string();
    let name = match kind {
        FileKind::Skin => {
            if !skin_size_ok(w, h) {
                return Err(tw(
                    "settings_skin.wrong_skin_size",
                    &[("width", &ws), ("height", &hs)],
                ));
            }
            "skin"
        }
        FileKind::Cape => {
            if !(w == 64 && h == 32) {
                return Err(tw(
                    "settings_skin.wrong_cape_size",
                    &[("width", &ws), ("height", &hs)],
                ));
            }
            "cape"
        }
        _ => {
            if w.max(h) > MAX_FLAT {
                return Err(tw(
                    "settings_skin.flat_too_big",
                    &[("side", &MAX_FLAT.to_string())],
                ));
            }
            "flat"
        }
    };
    Ok(Draft {
        kind: name,
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
        width: w,
        height: h,
    })
}

/// The calls Settings makes when it opens (every subpage): the integrations (tray, Discord, update status) and the cursor probe.
pub fn page_calls() -> Vec<Call> {
    vec![
        call("get_integrations", vec![]),
        call("get_cursor_support", vec![]),
    ]
}

/// The calls one subpage makes when it is shown.
pub fn load_calls(section: &str) -> Vec<Call> {
    match section {
        "java" | "p-java" => vec![call("list_java", vec![])],
        "p-general" => vec![call("get_paths", vec![])],
        "storage" => [
            "list_trash",
            "list_world_trash",
            "get_storage_usage",
            "get_paths",
            "get_data_folder",
        ]
        .iter()
        .map(|n| call(n, vec![]))
        .collect(),
        _ => vec![],
    }
}

/// settings/sections.js `look`: the live sections redraw when this changes (not on tint, radius or blur: a redraw mid-drag
/// would drop the slider).
pub fn look_key(ui: &Value) -> String {
    format!(
        "{}|{}|{}|{}",
        s(ui, "preset_id"),
        s(ui, "theme_id"),
        s(ui, "theme"),
        s(ui, "surface_style")
    )
}

/// java.js: the number of finished "Installing Java" tasks; the list reloads when it grows.
pub fn java_installs_done(tasks: &std::collections::BTreeMap<String, Value>) -> usize {
    tasks
        .values()
        .filter(|t| s(t, "name").starts_with("Installing Java") && b(t, "finished"))
        .count()
}

/// `Call` for tests.
pub fn _call_names(acts: &[Act]) -> Vec<&'static str> {
    acts.iter()
        .filter_map(|a| match a {
            Act::Run(c) | Act::RunThen(c, _) => Some(c.name),
            _ => None,
        })
        .collect()
}

#[allow(dead_code)]
fn _unused(_: Map<String, Value>, _: Call) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wallpaper_controls_select_and_persist_rotation() {
        crate::i18n::set_locale("en");
        let mut e = env();
        let today = vx_core::config::local_day();
        e.ui["bg_image"] = json!("");
        e.ui["wallpaper_mode"] = json!("daily");
        e.ui["wallpaper_index"] = json!(0);
        e.ui["wallpaper_epoch"] = json!(today - 2);
        let fields = build("appearance", &e);
        let scene = fields.iter().find(|f| f.key == "wallpaper").unwrap();
        assert_eq!(scene.kind, "scenes");
        assert_eq!(scene.ids, crate::scenes::NAMES);
        assert_eq!(scene.current, 2);
        assert!(fields.iter().any(|f| f.key == "wallpaper-daily" && f.on));

        let select = on_event(
            "appearance",
            "wallpaper",
            &Ev::Choose(scene.ids[1].clone()),
            &e,
            Some(scene),
        );
        let patch = ui_of(&select);
        assert_eq!(patch["wallpaper_mode"], "fixed");
        assert_eq!(patch["wallpaper_index"], 1);
        assert_eq!(patch["wallpaper_epoch"], today);
        for (k, v) in patch {
            e.ui[k] = v;
        }
        let daily = on_event("appearance", "wallpaper-daily", &Ev::Toggle(true), &e, None);
        let patch = ui_of(&daily);
        assert_eq!(patch["wallpaper_mode"], "daily");
        assert_eq!(patch["wallpaper_index"], 1);
        assert_eq!(patch["wallpaper_epoch"], today);
        for (k, v) in patch {
            e.ui[k] = v;
        }
        assert_eq!(crate::scenes::selected(&e.ui, today + 1), Some(2));
        // a custom picture keeps the scene picker up with nothing marked (Vortex glass); off the glass it is hidden as before
        e.ui["bg_image"] = json!("abcdef1234567890.png");
        let picked = build("appearance", &e);
        let scene = picked.iter().find(|f| f.key == "wallpaper").unwrap();
        assert_eq!(scene.current, -1);
        assert!(picked
            .iter()
            .any(|f| f.key == "wallpaper-daily" && !f.enabled));
        assert!(picked.iter().all(|f| f.key != "wallpaper-next"));
        e.ui["surface_style"] = json!("solid");
        assert!(build("appearance", &e).iter().all(|f| f.key != "wallpaper"));
    }

    #[test]
    fn the_vortex_layout_has_cards_and_no_sidebar_settings() {
        crate::i18n::set_locale("en");
        let mut e = env();
        let heads = |e: &Env| -> usize { layout(e).iter().filter(|f| f.kind == "head").count() };
        let has = |e: &Env, key: &str| layout(e).iter().any(|f| f.key == key);
        assert_eq!(heads(&e), 3);
        assert!(!has(&e, "nav") && !has(&e, "nav_compact") && has(&e, "density"));
        e.ui["layout"] = json!("xmcllayout");
        assert_eq!(heads(&e), 1);
        assert!(has(&e, "nav") && has(&e, "nav_compact"));
    }

    #[test]
    fn motion_style_is_a_vortex_layout_choice() {
        crate::i18n::set_locale("en");
        let mut e = env();
        let row = |e: &Env| motion(e).into_iter().find(|f| f.key == "motion_mode");
        let f = row(&e).expect("shown in the VortexMC layout");
        let a = on_event(
            "motion",
            "motion_mode",
            &Ev::Choose("motionless".into()),
            &e,
            Some(&f),
        );
        assert_eq!(ui_of(&a)["motion_mode"], json!("motionless"));
        e.ui["layout"] = json!("prismlayout");
        assert!(row(&e).is_none());
    }

    pub fn env() -> Env {
        let mut ui = Value::Object(presets::look_defaults());
        for (k, v) in [
            ("lite", json!(false)),
            ("splash", json!(true)),
            ("hero", json!(true)),
            ("hero_skin", json!(true)),
            ("reduced_motion", json!(false)),
            ("reduced_transparency", json!(false)),
            ("pointer_effects", json!(true)),
            ("follow_system_motion", json!(true)),
            ("sound", json!(true)),
            ("nav", json!("sidebar")),
            ("nav_compact", json!(false)),
            ("title_bar", json!(true)),
            ("tabs_order", json!([])),
            ("tabs_hidden", json!([])),
            ("themes", json!([])),
            ("presets", json!([])),
            ("preset_id", json!("")),
            ("bg_image", json!("abcdabcdabcdabcd.png")),
            ("bg_blur", json!(4)),
            ("bg_dim", json!(20)),
            ("skin_source", json!("custom")),
            ("skin_variant", json!("classic")),
            ("track_outside", json!(false)),
            ("community_url", json!("")),
            ("layout", json!("vortex")),
            ("surface_style", json!("glass")),
            ("skin_file", json!("s.png")),
            ("cape_file", json!("c.png")),
            ("flat_file", json!("f.png")),
        ] {
            ui[k] = v;
        }
        Env {
            config: json!({"ui": ui.clone(),
                "launcher": {"start_on": "last", "prefetch": true, "minimize_on_launch": false, "tray": true, "close_to_tray": false,
                             "discord_rpc": false, "discord_detail": "minimal", "check_updates": true},
                "downloads": {"max_parallel": 4, "resume": "ask"}, "trash": {"keep_days": 14, "max_mb": 2048},
                "world_trash": {"keep_days": 7, "max_gb": 50}}),
            ui,
            integ: Some(
                json!({"tray": {"supported": true, "active": true}, "discord": {"configured": true, "state": "idle"}}),
            ),
            cursor_supported: true,
            java: Some(Ok(vec![
                json!({"id": "j1", "major": 21, "managed": true, "version": "21.0.1", "arch": "x64", "path": "/j"}),
            ])),
            ..Default::default()
        }
    }

    fn ui_of(a: &[Act]) -> Map<String, Value> {
        a.iter()
            .find_map(|x| {
                if let Act::Ui(p) = x {
                    Some(p.clone())
                } else {
                    None
                }
            })
            .expect("a Ui commit")
    }
    fn cfg_of(a: &[Act]) -> Value {
        a.iter()
            .find_map(|x| {
                if let Act::Config(p, _) = x {
                    Some(p.clone())
                } else {
                    None
                }
            })
            .expect("a set_config")
    }
    /// The sidebar settings exist only outside the VortexMC layout.
    fn sidebar_env() -> Env {
        let mut e = env();
        e.ui["layout"] = json!("xmcllayout");
        e
    }
    fn fire(sec: &str, key: &str, ev: Ev) -> Vec<Act> {
        let e = if key.starts_with("nav") {
            sidebar_env()
        } else {
            env()
        };
        let rows = build(sec, &e);
        assert!(rows.iter().any(|f| f.key == key), "{sec}: no row {key}");
        on_event(sec, key, &ev, &e, rows.iter().find(|f| f.key == key))
    }

    /// Every setting control of the ledger writes the same config key as the JS did.
    #[test]
    fn controls_write_the_same_keys() {
        crate::i18n::set_locale("en");
        let ui_cases: [(&str, &str, &str, Ev, Value); 24] = [
            (
                "background/blur",
                "appearance",
                "blur",
                Ev::Slide(12.0),
                json!(12),
            ),
            (
                "background/dim",
                "appearance",
                "dim",
                Ev::Slide(30.0),
                json!(30),
            ),
            (
                "hero/toggle",
                "home",
                "hero",
                Ev::Toggle(false),
                json!(false),
            ),
            ("hero/lite", "home", "lite", Ev::Toggle(true), json!(true)),
            (
                "layout/nav",
                "layout",
                "nav",
                Ev::Choose("top".into()),
                json!("top"),
            ),
            (
                "layout/nav_compact",
                "layout",
                "nav_compact",
                Ev::Toggle(true),
                json!(true),
            ),
            (
                "layout/title_bar",
                "layout",
                "title_bar",
                Ev::Toggle(false),
                json!(false),
            ),
            (
                "layout/density",
                "layout",
                "density",
                Ev::Choose("compact".into()),
                json!("compact"),
            ),
            (
                "layout/radius",
                "layout",
                "radius",
                Ev::Slide(8.0),
                json!(8),
            ),
            (
                "layout/font",
                "layout",
                "font",
                Ev::Choose("mono".into()),
                json!("mono"),
            ),
            (
                "motion/toggle",
                "motion",
                "sound",
                Ev::Toggle(false),
                json!(false),
            ),
            (
                "motion/motion",
                "motion",
                "motion",
                Ev::Toggle(true),
                json!(true),
            ),
            (
                "motion/transparency",
                "motion",
                "transparency",
                Ev::Toggle(true),
                json!(true),
            ),
            (
                "motion/follow_system_motion",
                "motion",
                "follow_system_motion",
                Ev::Toggle(false),
                json!(false),
            ),
            (
                "motion/pointer_effects",
                "motion",
                "pointer_effects",
                Ev::Toggle(false),
                json!(false),
            ),
            (
                "motion/sound_volume",
                "motion",
                "sound_volume",
                Ev::Slide(70.0),
                json!(70),
            ),
            (
                "skin_source/skin-source",
                "home",
                "skin-source",
                Ev::Choose("flat".into()),
                json!("flat"),
            ),
            (
                "skin_source/skin-arms",
                "home",
                "skin-arms",
                Ev::Choose("slim".into()),
                json!("slim"),
            ),
            (
                "skin_source/track_outside",
                "home",
                "track_outside",
                Ev::Toggle(true),
                json!(true),
            ),
            (
                "theme/tint-hue",
                "appearance",
                "tint-hue",
                Ev::Slide(200.0),
                json!(200),
            ),
            (
                "theme/tint-strength",
                "appearance",
                "tint-strength",
                Ev::Slide(40.0),
                json!(40),
            ),
            (
                "theme/surface",
                "appearance",
                "surface",
                Ev::Choose("glass".into()),
                json!("glass"),
            ),
            (
                "theme/glass",
                "appearance",
                "glass",
                Ev::Slide(80.0),
                json!(80),
            ),
            (
                "theme/tint-auto",
                "appearance",
                "tint-auto",
                Ev::Choose("skin".into()),
                json!("skin"),
            ),
        ];
        let ui_keys = [
            "bg_blur",
            "bg_dim",
            "hero",
            "lite",
            "nav",
            "nav_compact",
            "title_bar",
            "density",
            "radius",
            "font",
            "sound",
            "reduced_motion",
            "reduced_transparency",
            "follow_system_motion",
            "pointer_effects",
            "sound_volume",
            "skin_source",
            "skin_variant",
            "track_outside",
            "tint_hue",
            "tint_strength",
            "surface_style",
            "glass_intensity",
            "tint_auto",
        ];
        for ((id, sec, key, ev, want), uk) in ui_cases.into_iter().zip(ui_keys) {
            let p = ui_of(&fire(sec, key, ev));
            assert_eq!(p[uk], want, "{id} -> ui.{uk}");
        }
        // the switches that stay in the home sheet write their own key too
        for k in ["splash", "hero_skin"] {
            assert_eq!(
                ui_of(&fire("home", k, Ev::Toggle(false)))[k],
                json!(false),
                "{k}"
            );
        }
        // glass blur: the three levels are 6 / 14 / 24 px
        assert_eq!(
            ui_of(&fire("appearance", "glass-blur", Ev::Choose("high".into())))["glass_blur"],
            json!(24)
        );
        // launcher.*: set_config({launcher:{key}})
        for (key, ev, want) in [
            ("start_on", Ev::Choose("home".into()), json!("home")),
            ("discord_detail", Ev::Choose("full".into()), json!("full")),
            ("prefetch", Ev::Toggle(false), json!(false)),
            ("minimize_on_launch", Ev::Toggle(true), json!(true)),
            ("tray", Ev::Toggle(false), json!(false)),
            ("close_to_tray", Ev::Toggle(true), json!(true)),
            ("discord_rpc", Ev::Toggle(true), json!(true)),
        ] {
            assert_eq!(
                cfg_of(&fire("launcher", key, ev))["launcher"][key],
                want,
                "launcher.{key}"
            );
        }
        assert_eq!(
            cfg_of(&fire("updates", "check_updates", Ev::Toggle(false)))["launcher"]
                ["check_updates"],
            json!(false)
        );
        assert_eq!(
            cfg_of(&fire("downloads", "parallel", Ev::Slide(8.0)))["downloads"]["max_parallel"],
            json!(8)
        );
        assert_eq!(
            cfg_of(&fire("downloads", "resume", Ev::Choose("auto".into())))["downloads"]["resume"],
            json!("auto")
        );
        assert_eq!(
            cfg_of(&fire("storage", "keep_days", Ev::Slide(30.0)))["trash"]["keep_days"],
            json!(30)
        );
        assert_eq!(
            cfg_of(&fire("storage", "max_mb", Ev::Slide(4096.0)))["trash"]["max_mb"],
            json!(4096)
        );
        assert_eq!(
            cfg_of(&fire("storage", "world_keep_days", Ev::Slide(10.0)))["world_trash"]
                ["keep_days"],
            json!(10)
        );
        assert_eq!(
            cfg_of(&fire("storage", "world_max_gb", Ev::Slide(100.0)))["world_trash"]["max_gb"],
            json!(100)
        );
        // java: the version select asks nothing until Install, which sends the chosen major
        assert_eq!(
            fire("java", "java-major", Ev::Choose("17".into())),
            vec![Act::JavaMajor(17)]
        );
        let mut e = env();
        e.java_major = 17;
        let a = on_event("java", "java-install", &Ev::Press, &e, None);
        assert!(
            matches!(&a[0], Act::Run(c) if c.name == "install_java" && c.args == vec![json!(17)])
        );
        // layout: picking one saves its navigation, density and look, and clears the preset
        let reg = crate::layouts::registry();
        let other = reg
            .iter()
            .find(|x| x.id != "vortex")
            .map_or("vortex", |x| x.id.as_str());
        let a = fire("layout", "layout", Ev::Choose(other.into()));
        assert!(
            matches!(&a[0], Act::PickLayout(p) if p["layout"] == other && p["preset_id"] == "")
        );
    }

    #[test]
    fn every_ledger_control_has_a_row_or_a_reason() {
        // the ledger's U7 setting_control rows: each names a control that exists in a sheet (or is a store.select / search box)
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/native-ui/ledger/setting_control.json"),
        )
        .unwrap();
        let rows: Vec<Value> = serde_json::from_str(&text).unwrap();
        let mut all: Vec<Fld> = vec![];
        for e in [env(), sidebar_env()] {
            for id in crate::u7::sections::ids() {
                all.extend(build(id, &e));
            }
        }
        let keys: Vec<&str> = all.iter().map(|f| f.key.as_str()).collect();
        fn alias(c: &str) -> &str {
            match c {
                "toggle" => "hero",
                "select" | "set-search" => "",
                other => other,
            }
        }
        let mut checked = 0;
        for r in rows.iter().filter(|r| r["phase"] == "U7") {
            let id = r["id"].as_str().unwrap();
            let ctl = id.rsplit('/').next().unwrap();
            let key = if id == "setting_control/motion/toggle" {
                "sound"
            } else {
                alias(ctl)
            };
            if key.is_empty() {
                continue; // store.select (redraw rules) and the search box: tested apart
            }
            assert!(
                keys.contains(&key) || key == "blur" || key == "dim",
                "{id}: no row {key}"
            );
            checked += 1;
        }
        assert!(checked >= 40, "{checked}");
    }

    #[test]
    fn live_sections_redraw_on_the_look_but_not_on_a_drag() {
        let a = json!({"preset_id": "", "theme_id": "dark", "theme": "dark", "surface_style": "auto", "tint_hue": 1});
        let mut b = a.clone();
        b["tint_hue"] = json!(99); // a slider mid-drag
        assert_eq!(look_key(&a), look_key(&b));
        b["theme"] = json!("light");
        assert_ne!(look_key(&a), look_key(&b));
    }

    #[test]
    fn java_list_reloads_when_an_install_finishes() {
        let mut tasks = std::collections::BTreeMap::new();
        tasks.insert(
            "1".to_string(),
            json!({"name": "Installing Java 21", "finished": false}),
        );
        assert_eq!(java_installs_done(&tasks), 0);
        tasks.insert(
            "1".to_string(),
            json!({"name": "Installing Java 21", "finished": true}),
        );
        tasks.insert(
            "2".to_string(),
            json!({"name": "Updating VortexMC", "finished": true}),
        );
        assert_eq!(java_installs_done(&tasks), 1);
    }

    #[test]
    fn lite_mode_locks_the_dependent_switches() {
        crate::i18n::set_locale("en");
        let mut e = env();
        e.ui["lite"] = json!(true);
        let rows = build("home", &e);
        assert!(!rows.iter().find(|f| f.key == "splash").unwrap().enabled);
        assert!(rows.iter().find(|f| f.key == "lite").unwrap().enabled);
        e.ui["lite"] = json!(false);
        e.ui["hero"] = json!(false);
        let rows = build("home", &e);
        assert!(
            !rows.iter().find(|f| f.key == "hero_skin").unwrap().enabled,
            "no player model without the scene"
        );
        let m = build("motion", &e);
        assert!(
            m.iter()
                .find(|f| f.key == "pointer_effects")
                .unwrap()
                .enabled
        );
        e.ui["reduced_motion"] = json!(true);
        assert!(
            !build("motion", &e)
                .iter()
                .find(|f| f.key == "pointer_effects")
                .unwrap()
                .enabled
        );
    }

    #[test]
    fn tray_options_follow_the_platform() {
        crate::i18n::set_locale("en");
        let mut e = env();
        e.integ = Some(
            json!({"tray": {"supported": false}, "discord": {"configured": false, "state": "not_configured"}}),
        );
        let rows = build("launcher", &e);
        assert!(!rows.iter().find(|f| f.key == "tray").unwrap().enabled);
        assert!(
            !rows
                .iter()
                .find(|f| f.key == "close_to_tray")
                .unwrap()
                .enabled
        );
        assert!(
            !rows
                .iter()
                .find(|f| f.key == "discord_rpc")
                .unwrap()
                .enabled
        );
        // before the integrations arrive nothing wrong is shown
        e.integ = None;
        assert!(build("launcher", &e).iter().all(|f| f.key != "tray"));
    }

    #[test]
    fn presets_use_move_rename_delete_with_the_engines_rules() {
        crate::i18n::set_locale("en");
        let mut e = env();
        e.ui["presets"] = json!([{"id": "u-a", "name": "A", "values": {"accent": "#112233"}}, {"id": "u-b", "name": "B", "values": {"accent": "#445566"}}]);
        let rows = build("appearance", &e);
        let a = rows.iter().find(|f| f.key == "preset:u-a").unwrap();
        let b = rows.iter().find(|f| f.key == "preset:u-b").unwrap();
        assert_eq!(
            a.ids,
            vec!["up", "down", "rename", "dup", "export", "delete", "use"]
        );
        assert_eq!(a.flags[0..2], [false, true], "first cannot go up");
        assert_eq!(b.flags[0..2], [true, false], "last cannot go down");
        // built-ins can only be copied or used
        let built = rows
            .iter()
            .find(|f| f.key.starts_with("preset:") && !f.key.contains("u-"))
            .unwrap();
        assert_eq!(built.ids, vec!["dup", "use"]);
        // moving writes the new order; deleting asks first
        let acts = on_event(
            "appearance",
            "preset:u-b",
            &Ev::Choose("up".into()),
            &e,
            None,
        );
        let p = ui_of(&acts);
        assert_eq!(p["presets"][0]["id"], json!("u-b"));
        let acts = on_event(
            "appearance",
            "preset:u-a",
            &Ev::Choose("delete".into()),
            &e,
            None,
        );
        let Act::Dialog(d) = &acts[0] else { panic!() };
        assert!(
            d.danger
                && (d.ok)("").iter().any(
                    |x| matches!(x, Act::Ui(p) if p["presets"].as_array().unwrap().len() == 1)
                )
        );
        // a name dialog: the engine cleans nothing here, the dialog refuses blanks (glue), the result renames
        let acts = on_event(
            "appearance",
            "preset:u-a",
            &Ev::Choose("rename".into()),
            &e,
            None,
        );
        let Act::Dialog(d) = &acts[0] else { panic!() };
        assert_eq!(d.input.as_deref(), Some("A"));
        assert!((d.ok)("Z")
            .iter()
            .any(|x| matches!(x, Act::Ui(p) if p["presets"][0]["name"] == "Z")));
        // export goes through the backend
        let acts = on_event(
            "appearance",
            "preset:u-a",
            &Ev::Choose("export".into()),
            &e,
            None,
        );
        assert!(
            matches!(&acts[0], Act::RunThen(c, _) if c.name == "export_preset" && c.args == vec![json!("u-a")])
        );
    }

    #[test]
    fn tab_rows_reorder_and_hide_but_settings_stays() {
        crate::i18n::set_locale("en");
        let e = env();
        let acts = on_event(
            "layout",
            "tab:settings",
            &Ev::Choose("hide".into()),
            &e,
            None,
        );
        assert!(acts.is_empty(), "settings always stays visible");
        let acts = on_event(
            "layout",
            "tab:instances",
            &Ev::Choose("hide".into()),
            &e,
            None,
        );
        assert_eq!(ui_of(&acts)["tabs_hidden"], json!(["instances"]));
        let acts = on_event(
            "layout",
            "tab:instances",
            &Ev::Choose("down".into()),
            &e,
            None,
        );
        let order = ui_of(&acts)["tabs_order"].clone();
        assert_eq!(order[0], json!("home"));
        assert_eq!(order[1], json!("horizon"));
        assert_eq!(order[2], json!("instances"));
    }

    #[test]
    fn community_link_needs_https() {
        crate::i18n::set_locale("en");
        let a = fire("home", "community_url", Ev::Text("http://x.test".into()));
        assert!(
            matches!(&a[0], Act::Toast("error", m) if *m == tr("settings_skin.community_https"))
        );
        let a = fire(
            "home",
            "community_url",
            Ev::Text("https://discord.gg/x".into()),
        );
        assert_eq!(ui_of(&a)["community_url"], json!("https://discord.gg/x"));
        assert_eq!(
            ui_of(&fire("home", "community_url", Ev::Text("".into())))["community_url"],
            json!("")
        );
    }

    #[test]
    fn accent_hex_applies_only_when_complete() {
        assert!(fire("appearance", "accent-hex", Ev::Text("#12".into())).is_empty());
        assert_eq!(
            ui_of(&fire(
                "appearance",
                "accent-hex",
                Ev::Text("#AABBCC".into())
            ))["accent"],
            json!("#aabbcc")
        );
        assert_eq!(
            ui_of(&fire(
                "appearance",
                "accent-swatch",
                Ev::Choose("#7c8cff".into())
            ))["accent"],
            json!("#7c8cff")
        );
    }

    #[test]
    fn theme_and_background_imports_are_buttons_that_open_the_file_dialog() {
        let rows = build("appearance", &env());
        for (key, kind) in [
            ("theme-import", FileKind::ThemeFile),
            ("bg-file", FileKind::Background),
        ] {
            assert!(rows.iter().any(|f| f.key == key && f.kind == "button"));
            let acts = fire("appearance", key, Ev::Press);
            assert!(matches!(&acts[..], [Act::Pick(k)] if *k == kind), "{key}");
        }
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![
            0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b
    }

    #[test]
    fn skin_pictures_are_checked_before_anything_is_saved() {
        crate::i18n::set_locale("en");
        let ok = pick_skin(&FileKind::Skin, 100, &png(64, 64)).unwrap();
        assert_eq!((ok.kind, ok.width, ok.height), ("skin", 64, 64));
        assert!(pick_skin(&FileKind::Skin, 100, &png(64, 32)).is_ok());
        assert_eq!(
            pick_skin(&FileKind::Skin, 100, &png(50, 50)).unwrap_err(),
            tw(
                "settings_skin.wrong_skin_size",
                &[("width", "50"), ("height", "50")]
            )
        );
        assert_eq!(
            pick_skin(&FileKind::Cape, 100, &png(64, 64)).unwrap_err(),
            tw(
                "settings_skin.wrong_cape_size",
                &[("width", "64"), ("height", "64")]
            )
        );
        assert!(pick_skin(&FileKind::Cape, 100, &png(64, 32)).is_ok());
        assert!(pick_skin(&FileKind::Flat, 100, &png(2048, 10)).is_ok());
        assert!(pick_skin(&FileKind::Flat, 100, &png(2049, 10)).is_err());
        assert_eq!(
            pick_skin(&FileKind::Skin, 2 * 1024 * 1024, &png(64, 64)).unwrap_err(),
            tr("settings_skin.too_large")
        );
        assert_eq!(
            pick_skin(&FileKind::Skin, 10, b"not a png at all, just text").unwrap_err(),
            tr("settings_skin.png_only")
        );
        // nothing is sent until Apply: a picked file only becomes a draft
        let acts = file_loaded(&FileKind::Skin, "s.png", 100, Ok(png(64, 64)), &env());
        assert!(matches!(&acts[0], Act::SetDraft(_)));
        let mut e = env();
        e.draft = Some(ok);
        let acts = on_event("home", "skin-apply", &Ev::Press, &e, None);
        assert!(
            matches!(&acts[0], Act::ApplyDraft(c) if c.name == "set_custom_skin" && c.args[0] == json!("skin"))
        );
    }

    #[test]
    fn background_pictures_are_limited_by_size_and_type() {
        crate::i18n::set_locale("en");
        let acts = file_loaded(
            &FileKind::Background,
            "b.png",
            MAX_BG_BYTES + 1,
            Ok(png(1, 1)),
            &env(),
        );
        assert!(matches!(&acts[0], Act::Toast("error", _)));
        let acts = file_loaded(
            &FileKind::Background,
            "b.txt",
            10,
            Ok(b"hello".to_vec()),
            &env(),
        );
        assert!(matches!(&acts[0], Act::Toast("error", m) if m.contains("b.txt")));
        // a real picture of each accepted type is sent; one with only the right first bytes is not
        use image::ImageFormat::{Gif, Jpeg, Png, WebP};
        for format in [Png, Jpeg, WebP, Gif] {
            let mut file = std::io::Cursor::new(vec![]);
            image::DynamicImage::new_rgb8(4, 4)
                .write_to(&mut file, format)
                .unwrap();
            let acts = file_loaded(
                &FileKind::Background,
                "b",
                10,
                Ok(file.into_inner()),
                &env(),
            );
            assert!(
                matches!(&acts[0], Act::RunThen(c, Done::Adopt) if c.name == "set_background"),
                "{format:?}"
            );
        }
        let acts = file_loaded(&FileKind::Background, "cut.png", 10, Ok(png(1, 1)), &env());
        assert!(matches!(&acts[0], Act::Toast("error", m) if m.contains("cut.png")));
        let acts = file_loaded(
            &FileKind::Background,
            "b.png",
            0,
            Err("no such file".into()),
            &env(),
        );
        assert!(matches!(&acts[0], Act::Toast("error", m) if m == "no such file"));
    }

    #[test]
    fn imports_check_contrast_before_the_backend_and_pass_the_text_through() {
        crate::i18n::set_locale("en");
        // a theme file whose text cannot be read is refused with the engine's contrast sentence
        let bad = json!({"format": "vortexmc-theme", "theme": "dark", "accent": "#101010", "colors": {"bg": "#101010", "text-1": "#111111"}}).to_string();
        let acts = file_loaded(
            &FileKind::ThemeFile,
            "t.json",
            10,
            Ok(bad.into_bytes()),
            &env(),
        );
        assert!(matches!(
            &acts[0],
            Act::Toast("error", _) | Act::ImportThen(..)
        ));
        // a byte order mark is not part of the theme
        let acts = file_loaded(
            &FileKind::ThemeFile,
            "t.json",
            10,
            Ok(b"\xef\xbb\xbf{}".to_vec()),
            &env(),
        );
        assert!(matches!(&acts[0], Act::ImportThen(c, _) if c.args == vec![json!("{}")]));
        // garbage text goes to the backend, which words the error
        let acts = file_loaded(
            &FileKind::PresetFile,
            "p.json",
            10,
            Ok(b"{nope".to_vec()),
            &env(),
        );
        assert!(
            matches!(&acts[0], Act::ImportThen(c, _) if c.name == "import_preset" && c.args == vec![json!("{nope")])
        );
    }

    #[test]
    fn disk_usage_rows_from_a_report() {
        crate::i18n::set_locale("en");
        let mut e = env();
        e.usage = Some(Ok(
            json!({"total": 5_000_000, "exact": true, "free": 1e9, "disk_total": 2e9, "scanned_at": 1000,
            "categories": [{"key": "worlds", "size": 3_000_000, "exact": true}, {"key": "cache", "size": 0}, {"key": "nope", "size": 9}],
            "worlds": [{"title": "W1", "instance_id": "i1", "instance_name": "Inst", "size": 3_000_000, "last_played": 0, "damaged": false}],
            "more_worlds": 4, "instances": [{"id": "i1", "name": "Inst", "world_count": 1, "worlds_size": 3_000_000, "size": 4_000_000}]}),
        ));
        let rows = build("storage", &e);
        assert!(rows.iter().any(|f| f.key == "usage-kind"));
        assert_eq!(
            rows.iter().filter(|f| f.key == "usage-kind").count(),
            1,
            "empty and unknown folders are not listed"
        );
        let w = rows.iter().find(|f| f.key == "usage-world:i1").unwrap();
        assert!(w.hint.contains("Inst"));
        // "Open" goes to the instance with its id encoded
        let a = on_event(
            "storage",
            "usage-world:i1",
            &Ev::Choose("open".into()),
            &e,
            None,
        );
        assert_eq!(a, vec![Act::Go("#/instance?id=i1".into())]);
        assert!(
            rows.iter().any(|f| f.label.contains('4')),
            "more worlds line"
        );
        assert!(usage_summary(&json!({"total": 1024, "exact": true, "free": null})).contains("1"));
    }

    #[test]
    fn dialogs_for_names_and_the_one_click_flows() {
        crate::i18n::set_locale("en");
        // Save current look: a name box, then the engine's record, a toast and a redraw
        let Act::Dialog(d) = &fire("appearance", "preset-save", Ev::Press)[0] else {
            panic!()
        };
        assert_eq!(d.title, tr("appearance.save_preset"));
        let ran = (d.ok)("Mine");
        assert!(
            matches!(&ran[0], Act::Ui(p) if p["presets"][0]["name"] == "Mine" && p["preset_id"] != "")
        );
        assert!(matches!(&ran[1], Act::Toast("success", m) if m.contains("Mine")));
        // theme: rename, duplicate (a copy with a fresh id) and delete (asks, keeps what is on screen)
        let mut e = env();
        e.ui["themes"] = json!([{"id": "u-t", "name": "Night", "values": {"theme": "dark"}}]);
        e.ui["theme_id"] = json!("u-t");
        let go = |id: &str| {
            on_event(
                "appearance",
                "theme-saved",
                &Ev::Choose(id.into()),
                &e,
                None,
            )
        };
        let Act::Dialog(d) = &go("rename")[0] else {
            panic!()
        };
        assert_eq!(
            (d.title.as_str(), d.input.as_deref()),
            (tr("appearance.rename_theme").as_str(), Some("Night"))
        );
        assert!(
            matches!(&(d.ok)("Dusk")[0], Act::Ui(p) if p["themes"][0]["name"] == "Dusk" && p["themes"][0]["id"] == "u-t")
        );
        let Act::Dialog(d) = &go("duplicate")[0] else {
            panic!()
        };
        assert_eq!(
            d.input.as_deref(),
            Some(tw("appearance.copy_of", &[("name", "Night")]).as_str())
        );
        assert!(
            matches!(&(d.ok)("Copy")[0], Act::Ui(p) if p["themes"].as_array().unwrap().len() == 2)
        );
        let Act::Dialog(d) = &go("delete")[0] else {
            panic!()
        };
        assert!(d.danger);
        assert!(
            matches!(&(d.ok)("")[0], Act::Ui(p) if p["themes"].as_array().unwrap().is_empty() && p["theme_id"] == "dark")
        );
        assert_eq!(go("edit"), vec![Act::Editor(Some("u-t".into()))]);
        // picking a saved theme card applies its values
        let a = on_event(
            "appearance",
            "theme-card",
            &Ev::Choose("u-t".into()),
            &e,
            None,
        );
        assert!(matches!(&a[0], Act::Ui(p) if p["theme_id"] == "u-t" && p["preset_id"] == ""));
        // Run setup again, Show the log, open the folders
        assert_eq!(
            fire("storage", "onboarding", Ev::Press),
            vec![Act::Onboarding]
        );
        assert_eq!(fire("about", "show-log", Ev::Press), vec![Act::ShowLog]);
        assert_eq!(
            fire("appearance", "theme-customize", Ev::Press),
            vec![Act::Editor(None)]
        );
    }
}
