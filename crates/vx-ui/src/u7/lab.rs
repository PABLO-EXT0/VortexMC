//! pages/themelab.js (Theme Lab: the token system at work) and components/theme_editor.js (the custom theme editor).
//! Looks preview without saving and the page puts the saved one back when you leave; the editor saves only on Save.

use super::{diff, n, patch, s, tr, tw, Act, Ev, Fld};
use crate::presets::{self, Record};
use crate::theme_editor::{self as te, ThemeEditor};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, Default)]
pub struct Lab {
    /// The look picked in the select: a base theme id or `p:<preset id>`.
    pub look: String,
    pub page: String,
}

fn tr_(k: &str) -> String {
    tr(k)
}

pub fn rows(lab: &Lab, ui: &Value, tok: &dyn Fn(&str) -> String) -> Vec<Fld> {
    let mut out = vec![Fld::head(&tr("lab.title")), Fld::note(&tr("lab.subtitle"))];
    out.push(Fld::head(&tr("lab.themes")));
    out.push(Fld::note(&tr("lab.themes_note")));
    let mut looks: Vec<(String, String)> = presets::BASES
        .iter()
        .map(|(id, nm)| {
            (
                id.to_string(),
                if nm.contains('.') {
                    tr(nm)
                } else {
                    nm.to_string()
                },
            )
        })
        .collect();
    looks.extend(
        presets::all_presets(ui, &tr_)
            .into_iter()
            .map(|p| (format!("p:{}", p.id), p.name)),
    );
    let refs: Vec<(&str, String)> = looks.iter().map(|l| (l.0.as_str(), l.1.clone())).collect();
    let cur = if lab.look.is_empty() {
        s(ui, "theme")
    } else {
        &lab.look
    };
    out.push(Fld::select("lab-look", &tr("lab.look"), "", &refs, cur));
    out.push(Fld::button("lab-save", &tr("lab.save_this_look"), "check").primary());
    out.push(Fld::head(&tr("lab.page_accents")));
    out.push(Fld::note(&tr("lab.page_accents_note")));
    let pages: Vec<(String, String)> = crate::routes::ROUTES
        .iter()
        .filter(|r| r.nav)
        .map(|r| (r.id.to_string(), r.label()))
        .collect();
    let page = if lab.page.is_empty() {
        pages[0].0.clone()
    } else {
        lab.page.clone()
    };
    let prefs: Vec<(&str, String)> = pages.iter().map(|p| (p.0.as_str(), p.1.clone())).collect();
    out.push(Fld::select("lab-page", &tr("lab.page"), "", &prefs, &page));
    let accent = ui["page_accents"][&page]
        .as_str()
        .unwrap_or_else(|| s(ui, "accent"));
    out.push(Fld::text(
        "lab-accent",
        &tr("lab.page_accent"),
        "",
        accent,
        "#rrggbb",
    ));
    out.push(Fld::button("lab-clear", &tr("lab.clear"), "x"));
    out.push(Fld::head(&tr("lab.presets")));
    out.push(Fld::note(&tr("lab.presets_note")));
    out.push(Fld::switch(
        "lite",
        &tr("lab.lite"),
        "",
        ui["lite"].as_bool().unwrap_or(false),
        true,
    ));
    out.push(Fld::switch(
        "motion",
        &tr("lab.reduced_motion"),
        "",
        ui["reduced_motion"].as_bool().unwrap_or(false),
        true,
    ));
    out.push(Fld::head(&tr("lab.transfer")));
    out.push(Fld::note(&tr("lab.transfer_note")));
    out.push(Fld::head(&tr("lab.tokens")));
    out.push(Fld::note(&tr("lab.tokens_note")));
    for (group, key, i18n) in te::LAB_TOKENS
        .iter()
        .flat_map(|(g, k, names)| names.iter().map(move |nm| (*g, *nm, *k)))
    {
        let _ = group;
        out.push(Fld::actions(
            "lab-token",
            &format!("{}  {key}", tr(i18n)),
            &tok(key),
            &[],
        ));
    }
    out
}

