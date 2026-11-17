//! pages/design.js + pages/design/*.js: the gallery of every token and component in every state, in any theme.
//! Choosing a theme or a surface here previews it without saving; leaving the page puts the saved look back.
//! The pixel gallery of the widgets is U2's (`gallery.slint`); this page is the same inventory as sheets of rows:
//! foundations are read from the live tokens (colour with contrast numbers), the rest are samples of each state.

use super::{patch, tr, tw, Act, DialogSpec, Ev, Fld};
use crate::presets;
use serde_json::{json, Value};
use std::sync::Arc;

/// (id, label key) in the order of the tab strip.
pub const TABS: [(&str, &str); 14] = [
    ("foundations", "design.foundations"),
    ("controls", "design.controls"),
    ("menus", "gx.tab_menus"),
    ("overlays", "gx.tab_overlays"),
    ("feedback", "gx.tab_feedback"),
    ("data", "gx.tab_data"),
    ("motion", "design.motion"),
    ("alive", "gx.tab_alive"),
    ("shell", "gx.tab_shell"),
    ("home", "gx.tab_home"),
    ("instances", "common.instances"),
    ("content", "gx.tab_content"),
    ("accounts", "routes.accounts"),
    ("system", "gx.tab_system"),
];

pub fn pick(tab: Option<&str>) -> &'static str {
    TABS.iter()
        .find(|t| Some(t.0) == tab)
        .map_or(TABS[0].0, |t| t.0)
}

#[derive(Clone, Debug, Default)]
pub struct Look {
    pub theme: String,
    /// "auto" | solid | frosted | glass
    pub surface: String,
    /// The saved `nav_compact`, for the shell tab's rail toggle.
    pub compact: bool,
}

/// The two selects of the page header.
pub fn header(look: &Look) -> Vec<Fld> {
    let themes: Vec<(&str, String)> = presets::BASES
        .iter()
        .map(|(id, n)| {
            (
                *id,
                if n.contains('.') {
                    tr(n)
                } else {
                    n.to_string()
                },
            )
        })
        .collect();
    vec![
        Fld::head(&tr("design.every_token_and_component")),
        Fld::note(&tr("design.with_every_state_switch_themes_to")),
        Fld::select(
            "gx-theme",
            &tr("design.preview_theme"),
            "",
            &themes,
            &look.theme,
        ),
        Fld::choice(
            "gx-surface",
            &tr("gx.surface"),
            "",
            &[
                ("auto", tr("gx.surface_auto")),
                ("solid", tr("gx.surface_solid")),
                ("frosted", tr("gx.surface_frosted")),
                ("glass", tr("gx.surface_glass")),
            ],
            &look.surface,
        ),
    ]
}

pub fn on_event(key: &str, ev: &Ev, look: &Look) -> Vec<Act> {
    match (key, ev) {
        ("gx-theme", Ev::Choose(id)) => vec![
            Act::Preview(patch(&[
                ("theme", json!(id)),
                ("surface_style", json!(look.surface)),
                ("colors", json!({})),
            ])),
            Act::Redraw,
        ],
        ("gx-surface", Ev::Choose(s)) => vec![
            Act::Preview(patch(&[
                ("theme", json!(look.theme)),
                ("surface_style", json!(s)),
                ("colors", json!({})),
            ])),
            Act::Redraw,
        ],
        ("gx-d-rename", Ev::Press) => vec![dialog(
            tr("gx.rename_instance"),
            String::new(),
            Some(tr("gx.rename_instance")),
            tr("gx.rename"),
            false,
        )],
        ("gx-d-delete", Ev::Press) => vec![dialog(
            tr("gx.delete_world_title"),
            tr("gx.delete_world_body"),
            None,
            tr("common.delete"),
            true,
        )],
        ("gx-t-info", Ev::Press) => vec![Act::Toast("info", tr("gx.copied"))],
        ("gx-t-success", Ev::Press) => vec![Act::Toast("success", tr("gx.mod_removed"))],
        ("gx-t-warning", Ev::Press) => vec![Act::Toast("warning", tr("gx.low_memory"))],
        ("gx-t-error", Ev::Press) => vec![Act::Toast("error", tr("gx.download_failed"))],
        ("gx-shell-rail", Ev::Press) => {
            vec![Act::Ui(patch(&[("nav_compact", json!(!look.compact))]))]
        }
        ("gx-shell-dialog", Ev::Press) => vec![
            dialog(
                tr("gx.shell_dialog_title"),
                tr("gx.shell_dialog_body"),
                None,
                tr("common.close"),
                false,
            ),
            Act::Toast("success", tr("gx.shell_repeat_msg")),
        ],
        ("gx-shell-repeat", Ev::Press) => vec![Act::Toast("info", tr("gx.shell_repeat_msg"))],
        _ => vec![],
    }
}

