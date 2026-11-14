//! app.js `boot()` and the wiring around it, without a window: the four boot reads in parallel into the store,
//! the `task` and `accounts` events into the store, the theme applied from `config.ui`, and UI error reporting
//! (`report_ui_error`, truncated like the JS). The window shell (`shell`) drives this; tests drive it with a fake backend.

use crate::bridge::{ApiError, Bridge};
use crate::overlay::{Announcer, Dialogs, Toasts, Tooltips};
use crate::store::{AppState, AppStore, Store};
use crate::theme::Theme;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use vx_core::events::Subscription;

pub struct Core {
    pub bridge: Bridge,
    pub store: AppStore,
    pub theme: Mutex<Theme>,
    pub toasts: Mutex<Toasts>,
    pub tooltips: Mutex<Tooltips>,
    pub dialogs: Mutex<Dialogs>,
    pub announcer: Mutex<Announcer>,
}

impl Core {
    pub fn new(bridge: Bridge) -> Arc<Self> {
        Arc::new(Self {
            bridge,
            store: Store::new(AppState::default()),
            theme: Mutex::new(Theme::new()),
            toasts: Mutex::new(Toasts::default()),
            tooltips: Mutex::new(Tooltips::default()),
            dialogs: Mutex::new(Dialogs::default()),
            announcer: Mutex::new(Announcer::default()),
        })
    }

    /// `on('task')` and `on('accounts')` of app.js. Keep the returned subscriptions for the life of the window.
    pub fn subscribe_events(self: &Arc<Self>) -> Vec<Subscription> {
        let (a, b) = (self.clone(), self.clone());
        vec![
            self.bridge.on("task", move |t| {
                let id = t["id"].as_str().unwrap_or_default().to_string();
                let t = t.clone();
                a.store.set(|s| {
                    let mut tasks = s.tasks.clone();
                    tasks.insert(id.clone(), t.clone());
                    AppState { tasks, ..s.clone() }
                });
            }),
            self.bridge.on("accounts", move |v| {
                let v = v.clone();
                b.store.set(|s| AppState {
                    accounts: v.clone(),
                    ..s.clone()
                });
            }),
        ]
    }