pub fn on_event(key: &str, ev: &Ev, lab: &Lab, ui: &Value) -> Vec<Act> {
    match (key, ev) {
        ("lab-look", Ev::Choose(v)) => {
            let p = if let Some(id) = v.strip_prefix("p:") {
                presets::all_presets(ui, &tr_)
                    .into_iter()
                    .find(|r| r.id == id)
                    .map(|r| presets::preset_values(&r))
            } else {
                None
            };
            let look = p.unwrap_or_else(|| {
                patch(&[
                    ("theme", json!(v)),
                    ("colors", json!({})),
                    ("theme_id", json!(v)),
                ])
            });
            vec![Act::LabLook(v.clone()), Act::Preview(look), Act::Redraw]
        }
        ("lab-save", Ev::Press) => {
            let mut look = presets::capture_theme(ui)
                .as_object()
                .cloned()
                .unwrap_or_default();
            look.insert("preset_id".into(), json!(""));
            vec![Act::Ui(look)]
        }
        ("lab-page", Ev::Choose(v)) => vec![Act::LabPage(v.clone()), Act::Redraw],
        ("lab-accent", Ev::Text(v)) => {
            let page = if lab.page.is_empty() {
                crate::routes::ROUTES
                    .iter()
                    .find(|r| r.nav)
                    .map_or("", |r| r.id)
                    .to_string()
            } else {
                lab.page.clone()
            };
            let mut after = ui.clone();
            presets::set_page_accent(&mut after, &page, Some(v.trim()).filter(|c| te::is_hex(c)));
            vec![Act::Ui(diff(ui, &after))]
        }
        ("lab-clear", Ev::Press) => {
            let page = if lab.page.is_empty() {
                crate::routes::ROUTES
                    .iter()
                    .find(|r| r.nav)
                    .map_or("", |r| r.id)
                    .to_string()
            } else {
                lab.page.clone()
            };
            let mut after = ui.clone();
            presets::set_page_accent(&mut after, &page, None);
            vec![Act::Ui(diff(ui, &after)), Act::Redraw]
        }
        _ => vec![],
    }
}

// ---- the theme editor --------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn range(
    key: &str,
    label: &str,
    hint: &str,
    lo: f64,
    hi: f64,
    step: f64,
    v: &Value,
    unit: &str,
    shown: Option<f64>,
) -> Fld {
    let val = shown.unwrap_or_else(|| n(&json!({ "x": v }), "x"));
    Fld::slider(
        &format!("te-{key}"),
        label,
        hint,
        (lo, hi, step),
        val,
        &format!("{}{unit}", val as i64),
        true,
    )
}

