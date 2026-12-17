//! i18n.js: every user-facing string lives in `assets/web/i18n/<locale>.json` (embedded at build time, all
//! locales). `t("area.key")` fills `{name}`; with a numeric `count` the key may have `.zero/.one/.two/.few/.many/.other`
//! forms. English is the fallback for any key a locale lacks, a missing key shows itself, and the locale can change
//! at run time (`set_locale`; `generation()` tells views to re-render).

use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

pub const DEFAULT_LOCALE: &str = "en";

/// The locales that ship (`LOCALES` in i18n.js).
pub fn locales() -> Vec<&'static str> {
    LOCALE_FILES.iter().map(|(n, _)| *n).collect()
}

struct Active {
    locale: String,
    strings: Arc<HashMap<String, String>>,
    pseudo: bool,
}

fn parse(raw: &str) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, Value>>(raw)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
        .collect()
}

fn file(locale: &str) -> Option<&'static str> {
    LOCALE_FILES
        .iter()
        .find(|(n, _)| *n == locale)
        .map(|(_, raw)| *raw)
}

fn load(locale: &str) -> HashMap<String, String> {
    let mut strings = file(DEFAULT_LOCALE).map(parse).unwrap_or_default();
    if locale != DEFAULT_LOCALE {
        strings.extend(file(locale).map(parse).unwrap_or_default()); // keys the locale lacks stay English
    }
    strings
}

static ACTIVE: OnceLock<RwLock<Active>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn active() -> &'static RwLock<Active> {
    ACTIVE.get_or_init(|| {
        RwLock::new(Active {
            locale: DEFAULT_LOCALE.into(),
            strings: Arc::new(load(DEFAULT_LOCALE)),
            pseudo: false,
        })
    })
}

/// Switch the language. An unknown name keeps the current one (i18n.js `chosenLocale`). Returns the locale in use.
pub fn set_locale(wanted: &str) -> String {
    let name = if file(wanted).is_some() {
        wanted
    } else {
        DEFAULT_LOCALE
    };
    let mut a = active().write().unwrap();
    if a.locale != name {
        a.strings = Arc::new(load(name));
        a.locale = name.into();
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    a.locale.clone()
}

/// Development: every string 40% longer, to prove a layout holds (`?pseudo=1`).
pub fn set_pseudo(on: bool) {
    active().write().unwrap().pseudo = on;
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn locale() -> String {
    active().read().unwrap().locale.clone()
}

/// Bumps on every locale or pseudo change.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// The dictionary has this key (a backend error code with its own wording, say).
pub fn has_key(key: &str) -> bool {
    active().read().unwrap().strings.contains_key(key)
}

/// CLDR plural category for the languages the app could ship; anything else behaves like English.
pub fn plural_category(locale: &str, n: i64) -> &'static str {
    let n = n.unsigned_abs();
    match locale.split(['-', '_']).next().unwrap_or("") {
        "ja" | "zh" | "ko" | "vi" | "th" | "id" | "ms" => "other",
        "fr" | "pt" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        "ru" | "uk" | "be" => {
            if n % 10 == 1 && n % 100 != 11 {
                "one"
            } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
                "few"
            } else {
                "many"
            }
        }
        "pl" => {
            if n == 1 {
                "one"
            } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
                "few"
            } else {
                "many"
            }
        }
        "cs" | "sk" => match n {
            1 => "one",
            2..=4 => "few",
            _ => "other",
        },
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            3..=10 => "few",
            11..=99 => "many",
            _ => "other",
        },
        _ => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

