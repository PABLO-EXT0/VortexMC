//! components/contentcard.js and components/loaderpicker.js `drawBuilds`: one search result as data, and the loader
//! build list for a Minecraft version. Every string on a card came from a site: it is only ever shown as plain text.

use super::port::{arr, s, Api};
use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use crate::kit::format::{format_compact, time_ago};
use crate::kit::play::{build_label, loader_name, pick_build};
use serde_json::{json, Value};

pub fn source_label(source: &str) -> String {
    match source {
        "modrinth" => t("common.modrinth"),
        "curseforge" => t("common.curseforge"),
        "horizon" => t("common.horizon"),
        other => other.to_string(),
    }
}

/// "by Author · 1.2M downloads".
pub fn project_meta(hit: &Value) -> String {
    let mut parts = vec![];
    if !s(hit, "author").is_empty() {
        parts.push(t_with("contentcard.by", &[("author", s(hit, "author"))]));
    }
    if let Some(d) = hit.get("downloads").and_then(Value::as_f64) {
        parts.push(t_with(
            "contentcard.downloads",
            &[("value", &format_compact(d))],
        ));
    }
    parts.join(" · ")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub text: String,
    /// "" or "warn".
    pub kind: &'static str,
    pub tip: String,
}

/// The badges under the summary: source, other sources, not for this version, manual download.
pub fn tags(hit: &Value) -> Vec<Tag> {
    let tag = |text: String, kind, tip: String| Tag { text, kind, tip };
    let mut out = vec![tag(source_label(s(hit, "source")), "", String::new())];
    for o in arr(hit, "also") {
        out.push(tag(
            format!("+ {}", source_label(o.as_str().unwrap_or(""))),
            "",
            t("contentcard.also_listed_there"),
        ));
    }
    if hit.get("compatible") == Some(&json!(false)) {
        out.push(tag(
            t("contentcard.not_for_this_version"),
            "warn",
            String::new(),
        ));
    }
    if hit.get("manual").and_then(Value::as_bool) == Some(true) {
        out.push(tag(
            t("contentcard.manual_download"),
            "warn",
            t("contentcard.the_author_only_allows_downloads_from"),
        ));
    }
    out
}

/// "Updated 3 days ago", or "" for a missing or unparsable date (an ISO 8601 stamp).
pub fn age(updated: &str, now: i64, offset: i64) -> String {
    match parse_iso(updated) {
        Some(secs) => t_with(
            "contentcard.updated",
            &[("when", &time_ago(secs, now, offset))],
        ),
        None => String::new(),
    }
}

/// `Date.parse` for the stamps the sites send: `YYYY-MM-DD` with an optional `Thh:mm:ss[.fff]` and `Z` or `+hh:mm`.
pub fn parse_iso(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T').unwrap_or((s, ""));
    let mut d = date.split('-');
    let (y, m, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hh, mut mm, mut ss, mut off) = (0i64, 0i64, 0i64, 0i64);
    if !rest.is_empty() {
        let split = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
        let (clock, zone) = rest.split_at(split);
        let mut c = clock.split(':');
        hh = c.next()?.parse().ok()?;
        mm = c.next().unwrap_or("0").parse().ok()?;
        ss = c.next().unwrap_or("0").split('.').next()?.parse().ok()?;
        if let Some(sign) = zone.chars().next().filter(|c| *c != 'Z') {
            let z = zone[1..].replace(':', "");
            let (zh, zm) = (
                z.get(0..2)?.parse::<i64>().ok()?,
                z.get(2..4).unwrap_or("00").parse::<i64>().ok()?,
            );
            off = (zh * 3600 + zm * 60) * if sign == '-' { -1 } else { 1 };
        }
    }
    // days from civil (Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss - off)
}

/// The card, flattened for the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub key: String,
    pub title: String,
    pub meta: String,
    pub summary: String,
    pub tags: Vec<Tag>,
    pub age: String,
    pub icon_url: String,
    pub incompatible: bool,
    /// `{"kind":"discover","ref":{..}}` for prefetch-on-intent, as the JS put on `data-prefetch`.
    pub prefetch: Option<String>,
}

pub fn card(hit: &Value, prefetch: Option<Value>, now: i64, offset: i64) -> Card {
    Card {
        key: format!("{}:{}", s(hit, "source"), s(hit, "id")),
        title: s(hit, "title").into(),
        meta: project_meta(hit),
        summary: s(hit, "summary").into(),
        tags: tags(hit),
        age: age(s(hit, "updated"), now, offset),
        icon_url: s(hit, "icon").into(),
        incompatible: hit.get("compatible") == Some(&json!(false)),
        prefetch: prefetch.map(|p| p.to_string()),
    }
}

