//! components/notify.js + notify_item.js: the bell and the notification centre. The list lives in the backend; this is
//! the badge, the grouping (New / Earlier), the empty and failed states, and what each row's action button does
//! (the backend stores only an action type and an instance id, never a link: this table is the only place that turns
//! them into a page change).

use super::format::time_ago;
use serde_json::Value;
use vx_ui_base::i18n::{t, t_count, t_with};

pub fn badge_text(n: u32) -> String {
    if n > 9 {
        "9+".into()
    } else {
        n.to_string()
    }
}

pub fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "download" => "download",
        "update" => "sparkles",
        "crash" => "bug",
        "repair" => "wrench",
        "trash" => "trash-2",
        _ => "info",
    }
}

fn instance_hash(id: &str, focus: Option<&str>) -> String {
    let enc: String = id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!(
        "#/instance?id={enc}{}",
        focus.map_or(String::new(), |f| format!("&focus={f}"))
    )
}

/// (button label, target hash) for an action type; None for an unknown type (no button).
pub fn action(kind: &str, instance_id: &str) -> Option<(String, String)> {
    Some(match kind {
        "analyze" => (
            t("notify_item.analyze"),
            instance_hash(instance_id, Some("issues")),
        ),
        "repair" => (
            t("common.repair"),
            instance_hash(instance_id, Some("issues")),
        ),
        "open_instance" => (t("common.open"), instance_hash(instance_id, None)),
        "view_update" => (t("common.view"), "#/settings?focus=updates".into()),
        "open_world_trash" => (t("common.open"), "#/trash?tab=worlds".into()),
        _ => return None,
    })
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub icon: &'static str,
    pub title: String,
    pub body: String,
    pub meta: String,
    pub unread: bool,
    pub unread_label: String,
    pub action: Option<(String, String)>,
    pub mark_read_label: Option<String>,
    pub dismiss_label: String,
}

pub fn row(n: &Value, now: i64, offset: i64) -> Row {
    let s = |k: &str| n.get(k).and_then(Value::as_str).unwrap_or("");
    let read = n.get("read").and_then(Value::as_bool).unwrap_or(false);
    let a = n.get("action").filter(|a| a.is_object());
    let title = s("title");
    Row {
        id: s("id").into(),
        icon: kind_icon(s("kind")),
        title: title.into(),
        body: s("body").into(),
        meta: time_ago(
            n.get("time").and_then(Value::as_i64).unwrap_or(0),
            now,
            offset,
        ),
        unread: !read,
        unread_label: t("notify_item.unread"),
        action: a.and_then(|a| {
            action(
                a.get("type").and_then(Value::as_str).unwrap_or(""),
                a.get("instance_id").and_then(Value::as_str).unwrap_or(""),
            )
        }),
        mark_read_label: (!read)
            .then(|| t_with("notify_item.mark_title_as_read", &[("title", title)])),
        dismiss_label: t_with("notify_item.dismiss_title", &[("title", title)]),
    }
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    Group(String),
    Row(usize),
}

#[derive(Debug, PartialEq)]
pub enum Body {
    /// Could not load and nothing to show: message + retry.
    Failed(String),
    Empty,
    List(Vec<Entry>),
}

pub struct View {
    pub unread: u32,
    pub badge: Option<String>,
    pub aria: String,
    pub mark_all_enabled: bool,
    pub clear_enabled: bool,
    pub body: Body,
    /// The count grew: pulse the badge.
    pub pulse: bool,
}

