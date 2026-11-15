//! The bridge calls the shared components make, with the exact method names and argument order the JS used
//! (`api.<name>(...)`), and the three events they listen to. Pages and widgets build a `Call` and run it with
//! `Bridge::call` / `Bridge::spawn` (plain std threads, never the UI thread).

use crate::bridge::{ApiError, Bridge};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: &'static str,
    pub args: Vec<Value>,
}

impl Call {
    fn new(name: &'static str, args: Vec<Value>) -> Self {
        Self { name, args }
    }
    pub fn run(&self, b: &Bridge) -> Result<Value, ApiError> {
        b.call(self.name, self.args.clone())
    }
}

fn opt(s: Option<&str>) -> Value {
    s.map_or(Value::Null, |s| json!(s))
}

// downloads.js
pub fn list_downloads() -> Call {
    Call::new("list_downloads", vec![])
}
/// `group` None resumes every stopped download.
pub fn resume_downloads(group: Option<&str>) -> Call {
    Call::new("resume_downloads", vec![opt(group)])
}
pub fn dismiss_downloads(group: &str) -> Call {
    Call::new("dismiss_downloads", vec![json!(group)])
}
// task_row.js
pub fn pause_download(id: &str) -> Call {
    Call::new("pause_download", vec![json!(id)])
}
pub fn cancel_task(id: &str) -> Call {
    Call::new("cancel_task", vec![json!(id)])
}
// external.js: first without, then (after the player agreed) with the confirmation flag
pub fn open_content_page(url: &str, confirmed: bool) -> Call {
    let mut a = vec![json!(url)];
    if confirmed {
        a.push(json!(true));
    }
    Call::new("open_content_page", a)
}
// instance_icon.js
pub fn rename_instance(id: &str, name: &str) -> Call {
    Call::new("update_instance", vec![json!(id), json!({ "name": name })])
}
pub fn set_instance_icon(id: &str, key: &str) -> Call {
    Call::new("set_instance_icon", vec![json!(id), json!(key)])
}
pub fn upload_instance_icon(id: &str, picture: &str) -> Call {
    Call::new("upload_instance_icon", vec![json!(id), json!(picture)])
}
// loaderpicker.js: the third argument is `false` (no forced refresh)
pub fn list_loader_versions(loader: &str, mc: &str) -> Call {
    Call::new(
        "list_loader_versions",
        vec![json!(loader), json!(mc), json!(false)],
    )
}
// notify.js
pub fn list_notifications() -> Call {
    Call::new("list_notifications", vec![])
}
pub fn mark_notification_read(id: &str) -> Call {
    Call::new("mark_notification_read", vec![json!(id)])
}
pub fn mark_all_notifications_read() -> Call {
    Call::new("mark_all_notifications_read", vec![])
}
pub fn clear_notifications() -> Call {
    Call::new("clear_notifications", vec![])
}
pub fn dismiss_notification(id: &str) -> Call {
    Call::new("dismiss_notification", vec![json!(id)])
}
// palette.js, palette_items.js
pub fn list_instances() -> Call {
    Call::new("list_instances", vec![])
}
pub fn stop_instance(id: &str) -> Call {
    Call::new("stop_instance", vec![json!(id)])
}
pub fn check_for_updates() -> Call {
    Call::new("check_for_updates", vec![])
}
/// `which` is "data" or "logs".
pub fn open_folder(which: &str) -> Call {
    Call::new("open_folder", vec![json!(which)])
}
pub fn quit_app() -> Call {
    Call::new("quit_app", vec![])
}
// play.js: `quick` (Quick Play target) is passed only when given
pub fn launch_instance(id: &str, confirmed: bool, quick: Option<Value>) -> Call {
    let mut a = vec![json!(id), json!(confirmed)];
    if let Some(q) = quick {
        a.push(q);
    }
    Call::new("launch_instance", a)
}
pub fn get_instance(id: &str) -> Call {
    Call::new("get_instance", vec![json!(id)])
}

/// Events the components subscribe to (`api.on(name, fn)`): downloads (the stopped-groups view), notifications (the list
/// view), game (`{instance_id, state, started}`).
pub const EVENT_DOWNLOADS: &str = "downloads";
pub const EVENT_NOTIFICATIONS: &str = "notifications";
pub const EVENT_GAME: &str = "game";