/// Only https pictures go through the launcher's own cache (`/icon?u=`); anything else is shown as given.
pub fn icon_cacheable(url: &str) -> bool {
    url.starts_with("https://")
}

// ---- loaderpicker.js drawBuilds ----

#[derive(Debug, Clone, PartialEq)]
pub enum Builds {
    /// `onChange('')` happened and the skeleton shows.
    Loading,
    Failed(String),
    /// "Fabric has no build for Minecraft 1.99".
    None(String),
    Ready {
        /// (version, label)
        options: Vec<(String, String)>,
        chosen: String,
        stale: Option<String>,
    },
}

/// `list_loader_versions(loader, mc, false)` and the choice it leads to (`current`, else the recommended, else the first).
pub fn load_builds(api: &dyn Api, loader: &str, mc: &str, current: &str) -> Builds {
    let res = match crate::kit::calls::list_loader_versions(loader, mc).run_on(api) {
        Ok(v) => v,
        Err(e) => return Builds::Failed(e.message),
    };
    let rows = arr(&res, "versions");
    if rows.is_empty() {
        return Builds::None(t_with(
            "loaderpicker.loadername_has_no_build_for_minecraft",
            &[("loaderName", &loader_name(loader)), ("mc", mc)],
        ));
    }
    let chosen = pick_build(rows, current).map_or(String::new(), |b| s(b, "version").into());
    Builds::Ready {
        options: rows
            .iter()
            .map(|b| {
                (
                    s(b, "version").to_string(),
                    build_label(
                        s(b, "version"),
                        b.get("recommended") == Some(&json!(true)),
                        b.get("stable") != Some(&json!(false)),
                    ),
                )
            })
            .collect(),
        chosen,
        stale: (res.get("stale") == Some(&json!(true)))
            .then(|| t("loaderpicker.could_not_reach_the_loader_service")),
    }
}

impl crate::kit::calls::Call {
    /// Run through the `Api` seam (the same call `run(&Bridge)` makes).
    pub fn run_on(&self, api: &dyn Api) -> Result<Value, ApiError> {
        api.call(self.name, self.args.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    #[test]
    fn meta_tags_and_age() {
        let hit = json!({"source":"modrinth","id":"x","title":"Sodium","author":"jelly","downloads":1_500_000,
            "also":["curseforge"],"compatible":false,"manual":true,"updated":"2026-01-01T00:00:00Z"});
        assert!(project_meta(&hit).contains("jelly"));
        let kinds: Vec<_> = tags(&hit).iter().map(|t| t.kind).collect();
        assert_eq!(kinds, ["", "", "warn", "warn"]);
        assert_eq!(tags(&hit)[1].text, "+ CurseForge");
        assert_eq!(parse_iso("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(parse_iso("1970-01-01T01:00:00+01:00"), Some(0));
        assert_eq!(parse_iso("nonsense"), None);
        assert_eq!(age("", 0, 0), "");
        let c = card(&hit, None, 1_800_000_000, 0);
        assert_eq!(c.key, "modrinth:x");
        assert!(c.incompatible);
    }

    #[test]
    fn only_https_pictures_are_cached() {
        assert!(icon_cacheable("https://cdn.modrinth.com/a.png"));
        assert!(!icon_cacheable("http://x/a.png"));
        assert!(!icon_cacheable("data:image/png;base64,AA"));
    }

    #[test]
    fn builds_choose_current_then_recommended_then_first() {
        let api = FakeApi::new();
        api.ok("list_loader_versions", json!({"versions":[{"version":"0.2","recommended":false,"stable":false},{"version":"0.1","recommended":true,"stable":true}],"stale":true}));
        let Builds::Ready {
            chosen,
            options,
            stale,
        } = load_builds(&api, "fabric", "1.21", "")
        else {
            panic!()
        };
        assert_eq!(chosen, "0.1");
        assert!(options[0].1.contains("unstable") && options[1].1.contains("recommended"));
        assert!(stale.is_some());
        assert_eq!(
            api.calls("list_loader_versions")[0],
            vec![json!("fabric"), json!("1.21"), json!(false)]
        );
        let Builds::Ready { chosen, .. } = load_builds(&api, "fabric", "1.21", "0.2") else {
            panic!()
        };
        assert_eq!(chosen, "0.2");
    }

    #[test]
    fn builds_errors_and_empty() {
        let api = FakeApi::new();
        api.on("list_loader_versions", Err(err("network", "no route")));
        assert_eq!(
            load_builds(&api, "forge", "1.7", ""),
            Builds::Failed("no route".into())
        );
        let api = FakeApi::new();
        api.ok("list_loader_versions", json!({"versions":[]}));
        let Builds::None(m) = load_builds(&api, "forge", "1.99", "") else {
            panic!()
        };
        assert!(m.contains("1.99"));
    }
}
