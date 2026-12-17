//! components/fastlist.js: the curated performance mods as a checklist. Mods with no build for this Minecraft version
//! are dimmed with why. Available, not-yet-installed mods start ticked; the caller owns the selected set.

use serde_json::Value;
use std::collections::BTreeSet;
use vx_ui_base::i18n::t;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub slug: String,
    pub title: String,
    /// What it does (available or installed), else why it is unavailable.
    pub detail: String,
    pub usable: bool,
    pub checked: bool,
    /// Right side: "Installed" badge (ok), version text, or "Not available" badge (warn).
    pub side: Side,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Side {
    Installed(String),
    Version(String),
    Unavailable(String),
}

/// Fills `selected` with every available, not-installed slug (like the JS) and returns the rows.
pub fn rows(mods: &[Value], selected: &mut BTreeSet<String>) -> Vec<Row> {
    let b = |m: &Value, k: &str| m.get(k).and_then(Value::as_bool).unwrap_or(false);
    let s = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    for m in mods {
        if b(m, "available") && !b(m, "installed") {
            selected.insert(s(m, "slug"));
        }
    }
    mods.iter()
        .map(|m| {
            let usable = b(m, "available") && !b(m, "installed");
            Row {
                slug: s(m, "slug"),
                title: s(m, "title"),
                detail: if b(m, "available") || b(m, "installed") {
                    s(m, "does")
                } else {
                    s(m, "reason")
                },
                usable,
                checked: usable && selected.contains(&s(m, "slug")),
                side: if b(m, "installed") {
                    Side::Installed(t("common.installed"))
                } else if b(m, "available") {
                    Side::Version(s(m, "version"))
                } else {
                    Side::Unavailable(t("fastlist.not_available"))
                },
            }
        })
        .collect()
}

/// A tick changed: update the set.
pub fn toggle(selected: &mut BTreeSet<String>, slug: &str, on: bool) {
    if on {
        selected.insert(slug.into());
    } else {
        selected.remove(slug);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn available_mods_start_ticked_installed_and_missing_are_off() {
        vx_ui_base::i18n::set_locale("en");
        let mods = [
            json!({"slug": "sodium", "title": "Sodium", "does": "Faster", "available": true, "version": "1.0"}),
            json!({"slug": "lithium", "title": "Lithium", "does": "Logic", "available": true, "installed": true}),
            json!({"slug": "old", "title": "Old", "reason": "No build for 1.21", "available": false}),
        ];
        let mut sel = BTreeSet::new();
        let r = rows(&mods, &mut sel);
        assert_eq!(sel.iter().collect::<Vec<_>>(), ["sodium"]);
        assert!(r[0].usable && r[0].checked && r[0].side == Side::Version("1.0".into()));
        assert!(
            !r[1].usable
                && !r[1].checked
                && matches!(r[1].side, Side::Installed(_))
                && r[1].detail == "Logic"
        );
        assert!(
            !r[2].usable
                && r[2].detail == "No build for 1.21"
                && matches!(r[2].side, Side::Unavailable(_))
        );
    }

    #[test]
    fn unticking_sticks() {
        let mods = [json!({"slug": "a", "title": "A", "available": true})];
        let mut sel = BTreeSet::new();
        rows(&mods, &mut sel);
        toggle(&mut sel, "a", false);
        // opening the list again re-ticks, like the JS (it only happens when the list is rebuilt)
        assert!(sel.is_empty());
        toggle(&mut sel, "a", true);
        assert!(rows(&mods, &mut sel)[0].checked);
    }
}
