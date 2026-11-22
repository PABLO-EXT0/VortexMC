//! pages/instances/card.js: an instance on the Instances page (one card for grid and list), its status line and its
//! context menu. Drawing is the Slint card; this decides every string and the menu.

use super::{call, n, s, Call};
use crate::i18n::{t, t_with};
use crate::kit::format::format_number_f;
use crate::kit::menu::{Entry, Item};
use crate::kit::play::{self, Inst, Status};
use serde_json::Value;

pub fn format_playtime(seconds: f64) -> String {
    let m = (seconds / 60.0).floor() as i64;
    if m < 1 {
        return t("instances.not_played_yet");
    }
    if m < 60 {
        t_with(
            "instances.minutes_played",
            &[("minutes", &format_number_f(m as f64, 0))],
        )
    } else {
        t_with(
            "instances.hours_played",
            &[("hours", &super::fixed1(m as f64 / 60.0))],
        )
    }
}

/// `#/instance?id=..&tab=..`
pub fn instance_hash(id: &str, tab: Option<&str>) -> String {
    let mut h = format!("#/instance?id={}", crate::router::percent_encode(id));
    if let Some(tab) = tab {
        h.push_str("&tab=");
        h.push_str(tab);
    }
    h
}

/// components/channel.js `channelName`.
pub fn channel_name(channel: &str) -> String {
    t(if channel == "native" {
        "channel.native"
    } else {
        "channel.nightly"
    })
}

/// The quiet word beside the status: channel for Horizon, else Fast, the loader or Vanilla.
pub fn type_mark(i: &Value) -> String {
    if s(i, "type") == "horizon" {
        return channel_name(s(i, "horizon_channel"));
    }
    if i.get("fast").and_then(Value::as_bool) == Some(true) {
        t("instance_card.fast")
    } else if !s(i, "loader").is_empty() {
        play::loader_name(s(i, "loader"))
    } else {
        t("instance_card.vanilla")
    }
}

/// The second line of a card: label, plus the short id when another instance has the same name.
pub fn sub_line(i: &Value, twin: bool) -> String {
    let id = s(i, "id");
    let tail = if twin {
        format!("#{}", &id[id.len().saturating_sub(6)..])
    } else {
        String::new()
    };
    [play::instance_label(&Inst::from_value(i)), tail]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What the card says under its name: the launch step, how long it has run, or the play time.
pub fn meta_line(i: &Value, st: &Status, now_s: f64) -> String {
    match st.id {
        "preparing" => st.step.clone(),
        "running" if st.started > 0.0 => play::clock(now_s - st.started),
        _ => format_playtime(n(i, "playtime_s")),
    }
}

/// Actions of the card's menu and of the plate's context menu on the Instances page.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Open,
    Rename,
    ChangeIcon,
    ShowConsole,
    AddContent,
    OpenFolder,
    Delete,
}

pub fn actions() -> Vec<(Entry, Option<Action>)> {
    let it = |id: &str, label: &str, icon: &str, danger: bool, a: Action| {
        (
            Entry::Item(Item {
                icon: icon.into(),
                danger,
                ..Item::new(id, label)
            }),
            Some(a),
        )
    };
    vec![
        it(
            "open",
            &t("home_side.open_instance"),
            "box",
            false,
            Action::Open,
        ),
        it(
            "rename",
            &t("instance_icon.rename"),
            "pencil",
            false,
            Action::Rename,
        ),
        it(
            "icon",
            &t("instance_icon.change_icon"),
            "image",
            false,
            Action::ChangeIcon,
        ),
        it(
            "console",
            &t("home_status_panel.show_console"),
            "terminal",
            false,
            Action::ShowConsole,
        ),
        it(
            "content",
            &t("instance.add_content"),
            "compass",
            false,
            Action::AddContent,
        ),
        it(
            "folder",
            &t("instance.open_folder"),
            "folder",
            false,
            Action::OpenFolder,
        ),
        (Entry::Separator, None),
        it(
            "delete",
            &t("common.delete"),
            "trash-2",
            true,
            Action::Delete,
        ),
    ]
}

