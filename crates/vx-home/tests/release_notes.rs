//! The Home changelog card's notes from the GitHub Releases feed (tests/test_release_notes_feed.py, test_release_notes.py).
mod common;
use common::Site;
use serde_json::json;
use std::sync::{Arc, Mutex};
use vx_home::release_notes::{notes_from_html, parse_feed, ReleaseNotes, FRESH, RETRY};

const REPO: &str = "pablo/vortexmc-releases";
const BODY_108: &str = "<h3>Added</h3><ul><li>Eleven more <strong>app layouts</strong> in Settings &gt; Layout, see <a href=\"https://example.org/x\">the guide</a>.</li></ul><h3>Fixed</h3><ul><li>Top tabs work.<ul><li>Even nested ones.</li></ul></li><li>The card <code>reads</code> GitHub.</li></ul><p><strong>Full Changelog</strong>: v1.0.7...v1.0.8</p>";
const BODY_107: &str = "<h3>Added</h3><ul><li>Disk usage in Settings.</li></ul>";

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn entry(tag: &str, body: &str, day: &str) -> String {
    format!("<entry><id>tag:github.com,2008:Repository/1/{tag}</id><updated>{day}T10:00:00Z</updated><link rel=\"alternate\" type=\"text/html\" href=\"https://github.com/{REPO}/releases/tag/{tag}\"/><title>VortexMC {tag}</title><content type=\"html\">{}</content></entry>", escape(body))
}
fn feed(entries: &[String]) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><feed xmlns=\"http://www.w3.org/2005/Atom\"><title>Releases</title>{}</feed>", entries.concat()).into_bytes()
}
fn default_feed() -> Vec<u8> {
    feed(&[
        entry("v1.0.8", BODY_108, "2026-11-11"),
        entry("v1.0.7", BODY_107, "2026-11-08"),
    ])
}
fn serving(status: u16, body: Vec<u8>) -> Arc<Site> {
    Site::new(Box::new(move |_| {
        Ok((
            status,
            String::new(),
            if status == 200 { body.clone() } else { vec![] },
        ))
    }))
}
fn notes(
    dir: &std::path::Path,
    site: &Arc<Site>,
    clock: &Arc<Mutex<f64>>,
    enabled: bool,
    repo: &'static str,
) -> ReleaseNotes {
    let mut n = ReleaseNotes::new(dir);
    n.enabled = Box::new(move || enabled);
    n.identity = Box::new(move || (repo.into(), "key".into()));
    n.fetch = site.fetcher();
    let c = clock.clone();
    n.now = Box::new(move || *c.lock().unwrap());
    n
}
fn clock() -> Arc<Mutex<f64>> {
    Arc::new(Mutex::new(1_000_000.0))
}

#[test]
fn parse_reads_sections_dates_and_plain_text() {
    let found = parse_feed(&default_feed()).unwrap();
    assert_eq!(found.keys().collect::<Vec<_>>(), ["1.0.8", "1.0.7"]);
    let got = &found["1.0.8"];
    assert_eq!(
        (got["date"].as_str(), got["source"].as_str()),
        (Some("2026-11-11"), Some("github"))
    );
    assert_eq!(
        got["sections"][0],
        json!({"title": "Added", "items": ["Eleven more app layouts in Settings > Layout, see the guide."]})
    );
    assert_eq!(got["sections"][1]["title"], "Fixed");
    let mut fixed: Vec<&str> = got["sections"][1]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_str().unwrap())
        .collect();
    fixed.sort();
    assert_eq!(
        fixed,
        [
            "Even nested ones.",
            "The card reads GitHub.",
            "Top tabs work."
        ]
    );
    let flat: Vec<&str> = got["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["items"].as_array().unwrap())
        .map(|i| i.as_str().unwrap())
        .collect();
    assert!(flat.iter().all(|i| !i.contains('<') && !i.contains("http"))); // markup and links are gone: text only
    assert!(!flat.iter().any(|i| i.contains("Full Changelog"))); // a paragraph after a list is not a note
}

#[test]
fn html_is_cut_down_to_text() {
    let out = notes_from_html(
        "<h3>Added</h3><ul><li>one<script>alert(1)</script> <img src=x onerror=alert(2)></li></ul>",
    );
    assert_eq!(out, [json!({"title": "Added", "items": ["one"]})]);
    // a script body that contains markup stays out, and a bare "<" is text
    let out = notes_from_html("<ul><li>a < b<style>li{x:'</li>'}</style></li></ul>");
    assert_eq!(out, [json!({"title": "", "items": ["a < b"]})]);
}

