//! theme_audit.js: the contrast guard. Pure: give it ui values, it returns what would be unreadable. A look with any
//! failure can be previewed but not saved. WCAG: 4.5:1 for text, 3:1 for control edges.

use crate::colorcore::{self as cc};
use serde_json::Value;

const TEXT: f64 = 4.5;
const UI: f64 = 3.0;
const LAYERS: [&str; 4] = ["bg", "surface-1", "surface-2", "surface-3"];

#[derive(Clone, Debug, PartialEq)]
pub struct Fail {
    pub what: String,
    pub on: String,
    pub ratio: f64,
    pub need: f64,
}

fn mix_share(theme: &str) -> f64 {
    match theme {
        "light" | "glass-light" => 0.75,
        "high-contrast" => 0.25,
        _ => 0.6,
    }
}

pub fn audit_look(ui: &Value) -> Vec<Fail> {
    let pal = cc::palette(ui);
    let theme = ui["theme"].as_str().unwrap_or("dark");
    let mut fails = vec![];
    let mut check = |what: &str, fg: &str, on: &str, bg: &str, need: f64| {
        let value = cc::ratio(fg, bg);
        if value < need {
            fails.push(Fail {
                what: what.into(),
                on: on.into(),
                ratio: value,
                need,
            });
        }
    };
    for layer in LAYERS {
        let bg = pal.get(layer);
        for t in ["text-1", "text-2", "text-3"] {
            check(t, pal.get(t), layer, bg, TEXT);
        }
        let edge = cc::mix(pal.get("text-2"), pal.get("surface-1"), 0.9);
        check("border-strong", &edge, layer, bg, UI);
    }
    for layer in &LAYERS[1..] {
        for s in cc::STATUS {
            check(s, pal.get(s), layer, pal.get(layer), TEXT);
        }
    }
    let accent = ui["accent"].as_str().unwrap_or("#f7a830").to_lowercase();
    let fill = cc::accent_fill(&accent, theme);
    check("on-accent", cc::on_color(&fill), "accent", &fill, TEXT);
    let accent_text = cc::mix(&fill, pal.get("text-1"), mix_share(theme));
    for layer in ["surface-1", "surface-2"] {
        check("accent-text", &accent_text, layer, pal.get(layer), TEXT);
    }
    if cc::surface_of(ui) != "solid" {
        let look = cc::glass_look(ui, Some(&[]));
        for back in ["#000000", "#ffffff"].map(|x| cc::over(pal.get("bg"), x, look.scrim)) {
            let glass = cc::over(pal.get("surface-1"), &back, look.a1);
            check("text-1", pal.get("text-1"), "glass", &glass, TEXT);
            check("text-2", pal.get("text-2"), "glass", &glass, TEXT);
        }
    }
    fails.sort_by(|a, b| {
        (a.ratio / a.need)
            .partial_cmp(&(b.ratio / b.need))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    fails
}

/// Colours for a small picture of a look: (bg, surface, accent fill).
pub fn look_swatch(ui: &Value) -> (String, String, String) {
    let pal = cc::palette(ui);
    let accent = ui["accent"].as_str().unwrap_or("#f7a830").to_lowercase();
    (
        pal.get("bg").into(),
        pal.get("surface-2").into(),
        cc::accent_fill(&accent, ui["theme"].as_str().unwrap_or("dark")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_matches_the_js() {
        let f: Value = serde_json::from_str(include_str!(
            "../../vx-ui/tests/fixtures/color_vectors.json"
        ))
        .unwrap();
        for (c, want) in f["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip(f["audit"].as_array().unwrap())
        {
            let got = audit_look(&c["ui"]);
            let want = want.as_array().unwrap();
            assert_eq!(got.len(), want.len(), "{}", c["ui"]);
            for (g, w) in got.iter().zip(want) {
                assert_eq!(
                    (g.what.as_str(), g.on.as_str()),
                    (w[0].as_str().unwrap(), w[1].as_str().unwrap())
                );
                assert!((g.ratio - w[2].as_f64().unwrap()).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn shipped_themes_pass_their_own_guard() {
        for t in cc::THEMES {
            assert!(
                audit_look(&serde_json::json!({"theme": t, "accent": "#f7a830"})).is_empty(),
                "{t}"
            );
        }
    }
}