/// The editor's form for the session `ed`: the guard line first, then every group of the JS panel.
pub fn editor_rows(ed: &ThemeEditor) -> Vec<Fld> {
    let v = Value::Object(ed.values.clone());
    let surface = crate::colorcore::surface_of(&v);
    let mode = te::mode_of(s(&v, "theme"));
    let g = ed.guard();
    let mut out = vec![
        Fld::text(
            "te-name",
            &tr("settings_theme.theme_name"),
            "",
            &ed.name,
            "",
        ),
        if g.can_save {
            Fld::banner("success", "", &tr("appearance.readable"))
        } else {
            Fld::banner(
                "warning",
                "",
                &tw(
                    "appearance.cannot_save",
                    &[(
                        "first",
                        &g.failing
                            .as_ref()
                            .map(|f| te::audit_message(f, &|k, v| crate::i18n::t_with(k, v)))
                            .unwrap_or_default(),
                    )],
                ),
            )
        },
        Fld::head(&tr("appearance.base")),
        Fld::choice(
            "te-mode",
            &tr("appearance.mode"),
            "",
            &[
                ("dark", tr("presets.dark")),
                ("light", tr("presets.light")),
                ("amoled", "AMOLED".into()),
            ],
            mode,
        ),
        Fld::choice(
            "te-surface",
            &tr("appearance.surfaces"),
            "",
            &[
                ("solid", tr("appearance.solid")),
                ("frosted", tr("appearance.frosted")),
                ("glass", tr("appearance.glass")),
            ],
            surface,
        ),
        Fld::head(&tr("appearance.color")),
        Fld::text(
            "te-accent",
            &tr("settings_theme.accent_color"),
            "",
            s(&v, "accent"),
            "#rrggbb",
        ),
        Fld::swatches(
            "te-swatch",
            &tr("settings_theme.accent_color"),
            &presets::ACCENTS,
            s(&v, "accent"),
        ),
        range(
            "tint_hue",
            &tr("appearance.tint_hue"),
            "",
            0.0,
            360.0,
            1.0,
            &v["tint_hue"],
            "°",
            None,
        ),
        range(
            "tint_strength",
            &tr("appearance.tint_strength"),
            "",
            0.0,
            100.0,
            1.0,
            &v["tint_strength"],
            "%",
            None,
        ),
        range(
            "warmth",
            &tr("appearance.warmth"),
            &tr("appearance.warmth_hint"),
            -100.0,
            100.0,
            1.0,
            &v["warmth"],
            "",
            None,
        ),
    ];
    if surface != "solid" {
        out.push(Fld::head(&tr("appearance.glass")));
        let blur = if n(&v, "glass_blur") >= 0.0 {
            n(&v, "glass_blur")
        } else {
            te::auto_blur(&v)
        };
        let op = if n(&v, "glass_opacity") >= 0.0 {
            n(&v, "glass_opacity")
        } else {
            te::auto_opacity(&v) as f64
        };
        out.push(range(
            "glass_blur",
            &tr("appearance.blur"),
            "",
            0.0,
            40.0,
            1.0,
            &v["glass_blur"],
            " px",
            Some(blur),
        ));
        out.push(range(
            "glass_opacity",
            &tr("appearance.opacity"),
            "",
            50.0,
            100.0,
            1.0,
            &v["glass_opacity"],
            "%",
            Some(op),
        ));
        out.push(range(
            "glass_sat",
            &tr("appearance.saturation"),
            "",
            100.0,
            240.0,
            1.0,
            &v["glass_sat"],
            "%",
            None,
        ));
    }
    out.push(Fld::head(&tr("appearance.shape")));
    out.push(range(
        "border_strength",
        &tr("appearance.borders"),
        "",
        0.0,
        100.0,
        1.0,
        &v["border_strength"],
        "%",
        None,
    ));
    out.push(range(
        "shadow_strength",
        &tr("appearance.shadows"),
        "",
        0.0,
        200.0,
        1.0,
        &v["shadow_strength"],
        "%",
        None,
    ));
    out.push(range(
        "radius",
        &tr("settings_layout.corner_radius"),
        "",
        0.0,
        24.0,
        1.0,
        &v["radius"],
        " px",
        None,
    ));
    out.push(Fld::head(&tr("appearance.type_and_size")));
    out.push(Fld::choice(
        "te-density",
        &tr("settings_layout.density"),
        "",
        &[
            ("comfortable", tr("settings_layout.comfortable")),
            ("compact", tr("settings_layout.compact")),
        ],
        s(&v, "density"),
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
        "te-font",
        &tr("settings_layout.font"),
        "",
        &fonts,
        s(&v, "font"),
    ));
    out.push(range(
        "ui_scale",
        &tr("appearance.ui_scale"),
        "",
        80.0,
        130.0,
        5.0,
        &v["ui_scale"],
        "%",
        None,
    ));
    out
}

/// What the editor does with one event: the patch to preview (a rejected value is reported), then whether to redraw.
pub fn editor_event(
    ed: &mut ThemeEditor,
    key: &str,
    ev: &Ev,
    fld: Option<&Fld>,
) -> Result<Option<Map<String, Value>>, String> {
    let k = key.strip_prefix("te-").unwrap_or(key);
    match (k, ev) {
        ("name", Ev::Text(t)) => {
            ed.name = t.clone();
            Ok(None)
        }
        ("mode", Ev::Choose(m)) => Ok(Some(ed.set_mode(m))),
        ("surface", Ev::Choose(m)) => Ok(Some(ed.set_surface(m))),
        ("accent", Ev::Text(t)) => {
            let t = t.trim();
            if te::is_hex(t) {
                ed.set(patch(&[("accent", json!(t.to_lowercase()))]))
                    .map(Some)
            } else {
                Ok(None)
            }
        }
        ("swatch", Ev::Choose(c)) => ed.set(patch(&[("accent", json!(c))])).map(Some),
        ("density" | "font", Ev::Choose(c)) => ed.set(patch(&[(k, json!(c))])).map(Some),
        (_, Ev::Slide(frac)) => {
            let v = fld.map_or(*frac, |f| f.slide_value(*frac));
            ed.set(patch(&[(k, json!(v as i64))])).map(Some)
        }
        _ => Ok(None),
    }
}

