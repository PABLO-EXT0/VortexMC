//! pages/instance/backups.js: the backups list inside the worlds card, newest day first.

use super::{call, n, s, Call};
use crate::i18n::{locale, t, t_count, t_with};
use crate::kit::format::{civil_from_unix, format_bytes, format_date_in, format_time, format_when};
use serde_json::Value;

pub fn restore_backup(id: &str, backup: &str) -> Call {
    call("restore_backup", vec![id.into(), backup.into()])
}
pub fn delete_backup(id: &str, backup: &str) -> Call {
    call("delete_backup", vec![id.into(), backup.into()])
}

#[derive(Debug, PartialEq)]
pub struct BackupRow {
    pub id: String,
    pub title: String,
    pub meta: String,
    pub kind_badge: String,
    pub is_world: bool,
}

#[derive(Debug, PartialEq)]
pub struct Day {
    pub date: String,
    pub rows: Vec<BackupRow>,
}

pub struct List {
    pub heading: String,
    pub note: String,
    pub days: Vec<Day>,
    /// Empty state (title, body) when there is none.
    pub empty: Option<(String, String)>,
}

pub fn build(backups: &[Value], locked: bool, horizon: bool, offset: i64) -> List {
    let mut sorted: Vec<&Value> = backups.iter().collect();
    sorted.sort_by(|a, b| n(b, "created").total_cmp(&n(a, "created")));
    let loc = locale();
    let mut days: Vec<Day> = vec![];
    for bk in sorted {
        let c = civil_from_unix(n(bk, "created") as i64, offset);
        let date = format_date_in(&loc, c);
        let world = s(bk, "kind") == "world";
        let title = if world {
            let w = s(bk, "world");
            if w.is_empty() { s(bk, "label") } else { w }.to_string()
        } else {
            t_with(
                "instance_backups.label_whole_instance",
                &[("label", s(bk, "label"))],
            )
        };
        let mut bits = vec![format_time(c), format_bytes(n(bk, "size"), true)];
        if n(bk, "files") > 0.0 {
            bits.push(t_count(
                "instance_backups.files",
                n(bk, "files") as i64,
                &[],
            ));
        }
        let row = BackupRow {
            id: s(bk, "id").into(),
            title,
            meta: bits.join(" · "),
            kind_badge: t(if world {
                "common.world"
            } else {
                "common.instance"
            }),
            is_world: world,
        };
        match days.last_mut() {
            Some(d) if d.date == date => d.rows.push(row),
            _ => days.push(Day {
                date,
                rows: vec![row],
            }),
        }
    }
    let total: f64 = backups.iter().map(|b| n(b, "size")).sum();
    List {
        heading: t("instance_backups.backups"),
        note: if locked {
            t("instance_backups.stop_the_game_to_back_up")
        } else if backups.is_empty() {
            String::new()
        } else {
            t_count(
                "instance_backups.total",
                backups.len() as i64,
                &[("size", &format_bytes(total, true))],
            )
        },
        days,
        empty: backups.is_empty().then(|| {
            (
                t("instance_backups.no_backups_title"),
                t(if horizon {
                    "instance_backups.no_backups_yet_horizon"
                } else {
                    "instance_backups.no_backups_yet_back_up_a"
                }),
            )
        }),
    }
}

/// The confirmation before deleting a backup.
pub fn delete_dialog(b: &Value, now: i64, offset: i64) -> (String, String, String) {
    let label = if s(b, "label").is_empty() {
        t("instance_backups.this_backup")
    } else {
        s(b, "label").to_string()
    };
    (
        t("instance_backups.delete_this_backup"),
        t_with(
            "instance_backups.label_from_when_will_be_removed",
            &[
                ("label", &label),
                (
                    "when",
                    &format_when(n(b, "created") as i64, now, offset, true),
                ),
            ],
        ),
        t("common.delete"),
    )
}

/// After a restore: a toast, with Open when an instance was made.
pub struct Restored {
    pub message: String,
    pub open: Option<String>,
}

pub fn restored(res: &Value) -> Restored {
    if s(res, "kind") == "instance" {
        Restored {
            message: t_with(
                "instance_backups.restored_as_a_new_instance_name",
                &[("name", s(res, "name"))],
            ),
            open: Some(format!(
                "#/instance?id={}",
                crate::router::percent_encode(s(res, "new_instance_id"))
            )),
        }
    } else {
        Restored {
            message: t_with(
                "instance_backups.restored_as_name",
                &[("name", s(res, "name"))],
            ),
            open: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn newest_day_first_grouped() {
        crate::i18n::set_locale("en");
        let day = 86400.0;
        let b = vec![
            json!({"id":"1","kind":"world","world":"Survival","created": 10.0 * day + 100.0, "size": 2048, "files": 3}),
            json!({"id":"2","kind":"instance","label":"Pack","created": 12.0 * day, "size": 4096}),
            json!({"id":"3","kind":"world","label":"Old","created": 10.0 * day + 5.0, "size": 1024}),
        ];
        let l = build(&b, false, false, 0);
        assert_eq!(l.days.len(), 2);
        assert_eq!(l.days[0].rows.len(), 1); // the 12th first
        assert!(l.days[0].rows[0].title.contains("Pack") && !l.days[0].rows[0].is_world);
        assert_eq!(
            l.days[1]
                .rows
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            ["1", "3"]
        );
        assert_eq!(l.days[1].rows[0].title, "Survival");
        assert_eq!(l.days[1].rows[1].title, "Old"); // falls back to the label
        assert!(l.days[1].rows[0].meta.contains("3 files"));
        assert!(l.note.contains("3") && l.empty.is_none());
        assert_eq!(
            build(&b, true, false, 0).note,
            t("instance_backups.stop_the_game_to_back_up")
        );
    }

    #[test]
    fn empty_state_differs_for_horizon() {
        crate::i18n::set_locale("en");
        let a = build(&[], false, false, 0).empty.unwrap();
        let h = build(&[], false, true, 0).empty.unwrap();
        assert_eq!(a.0, h.0);
        assert_ne!(a.1, h.1);
    }

    #[test]
    fn dialogs_toasts_and_calls() {
        crate::i18n::set_locale("en");
        let (title, body, ok) = delete_dialog(&json!({"label":"","created":0}), 0, 0);
        assert!(
            !title.is_empty()
                && body.contains(&t("instance_backups.this_backup"))
                && ok == "Delete"
        );
        let r = restored(&json!({"kind":"instance","name":"N","new_instance_id":"a b"}));
        assert_eq!(r.open.unwrap(), "#/instance?id=a%20b");
        assert!(restored(&json!({"kind":"world","name":"W"})).open.is_none());
        assert_eq!(restore_backup("i", "b").args, vec![json!("i"), json!("b")]);
        assert!(
            js_calls("pages/instance/backups.js", "restore_backup")
                && js_calls("pages/instance/backups.js", "delete_backup")
        );
        assert_eq!(delete_backup("i", "b").name, "delete_backup");
    }
}
