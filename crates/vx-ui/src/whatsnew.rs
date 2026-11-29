//! whatsnew.js: the bundled changelog (shown at once and offline; replaced by GitHub's notes when "check for
//! updates" is on) and the tip of the day. Entries after 1.0.7 are not here: `ui/changelog.json` is generated from
//! CHANGELOG.md by CI. Texts are i18n keys, resolved when shown.

use crate::i18n::t;

pub struct Entry {
    pub version: &'static str,
    pub date: &'static str,
    pub items: &'static [&'static str],
}

pub static CHANGELOG: &[Entry] = &[
    Entry {
        version: "1.0.7",
        date: "2026-11-08",
        items: &["whatsnew.v107_disk_usage", "whatsnew.v107_home_fixes"],
    },
    Entry {
        version: "1.0.6",
        date: "2026-11-08",
        items: &[
            "whatsnew.v106_ely_accounts",
            "whatsnew.v106_horizon_skins_profiles",
            "whatsnew.v106_import_health",
        ],
    },
    Entry {
        version: "1.0.5",
        date: "2026-11-07",
        items: &[
            "whatsnew.v105_glass_layouts",
            "whatsnew.v105_more_importers",
        ],
    },
    Entry {
        version: "1.0.4",
        date: "2026-11-07",
        items: &[
            "whatsnew.v104_linux_folder_crash",
            "whatsnew.v104_unofficial_mods",
        ],
    },
    Entry {
        version: "1.0.3",
        date: "2026-11-07",
        items: &[
            "whatsnew.v103_world_transfer",
            "whatsnew.v103_smaller_linux",
        ],
    },
    Entry {
        version: "1.0.1",
        date: "2026-11-06",
        items: &["whatsnew.v101_maintenance"],
    },
    Entry {
        version: "1.0.0",
        date: "2026-11-06",
        items: &[
            "whatsnew.v100_first_release",
            "whatsnew.v100_long_paths",
            "whatsnew.v100_signed_updates",
        ],
    },
    Entry {
        version: "0.1.0",
        date: "",
        items: &[
            "whatsnew.a_home_page_with_your_last",
            "whatsnew.a_first_run_setup_and_a",
            "whatsnew.a_checker_that_looks_for_broken",
        ],
    },
];

/// A tip is an i18n key, or plain text where whatsnew.js had a literal.
pub enum Tip {
    Key(&'static str),
    Text(&'static str),
}

pub static TIPS: &[Tip] = &[
    Tip::Key("whatsnew.press_ctrl_k_to_jump_to"),
    Tip::Key("whatsnew.press_ctrl_to_open_settings_from"),
    Tip::Key("whatsnew.a_colored_dot_on_a_play"),
    Tip::Text(
        "New instance > Fast adds performance mods and a memory setting that fits your computer.",
    ),
    Tip::Key("whatsnew.back_up_a_world_from_the"),
    Tip::Text("Turn on Rich Presence in Settings > Launcher to show what you play on Discord."),
    Tip::Key("whatsnew.dropping_a_mod_in_by_hand"),
];

pub(crate) fn parts(v: &str) -> [u64; 3] {
    let core = v.split(['-', '+']).next().unwrap_or("");
    let mut out = [0; 3];
    for (i, n) in core.split('.').take(3).enumerate() {
        out[i] = n.parse().unwrap_or(0);
    }
    out
}

/// Exact version match ('1.0.10' never matches the 1.0.1 entry); a build with no entry of its own gets the newest
/// entry that is not newer than it, never an arbitrary one.
pub fn changelog_for(version: &str) -> &'static Entry {
    let v = parts(version);
    CHANGELOG
        .iter()
        .find(|c| parts(c.version) == v)
        .or_else(|| CHANGELOG.iter().find(|c| parts(c.version) < v))
        .unwrap_or(&CHANGELOG[0])
}

/// The same tip all day, a new one tomorrow (`epoch_ms` is `Date.getTime()`).
pub fn tip_of_the_day(epoch_ms: u64) -> String {
    match &TIPS[(epoch_ms / 86_400_000) as usize % TIPS.len()] {
        Tip::Key(k) => t(k),
        Tip::Text(s) => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_matching() {
        assert_eq!(changelog_for("1.0.1").version, "1.0.1");
        assert_eq!(
            changelog_for("1.0.10").version,
            "1.0.7",
            "never the 1.0.1 entry"
        );
        assert_eq!(changelog_for("1.0.2").version, "1.0.1");
        assert_eq!(changelog_for("1.1.0-dev+3").version, "1.0.7");
        assert_eq!(
            changelog_for("0.0.1").version,
            "1.0.7",
            "older than every entry: the first"
        );
        assert_eq!(changelog_for("garbage").version, "1.0.7");
    }

    #[test]
    fn every_text_resolves() {
        for e in CHANGELOG {
            for k in e.items {
                assert_ne!(&t(k), k, "{k}");
            }
        }
        for tip in TIPS {
            if let Tip::Key(k) = tip {
                assert_ne!(&t(k), k, "{k}");
            }
        }
        assert_eq!(tip_of_the_day(0), tip_of_the_day(86_399_999));
        assert_ne!(tip_of_the_day(0), tip_of_the_day(86_400_000));
    }
}