#[test]
fn limits_and_paragraph_fallback() {
    let long = notes_from_html(&format!("<ul><li>{}</li></ul>", "x".repeat(5000)));
    let item = long[0]["items"][0].as_str().unwrap();
    assert!(item.chars().count() == 700 && item.ends_with('\u{2026}'));
    let many = notes_from_html(&format!("<ul>{}</ul>", "<li>n</li>".repeat(100)));
    assert!(
        many.iter()
            .map(|s| s["items"].as_array().unwrap().len())
            .sum::<usize>()
            <= 20
    );
    assert_eq!(
        notes_from_html("<p>Just a sentence.</p><p>Another.</p>"),
        [json!({"title": "", "items": ["Just a sentence.", "Another."]})]
    );
    assert!(notes_from_html("").is_empty() && notes_from_html("<h3>Added</h3>").is_empty());
}

#[test]
fn a_hostile_or_broken_feed_is_refused() {
    for bad in [
        b"<!DOCTYPE feed [<!ENTITY a 'b'>]><feed/>".to_vec(),
        b"not xml at all".to_vec(),
        vec![b'x'; 600 * 1024],
        b"<!doctype x><feed/>".to_vec(),
    ] {
        assert!(parse_feed(&bad).is_err());
    }
}

#[test]
fn releases_without_a_version_tag_or_notes_are_skipped() {
    let odd = feed(&[
        entry("nightly", BODY_108, "2026-11-11"),
        entry("v1.0.9", "<p></p>", "2026-11-11"),
        entry("v1.0.8", BODY_108, "2026-11-11"),
    ]);
    assert_eq!(
        parse_feed(&odd).unwrap().keys().collect::<Vec<_>>(),
        ["1.0.8"]
    );
}

#[test]
fn gets_the_notes_for_exactly_that_version() {
    let d = tempfile::tempdir().unwrap();
    let site = serving(200, default_feed());
    let n = notes(d.path(), &site, &clock(), true, REPO);
    assert_eq!(n.get("1.0.8").unwrap()["sections"][0]["title"], "Added");
    assert_eq!(n.get("1.0.7").unwrap()["date"], "2026-11-08");
    assert!(n.get("1.0.10").is_none() && n.get("0.1.0-mock").is_none() && n.get("junk").is_none()); // never a prefix or nearest match
    assert_eq!(
        site.hits(),
        [format!("https://github.com/{REPO}/releases.atom")]
    ); // one request served all of them
}

#[test]
fn latest_is_the_highest_version_whatever_the_feed_order() {
    let d = tempfile::tempdir().unwrap();
    let site = serving(
        200,
        feed(&[
            entry("v1.0.7", BODY_107, "2026-11-08"),
            entry("v1.0.10", BODY_108, "2026-11-12"),
            entry("v1.0.8", BODY_108, "2026-11-11"),
        ]),
    );
    let n = notes(d.path(), &site, &clock(), true, REPO);
    assert_eq!(n.get("latest").unwrap()["version"], "1.0.10");
    let off = notes(d.path(), &serving(404, vec![]), &clock(), false, REPO);
    assert!(off.get("latest").is_none());
}

#[test]
fn a_good_answer_is_reused_then_refreshed() {
    let d = tempfile::tempdir().unwrap();
    let (site, c) = (serving(200, default_feed()), clock());
    let n = notes(d.path(), &site, &c, true, REPO);
    n.get("1.0.8");
    *c.lock().unwrap() += FRESH - 1.0;
    n.get("1.0.8");
    assert_eq!(site.hits().len(), 1);
    *c.lock().unwrap() += 2.0;
    n.get("1.0.8");
    assert_eq!(site.hits().len(), 2);
    assert!(
        notes(d.path(), &site, &c, true, REPO)
            .get("1.0.8")
            .is_some()
            && site.hits().len() == 2
    ); // a new run reads the saved copy
}

#[test]
fn failure_keeps_the_last_notes_and_retries_later() {
    let d = tempfile::tempdir().unwrap();
    let (site, c) = (serving(200, default_feed()), clock());
    let n = notes(d.path(), &site, &c, true, REPO);
    assert!(n.get("1.0.8").is_some());
    site.set(Box::new(|_| Ok((503, String::new(), vec![]))));
    *c.lock().unwrap() += FRESH + 1.0;
    assert!(n.get("1.0.8").is_some() && site.hits().len() == 2); // refresh failed, the saved notes still serve
    n.get("1.0.8");
    assert_eq!(site.hits().len(), 2); // and it does not hammer the server
    *c.lock().unwrap() += RETRY + 1.0;
    let body = feed(&[entry("v1.0.8", BODY_107, "2026-11-11")]);
    site.set(Box::new(move |_| Ok((200, String::new(), body.clone()))));
    assert_eq!(
        n.get("1.0.8").unwrap()["sections"][0]["items"],
        json!(["Disk usage in Settings."])
    );
    assert_eq!(site.hits().len(), 3);
}

