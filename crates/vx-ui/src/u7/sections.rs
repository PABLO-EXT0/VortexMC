//! pages/settings.js + settings/sections.js: the index on the left (groups of subpages), `?section=` and the older
//! `?focus=` links, and the search over the real rows of every subpage.

use super::{tr, tw, Fld};

/// (id, label, icon, hint) of every subpage, in the order of the index.
pub struct Def {
    pub id: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub hint: String,
}

pub struct Group {
    pub title: String,
    pub items: Vec<Def>,
}

fn d(id: &'static str, label: String, icon: &'static str, hint: &str) -> Def {
    Def {
        id,
        label,
        icon,
        hint: tr(hint),
    }
}

/// `GROUPS()`: groups say what the sections are for, not how they are built.
pub fn groups() -> Vec<Group> {
    vec![
        Group {
            title: tr("settings.group_look"),
            items: vec![
                d(
                    "appearance",
                    tr("settings.nav_appearance"),
                    "palette",
                    "settings.nav_appearance_hint",
                ),
                d(
                    "layout",
                    tr("settings.interface"),
                    "layout-grid",
                    "settings.nav_interface_hint",
                ),
                d(
                    "home",
                    tr("settings.nav_home"),
                    "house",
                    "settings.nav_home_hint",
                ),
                d(
                    "motion",
                    tr("settings.nav_motion_title"),
                    "sparkles",
                    "settings.nav_motion_a11y_hint",
                ),
            ],
        },
        Group {
            title: tr("settings.group_game"),
            items: vec![
                d(
                    "launcher",
                    tr("settings_launcher.launcher"),
                    "sliders-horizontal",
                    "settings.nav_launcher_hint",
                ),
                d(
                    "java",
                    tr("settings_java.java"),
                    "cpu",
                    "settings.nav_java_hint",
                ),
                d(
                    "downloads",
                    tr("common.downloads"),
                    "download",
                    "settings.nav_downloads_hint",
                ),
            ],
        },
        Group {
            title: tr("settings.group_data"),
            items: vec![
                d(
                    "storage",
                    tr("settings.nav_storage"),
                    "hard-drive",
                    "settings.nav_storage_hint",
                ),
                d(
                    "security",
                    tr("common.security_privacy"),
                    "shield-check",
                    "settings.nav_security_hint",
                ),
            ],
        },
        Group {
            title: tr("settings.group_app"),
            items: vec![
                d(
                    "updates",
                    tr("settings_updates.updates"),
                    "refresh-cw",
                    "settings.nav_updates_hint",
                ),
                d(
                    "about",
                    tr("settings.about"),
                    "info",
                    "settings.nav_about_hint",
                ),
            ],
        },
    ]
}

pub fn ids() -> Vec<&'static str> {
    groups()
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.id))
        .collect()
}

/// Old links name a card ("#/settings?focus=updates"); the card now lives in a subpage.
pub fn focus_section(focus: &str) -> Option<&'static str> {
    match focus {
        "updates" => Some("updates"),
        "trash" | "setup" => Some("storage"),
        "presets" => Some("appearance"),
        _ => None,
    }
}

/// The subpage a link asks for: `focus` first (an old card), then `section`; the first subpage when unknown.
pub fn pick(focus: Option<&str>, section: Option<&str>) -> &'static str {
    let all = ids();
    focus
        .and_then(focus_section)
        .or_else(|| section.and_then(|s| all.iter().copied().find(|i| *i == s)))
        .unwrap_or(all[0])
}

/// One hit of the search box.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub section: &'static str,
    pub title: String,
    /// "in <section> · <hint up to 90 chars>"
    pub line: String,
    /// Position among the rows of that section (for scrolling to it).
    pub row: usize,
}

pub fn norm(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        // NFKD without a table: keep letters as they are, fold the common Latin accents so "café" finds "cafe"
        let _ = write!(out, "{}", fold(c));
    }
    out
}

fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => c,
    }
}

/// The rows of every subpage that can be found: card titles and setting rows (their label and hint).
/// `pages` is (id, section label, the sheet).
pub fn search(pages: &[(&'static str, String, Vec<Fld>)], text: &str) -> Vec<Hit> {
    let q = norm(text.trim());
    if q.is_empty() {
        return vec![];
    }
    let mut hits = vec![];
    for (id, section, rows) in pages {
        for (i, f) in rows.iter().enumerate() {
            let findable = matches!(
                f.kind,
                "head"
                    | "switch"
                    | "choice"
                    | "slider"
                    | "text"
                    | "number"
                    | "radio"
                    | "select"
                    | "swatches"
            );
            if !findable || f.label.is_empty() {
                continue;
            }
            if norm(&format!("{} {}", f.label, f.hint)).contains(&q) {
                let hint: String = f.hint.chars().take(90).collect();
                let mut line = tw("settings.search_in", &[("section", section)]);
                if !hint.is_empty() {
                    line.push_str(&format!(" · {hint}"));
                }
                hits.push(Hit {
                    section: id,
                    title: f.label.clone(),
                    line,
                    row: i,
                });
                if hits.len() == 40 {
                    return hits;
                }
            }
        }
    }
    hits
}

/// `settings.search_none`
pub fn no_hits(text: &str) -> String {
    tw("settings.search_none", &[("text", text.trim())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eleven_subpages_in_four_groups() {
        crate::i18n::set_locale("en");
        let g = groups();
        assert_eq!(g.len(), 4);
        assert_eq!(ids().len(), 11);
        assert_eq!(ids()[0], "appearance");
    }

    #[test]
    fn links_land_on_their_subpage() {
        assert_eq!(pick(Some("trash"), None), "storage");
        assert_eq!(pick(Some("presets"), Some("java")), "appearance");
        assert_eq!(pick(None, Some("java")), "java");
        assert_eq!(pick(None, Some("nope")), "appearance");
        assert_eq!(pick(None, None), "appearance");
    }

    #[test]
    fn search_reads_labels_and_hints_of_the_rows() {
        crate::i18n::set_locale("en");
        let rows = vec![
            Fld::head("Trash"),
            Fld::switch(
                "a",
                "Tray icon",
                "Adds an icon to the notification area",
                true,
                true,
            ),
            Fld::button("b", "Tray button", ""),
        ];
        let pages = vec![("launcher", "Launcher".to_string(), rows)];
        let hits = search(&pages, "  NOTIFICATION ");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Tray icon");
        assert_eq!(hits[0].row, 1);
        assert!(hits[0].line.contains("Launcher"));
        assert!(search(&pages, "zzz").is_empty());
        assert!(search(&pages, "   ").is_empty());
        assert_eq!(
            search(&pages, "tr").len(),
            2,
            "head and switch, not the button"
        );
    }

    #[test]
    fn search_stops_at_forty() {
        let rows: Vec<Fld> = (0..60)
            .map(|i| Fld::switch("k", &format!("row {i}"), "", false, true))
            .collect();
        assert_eq!(search(&[("a", "A".into(), rows)], "row").len(), 40);
    }
}
