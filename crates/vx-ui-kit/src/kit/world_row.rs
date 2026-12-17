//! components/world_row.js: a world's one-line facts, compatibility flag badges and the time-left sentence. The same
//! facts show in the Worlds tab, the Transfer sheet and Trash > Worlds.

use super::format::{format_bytes, format_when};
use serde_json::Value;
use vx_ui_base::i18n::t_with;

pub struct Facts {
    pub played: bool,
    pub size: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            played: true,
            size: true,
        }
    }
}

/// Facts in reading order, empty parts dropped: mode · version · size · played.
pub fn world_facts(w: &Value, opt: &Facts, now: i64, offset: i64) -> String {
    let s = |k: &str| w.get(k).and_then(Value::as_str).unwrap_or("");
    let mut parts: Vec<String> = vec![s("mode").into()];
    if !s("version").is_empty() {
        parts.push(t_with(
            "instance_worlds.minecraft_version",
            &[("version", s("version"))],
        ));
    }
    if opt.size {
        if let Some(size) = w.get("size").and_then(Value::as_f64) {
            parts.push(format_bytes(
                size,
                w.get("size_exact").and_then(Value::as_bool) != Some(false),
            ));
        }
    }
    if opt.played {
        if let Some(lp) = w.get("last_played").and_then(Value::as_i64) {
            parts.push(t_with(
                "instance_worlds.played_when",
                &[("when", &format_when(lp, now, offset, true))],
            ));
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// The row title: title, else world_name, else the folder.
pub fn world_title(w: &Value) -> String {
    ["title", "world_name", "folder"]
        .iter()
        .find_map(|k| w.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .into()
}

/// The meta line: a damaged world shows its folder, else the facts.
pub fn world_meta(w: &Value, now: i64, offset: i64) -> String {
    if w.get("damaged").and_then(Value::as_bool) == Some(true) {
        t_with(
            "instance_worlds.folder_folder",
            &[(
                "folder",
                w.get("folder").and_then(Value::as_str).unwrap_or(""),
            )],
        )
    } else {
        world_facts(w, &Facts::default(), now, offset)
    }
}

/// Badge for a compatibility flag: (kind, text). red newer, amber older (opening upgrades it), blue modded or unknown.
pub fn flag_badge(code: &str, loader: &str) -> (&'static str, String) {
    let (kind, key) = match code {
        "newer" => ("bad", "world_row.flag_newer"),
        "older" => ("warn", "world_row.flag_older"),
        "modded" => ("info", "world_row.flag_modded"),
        "modded_same" => ("info", "world_row.flag_modded_same"),
        "horizon_newer" => ("bad", "world_row.flag_horizon_newer"),
        "horizon_mods" => ("info", "world_row.flag_horizon_mods"),
        _ => ("info", "world_row.flag_unknown"),
    };
    (kind, t_with(key, &[("loader", loader)]))
}

fn unit(n: u64, u: &str) -> String {
    // Intl narrow units: 6d, 4h, 12m
    format!("{n}{u}")
}

/// "6d 4h left", "3h 10m left", "12m left".
pub fn time_left(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60);
    if d > 0 {
        t_with(
            "world_row.left_two",
            &[("a", &unit(d, "d")), ("b", &unit(h, "h"))],
        )
    } else if h > 0 {
        t_with(
            "world_row.left_two",
            &[("a", &unit(h, "h")), ("b", &unit(m, "m"))],
        )
    } else {
        t_with("world_row.left_one", &[("a", &unit(m.max(1), "m"))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn facts_drop_empty_parts_in_order() {
        vx_ui_base::i18n::set_locale("en");
        let w =
            json!({"mode": "Survival", "version": "1.21", "size": 5242880, "last_played": 1000});
        assert_eq!(
            world_facts(&w, &Facts::default(), 1000 + 60, 0),
            "Survival · Minecraft 1.21 · 5 MB · played today, 00:16"
        );
        assert_eq!(
            world_facts(
                &w,
                &Facts {
                    played: false,
                    size: false
                },
                0,
                0
            ),
            "Survival · Minecraft 1.21"
        );
        assert_eq!(world_facts(&json!({}), &Facts::default(), 0, 0), "");
        let inexact = json!({"size": 2048, "size_exact": false});
        assert_eq!(
            world_facts(
                &inexact,
                &Facts {
                    played: false,
                    size: true
                },
                0,
                0
            ),
            "at least 2 kB"
        );
    }

    #[test]
    fn title_and_damaged_meta() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(world_title(&json!({"title": "A", "folder": "f"})), "A");
        assert_eq!(
            world_title(&json!({"title": "", "world_name": "W", "folder": "f"})),
            "W"
        );
        assert_eq!(world_title(&json!({"folder": "f"})), "f");
        assert!(world_meta(&json!({"damaged": true, "folder": "Broken"}), 0, 0).contains("Broken"));
    }

    #[test]
    fn flags() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(flag_badge("newer", ""), ("bad", "Newer than target".into()));
        assert_eq!(flag_badge("older", "").0, "warn");
        assert_eq!(flag_badge("???", "").1, "Version unknown");
        assert_eq!(flag_badge("horizon_newer", "").0, "bad");
    }

    #[test]
    fn time_left_units() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(time_left(6.0 * 86400.0 + 4.0 * 3600.0 + 59.0), "6d 4h left");
        assert_eq!(time_left(3.0 * 3600.0 + 600.0), "3h 10m left");
        assert_eq!(time_left(12.0 * 60.0), "12m left");
        assert_eq!(time_left(5.0), "1m left");
        assert_eq!(time_left(-5.0), "1m left");
    }
}