/// The `game` payload: (instance id, state, started seconds).
pub fn game_event(v: &Value) -> Option<(String, String, f64)> {
    Some((
        v.get("instance_id")?.as_str()?.to_owned(),
        v.get("state")?.as_str()?.to_owned(),
        v.get("started").and_then(Value::as_f64).unwrap_or(0.0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn src(file: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../vortexmc/ui/js/components")
                .join(file),
        )
        .unwrap()
    }

    #[test]
    fn every_call_name_is_used_by_the_js_component_it_comes_from() {
        let table: [(&str, Call); 21] = [
            ("downloads.js", list_downloads()),
            ("downloads.js", resume_downloads(None)),
            ("downloads.js", dismiss_downloads("g")),
            ("task_row.js", pause_download("t")),
            ("task_row.js", cancel_task("t")),
            ("external.js", open_content_page("u", false)),
            ("instance_icon.js", rename_instance("i", "n")),
            ("instance_icon.js", set_instance_icon("i", "k")),
            ("instance_icon.js", upload_instance_icon("i", "p")),
            ("loaderpicker.js", list_loader_versions("fabric", "1.21")),
            ("notify.js", list_notifications()),
            ("notify.js", mark_notification_read("n")),
            ("notify.js", mark_all_notifications_read()),
            ("notify.js", clear_notifications()),
            ("notify.js", dismiss_notification("n")),
            ("palette.js", list_instances()),
            ("palette_items.js", stop_instance("i")),
            ("palette_items.js", check_for_updates()),
            ("palette_items.js", open_folder("data")),
            ("palette_items.js", quit_app()),
            ("play.js", launch_instance("i", false, None)),
        ];
        for (file, call) in table {
            let name = if call.name == "update_instance" {
                "update_instance"
            } else {
                call.name
            };
            assert!(
                src(file).contains(&format!("api.{name}(")),
                "{file} does not call {name}"
            );
        }
        assert!(
            src("play.js").contains("api.get_instance(")
                && src("play.js").contains("api.stop_instance(")
        );
        assert_eq!(get_instance("i").name, "get_instance");
    }

    #[test]
    fn argument_order_matches_the_js() {
        assert_eq!(resume_downloads(None).args, vec![Value::Null]);
        assert_eq!(resume_downloads(Some("g")).args, vec![json!("g")]);
        assert_eq!(dismiss_downloads("g").args, vec![json!("g")]);
        assert_eq!(
            open_content_page("https://x", false).args,
            vec![json!("https://x")]
        );
        assert_eq!(
            open_content_page("https://x", true).args,
            vec![json!("https://x"), json!(true)]
        );
        assert_eq!(
            rename_instance("i1", "New").args,
            vec![json!("i1"), json!({"name": "New"})]
        );
        assert_eq!(
            set_instance_icon("i1", "star").args,
            vec![json!("i1"), json!("star")]
        );
        assert_eq!(
            upload_instance_icon("i1", "data").args,
            vec![json!("i1"), json!("data")]
        );
        assert_eq!(
            list_loader_versions("fabric", "1.21").args,
            vec![json!("fabric"), json!("1.21"), json!(false)]
        );
        assert_eq!(
            launch_instance("i", false, None).args,
            vec![json!("i"), json!(false)]
        );
        assert_eq!(
            launch_instance("i", true, Some(json!({"world": "w"}))).args,
            vec![json!("i"), json!(true), json!({"world": "w"})]
        );
        assert_eq!(open_folder("logs").args, vec![json!("logs")]);
        assert!(
            list_instances().args.is_empty()
                && quit_app().args.is_empty()
                && check_for_updates().args.is_empty()
        );
    }

    #[test]
    fn event_names_and_the_game_payload() {
        assert_eq!(
            (EVENT_DOWNLOADS, EVENT_NOTIFICATIONS, EVENT_GAME),
            ("downloads", "notifications", "game")
        );
        assert!(
            src("downloads.js").contains("on('downloads'")
                && src("notify.js").contains("on('notifications'")
                && src("play.js").contains("on('game'")
        );
        assert_eq!(
            game_event(&json!({"instance_id": "i", "state": "running", "started": 5.5})),
            Some(("i".into(), "running".into(), 5.5))
        );
        assert_eq!(game_event(&json!({"state": "x"})), None);
    }

    #[test]
    fn runs_through_the_bridge_envelope() {
        use std::sync::{Arc, Mutex};
        let seen = Arc::new(Mutex::new(vec![]));
        let s = seen.clone();
        let call: crate::bridge::CallFn = Arc::new(move |name, args| {
            s.lock().unwrap().push((name.to_owned(), args));
            json!({"ok": true, "data": {"fine": 1}})
        });
        let b = Bridge::new(
            call,
            Arc::new(vx_core::events::EventBus::default()),
            vec!["resume_downloads".into()],
        );
        assert_eq!(
            resume_downloads(Some("g")).run(&b).unwrap(),
            json!({"fine": 1})
        );
        assert_eq!(
            seen.lock().unwrap()[0],
            ("resume_downloads".to_string(), vec![json!("g")])
        );
    }
}