/// `items`: the backend list (newest first). Fresh rows first, "New"/"Earlier" headers only when both groups exist.
pub fn view(items: &[Value], unread: u32, failed: Option<&str>, last_unread: u32) -> View {
    let read = |n: &Value| n.get("read").and_then(Value::as_bool).unwrap_or(false);
    let body = if let (Some(m), true) = (failed, items.is_empty()) {
        Body::Failed(m.into())
    } else if items.is_empty() {
        Body::Empty
    } else {
        let fresh: Vec<usize> = (0..items.len()).filter(|&i| !read(&items[i])).collect();
        let older: Vec<usize> = (0..items.len()).filter(|&i| read(&items[i])).collect();
        let both = !fresh.is_empty() && !older.is_empty();
        let mut v = vec![];
        if both {
            v.push(Entry::Group(t("notify.new")));
        }
        v.extend(fresh.into_iter().map(Entry::Row));
        if both {
            v.push(Entry::Group(t("notify.earlier")));
        }
        v.extend(older.into_iter().map(Entry::Row));
        Body::List(v)
    };
    View {
        unread,
        badge: (unread > 0).then(|| badge_text(unread)),
        aria: if unread > 0 {
            t_count(
                "notify.notifications_unread_unread",
                i64::from(unread),
                &[("unread", &unread.to_string())],
            )
        } else {
            t("notify.notifications")
        },
        mark_all_enabled: unread > 0,
        clear_enabled: !items.is_empty(),
        body,
        pulse: unread > last_unread,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn badge_caps_at_nine_plus() {
        assert_eq!(
            (
                badge_text(3).as_str(),
                badge_text(9).as_str(),
                badge_text(10).as_str()
            ),
            ("3", "9", "9+")
        );
    }

    #[test]
    fn actions_map_to_pages_and_encode_ids() {
        vx_ui_base::i18n::set_locale("en");
        assert_eq!(
            action("repair", "a b/c").unwrap().1,
            "#/instance?id=a%20b%2Fc&focus=issues"
        );
        assert_eq!(action("open_instance", "x").unwrap().1, "#/instance?id=x");
        assert_eq!(
            action("view_update", "").unwrap().1,
            "#/settings?focus=updates"
        );
        assert_eq!(
            action("open_world_trash", "").unwrap().1,
            "#/trash?tab=worlds"
        );
        assert_eq!(action("analyze", "x").unwrap().0, "Analyze");
        assert!(action("rm_rf", "x").is_none());
        assert_eq!(kind_icon("crash"), "bug");
        assert_eq!(kind_icon("???"), "info");
    }

    #[test]
    fn row_reads_unread_and_labels() {
        vx_ui_base::i18n::set_locale("en");
        let n = json!({"id": "n1", "kind": "update", "title": "New!", "body": "b", "time": 1000, "read": false, "action": {"type": "view_update"}});
        let r = row(&n, 1000 + 300, 0);
        assert!(r.unread && r.mark_read_label.is_some());
        assert_eq!((r.icon, r.meta.as_str()), ("sparkles", "5 min. ago"));
        assert_eq!(r.action.unwrap().0, "View");
        let mut read = n.clone();
        read["read"] = json!(true);
        read["action"] = json!({"type": "nope"});
        let r = row(&read, 2000, 0);
        assert!(!r.unread && r.mark_read_label.is_none() && r.action.is_none());
        assert!(r.dismiss_label.contains("New!"));
    }

    #[test]
    fn view_groups_and_states() {
        vx_ui_base::i18n::set_locale("en");
        let items = [
            json!({"read": true}),
            json!({"read": false}),
            json!({"read": false}),
            json!({"read": true}),
        ];
        let v = view(&items, 2, None, 1);
        assert!(v.pulse && v.mark_all_enabled && v.clear_enabled);
        assert_eq!(v.badge.as_deref(), Some("2"));
        match v.body {
            Body::List(l) => assert_eq!(
                l,
                vec![
                    Entry::Group("New".into()),
                    Entry::Row(1),
                    Entry::Row(2),
                    Entry::Group("Earlier".into()),
                    Entry::Row(0),
                    Entry::Row(3)
                ]
            ),
            b => panic!("{b:?}"),
        }
        // only one group: no headers
        match view(&[json!({"read": false})], 1, None, 1).body {
            Body::List(l) => assert_eq!(l, vec![Entry::Row(0)]),
            b => panic!("{b:?}"),
        }
        let e = view(&[], 0, None, 0);
        assert!(
            (e.body == Body::Empty)
                && e.badge.is_none()
                && !e.mark_all_enabled
                && !e.clear_enabled
                && !e.pulse
        );
        assert_eq!(
            view(&[], 0, Some("boom"), 0).body,
            Body::Failed("boom".into())
        );
        // a failure with items on screen keeps the items
        assert!(matches!(
            view(&items, 2, Some("boom"), 2).body,
            Body::List(_)
        ));
    }
}
