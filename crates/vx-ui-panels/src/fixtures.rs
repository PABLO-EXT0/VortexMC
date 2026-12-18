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
        "04-choose-instance",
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
        "04-choose-instance" => "instances",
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
    pub instances: Value,
}

pub fn screenshot_fixture(state: &str) -> Option<Fixture> {
    let mut fixture = Fixture {
        loading: false,
        error: String::new(),
        now: FIXTURE_NOW,
        notifications: json!({"unread": 2, "items": [
            {"id": "n1", "kind": "update", "title": "Launcher update available", "body": "A new version is ready",
             "time": 999_880, "read": false, "tone": "info", "action": {"type": "view_update"}},
            {"id": "n2", "kind": "download", "title": "Sodium finished downloading", "body": "Ready to use",
             "time": 999_160, "read": false, "tone": "success", "action": null},
            {"id": "n3", "kind": "download", "title": "Better Adventures added", "body": "Installed",
             "time": 913_600, "read": true, "tone": "success", "action": null}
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
        instances: json!({"instances": [
            {"id": "i1", "name": "Northstar"},
            {"id": "i2", "name": "Cherry Grove"},
            {"id": "i3", "name": "Better Adventures"},
            {"id": "i4", "name": "Sky Factory"},
            {"id": "i5", "name": "Winterhold"},
            {"id": "i6", "name": "Create Workshop"}
        ]}),
    };
    match state {
        "default" | "04-choose-instance" | "05-downloads" | "06-notifications" | "account"
        | "settings" | "refresh" => {}
        "empty" => {
            fixture.notifications = json!({"unread": 0, "items": []});
            fixture.live_downloads = json!([]);
            fixture.accounts = json!({"active": null, "accounts": []});
            fixture.instances = json!({"instances": []});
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
    use crate::views::{
        accounts_view, downloads_view, instances_view, live_download_rows, notifications_view_at,
    };

    #[test]
    fn every_screenshot_state_has_fixture_data_and_a_panel() {
        for state in screenshot_states() {
            assert!(screenshot_fixture(state).is_some(), "{state}");
        }
        assert!(screenshot_fixture("unknown").is_none());
        assert_eq!(screenshot_panel("04-choose-instance"), "instances");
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
        assert_eq!(whens, ["2 min ago", "14 min ago", "Yesterday"]);
        assert_eq!(view.unread, 2);
    }

    #[test]
    fn empty_fixture_has_no_rows_anywhere() {
        let f = screenshot_fixture("empty").unwrap();
        assert!(notifications_view_at(&f.notifications, f.now)
            .rows
            .is_empty());
        assert!(live_download_rows(&f.live_downloads).is_empty());
        assert!(accounts_view(&f.accounts).rows.is_empty());
        assert!(instances_view(&f.instances).is_empty());
    }
}