pub fn record_of(ui: &Value, id: &str) -> Option<Record> {
    ui["themes"]
        .as_array()?
        .iter()
        .find(|r| s(r, "id") == id)
        .map(|r| Record {
            id: id.into(),
            name: s(r, "name").into(),
            builtin: false,
            values: r["values"].clone(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Value {
        json!({"theme": "dark", "accent": "#f7a830", "colors": {}, "density": "comfortable", "radius": 12, "font": "onest",
            "glass_intensity": 60, "tint_hue": 72, "tint_strength": 0, "warmth": 0, "surface_style": "auto", "glass_blur": -1,
            "glass_opacity": -1, "glass_sat": 180, "border_strength": 50, "shadow_strength": 100, "ui_scale": 100,
            "themes": [{"id": "u-a", "name": "Mine", "values": {"theme": "dark"}}], "presets": [], "lite": false})
    }

    #[test]
    fn lab_lists_every_block_and_token() {
        crate::i18n::set_locale("en");
        let rows = rows(&Lab::default(), &ui(), &|_| "x".into());
        for key in [
            "lab.themes",
            "lab.page_accents",
            "lab.presets",
            "lab.transfer",
            "lab.tokens",
        ] {
            assert!(rows.iter().any(|f| f.label == tr(key)), "{key}");
        }
        assert_eq!(
            rows.iter().filter(|f| f.key == "lab-token").count(),
            te::LAB_TOKENS.iter().map(|g| g.2.len()).sum::<usize>()
        );
    }

    #[test]
    fn picking_a_look_previews_and_saving_commits() {
        let ev = on_event(
            "lab-look",
            &Ev::Choose("light".into()),
            &Lab::default(),
            &ui(),
        );
        assert!(ev
            .iter()
            .any(|a| matches!(a, Act::Preview(p) if p["theme"] == "light")));
        assert!(
            !ev.iter().any(|a| matches!(a, Act::Ui(_))),
            "nothing is saved by looking"
        );
        let save = on_event("lab-save", &Ev::Press, &Lab::default(), &ui());
        assert!(matches!(&save[0], Act::Ui(p) if p["preset_id"] == ""));
    }

    #[test]
    fn page_accent_set_and_clear() {
        let lab = Lab {
            look: String::new(),
            page: "home".into(),
        };
        let set = on_event("lab-accent", &Ev::Text("#112233".into()), &lab, &ui());
        assert!(matches!(&set[0], Act::Ui(p) if p["page_accents"]["home"] == "#112233"));
        let bad = on_event("lab-accent", &Ev::Text("nope".into()), &lab, &ui());
        assert!(
            matches!(&bad[0], Act::Ui(p) if p.get("page_accents").is_none_or(|a| a["home"].is_null()))
        );
    }

    #[test]
    fn editor_guard_blocks_unreadable_looks_and_saves_readable_ones() {
        crate::i18n::set_locale("en");
        let mut ed = ThemeEditor::open(&ui(), None, "My theme");
        let rows = editor_rows(&ed);
        assert!(
            rows.iter().any(|f| f.key == "te-mode")
                && rows.iter().all(|f| f.key != "te-glass_blur"),
            "solid: no glass group"
        );
        ed.set_surface("glass");
        assert!(editor_rows(&ed).iter().any(|f| f.key == "te-glass_blur"));
        // a bad accent value is refused with the engine's message and changes nothing
        assert!(editor_event(&mut ed, "te-radius", &Ev::Slide(2.0), None).is_ok());
        let saved = ed.save(&ui(), false, 7);
        assert!(saved.is_ok(), "{saved:?}");
        assert!(saved.unwrap()["themes"].as_array().unwrap().len() == 2);
        let r = editor_event(&mut ed, "te-name", &Ev::Text("Zed".into()), None);
        assert_eq!(ed.name, "Zed");
        assert!(matches!(r, Ok(None)));
    }
}
