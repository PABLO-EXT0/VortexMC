//! app.js `boot()` and the wiring around it, without a window: the four boot reads in parallel into the store,
//! the `task` and `accounts` events into the store, the theme applied from `config.ui`, and UI error reporting
//! (`report_ui_error`, truncated like the JS). The window shell (`shell`) drives this; tests drive it with a fake backend.

use crate::bridge::{ApiError, Bridge};
use crate::overlay::{Announcer, Dialogs, Toasts, Tooltips};
use crate::store::{AppState, AppStore, Store};
use crate::theme::Theme;
use serde_json::{json, Map, Value};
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
    /// Session looks over the saved one; only `auto-tint` lives here (auto_tint.js).
    layers: Mutex<crate::presets::Layers>,
    /// the `?id=` of the instance or packs page on screen, for the `instance` tint source.
    instance_on_screen: Mutex<Option<String>>,
    /// Newest refresh wins (`asked` of auto_tint.js).
    tint_asked: std::sync::atomic::AtomicU64,
    repaint: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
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
            layers: Mutex::new(Default::default()),
            instance_on_screen: Mutex::new(None),
            tint_asked: Default::default(),
            repaint: Mutex::new(None),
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
        self.apply_ui(&config["ui"]);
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
    pub fn adopt_config(self: &Arc<Self>, config: Value) {
        self.apply_ui(&config["ui"]);
        self.store.set(|s| AppState {
            config: Some(config.clone()),
            ..s.clone()
        });
        self.refresh_auto_tint();
    }

    /// The saved look with the session layers over it.
    fn apply_ui(&self, ui: &Value) {
        let eff = self.layers.lock().unwrap().effective(ui);
        self.theme.lock().unwrap().apply(&eff);
    }

    /// auto_tint.js `initAutoTint`: the tint follows the skin, the instance on screen or the background when
    /// `ui.tint_auto` says so. `repaint` runs (on any thread) after the layer changed the theme.
    pub fn start_auto_tint(self: &Arc<Self>, repaint: impl Fn() + Send + Sync + 'static) {
        *self.repaint.lock().unwrap() = Some(Arc::new(repaint));
        let me = Arc::downgrade(self); // the store lives inside Core: no cycle
        let _ = self.store.select(
            |s| {
                (
                    s.ui()["tint_auto"].as_str().map(String::from),
                    s.ui()["bg_image"].as_str().map(String::from),
                    s.accounts["active"].as_str().map(String::from),
                )
            },
            move |_| {
                if let Some(me) = me.upgrade() {
                    me.refresh_auto_tint()
                }
            },
        );
        self.refresh_auto_tint();
    }

    /// The `hashchange` listener: only the `instance` source cares.
    pub fn route_changed(self: &Arc<Self>, route: &str, id: Option<&str>) {
        let id = id
            .filter(|_| matches!(route, "instance" | "packs"))
            .map(String::from);
        *self.instance_on_screen.lock().unwrap() = id;
        if self.store.get().ui()["tint_auto"] == "instance" {
            self.refresh_auto_tint();
        }
    }

    /// The wallpaper's accent of the day as the "scene-accent" layer. A user-chosen accent (anything but the stock one) wins.
    pub fn refresh_scene_accent(self: &Arc<Self>) {
        let st = self.store.get();
        let ui = st.ui();
        let day = crate::scenes::local_day();
        let scene = (ui["accent"]
            .as_str()
            .unwrap_or("#f7a830")
            .eq_ignore_ascii_case("#f7a830"))
        .then(|| crate::scenes::selected(ui, day))
        .flatten();
        let me = self.clone();
        let ui = ui.clone();
        // the JPG decode runs on a worker, like the auto-tint bridge calls
        std::thread::spawn(move || {
            let layer = scene
                .and_then(|i| {
                    #[cfg(feature = "gui")]
                    {
                        crate::scenes::decode(i)
                    }
                    #[cfg(not(feature = "gui"))]
                    {
                        let _ = i;
                        None
                    }
                })
                .map(|p| {
                    let [r, g, b] = crate::accent::pick(&p.data, day);
                    let mut m = Map::new();
                    m.insert("accent".into(), json!(format!("#{r:02x}{g:02x}{b:02x}")));
                    m
                });
            let mut l = me.layers.lock().unwrap();
            if l.of("scene-accent") == layer.as_ref() {
                return;
            }
            l.set("scene-accent", layer);
            drop(l);
            me.apply_ui(&ui);
            if let Some(f) = me.repaint.lock().unwrap().clone() {
                f();
            }
        });
    }

    /// `refreshAutoTint`: ask the source for a hue (a bridge call off the UI thread), then set or clear the layer.
    pub fn refresh_auto_tint(self: &Arc<Self>) {
        use crate::autotint::{instance_accent, refresh_auto_tint, Sources};
        self.refresh_scene_accent();
        let asked = self
            .tint_asked
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let st = self.store.get();
        let ui = st.ui().clone();
        let finish = {
            let me = self.clone();
            let ui = ui.clone();
            move |src: Sources| {
                if me.tint_asked.load(std::sync::atomic::Ordering::SeqCst) != asked {
                    return; // a newer ask is in flight
                }
                let layer = refresh_auto_tint(&ui, &src);
                let mut l = me.layers.lock().unwrap();
                if l.of("auto-tint") == layer.as_ref() {
                    return;
                }
                l.set("auto-tint", layer);
                drop(l);
                me.apply_ui(&ui);
                if let Some(f) = me.repaint.lock().unwrap().clone() {
                    f();
                }
            }
        };
        match ui["tint_auto"].as_str().unwrap_or("off") {
            "skin" => match st.accounts["active"].as_str().filter(|a| !a.is_empty()) {
                Some(active) => {
                    self.bridge
                        .spawn("get_account_skin", vec![json!(active)], move |r| {
                            let skin = r
                                .ok()
                                .and_then(|v| v["data"].as_str().map(String::from))
                                .and_then(|d| crate::skin_viewer::decode_png_b64(&d))
                                .and_then(|t| crate::autotint::accent_from_pixels(&t.data));
                            finish(Sources {
                                skin,
                                ..Default::default()
                            });
                        })
                }
                None => finish(Sources::default()),
            },
            "instance" => {
                let id = self.instance_on_screen.lock().unwrap().clone();
                match id {
                    Some(id) => self
                        .bridge
                        .spawn("get_instance", vec![json!(id)], move |r| {
                            finish(Sources {
                                instance: r.ok().map(|i| instance_accent(&i)),
                                ..Default::default()
                            })
                        }),
                    None => finish(Sources::default()),
                }
            }
            _ => finish(Sources::default()),
        }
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

    fn red_png_b64() -> String {
        use base64::Engine;
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, 4, 4);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            let mut w = e.write_header().unwrap();
            w.write_image_data(&[220, 40, 40, 255].repeat(16)).unwrap();
        }
        base64::engine::general_purpose::STANDARD.encode(out)
    }

    fn tint_core(
        ui: Value,
        route: Option<(&str, &str)>,
    ) -> (Arc<Core>, mpsc::Receiver<()>, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let png = red_png_b64();
        let (c, _) = core(move |n, a| {
            s2.lock().unwrap().push(n.to_string());
            match n {
                "get_account_skin" => ok(json!({"data": png})),
                "get_instance" => ok(json!({"id": a[0], "loader": "fabric"})),
                _ => backend(n, a),
            }
        });
        c.store.set(|s| AppState {
            config: Some(json!({ "ui": ui })),
            accounts: json!({"accounts": [], "active": "a"}),
            ..s.clone()
        });
        if let Some((r, id)) = route {
            *c.instance_on_screen.lock().unwrap() = (r == "instance").then(|| id.to_string());
        }
        let (tx, rx) = mpsc::channel();
        c.start_auto_tint(move || {
            let _ = tx.send(());
        });
        (c, rx, seen)
    }

    #[test]
    fn the_skin_tints_the_look_and_going_off_puts_it_back() {
        let (c, rx, seen) = tint_core(
            json!({"theme": "dark", "tint_auto": "skin", "tint_strength": 0}),
            None,
        );
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(seen
            .lock()
            .unwrap()
            .contains(&"get_account_skin".to_string()));
        assert!(c.layers.lock().unwrap().has("auto-tint"));
        let hue = c.layers.lock().unwrap().of("auto-tint").unwrap()["tint_hue"]
            .as_i64()
            .unwrap();
        assert!(
            (0..40).contains(&hue) || hue > 340,
            "a red skin gives a red hue, got {hue}"
        );
        // the strength has a floor so a source with no strength set still shows
        assert_eq!(
            c.layers.lock().unwrap().of("auto-tint").unwrap()["tint_strength"],
            30
        );
        c.adopt_config(json!({"ui": {"theme": "dark", "tint_auto": "off"}}));
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(!c.layers.lock().unwrap().has("auto-tint"));
    }

    #[test]
    fn the_instance_on_screen_tints_the_look() {
        let (c, rx, seen) = tint_core(
            json!({"theme": "dark", "tint_auto": "instance"}),
            Some(("instance", "i1")),
        );
        // the first refresh ran before the route was known only in tests; ask again as the router would
        c.route_changed("instance", Some("i1"));
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(seen.lock().unwrap().contains(&"get_instance".to_string()));
        assert!(c.layers.lock().unwrap().has("auto-tint"));
        // leaving the instance page clears it
        c.route_changed("home", None);
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(!c.layers.lock().unwrap().has("auto-tint"));
    }
}