fn dialog(
    title: String,
    body: String,
    input: Option<String>,
    confirm: String,
    danger: bool,
) -> Act {
    Act::Dialog(DialogSpec {
        title,
        body,
        confirm,
        danger,
        input,
        ok: Arc::new(|_| vec![]),
    })
}

fn block(title: &str, note: Option<&str>) -> Vec<Fld> {
    let mut v = vec![Fld::head(&tr(title))];
    if let Some(n) = note {
        v.push(Fld::note(&tr(n)));
    }
    v
}

/// WCAG contrast "4.5:1" of two `#rrggbb` token values, "-" when one is not a plain colour.
pub fn ratio_text(fg: &str, bg: &str) -> String {
    let ok = |c: &str| {
        c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
    };
    if ok(fg) && ok(bg) {
        format!("{:.1}:1", crate::colorcore::ratio(fg, bg))
    } else {
        "-".into()
    }
}

/// Foundations from the live tokens: `tok("--bg")` is the token's value in the current theme.
pub fn foundations(tok: &dyn Fn(&str) -> String) -> Vec<Fld> {
    let mut out = block(
        "design_foundations.color",
        Some("design_foundations.numbers_are_contrast_against_the_surface"),
    );
    let surface = tok("--surface-1");
    for t in [
        "--bg",
        "--surface-1",
        "--surface-2",
        "--surface-3",
        "--border",
        "--border-strong",
    ] {
        out.push(Fld::actions("gx-token", t, &tok(t), &[]));
    }
    out.push(Fld::head(&tr("design_foundations.ink_on_surface")));
    for t in [
        "--text-1",
        "--text-2",
        "--text-3",
        "--accent-text",
        "--status-danger",
        "--status-success",
        "--status-warning",
        "--status-info",
    ] {
        let v = tok(t);
        out.push(Fld::actions(
            "gx-token",
            t,
            &format!("{v} · {}", ratio_text(&v, &surface)),
            &[],
        ));
    }
    out.push(Fld::head(&tr("design_foundations.accent_ramp")));
    for n in [50, 100, 200, 300, 400, 500, 600, 700, 800, 900] {
        let t = format!("--accent-{n}");
        out.push(Fld::actions("gx-token", &t, &tok(&t), &[]));
    }
    out.extend(block("design_foundations.type", Some("gx.type_note")));
    for (cls, spec, key) in [
        ("t-display", "40 / 600", "design_foundations.display"),
        ("t-title", "28 / 600", "design_foundations.page_title"),
        ("t-heading", "20 / 600", "design_foundations.heading"),
        ("t-subheading", "16 / 600", "design_foundations.subheading"),
        (
            "t-body",
            "14 / 400",
            "design_foundations.body_text_for_most_things",
        ),
    ] {
        out.push(Fld::actions(
            "gx-type",
            &tr(key),
            &format!("{cls} {spec}"),
            &[],
        ));
    }
    out.extend(block(
        "design_foundations.spacing_and_radius",
        Some("gx.space_note"),
    ));
    for n in 1..=7 {
        let t = format!("--space-{n}");
        out.push(Fld::actions("gx-space", &t, &tok(&t), &[]));
    }
    for r in ["sm", "md", "lg", "pill"] {
        let t = format!("--radius-{r}");
        out.push(Fld::actions("gx-radius", &t, &tok(&t), &[]));
    }
    out.extend(block(
        "design_foundations.elevation",
        Some("design_foundations.four_layered_levels_1_resting_cards"),
    ));
    for n in 1..=4 {
        out.push(Fld::actions(
            "gx-shadow",
            &tw("design_foundations.level_n", &[("n", &n.to_string())]),
            &tok(&format!("--shadow-{n}")),
            &[],
        ));
    }
    out.extend(block(
        "design_foundations.motion",
        Some("design_foundations.transform_and_opacity_only_reduced_motion"),
    ));
    for (t, ms, use_) in [
        ("--dur-1", "90 ms", "press"),
        ("--dur-2", "150 ms", "hover"),
        ("--dur-3", "220 ms", "enter"),
    ] {
        out.push(Fld::actions("gx-dur", &format!("{t} {ms}"), use_, &[]));
    }
    out.push(Fld::actions(
        "gx-dur",
        "--dur-4 360 ms",
        &tr("design_foundations.large_move"),
        &[],
    ));
    out.extend(block(
        "design_foundations.icons",
        Some("design_foundations.lucide_one_sprite_1_5px_stroke"),
    ));
    out.push(Fld::note(&crate::icons::names().join(", ")));
    out
}

