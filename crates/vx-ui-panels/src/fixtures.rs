//! Named panel states for screenshots and the UI tour only. These values are never returned by the
//! bridge in a release build; the production controller only ever reads real method results.

use serde_json::{json, Value};

/// Fixed clock for the fixtures so relative times read "2 min ago", "14 min ago", "Yesterday".
pub const FIXTURE_NOW: f64 = 1_000_000.0;

pub fn screenshot_states() -> &'static [&'static str] {
    &[
        "default",
        "empty",
        "loading",
        "error",
        "05-downloads",
        "06-notifications",
        "account",
        "settings",
        "refresh",
    ]
}

/// Which header panel a screenshot state opens, or "" for the bare page.
pub fn screenshot_panel(state: &str) -> &'static str {
    match state {
        "05-downloads" | "loading" | "error" => "downloads",
        "06-notifications" | "empty" => "notifications",
        "account" => "account",
        "settings" => "settings",
        "refresh" => "refresh",
        _ => "",
    }
}

/// Raw bridge-shaped responses for one screenshot state. `loading` and `error` replace data with
/// the panel's loading skeleton and error message.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub loading: bool,
    pub error: String,
    pub now: f64,
    pub notifications: Value,
    pub live_downloads: Value,
    pub downloads: Value,
    pub accounts: Value,
}

pub fn screenshot_fixture(state: &str) -> Option<Fixture> {
    let mut fixture = Fixture {
        loading: false,
        error: String::new(),
        now: FIXTURE_NOW,
        notifications: json!({"unread": 5, "items": [
            {"id": "n1", "kind": "update", "title": "VortexMC 1.4.0 is available", "body": "Faster instance lists and a new skin catalog.",
             "source": "VortexMC", "time": 999_880, "read": false, "tone": "info", "key": "",
             "action": {"type": "view_update"}},
            {"id": "n2", "kind": "download", "title": "Installed Sodium 0.6.13", "body": "Took 42 s",
             "source": "Northstar", "time": 999_160, "read": false, "tone": "success", "key": "",
             "action": {"type": "open_instance", "instance_id": "north"}},
            {"id": "n4", "kind": "crash", "title": "Northstar crashed",
             "body": "Exited with code 1 after 42 s. The log names Sodium 0.6.13 and Fabric Loader 0.16.9, which do not work together on Minecraft 1.21.1. Update or remove one of them, then start the game again.",
             "source": "Northstar", "time": 998_900, "read": false, "tone": "danger", "key": "crash:north",
             "action": {"type": "analyze", "instance_id": "north"}},
            {"id": "n5", "kind": "repair", "title": "Repair suggested for Pixel Survival", "body": "Missing libraries in the loader folder",
             "source": "Pixel Survival", "time": 998_000, "read": false, "tone": "warning", "key": "repair:pixel",
             "action": {"type": "repair", "instance_id": "pixel"}},
            {"id": "n6", "kind": "trash", "title": "Old Spawn moved to the world trash", "body": "It is deleted in 30 days unless you restore it.",
             "source": "Skyblock", "time": 995_000, "read": false, "tone": "info", "key": "",
             "action": {"type": "open_world_trash"}},
            {"id": "n7", "kind": "duplicate", "title": "Duplicate mods found", "body": "Sodium is installed twice. Keep the newest copy?",
             "source": "Northstar", "time": 913_600, "read": true, "tone": "warning", "key": "dupes:north",
             "action": {"type": "keep_newest", "instance_id": "north"}}
        ]}),
        live_downloads: json!([
            {"id": "t1", "name": "Better Adventures", "icon": "mod", "state": "running", "percent": 70.0,
             "bytes_done": 190_840_832, "bytes_total": 272_629_760, "message": ""},
            {"id": "t2", "name": "Complementary Shaders", "icon": "pack", "state": "running", "percent": 25.0,
             "bytes_done": 4_194_304, "bytes_total": 16_777_216, "message": ""},
            {"id": "t3", "name": "Sodium", "icon": "mod", "state": "running", "percent": 100.0,
             "bytes_done": 1_258_291, "bytes_total": 1_258_291, "message": ""}
        ]),
        downloads: json!({"groups": [], "resumable": 0}),
        accounts: json!({"active": "a1", "accounts": [
            {"id": "a1", "name": "Pablo", "type": "microsoft"},
            {"id": "a2", "name": "Mika", "type": "elyby"}
        ]}),
    };
    match state {
        "default" | "05-downloads" | "06-notifications" | "account" | "settings" | "refresh" => {}
        "empty" => {
            fixture.notifications = json!({"unread": 0, "items": []});
            fixture.live_downloads = json!([]);
            fixture.accounts = json!({"active": null, "accounts": []});
        }
        "loading" => fixture.loading = true,
        "error" => fixture.error = "Could not load downloads. Try again.".into(),
        _ => return None,
    }
    Some(fixture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::{accounts_view, downloads_view, live_download_rows, notifications_view_at};

    #[test]
    fn every_screenshot_state_has_fixture_data_and_a_panel() {
        for state in screenshot_states() {
            assert!(screenshot_fixture(state).is_some(), "{state}");
        }
        assert!(screenshot_fixture("unknown").is_none());
        assert_eq!(screenshot_panel("default"), "");
    }

    #[test]
    fn downloads_fixture_matches_the_mockup_numbers() {
        let f = screenshot_fixture("05-downloads").unwrap();
        let rows = live_download_rows(&f.live_downloads);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].detail, "182 MB of 260 MB");
        assert_eq!(rows[1].detail, "4 MB of 16 MB");
        assert_eq!(rows[2].detail, "1.2 MB of 1.2 MB");
        assert_eq!(rows[1].percent, Some(25));
        let view = downloads_view(&f.live_downloads, &f.downloads);
        assert_eq!(view.live.len(), 3);
        assert!(view.stopped.is_empty());
    }

    #[test]
    fn notifications_fixture_uses_the_mockup_relative_times() {
        let f = screenshot_fixture("06-notifications").unwrap();
        let view = notifications_view_at(&f.notifications, f.now);
        let whens: Vec<&str> = view.rows.iter().map(|r| r.when.as_str()).collect();
        assert_eq!(whens[..2], ["2 min ago", "14 min ago"]);
        assert_eq!(whens[5], "Yesterday");
        assert_eq!(view.rows.len(), 6);
        assert_eq!(view.unread, 5);
        let metas: Vec<&str> = view.rows.iter().map(|r| r.meta.as_str()).collect();
        assert_eq!(metas[1], "Download, Northstar");
        assert_eq!(metas[5], "Duplicate mods, Northstar");
        assert!(view.rows[5].keep_newest && !view.rows[4].keep_newest);
        assert!(view.rows[2].body.chars().count() > 150);
    }

    #[test]
    fn empty_fixture_has_no_rows_anywhere() {
        let f = screenshot_fixture("empty").unwrap();
        assert!(notifications_view_at(&f.notifications, f.now)
            .rows
            .is_empty());
        assert!(live_download_rows(&f.live_downloads).is_empty());
        assert!(accounts_view(&f.accounts).rows.is_empty());
    }
}
