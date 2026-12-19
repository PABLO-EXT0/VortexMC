use super::*;
fn timed(items: &[(&str, i64)]) -> Vec<Row> {
    items
        .iter()
        .map(|(title, timestamp)| Row {
            id: (*title).into(),
            title: (*title).into(),
            timestamp: *timestamp,
            ..Row::default()
        })
        .collect()
}
#[test]
fn newest_sort_is_stable_on_ties() {
    let mut r = timed(&[("z", 1), ("a", 4), ("b", 4)]);
    sort_newest(&mut r);
    assert_eq!(
        r.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
        ["a", "b", "z"]
    );
}
#[test]
fn ignore_from_the_page_always_sends_a_reason() {
    // The page has no reason field; an empty reason is rejected by the engine.
    let args = ignore_args("inst", "jvm_xmx", "");
    assert_eq!(args[2], DEFAULT_IGNORE_REASON);
    assert_eq!(
        ignore_args("inst", "jvm_xmx", "   ")[2],
        DEFAULT_IGNORE_REASON
    );
    assert_eq!(ignore_args("inst", "jvm_xmx", " old mod ")[2], "old mod");
    assert_eq!(args[0], "inst");
    assert_eq!(args[1], "jvm_xmx");
}
#[test]
fn backup_policy_reads_config_and_clamps_the_count() {
    assert_eq!(
        BackupPolicy::from_config(&json!({})),
        BackupPolicy::default()
    );
    let off = json!({"world_backups": {"auto_on_exit": false, "keep_auto": 7}});
    assert_eq!(
        BackupPolicy::from_config(&off),
        BackupPolicy {
            auto_on_exit: false,
            keep_auto: 7
        }
    );
    let wild = json!({"world_backups": {"keep_auto": 99}});
    assert_eq!(BackupPolicy::from_config(&wild).keep_auto, 20);
    let zero = json!({"world_backups": {"keep_auto": 0}});
    assert_eq!(BackupPolicy::from_config(&zero).keep_auto, 1);
}
#[test]
fn backup_hint_follows_the_settings() {
    assert_eq!(
        backup_hint(BackupPolicy::default()),
        "Worlds are backed up automatically when the game closes (last 3 kept)."
    );
    let off = BackupPolicy {
        auto_on_exit: false,
        keep_auto: 3,
    };
    assert!(backup_hint(off).starts_with("Automatic backups are off."));
}
#[test]
fn title_filter_ignores_case_and_outer_space() {
    let r = timed(&[("East Ridge", 1), ("Lake", 2)]);
    assert_eq!(filter_title(&r, " ridge ").len(), 1);
}
#[test]
fn settings_formatters_handle_defaults() {
    assert_eq!(format_memory(6144), "6144 MB");
    assert_eq!(format_bytes(1_288_490_189), "1.2 GB");
    assert_eq!(format_dimensions(1280, 720), "1280 × 720");
    assert_eq!(format_dimensions(0, 0), "Default");
    let patch = settings_patch("  Northstar ", "6144", "", "", "1280", "720").unwrap();
    assert_eq!(patch["name"], "Northstar");
    assert_eq!(patch["memory_mb"], 6144);
    let blank = settings_patch("A", "4096", "", "", "", "").unwrap();
    assert_eq!(blank["width"], 0);
    assert_eq!(blank["height"], 0);
    assert!(!settings_need_confirmation("", ""));
    assert!(settings_need_confirmation("/custom/java", ""));
}
#[test]
fn settings_patch_rejects_unparsable_memory_instead_of_defaulting() {
    assert!(settings_patch("A", "8 GB", "", "", "", "").is_err());
    assert!(settings_patch("A", "8192 MB", "", "", "", "").is_err());
    assert!(settings_patch("A", "", "", "", "", "").is_err());
    assert!(settings_patch("A", "4096", "", "", "wide", "").is_err());
}
#[test]
fn relative_age_says_yesterday_for_one_day() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert_eq!(format_relative_age(now - 90_000.0), "Yesterday");
    assert_eq!(format_relative_age(now - 3.0 * 86_400.0), "3 days ago");
}
#[test]
fn ping_result_fills_motd_and_badge_only_on_a_mismatch() {
    let mut rows = vec![
        Row {
            id: "0".into(),
            detail: "mc.example.net".into(),
            ..Default::default()
        },
        Row {
            id: "1".into(),
            detail: "old.example.net".into(),
            ..Default::default()
        },
    ];
    let ping = json!({
        "0": {"ok": true, "latency_ms": 12, "online": 2, "max": 20, "version_ok": false,
              "version_note": "Needs 1.21.4",
              "motd_spans": [{"text": "Hi ", "color": "#FFAA00", "bold": true, "italic": false}, {"text": "there", "color": "#FFFFFF", "bold": false, "italic": true}]},
        "1": {"ok": false, "error": "Could not find that address.", "version_ok": true, "version_note": ""}
    });
    apply_server_pings(&mut rows, &ping);
    assert_eq!(
        rows[0].detail,
        "mc.example.net   /   12 ms   /   2/20 players"
    );
    assert_eq!(rows[0].badge, "Needs 1.21.4");
    assert_eq!(rows[0].motd.len(), 2);
    assert_eq!(
        rows[0].motd[0],
        MotdSpan {
            text: "Hi ".into(),
            color: "#FFAA00".into(),
            bold: true,
            italic: false
        }
    );
    assert!(rows[1].badge.is_empty() && rows[1].motd.is_empty());
    assert_eq!(
        rows[1].detail,
        "old.example.net   /   Could not find that address."
    );
}
#[test]
fn server_address_drops_ping_suffix() {
    assert_eq!(
        server_address("play.example.net / 42 ms / 3/20 players"),
        "play.example.net"
    );
    assert_eq!(server_address("play.example.net"), "play.example.net");
}
#[test]
fn java_options_put_automatic_first_and_skip_blanks() {
    let value = json!(["/usr/lib/jvm/java-21/bin/java", "", {"path": "/opt/java/bin/java"}]);
    assert_eq!(
        java_options(&value),
        [
            "Automatic",
            "/usr/lib/jvm/java-21/bin/java",
            "/opt/java/bin/java"
        ]
    );
    assert_eq!(java_options(&json!({"items": []})), ["Automatic"]);
}
#[test]
fn verify_progress_shows_message_and_percentage() {
    let running =
        json!({"state": "running", "progress": 0.426, "message": "Downloading 3 files again"});
    assert_eq!(
        verify_progress_line(&running),
        "Downloading 3 files again (43%)"
    );
    let no_progress =
        json!({"state": "running", "progress": null, "message": "Unpacking native libraries"});
    assert_eq!(
        verify_progress_line(&no_progress),
        "Unpacking native libraries"
    );
    assert_eq!(
        verify_progress_line(&json!({"state": "running", "message": "  "})),
        VERIFY_START
    );
}
#[test]
fn verify_result_uses_task_summary_or_error() {
    let fine = json!({"state": "done", "message": "All 1234 files are fine"});
    assert_eq!(verify_result_line(&fine), "All 1234 files are fine.");
    let repaired = json!({"state": "done", "message": "Checked 1234 files, repaired 3."});
    assert_eq!(
        verify_result_line(&repaired),
        "Checked 1234 files, repaired 3."
    );
    assert_eq!(
        verify_result_line(&json!({"state": "done", "message": ""})),
        "Game files checked."
    );
    let failed = json!({"state": "error", "error": "Stop the game first"});
    assert_eq!(verify_result_line(&failed), "Stop the game first.");
    assert_eq!(
        verify_result_line(&json!({"state": "error", "error": ""})),
        "The file check failed."
    );
    assert_eq!(
        verify_result_line(&json!({"state": "cancelled"})),
        "The file check was cancelled."
    );
}
#[test]
fn task_lookup_and_end_state() {
    let list = json!([
        {"id": "a1", "state": "done"},
        {"id": "b2", "state": "running"}
    ]);
    assert_eq!(task_from_list(&list, "b2").unwrap()["state"], "running");
    assert!(task_from_list(&list, "zz").is_none());
    assert!(task_ended(&json!({"state": "done"})));
    assert!(task_ended(&json!({"state": "error"})));
    assert!(!task_ended(&json!({"state": "running"})));
}

#[test]
fn only_red_findings_are_listed_for_the_ignore_confirm() {
    let value = json!({"findings": [
        {"id": "dup-mods", "severity": "red", "title": "Duplicate mod ids", "detail": ""},
        {"id": "low-mem", "severity": "amber", "title": "Low memory", "detail": ""}
    ]});
    let data = parse(Tab::Diagnostics, "inst", value);
    assert_eq!(data.diagnostics.red, vec!["dup-mods".to_string()]);
    assert_eq!(data.diagnostics.findings.len(), 2);
}
