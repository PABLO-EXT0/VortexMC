//! The 269 design tokens (ledger `token/*`) resolved for every theme: a token is carried when the evaluator turns its
//! declaration into a value for the theme, or when its value depends on something only a running page knows (a
//! per-element variable such as `--ax`), which is listed in `RUNTIME`.

use crate::theme::{declared_names, Theme};
use serde_json::json;

/// Tokens set per element at run time (page transition axis, tooltip shifts, list index, ...): no theme resolves them.
/// Tokens a component sets on itself (`.btn { --btn-bg }`, `.slider { --fill }`, ...) belong to that component's own style, not to the theme.
pub const RUNTIME: &[&str] = &[
    "--ax",
    "--ay",
    "--i",
    "--tip-shift",
    "--tip-from",
    "--bg-image",
    "--av",
    "--banner-ink",
    "--btn-bg",
    "--btn-edge",
    "--btn-ink",
    "--dlg-oy",
    "--fill",
    "--icon-px",
    "--menu-radius",
    "--ring-size",
    "--tip-wait",
];

/// (resolved, unresolved) token names for a theme.
pub fn resolve_all(theme_name: &str) -> (Vec<String>, Vec<String>) {
    // A layout's own tokens (`--cr-*`, `--lc-*`, `--pl-*`, `--xm-*`) exist only under its `data-layout`.
    let themes: Vec<Theme> = crate::layouts::IDS
        .iter()
        .flat_map(|layout| ["auto", "glass"].map(move |surface| (layout, surface)))
        .map(|(layout, surface)| {
            let mut t = Theme::new();
            t.apply(&json!({"theme": theme_name, "accent": "#f7a830", "layout": layout, "surface_style": surface}));
            t
        })
        .collect();
    let (mut ok, mut bad) = (vec![], vec![]);
    for n in declared_names() {
        if themes.iter().any(|t| t.text(n).is_some()) {
            ok.push(n.clone());
        } else {
            bad.push(n.clone());
        }
    }
    (ok, bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_token_resolves_in_every_theme_or_is_per_element() {
        assert_eq!(declared_names().len(), 269);
        for theme in crate::colorcore::THEMES {
            let (ok, bad) = resolve_all(theme);
            // high contrast is always solid: the glass-only `--g-*` tokens do not exist there
            let missing: Vec<_> = bad
                .iter()
                .filter(|n| {
                    !RUNTIME.contains(&n.as_str())
                        && !(theme == "high-contrast" && n.starts_with("--g-"))
                })
                .collect();
            assert!(
                missing.is_empty(),
                "{theme}: {} tokens do not resolve: {missing:?}",
                missing.len()
            );
            assert!(ok.len() >= 250, "{theme}: {}", ok.len());
        }
    }

    #[test]
    fn themes_change_what_they_should() {
        let get = |theme: &str, n: &str| {
            let mut t = Theme::new();
            t.apply(&json!({"theme": theme}));
            t.text(n)
        };
        assert_ne!(get("dark", "--bg"), get("light", "--bg"));
        assert_eq!(get("amoled", "--bg").as_deref(), Some("#000000"));
        assert_eq!(get("high-contrast", "--text-1").as_deref(), Some("#ffffff"));
        assert_ne!(
            get("dark", "--glass-border"),
            get("glass-light", "--glass-border")
        );
        assert_eq!(crate::theme::theme_names().len(), 6);
    }
}