fn states(label: &str, hint: &str) -> Vec<Fld> {
    vec![
        Fld::switch(
            "gx-on",
            &format!("{label}: {}", tr("gx.state_on")),
            hint,
            true,
            true,
        ),
        Fld::switch(
            "gx-off",
            &format!("{label}: {}", tr("gx.state_off")),
            "",
            false,
            true,
        ),
        Fld::switch(
            "gx-disabled",
            &format!("{label}: {}", tr("gx.state_disabled")),
            "",
            true,
            false,
        ),
    ]
}

/// One tab's sheet. Samples are static: nothing launches, nothing saves.
pub fn tab(id: &str, tok: &dyn Fn(&str) -> String) -> Vec<Fld> {
    match id {
        "foundations" => foundations(tok),
        "controls" => {
            let mut o = block("gx.buttons", None);
            o.push(Fld::button("gx-b1", &tr("common.save"), "check").primary());
            o.push(Fld::button("gx-b2", &tr("common.cancel"), ""));
            o.push(Fld::button("gx-b3", &tr("common.delete"), "trash-2").danger());
            o.push(Fld::button("gx-b4", &tr("common.open"), "external-link").with_enabled(false));
            o.extend(block("gx.buttons_in_use", None));
            o.extend(states(&tr("gx.switch"), ""));
            o.extend(block("gx.selection", Some("gx.selection_note")));
            o.push(Fld::choice(
                "gx-seg",
                &tr("gx.segmented"),
                "",
                &[("a", tr("gx.comfortable")), ("b", tr("gx.compact"))],
                "a",
            ));
            let mut radio = Fld::select(
                "gx-radio",
                &tr("gx.radio"),
                "",
                &[("a", tr("gx.overview")), ("b", tr("gx.logs"))],
                "a",
            );
            radio.kind = "radio";
            o.push(radio);
            o.extend(block("gx.sliders", Some("gx.sliders_note")));
            o.push(Fld::slider(
                "gx-slider",
                &tr("gx.glass_intensity"),
                "",
                (0.0, 100.0, 1.0),
                60.0,
                "60",
                true,
            ));
            o.extend(block("gx.text_fields", None));
            o.push(Fld::text("gx-text", &tr("gx.text_fields"), "", "", ""));
            let mut bad = Fld::text("gx-bad", &tr("gx.state_error"), "", "x", "");
            bad.error = tr("gx.state_error");
            o.push(bad);
            o
        }
        "menus" => {
            let mut o = block("gx.menus", Some("gx.menus_note"));
            o.push(Fld::button("gx-m1", &tr("common.open"), "external-link"));
            o.push(Fld::button("gx-m2", &tr("common.delete"), "trash-2").danger());
            o.extend(block("gx.context_menu", Some("gx.context_note")));
            o.extend(block("gx.menu_states", Some("gx.menu_states_note")));
            o.push(Fld::button("gx-m3", &tr("gx.state_disabled"), "").with_enabled(false));
            o
        }
        "overlays" => {
            let mut o = block("gx.dialogs", Some("gx.dialogs_note"));
            o.push(Fld::button("gx-d-rename", &tr("gx.rename"), "pencil"));
            o.push(Fld::button("gx-d-delete", &tr("gx.delete_world"), "trash-2").danger());
            o.extend(block("gx.toasts", Some("gx.toasts_note")));
            o.push(Fld::button("gx-t-info", &tr("gx.info"), ""));
            o.push(Fld::button("gx-t-success", &tr("gx.success_undo"), ""));
            o.push(Fld::button("gx-t-warning", &tr("gx.warning"), ""));
            o.push(Fld::button("gx-t-error", &tr("gx.error"), ""));
            o.extend(block("gx.tooltips", Some("gx.tooltips_note")));
            o
        }
        "feedback" => {
            let mut o = block("gx.banners", Some("gx.banners_note"));
            for k in ["info", "success", "warning", "danger"] {
                o.push(Fld::banner(k, k, &tr("gx.banners_note")));
            }
            o.extend(block("gx.badges_chips", Some("gx.badges_chips_note")));
            o.extend(block("gx.progress", Some("gx.progress_note")));
            o.push(Fld::slider(
                "gx-prog",
                &tr("gx.progress"),
                "",
                (0.0, 100.0, 1.0),
                40.0,
                "40%",
                false,
            ));
            o.extend(block("gx.states", Some("gx.states_note")));
            o
        }
        "data" => [
            "gx.cards",
            "gx.stats",
            "gx.avatars",
            "gx.lists",
            "gx.world_rows",
        ]
        .iter()
        .flat_map(|k| block(k, Some(&format!("{k}_note"))))
        .collect(),
        "motion" => {
            let mut o = block(
                "design_motion.durations_in_use",
                Some("design_motion.read_from_the_tokens_so_this"),
            );
            for (k, n) in [
                ("--dur-1", "90"),
                ("--dur-2", "150"),
                ("--dur-3", "220"),
                ("--dur-4", "360"),
            ] {
                o.push(Fld::actions(
                    "gx-dur",
                    k,
                    &format!("{n} ms · {}", tok(k)),
                    &[],
                ));
            }
            for (t, n) in [
                ("design_motion.page_transitions", None),
                (
                    "design_motion.lists_flip",
                    Some("design_motion.items_slide_to_their_new_place"),
                ),
                (
                    "design_motion.numbers_and_progress",
                    Some("design_motion.only_the_digits_change_in_tabular"),
                ),
                (
                    "design_motion.loading_without_flashing",
                    Some("design_motion.a_load_under_120_ms_shows"),
                ),
                (
                    "design_motion.launch_flow",
                    Some("design_motion.play_becomes_preparing_with_a_bar"),
                ),
            ] {
                o.extend(block(t, n));
            }
            o
        }
        "alive" => [
            "gx_alive.spring_title",
            "gx_alive.pointer_title",
            "gx_alive.sounds_title",
            "gx_alive.running_title",
            "gx_alive.icons_title",
            "gx_alive.reveal_title",
            "gx_alive.shared_title",
        ]
        .iter()
        .flat_map(|k| block(k, None))
        .collect(),
        "shell" => {
            let mut o = block("gx.shell_nav", Some("gx.shell_nav_note"));
            o.push(Fld::button(
                "gx-shell-rail",
                &tr("gx.shell_toggle_rail"),
                "",
            ));
            o.extend(block("gx.shell_titlebar", Some("gx.shell_titlebar_note")));
            o.extend(block("gx.shell_toasts", None));
            o.push(Fld::button("gx-shell-repeat", &tr("gx.shell_repeat"), ""));
            o.push(Fld::button(
                "gx-shell-dialog",
                &tr("gx.shell_dialog_title"),
                "layers",
            ));
            o.extend(block("gx.shell_palette", None));
            o
        }
        "home" => ["home_side.instances", "home_launch.launch"]
            .iter()
            .flat_map(|k| block(k, None))
            .collect(),
        "instances" => block("common.instances", None),
        "content" => block("gx.tab_content", None),
        "accounts" => {
            let mut o = block("gx_acct.flow", Some("gx_acct.flow_note"));
            o.extend(block("gx_acct.failures", None));
            o.extend(block("gx_acct.faces", None));
            o.extend(block("gx_acct.gates", None));
            o
        }
        "system" => {
            let mut o = block("gx_sys.settings_row", None);
            o.extend(states(&tr("gx_sys.row_label"), &tr("gx_sys.row_hint")));
            o.extend(block("gx_sys.verdict", None));
            for (k, state) in [
                ("security.active", "success"),
                ("security.check", "warning"),
                ("security.problem", "danger"),
            ] {
                o.push(Fld::banner(state, &tr(k), ""));
            }
            o.extend(block("gx_sys.signal", None));
            o.extend(block("gx_sys.track", None));
            o.extend(block("gx_sys.trash", None));
            o
        }
        _ => vec![],
    }
}