    /// app.js `boot()`: app_info, get_config, list_tasks and list_accounts in parallel, then the store and the theme.
    /// Blocking: call from a plain thread. The first failing read is the error (the shell shows the error state).
    pub fn boot(self: &Arc<Self>) -> Result<(), ApiError> {
        let b = &self.bridge;
        let (info, config, tasks, accounts) = std::thread::scope(|s| {
            let i = s.spawn(|| b.call("app_info", vec![]));
            let c = s.spawn(|| b.call("get_config", vec![]));
            let t = s.spawn(|| b.call("list_tasks", vec![]));
            let a = s.spawn(|| b.call("list_accounts", vec![]));
            let j = |h: std::thread::ScopedJoinHandle<Result<Value, ApiError>>| {
                h.join().unwrap_or_else(|_| {
                    Err(ApiError {
                        code: "internal".into(),
                        message: "a boot read crashed".into(),
                        details: json!({}),
                    })
                })
            };
            (j(i), j(c), j(t), j(a))
        });
        let (info, config, tasks, accounts) = (info?, config?, tasks?, accounts?);
        self.theme.lock().unwrap().apply(&config["ui"]);
        let tasks: std::collections::BTreeMap<String, Value> = tasks
            .as_array()
            .map(|l| {
                l.iter()
                    .map(|t| (t["id"].as_str().unwrap_or_default().to_string(), t.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.store.set(|s| AppState {
            info: Some(info.clone()),
            config: Some(config.clone()),
            tasks: tasks.clone(),
            accounts: accounts.clone(),
            ..s.clone()
        });
        Ok(())
    }

    /// app.js: `api.get_onboarding()`, asked in parallel so the wizard never waits on warm-up work. `show` says whether
    /// first run (or a setup left half-done) opens the wizard over Home (the wizard itself is U4). A failed read just
    /// means no wizard: nothing is blocked.
    pub fn onboarding(&self, done: impl FnOnce(Option<Value>) + Send + 'static) {
        self.bridge.spawn("get_onboarding", vec![], move |r| {
            done(r.ok().filter(|v| v["show"].as_bool().unwrap_or(false)))
        });
    }

    /// `report_ui_error` (never throws, never blocks the caller): message 2000 chars, stack 4000.
    pub fn report_error(&self, message: &str, stack: &str) {
        let (m, s): (String, String) = (
            message.chars().take(2000).collect(),
            stack.chars().take(4000).collect(),
        );
        self.bridge
            .spawn("report_ui_error", vec![json!(m), json!(s)], |_| {});
    }

    /// Replace `config` after a settings change (what `store.set({config})` did) and repaint the theme.
    pub fn adopt_config(&self, config: Value) {
        self.theme.lock().unwrap().apply(&config["ui"]);
        self.store.set(|s| AppState {
            config: Some(config.clone()),
            ..s.clone()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use vx_core::events::EventBus;

    fn core(
        reply: impl Fn(&str, &[Value]) -> Value + Send + Sync + 'static,
    ) -> (Arc<Core>, Arc<EventBus>) {
        let bus = Arc::new(EventBus::new());
        let call: crate::bridge::CallFn = Arc::new(move |n, a| reply(n, &a));
        (Core::new(Bridge::new(call, bus.clone(), vec![])), bus)
    }

    fn ok(d: Value) -> Value {
        json!({"ok": true, "data": d})
    }

    fn backend(n: &str, _: &[Value]) -> Value {
        match n {
            "app_info" => ok(json!({"name": "VortexMC", "version": "1.1.0", "platform": "linux"})),
            "get_config" => ok(
                json!({"ui": {"theme": "light", "radius": 20}, "launcher": {"start_on": "home"}}),
            ),
            "list_tasks" => ok(json!([{"id": "t1", "title": "x"}])),
            "list_accounts" => ok(json!({"accounts": [{"id": "a"}], "active": "a"})),
            _ => json!({"ok": false, "error": {"code": "missing", "message": "no"}}),
        }
    }

    #[test]
    fn boot_fills_the_store_and_themes_the_window() {
        let (c, _) = core(backend);
        c.boot().unwrap();
        let s = c.store.get();
        assert_eq!(s.info.as_ref().unwrap()["version"], "1.1.0");
        assert_eq!(s.tasks["t1"]["title"], "x");
        assert_eq!(s.accounts["active"], "a");
        assert_eq!(s.ui()["theme"], "light");
        let t = c.theme.lock().unwrap();
        assert_eq!(t.color("--bg").unwrap().to_hex(), "#f1f5f8");
        assert_eq!(t.px("--radius"), Some(20.0));
    }

    #[test]
    fn a_failing_read_is_the_boot_error_and_leaves_the_store_empty() {
        let (c, _) = core(|n, a| {
            if n == "get_config" {
                json!({"ok": false, "error": {"code": "no_backend", "message": "down"}})
            } else {
                backend(n, a)
            }
        });
        let e = c.boot().unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.message.as_str()),
            ("no_backend", "down")
        );
        assert!(c.store.get().config.is_none() && c.store.get().info.is_none());
    }

    #[test]
    fn events_reach_the_store() {
        let (c, bus) = core(backend);
        let _subs = c.subscribe_events();
        bus.emit("task", json!({"id": "t9", "progress": 0.5}));
        bus.emit("accounts", json!({"accounts": [], "active": null}));
        let s = c.store.get();
        assert_eq!(s.tasks["t9"]["progress"], 0.5);
        assert_eq!(s.accounts["active"], Value::Null);
    }

    #[test]
    fn ui_errors_are_reported_truncated_off_thread() {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let (c, _) = core(move |n, a| {
            tx.lock()
                .unwrap()
                .send((n.to_string(), a.to_vec(), std::thread::current().id()))
                .unwrap();
            ok(json!(true))
        });
        c.report_error(&"m".repeat(3000), &"s".repeat(9000));
        let (n, a, tid) = rx.recv().unwrap();
        assert_eq!(n, "report_ui_error");
        assert_eq!(
            (a[0].as_str().unwrap().len(), a[1].as_str().unwrap().len()),
            (2000, 4000)
        );
        assert_ne!(tid, std::thread::current().id());
    }

    #[test]
    fn onboarding_only_when_it_says_show() {
        for (reply, expect) in [
            (json!({"show": true, "step": "welcome"}), true),
            (json!({"show": false}), false),
        ] {
            let (c, _) = core(move |_, _| ok(reply.clone()));
            let (tx, rx) = mpsc::channel();
            c.onboarding(move |v| tx.send(v).unwrap());
            assert_eq!(rx.recv().unwrap().is_some(), expect);
        }
        let (c, _) = core(|_, _| json!({"ok": false, "error": {"code": "x", "message": "m"}}));
        let (tx, rx) = mpsc::channel();
        c.onboarding(move |v| tx.send(v).unwrap());
        assert!(rx.recv().unwrap().is_none());
    }

    #[test]
    fn adopt_config_repaints() {
        let (c, _) = core(backend);
        c.adopt_config(json!({"ui": {"theme": "amoled"}}));
        assert_eq!(
            c.theme.lock().unwrap().color("--bg").unwrap().to_hex(),
            "#000000"
        );
    }
}