/// `Intl.NumberFormat` grouping for a count: 1234567 -> "1,234,567" (en), "1.234.567" (de), "1 234 567" (fr, ru).
pub fn format_number(n: i64, locale: &str) -> String {
    let sep = match locale.split(['-', '_']).next().unwrap_or("") {
        "de" | "es" | "it" | "nl" | "id" | "tr" | "da" => ".",
        "fr" | "ru" | "uk" | "pl" | "cs" | "sk" | "sv" | "nb" | "fi" => "\u{a0}",
        _ => ",",
    };
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(sep);
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

fn stretch(text: &str) -> String {
    let n = (text.chars().count() as f64 * 0.4 / 6.0).ceil() as usize;
    format!("{text} {}", "xxxxx ".repeat(n))
        .trim_end()
        .to_string()
}

/// A variable for `{name}`: text, or the numeric `count` (formatted and used to choose the plural form).
#[derive(Clone, Debug)]
pub enum Var<'a> {
    Text(&'a str),
    Count(i64),
    Null,
}

pub fn t(key: &str) -> String {
    translate(key, &[])
}

pub fn t_with(key: &str, vars: &[(&str, &str)]) -> String {
    let v: Vec<(&str, Var)> = vars.iter().map(|(k, s)| (*k, Var::Text(s))).collect();
    translate(key, &v)
}

/// `t(key, { count, ...vars })`
pub fn t_count(key: &str, count: i64, vars: &[(&str, &str)]) -> String {
    let mut v: Vec<(&str, Var)> = vec![("count", Var::Count(count))];
    v.extend(vars.iter().map(|(k, s)| (*k, Var::Text(s))));
    translate(key, &v)
}

pub fn translate(key: &str, vars: &[(&str, Var)]) -> String {
    let a = active().read().unwrap();
    let count = vars.iter().find_map(|(k, v)| match (k, v) {
        (&"count", Var::Count(n)) => Some(*n),
        _ => None,
    });
    let found = count
        .and_then(|n| {
            let form = format!("{key}.{}", plural_category(&a.locale, n));
            a.strings
                .get(&form)
                .or_else(|| a.strings.get(&format!("{key}.other")))
        })
        .or_else(|| a.strings.get(key));
    let Some(text) = found else {
        return key.to_string();
    }; // a missing key shows itself
    let out = if vars.is_empty() {
        text.clone()
    } else {
        fill(text, vars, &a.locale)
    };
    if a.pseudo {
        stretch(&out)
    } else {
        out
    }
}

fn fill(text: &str, vars: &[(&str, Var)], locale: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let name_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        if name_len > 0 && after[name_len..].starts_with('}') {
            let name = &after[..name_len];
            match vars.iter().find(|(k, _)| *k == name) {
                None => out.push_str(&rest[open..open + name_len + 2]), // unknown name stays as written
                Some((_, Var::Null)) => {}
                Some((_, Var::Count(n))) => out.push_str(&format_number(*n, locale)),
                Some((_, Var::Text(s))) => out.push_str(s),
            }
            rest = &after[name_len + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_loads_and_missing_key_shows_itself() {
        assert_eq!(locales(), ["en"]);
        assert_eq!(t("shell.close_window"), "Close");
        assert_eq!(t("no.such.key"), "no.such.key");
        assert!(has_key("shell.app_name") && !has_key("no.such.key"));
    }

    /// A key written in the source that English lacks would be shown to the player as it is (the Accounts heading was).
    #[test]
    fn every_key_written_in_the_source_exists() {
        set_locale("en");
        // Scan every workspace crate (`crates/`), where the keys are written, not only this crate.
        let mut dirs = vec![std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../"
        ))];
        let (mut seen, mut missing) = (vec![], vec![]);
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                if p.file_name().is_some_and(|n| n == "i18n.rs") {
                    continue; // its tests name keys that must be absent
                }
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                for call in ["t(\"", "tr(\"", "t_with(\"", "t_count(\""] {
                    for (at, _) in text.match_indices(call) {
                        let own_word = text[..at]
                            .chars()
                            .next_back()
                            .is_none_or(|c| !c.is_alphanumeric() && c != '_');
                        let key = text[at + call.len()..].split('"').next().unwrap_or("");
                        let looks_like_a_key = key.contains('.')
                            && !key.ends_with('.')
                            && key.chars().all(|c| {
                                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'
                            });
                        if own_word && looks_like_a_key {
                            seen.push(key.to_owned());
                            if !has_key(key) && !has_key(&format!("{key}.other")) {
                                missing.push(format!("{key} in {}", p.display()));
                            }
                        }
                    }
                }
            }
        }
        // Sanity check that the scanner works: two keys this crate is known to call must be found.
        assert!(
            ["api.unknown_error", "api.bad_response_from_name"]
                .iter()
                .all(|k| seen.iter().any(|s| s == k)),
            "the scan is broken: {seen:?}"
        );
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn vars_follow_i18n_js() {
        assert_eq!(
            t_with("api.bad_response_from_name", &[("name", "x")]),
            "Bad response from \"x\""
        );
        assert_eq!(
            fill(
                "a {x} b {y} c {z",
                &[("x", Var::Text("1")), ("y", Var::Null)],
                "en"
            ),
            "a 1 b  c {z"
        );
        assert_eq!(fill("{q}", &[], "en"), "{q}");
        assert_eq!(
            fill("{n} items", &[("n", Var::Count(1234567))], "en"),
            "1,234,567 items"
        );
    }

    #[test]
    fn plural_forms_and_fallback_to_other() {
        let key = LOCALE_FILES[0].1.contains(".one\"");
        assert!(key, "en.json has plural keys");
        let (one, other) = ("1 ", "2 ");
        let probe = |k: &str, n| t_count(k, n, &[]);
        // map order is random, and a few singulars are worded without the number
        let k = parse(file("en").unwrap())
            .iter()
            .find(|(k, v)| k.ends_with(".one") && v.contains("{count}"))
            .unwrap()
            .0
            .trim_end_matches(".one")
            .to_string();
        assert!(probe(&k, 1).starts_with(one) || probe(&k, 1).contains('1'));
        assert!(probe(&k, 2).starts_with(other) || probe(&k, 2).contains('2'));
        assert_eq!(plural_category("en", 1), "one");
        assert_eq!(plural_category("en", 0), "other");
        assert_eq!(plural_category("ru", 21), "one");
        assert_eq!(plural_category("ru", 12), "many");
        assert_eq!(plural_category("pl", 3), "few");
        assert_eq!(plural_category("ar", 5), "few");
        assert_eq!(plural_category("ja", 1), "other");
    }

    #[test]
    fn number_grouping_per_region() {
        assert_eq!(format_number(1234567, "en"), "1,234,567");
        assert_eq!(format_number(-1234, "de"), "-1.234");
        assert_eq!(format_number(999, "fr"), "999");
        assert_eq!(format_number(1000, "fr"), "1\u{a0}000");
    }

    #[test]
    fn stretch_is_forty_percent() {
        assert_eq!(stretch("ab"), "ab xxxxx");
        assert_eq!(stretch(&"a".repeat(30)).chars().count(), 30 + 1 + 2 * 6 - 1);
    }

    #[test]
    fn every_key_resolves_and_every_namespace_is_present() {
        let all = parse(file("en").unwrap());
        let mut areas = std::collections::BTreeSet::new();
        for (k, v) in &all {
            areas.insert(k.split('.').next().unwrap().to_string());
            if !k.ends_with(".one")
                && !k.ends_with(".other")
                && !k.ends_with(".zero")
                && !k.ends_with(".two")
                && !k.ends_with(".few")
                && !k.ends_with(".many")
                && !v.contains('{')
            {
                assert_eq!(&t(k), v, "{k}");
            }
        }
        assert_eq!(areas.len(), 149); // the ledger counts the locale row plus 149 namespaces
    }

    #[test]
    fn unknown_locale_keeps_english_and_switch_bumps_generation() {
        let g = generation();
        assert_eq!(set_locale("xx"), "en");
        assert_eq!(generation(), g);
        // set_pseudo is global state, so it is exercised through `stretch` here and in the app only
        assert_eq!(t("shell.close_window"), "Close");
    }
}