/// The base look a preview starts from, and what the page restores on leave.
pub fn saved_look(ui: &Value) -> serde_json::Map<String, Value> {
    patch(&[
        ("theme", ui["theme"].clone()),
        ("colors", ui["colors"].clone()),
        ("surface_style", ui["surface_style"].clone()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok(t: &str) -> String {
        match t {
            "--surface-1" | "--bg" => "#111111".into(),
            "--text-1" => "#ffffff".into(),
            _ => "#808080".into(),
        }
    }

    #[test]
    fn fourteen_tabs_each_with_rows() {
        crate::i18n::set_locale("en");
        assert_eq!(TABS.len(), 14);
        for (id, _) in TABS {
            assert!(tab(id, &tok).iter().any(|f| f.kind == "head"), "{id}");
        }
        assert_eq!(pick(Some("nope")), "foundations");
        assert_eq!(pick(Some("motion")), "motion");
    }

    #[test]
    fn contrast_numbers_are_real() {
        assert_eq!(ratio_text("#ffffff", "#000000"), "21.0:1");
        assert_eq!(ratio_text("rgba(1,2,3,.5)", "#000000"), "-");
        crate::i18n::set_locale("en");
        let rows = foundations(&tok);
        let r = rows.iter().find(|f| f.label == "--text-1").unwrap();
        assert!(r.hint.ends_with(":1"), "{}", r.hint);
    }

    #[test]
    fn the_samples_open_their_dialogs_and_toasts() {
        crate::i18n::set_locale("en");
        let look = Look {
            theme: "dark".into(),
            surface: "auto".into(),
            compact: true,
        };
        let Act::Dialog(d) = &on_event("gx-d-delete", &Ev::Press, &look)[0] else {
            panic!()
        };
        assert!(d.danger && d.title == tr("gx.delete_world_title") && d.input.is_none());
        let Act::Dialog(d) = &on_event("gx-d-rename", &Ev::Press, &look)[0] else {
            panic!()
        };
        assert!(d.input.is_some());
        let a = on_event("gx-shell-dialog", &Ev::Press, &look);
        assert!(
            matches!(&a[0], Act::Dialog(d) if d.title == tr("gx.shell_dialog_title"))
                && matches!(a[1], Act::Toast("success", _))
        );
        assert!(
            matches!(&on_event("gx-shell-rail", &Ev::Press, &look)[0], Act::Ui(p) if p["nav_compact"] == false),
            "compact goes wide"
        );
        for (k, kind) in [
            ("gx-t-info", "info"),
            ("gx-t-success", "success"),
            ("gx-t-warning", "warning"),
            ("gx-t-error", "error"),
        ] {
            assert!(
                matches!(&on_event(k, &Ev::Press, &look)[0], Act::Toast(t, _) if *t == kind),
                "{k}"
            );
        }
    }

    #[test]
    fn picking_a_theme_previews_without_saving() {
        let look = Look {
            theme: "dark".into(),
            surface: "auto".into(),
            compact: false,
        };
        let acts = on_event("gx-theme", &Ev::Choose("light".into()), &look);
        assert!(
            matches!(&acts[0], Act::Preview(p) if p["theme"] == "light" && p["surface_style"] == "auto")
        );
        assert!(!acts
            .iter()
            .any(|a| matches!(a, Act::Ui(_) | Act::Config(..))));
    }
}