/// Where a menu action goes: a route hash, a bridge call, or a dialog the page opens.
pub enum Effect {
    Go(String),
    Call(Call),
    Dialog(&'static str),
}

pub fn effect(a: &Action, id: &str) -> Effect {
    match a {
        Action::Open => Effect::Go(instance_hash(id, None)),
        Action::ShowConsole => Effect::Go(instance_hash(id, Some("console"))),
        Action::AddContent => Effect::Go(format!(
            "#/discover?instance={}",
            crate::router::percent_encode(id)
        )),
        Action::OpenFolder => Effect::Call(open_instance_folder(id)),
        Action::Rename => Effect::Dialog("rename"),
        Action::ChangeIcon => Effect::Dialog("icon"),
        Action::Delete => Effect::Dialog("delete"),
    }
}

pub fn open_instance_folder(id: &str) -> Call {
    call("open_instance_folder", vec![id.into()])
}

pub fn more_label(name: &str) -> String {
    t_with("home_side.more_for_name", &[("name", name)])
}

/// Mouse: Ctrl/Meta/Shift or a non-primary button follow the link the browser way (nothing here); a plain click opens.
pub fn plain_click(ctrl: bool, meta: bool, shift: bool, button: u8) -> bool {
    !(ctrl || meta || shift || button != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::js_calls;
    use serde_json::json;

    #[test]
    fn playtime_words() {
        crate::i18n::set_locale("en");
        assert_eq!(format_playtime(0.0), t("instances.not_played_yet"));
        assert_eq!(format_playtime(59.0), t("instances.not_played_yet"));
        assert_eq!(format_playtime(300.0), "5 min played");
        assert_eq!(format_playtime(5400.0), "1.5 h played");
        assert_eq!(format_playtime(7200.0), "2.0 h played");
    }

    #[test]
    fn hash_and_marks() {
        crate::i18n::set_locale("en");
        assert_eq!(instance_hash("a b", None), "#/instance?id=a%20b");
        assert_eq!(
            instance_hash("x", Some("console")),
            "#/instance?id=x&tab=console"
        );
        assert_eq!(
            type_mark(&json!({"fast": true, "loader": "fabric"})),
            "Fast"
        );
        assert_eq!(type_mark(&json!({"loader": "quilt"})), "Quilt");
        assert_eq!(type_mark(&json!({})), "Vanilla");
        assert_eq!(
            type_mark(&json!({"type":"horizon","horizon_channel":"native"})),
            t("channel.native")
        );
        assert_eq!(type_mark(&json!({"type":"horizon"})), t("channel.nightly"));
        assert_eq!(
            sub_line(&json!({"id":"abcdefghij","mc_version":"1.21"}), true),
            "Minecraft 1.21 · #efghij"
        );
        assert_eq!(
            sub_line(&json!({"id":"ab","mc_version":"1.21"}), false),
            "Minecraft 1.21"
        );
    }

    #[test]
    fn meta_line_follows_status() {
        crate::i18n::set_locale("en");
        let i = json!({"playtime_s": 3600});
        let mk = |id: &'static str, step: &str, started: f64| Status {
            id,
            kind: "",
            label: String::new(),
            step: step.into(),
            progress: None,
            started,
            dot: true,
            live: false,
        };
        assert_eq!(
            meta_line(&i, &mk("preparing", "Libraries", 0.0), 10.0),
            "Libraries"
        );
        assert_eq!(meta_line(&i, &mk("running", "", 100.0), 165.0), "1:05");
        assert_eq!(meta_line(&i, &mk("ready", "", 0.0), 10.0), "1.0 h played");
    }

    #[test]
    fn menu_matches_the_js_order_and_targets() {
        crate::i18n::set_locale("en");
        let a = actions();
        assert_eq!(a.len(), 8);
        assert!(matches!(a[6].0, Entry::Separator));
        let Entry::Item(last) = &a[7].0 else { panic!() };
        assert!(last.danger);
        let Effect::Go(h) = effect(&Action::ShowConsole, "i") else {
            panic!()
        };
        assert_eq!(h, "#/instance?id=i&tab=console");
        let Effect::Go(h) = effect(&Action::AddContent, "i 1") else {
            panic!()
        };
        assert_eq!(h, "#/discover?instance=i%201");
        let Effect::Call(c) = effect(&Action::OpenFolder, "i") else {
            panic!()
        };
        assert_eq!((c.name, c.args), ("open_instance_folder", vec![json!("i")]));
        assert!(js_calls("pages/instances/card.js", "open_instance_folder"));
        assert!(
            plain_click(false, false, false, 0)
                && !plain_click(true, false, false, 0)
                && !plain_click(false, false, false, 1)
        );
    }
}