#[test]
fn offline_or_no_release_yet_is_none_not_an_error() {
    let d = tempfile::tempdir().unwrap();
    assert!(notes(d.path(), &serving(404, vec![]), &clock(), true, REPO)
        .get("1.0.8")
        .is_none());
    let off = Site::new(Box::new(|_| Err("offline".into())));
    assert!(notes(d.path(), &off, &clock(), true, REPO)
        .get("1.0.8")
        .is_none());
}

#[test]
fn switched_off_or_unconfigured_makes_no_request() {
    let d = tempfile::tempdir().unwrap();
    let site = serving(200, default_feed());
    assert!(notes(d.path(), &site, &clock(), false, REPO)
        .get("1.0.8")
        .is_none());
    assert!(notes(d.path(), &site, &clock(), true, "")
        .get("1.0.8")
        .is_none());
    assert!(notes(d.path(), &site, &clock(), true, "not a repo")
        .get("1.0.8")
        .is_none());
    assert!(site.hits().is_empty());
}

#[test]
fn only_allowed_hosts_are_followed() {
    let d = tempfile::tempdir().unwrap();
    let site = Site::new(Box::new(|_| {
        Ok((302, "https://evil.example/releases.atom".into(), vec![]))
    }));
    assert!(notes(d.path(), &site, &clock(), true, REPO)
        .get("1.0.8")
        .is_none());
    assert_eq!(
        site.hits(),
        [format!("https://github.com/{REPO}/releases.atom")]
    );
}

#[test]
fn a_saved_copy_for_another_repo_or_a_damaged_file_is_not_trusted() {
    let d = tempfile::tempdir().unwrap();
    let (site, c) = (serving(200, default_feed()), clock());
    notes(d.path(), &site, &c, true, REPO).get("1.0.8");
    notes(d.path(), &site, &c, true, "someone/else").get("1.0.8");
    assert_eq!(site.hits().len(), 2); // the other repo's cache is not reused
    std::fs::write(d.path().join("release_notes.json"), "{not json").unwrap();
    assert!(
        notes(d.path(), &site, &c, true, REPO)
            .get("1.0.8")
            .is_some()
            && site.hits().len() == 3
    );
    std::fs::write(
        d.path().join("release_notes.json"),
        json!({"repo": "someone/else", "fetched_at": "x", "entries": []}).to_string(),
    )
    .unwrap();
    assert!(
        notes(d.path(), &site, &c, true, REPO)
            .get("1.0.8")
            .is_some()
            && site.hits().len() == 4
    );
}

#[test]
fn saved_notes_outlive_the_feed_and_an_app_update_refetches() {
    let d = tempfile::tempdir().unwrap();
    let (site, c) = (serving(200, default_feed()), clock());
    let n = notes(d.path(), &site, &c, true, REPO);
    assert!(n.get("1.0.7").is_some());
    // 1.0.7 drops out of the feed: its saved notes still serve
    let body = feed(&[entry("v1.0.9", BODY_108, "2026-11-20")]);
    site.set(Box::new(move |_| Ok((200, String::new(), body.clone()))));
    *c.lock().unwrap() += FRESH + 1.0;
    assert!(n.get("1.0.7").is_some() && n.get("1.0.9").is_some() && site.hits().len() == 2);
    // a copy saved by another app version is asked again at once, and kept if that fails
    let file = d.path().join("release_notes.json");
    let mut saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    saved["app"] = json!("0.0.1");
    std::fs::write(&file, saved.to_string()).unwrap();
    site.set(Box::new(|_| Ok((503, String::new(), vec![]))));
    assert!(n.get("1.0.9").is_some() && site.hits().len() == 3);
}

// --- packaging/release_notes.py: the CI release reads the current version's CHANGELOG section ---
const LOG: &str = "# Changelog\n\n## [Unreleased]\n\n## [1.0.10] - 2026-12-01\n### Fixed\n- Ten.\n\n## [1.0.1] - 2026-11-06\n### Changed\n- One.\n\n## [1.0.0] - 2026-11-06\n";

#[test]
fn the_exact_version_section_only() {
    assert_eq!(
        vx_home::changelog::section(LOG, "1.0.1"),
        "### Changed\n- One."
    );
    assert_eq!(
        vx_home::changelog::section(LOG, "1.0.10"),
        "### Fixed\n- Ten."
    );
}

#[test]
fn missing_or_empty_sections_are_empty() {
    for v in ["1.0.2", "1.0.0", "1.0"] {
        assert_eq!(vx_home::changelog::section(LOG, v), "");
    }
}

#[test]
fn the_repository_changelog_has_the_current_version() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CHANGELOG.md"))
        .unwrap();
    assert!(!vx_home::changelog::section(&text, vx_core::release_info::VERSION).is_empty());
}
