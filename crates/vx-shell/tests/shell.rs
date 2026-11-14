//! Ports of test_window_ctl.py, test_window_state.py, test_shell.py (window parts), test_taskbar.py,
//! test_ui_wiring.py (wiring, boot query, UI server) plus Python-oracle contract tests for the start-up pieces.

use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::events::EventBus;
use vx_core::testing::Oracle;
use vx_shell::boot::{self, Screen, MIN_SIZE};
use vx_shell::window_ctl::{menu_label, Tray, WindowController, WindowOps};
use vx_shell::window_state::WindowState;

#[derive(Default)]
struct FakeWindow(Mutex<Vec<String>>);
impl FakeWindow {
    fn calls(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    fn push(&self, s: &str) {
        self.0.lock().unwrap().push(s.into())
    }
}
impl WindowOps for FakeWindow {
    fn minimize(&self) {
        self.push("minimize")
    }
    fn maximize(&self) {
        self.push("maximize")
    }
    fn restore(&self) {
        self.push("restore")
    }
    fn hide(&self) {
        self.push("hide")
    }
    fn show(&self) {
        self.push("show")
    }
    fn close(&self) {
        self.push("destroy") // pywebview's destroy() goes through `closing`, like our close request
    }
    fn destroy(&self) {
        self.push("destroy")
    }
    fn resize(&self, w: i64, h: i64) {
        self.push(&format!("resize {w}x{h}"))
    }
    fn set_title(&self, t: &str) {
        self.push(&format!("title {t}"))
    }
}

struct FakeTray(bool);
impl Tray for FakeTray {
    fn active(&self) -> bool {
        self.0
    }
}

type Played = Arc<Mutex<Vec<String>>>;

fn setup(
    minimize: bool,
    tray: bool,
    close_to_tray: bool,
    tray_active: bool,
    last: Option<Value>,
    fail_play: bool,
) -> (Arc<WindowController>, EventBus, Arc<FakeWindow>, Played) {
    let cfg = json!({"minimize_on_launch": minimize, "tray": tray, "close_to_tray": close_to_tray});
    let bus = EventBus::new();
    let win = Arc::new(FakeWindow::default());
    let played: Played = Arc::default();
    let p = played.clone();
    let ctl = WindowController::new(
        &bus,
        Arc::new(move || cfg.clone()),
        Arc::new(FakeTray(tray_active)),
        Arc::new(move || last.clone()),
        Arc::new(move |id| {
            if fail_play {
                return Err(vx_core::VxError::error("no account"));
            }
            p.lock().unwrap().push(id.into());
            Ok(())
        }),
    );
    ctl.attach(win.clone(), false);
    (ctl, bus, win, played)
}

fn game(bus: &EventBus, id: &str, state: &str) {
    bus.emit("game", json!({"instance_id": id, "state": state}));
}

fn wait(f: impl Fn() -> bool) -> bool {
    for _ in 0..100 {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

// --- test_window_ctl.py -------------------------------------------------------------------------------------------
#[test]
fn minimizes_when_the_game_runs_and_returns_when_it_ends() {
    let (_c, bus, win, _) = setup(true, false, false, false, None, false);
    game(&bus, "a", "preparing");
    assert!(win.calls().is_empty());
    game(&bus, "a", "running");
    assert_eq!(win.calls(), ["minimize"]);
    game(&bus, "a", "stopped");
    assert_eq!(win.calls(), ["minimize", "show", "restore"]);
}

#[test]
fn two_games_wait_for_the_last_one_and_a_crash_returns_at_once() {
    let (_c, bus, win, _) = setup(true, false, false, false, None, false);
    game(&bus, "a", "running");
    game(&bus, "b", "running");
    game(&bus, "a", "stopped");
    assert_eq!(win.calls(), ["minimize"]);
    game(&bus, "b", "crashed");
    assert_eq!(win.calls()[1..], ["show", "restore"]);
}

#[test]
fn setting_off_and_manual_return_are_respected() {
    let (_c, bus, win, _) = setup(false, false, false, false, None, false);
    game(&bus, "a", "running");
    game(&bus, "a", "stopped");
    assert!(win.calls().is_empty());
}

#[test]
fn hides_to_the_tray_only_when_the_tray_is_really_there() {
    let (_c, bus, win, _) = setup(true, true, false, true, None, false);
    game(&bus, "a", "running");
    assert_eq!(win.calls(), ["hide"]);
    let (_c, bus, win, _) = setup(true, true, false, false, None, false);
    game(&bus, "a", "running");
    assert_eq!(win.calls(), ["minimize"]);
}

#[test]
fn close_to_tray_cancels_the_close_unless_quitting() {
    let (ctl, _, win, _) = setup(true, true, true, true, None, false);
    assert!(!ctl.on_closing());
    assert_eq!(win.calls(), ["hide"]);
    ctl.quit();
    assert_eq!(win.calls().last().unwrap(), "destroy");
    assert!(ctl.on_closing());
    let (ctl, _, _, _) = setup(true, true, true, false, None, false);
    assert!(ctl.on_closing());
    let (ctl, _, _, _) = setup(true, true, false, true, None, false);
    assert!(ctl.on_closing());
}

#[test]
fn tray_menu_and_actions() {
    let name = format!("Fish & Chips {}", "x".repeat(80));
    let (ctl, _, win, played) = setup(
        true,
        false,
        false,
        false,
        Some(json!({"id": "abc", "name": name})),
        false,
    );
    let items = ctl.tray_items();
    assert_eq!(
        items.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["open", "play:abc", "-", "quit"]
    );
    assert!(items[1].1.starts_with("Play Fish && Chips") && items[1].1.chars().count() <= 50);
    let (c2, ..) = setup(true, false, false, false, None, false);
    assert_eq!(
        c2.tray_items()
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>(),
        ["open", "-", "quit"]
    );
    ctl.tray_select("open");
    assert_eq!(win.calls(), ["show", "restore"]);
    ctl.tray_select("play:abc");
    assert!(wait(|| !played.lock().unwrap().is_empty()));
    assert_eq!(*played.lock().unwrap(), ["abc"]);
    ctl.tray_select("quit");
    assert_eq!(win.calls().last().unwrap(), "destroy");
}

#[test]
fn a_failed_tray_launch_brings_the_window_back() {
    let (ctl, _, win, _) = setup(
        true,
        false,
        false,
        false,
        Some(json!({"id": "a", "name": "A"})),
        true,
    );
    ctl.tray_select("play:a");
    assert!(wait(|| win.calls().contains(&"show".to_string())));
}

#[test]
fn tray_labels_are_safe() {
    assert_eq!(menu_label("a&b\u{0}c", 40), "a&&bc");
}

// --- test_shell.py (window parts) -----------------------------------------------------------------------------------
#[test]
fn window_actions() {
    let (ctl, _, win, _) = setup(false, false, false, false, None, false);
    assert_eq!(
        ctl.frame_action("minimize").unwrap(),
        json!({"maximized": false})
    );
    assert_eq!(
        ctl.frame_action("maximize").unwrap(),
        json!({"maximized": true})
    );
    assert_eq!(
        ctl.frame_action("maximize").unwrap(),
        json!({"maximized": false})
    );
    assert_eq!(win.calls(), ["minimize", "maximize", "restore"]);
    assert_eq!(
        ctl.frame_action("fly").unwrap_err().message,
        "Unknown window action."
    );
}

#[test]
fn close_goes_through_the_window_so_close_to_tray_still_applies() {
    let (ctl, _, win, _) = setup(false, true, true, true, None, false);
    ctl.frame_action("close").unwrap();
    assert_eq!(win.calls(), ["destroy"]);
}

#[test]
fn a_maximized_window_ignores_the_grips_and_events_keep_state() {
    let (ctl, _, win, _) = setup(false, false, false, false, None, false);
    assert!(ctl.frame_resize(1000, 700));
    ctl.mark_maximized(true);
    assert!(!ctl.frame_resize(1000, 700));
    assert_eq!(
        ctl.frame_action("maximize").unwrap(),
        json!({"maximized": false})
    );
    assert_eq!(win.calls(), ["resize 1000x700", "restore"]);
}

#[test]
fn no_window_is_harmless() {
    let ctl = WindowController::new(
        &EventBus::new(),
        Arc::new(|| json!({})),
        Arc::new(FakeTray(false)),
        Arc::new(|| None),
        Arc::new(|_| Ok(())),
    );
    assert_eq!(
        ctl.frame_action("maximize").unwrap(),
        json!({"maximized": false})
    );
    assert!(!ctl.frame_resize(1000, 700));
}

#[test]
fn defaults_keep_the_system_title_bar_and_title_bar_opens_frameless() {
    assert!(!boot::frameless(&vx_core::config::DEFAULTS["ui"]));
    assert!(boot::frameless(&json!({"title_bar": true})));
}

// --- test_window_state.py -------------------------------------------------------------------------------------------
fn screen(x: i64, w: i64, h: i64) -> Screen {
    Screen {
        x,
        y: 0,
        width: w,
        height: h,
    }
}

fn saved(extra: Value) -> Value {
    let mut s = json!({"width": 1180, "height": 760, "x": -32768, "y": -32768, "maximized": false});
    for (k, v) in extra.as_object().unwrap() {
        s[k] = v.clone();
    }
    s
}

#[test]
fn placement_rules() {
    let p = boot::placement(&saved(json!({})), &[screen(0, 1920, 1080)], MIN_SIZE);
    assert_eq!(
        (p.width, p.height, p.maximized, p.position),
        (1180, 760, false, None)
    );
    let both = [screen(0, 1920, 1080), screen(-1920, 1920, 1080)];
    assert_eq!(
        boot::placement(&saved(json!({"x": -1500, "y": 100})), &both, MIN_SIZE).position,
        Some((-1500, 100))
    );
    assert_eq!(
        boot::placement(&saved(json!({"x": -1500, "y": 100})), &both[..1], MIN_SIZE).position,
        None
    );
    let p = boot::placement(
        &saved(json!({"width": 5000, "height": 4000})),
        &both[..1],
        MIN_SIZE,
    );
    assert_eq!((p.width, p.height), (1920, 1080));
    let p = boot::placement(&saved(json!({})), &[screen(0, 800, 500)], MIN_SIZE);
    assert_eq!((p.width, p.height), MIN_SIZE);
    assert_eq!(
        boot::placement(&saved(json!({"width": 2000})), &[], MIN_SIZE).width,
        2000
    );
}

fn state(delay: Duration) -> (WindowState, Arc<Mutex<Value>>) {
    let data = Arc::new(Mutex::new(saved(json!({}))));
    let d = data.clone();
    let st = WindowState::new(
        false,
        Arc::new(move |patch: &Value| {
            let mut w = d.lock().unwrap();
            for (k, v) in patch["window"].as_object().unwrap() {
                w[k] = v.clone();
            }
        }),
        delay,
    );
    (st, data)
}

#[test]
fn changes_are_saved_on_close_and_extremes_ignored() {
    let (st, data) = state(Duration::from_secs(60));
    st.resized(1400.0, 900.0);
    st.moved(120.0, 80.0);
    assert_eq!(data.lock().unwrap()["width"], 1180);
    st.minimized();
    st.moved(-32000.0, -32000.0);
    st.restored();
    st.flush();
    let w = data.lock().unwrap().clone();
    assert_eq!(
        (
            w["width"].clone(),
            w["height"].clone(),
            w["x"].clone(),
            w["y"].clone(),
            w["maximized"].clone()
        ),
        (json!(1400), json!(900), json!(120), json!(80), json!(false))
    );
}

#[test]
fn maximizing_keeps_the_normal_size() {
    let (st, data) = state(Duration::from_secs(60));
    st.resized(1000.0, 700.0);
    st.maximized();
    st.resized(1920.0, 1040.0);
    st.flush();
    assert_eq!(data.lock().unwrap()["width"], 1000);
    assert_eq!(data.lock().unwrap()["maximized"], true);
    st.restored();
    st.flush();
    assert_eq!(data.lock().unwrap()["maximized"], false);
}

#[test]
fn saving_is_debounced() {
    let (st, data) = state(Duration::from_millis(50));
    st.resized(1000.0, 700.0);
    st.resized(1100.0, 700.0);
    assert!(wait(|| data.lock().unwrap()["width"] == 1100));
}

// --- test_taskbar.py ----------------------------------------------------------------------------------------------
#[test]
fn taskbar_compute_and_gdbus_args_match_python() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let cases = [
        (json!([]), false),
        (json!([]), true),
        (
            json!([{"progress": 0.5}, {"progress": null}, {"progress": 0.25}]),
            false,
        ),
        (json!([{"progress": null}]), true),
    ];
    for (running, failed) in cases {
        let (s, f) = vx_shell::taskbar::Taskbar::compute(running.as_array().unwrap(), failed);
        assert_eq!(
            json!([s, f]),
            o.call(json!({"op": "taskbar_compute", "running": running, "failed": failed}))
        );
    }
    for (state, fraction) in [
        ("normal", 0.5),
        ("indeterminate", 0.3),
        ("none", 0.0),
        ("error", 1.0),
        ("normal", 1.7),
    ] {
        let py = o.call(json!({"op": "gdbus", "state": state, "fraction": fraction}));
        let visible = ["normal", "indeterminate", "paused", "error"].contains(&state);
        let value = if state == "indeterminate" {
            0.0
        } else {
            f64::clamp(fraction, 0.0, 1.0)
        };
        assert_eq!(
            json!([vx_shell::taskbar::gdbus_args(
                "/usr/bin/gdbus",
                visible,
                value
            )]),
            py,
            "{state}"
        );
    }
}

#[test]
fn taskbar_follows_tasks_and_titles() {
    struct Rec(Mutex<Vec<(String, f64)>>);
    impl vx_shell::taskbar::Backend for Rec {
        fn name(&self) -> &'static str {
            "rec"
        }
        fn active(&self) -> bool {
            true
        }
        fn start(&self) -> bool {
            true
        }
        fn set(&self, s: &str, f: f64) {
            self.0.lock().unwrap().push((s.into(), f))
        }
        fn stop(&self) {}
    }
    let bus = EventBus::new();
    let rec = Arc::new(Rec(Mutex::default()));
    let tb = vx_shell::taskbar::Taskbar::new(&bus, rec.clone());
    let titles = Arc::new(Mutex::new(vec![]));
    let t2 = titles.clone();
    tb.set_title_hook(Arc::new(move |t| t2.lock().unwrap().push(t.to_string())));
    bus.emit(
        "task",
        json!({"id": "a", "state": "running", "progress": 0.5, "step": ""}),
    );
    bus.emit(
        "task",
        json!({"id": "l", "state": "running", "progress": 0.1, "step": "files"}),
    );
    bus.emit(
        "task",
        json!({"id": "a", "state": "error", "progress": 0.5, "step": ""}),
    );
    let calls = rec.0.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![("normal".to_string(), 0.5), ("error".to_string(), 1.0)]
    );
    assert_eq!(*titles.lock().unwrap(), ["50% · VortexMC", "VortexMC"]);
    assert_eq!(tb.status()["state"], "error");
}

// --- test_ui_wiring.py / main.py --------------------------------------------------------------------------------------
#[test]
fn boot_query_and_window_bg_match_python() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let uis = [
        json!({}),
        json!({"theme": "dark", "accent": "#7c8cff", "nav": "sidebar", "density": "compact", "reduced_motion": true}),
        json!({"layout": "prismlayout", "lite": true, "bg_image": "0123456789abcdef.png", "tint_hue": 10, "ui_scale": 110,
               "surface_style": "glass", "nav_compact": true, "title_bar": true, "colors": {"bg": "#000000", "text": "#ffffff"}}),
        json!({"theme": "light", "splash": false, "glass_intensity": 0, "reduced_transparency": true, "warmth": -5}),
    ];
    for ui in uis {
        for splash in [true, false] {
            assert_eq!(
                json!(boot::boot_query(&ui, splash)),
                o.call(json!({"op": "boot_query", "ui": ui, "splash": splash})),
                "{ui}"
            );
        }
        let mut full = vx_core::config::DEFAULTS["ui"].clone();
        for (k, v) in ui.as_object().unwrap() {
            full[k] = v.clone();
        }
        assert_eq!(
            json!(boot::window_bg(&full)),
            o.call(json!({"op": "window_bg", "ui": ui}))
        );
    }
    let q = boot::boot_query(
        &json!({"theme": "dark", "accent": "#7c8cff", "nav": "sidebar", "density": "compact", "reduced_motion": true}),
        true,
    );
    assert!(q.contains("accent=%237c8cff") && q.contains("motion=reduced"));
}

#[test]
fn placement_matches_python() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let screens = [
        json!([]),
        json!([{"x": 0, "y": 0, "width": 1920, "height": 1080}]),
        json!([{"x": 0, "y": 0, "width": 1280, "height": 720}, {"x": -1920, "y": 0, "width": 1920, "height": 1080}]),
    ];
    let saves = [
        saved(json!({})),
        saved(json!({"x": -1500, "y": 100, "maximized": true})),
        saved(json!({"x": 1200, "y": 700})),
        saved(json!({"width": 5000, "height": 300, "x": 0, "y": 0})),
    ];
    for sc in &screens {
        let list: Vec<Screen> = sc
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Screen {
                x: s["x"].as_i64().unwrap(),
                y: s["y"].as_i64().unwrap(),
                width: s["width"].as_i64().unwrap(),
                height: s["height"].as_i64().unwrap(),
            })
            .collect();
        for sv in &saves {
            let p = boot::placement(sv, &list, MIN_SIZE);
            let mut rs = json!({"width": p.width, "height": p.height, "maximized": p.maximized});
            if let Some((x, y)) = p.position {
                rs["x"] = json!(x);
                rs["y"] = json!(y);
            }
            assert_eq!(
                rs,
                o.call(
                    json!({"op": "placement", "saved": sv, "screens": sc, "min_size": [900, 600]})
                ),
                "{sv} {sc}"
            );
        }
    }
}

#[test]
fn cli_like_argparse() {
    let a = |v: &[&str]| boot::parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(a(&["x"]).unwrap(), boot::Cli::default());
    let c = a(&[
        "x",
        "--debug",
        "--home",
        "/h",
        "--no-splash",
        "vortexmc://open",
    ])
    .unwrap();
    assert!(
        c.debug
            && c.no_splash
            && c.home.as_deref() == Some("/h")
            && c.link.as_deref() == Some("vortexmc://open")
    );
    assert!(a(&["x", "--native"]).unwrap().native);
    assert_eq!(a(&["x", "--nope"]).unwrap_err().0, 2);
    assert_eq!(a(&["x", "--home"]).unwrap_err().0, 2);
    assert_eq!(a(&["x", "-h"]).unwrap_err().0, 0);
}

fn ui_calls() -> std::collections::BTreeSet<String> {
    let re = regex_lite(r"\bapi\.([a-z_][a-z0-9_]*)\(");
    let mut used = std::collections::BTreeSet::new();
    let ui = vx_core::testing::repo_root().join("vortexmc/ui");
    let mut stack = vec![ui.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().unwrap() != "vendor" {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "js")
                && p.file_name().unwrap() != "mock.js"
            {
                for name in re(&std::fs::read_to_string(&p).unwrap()) {
                    used.insert(name);
                }
            }
        }
    }
    used
}

/// A tiny matcher for `\bapi\.NAME(` so the test needs no regex dependency.
fn regex_lite(_pat: &str) -> impl Fn(&str) -> Vec<String> {
    |text: &str| {
        let b = text.as_bytes();
        let mut out = vec![];
        let mut i = 0;
        while let Some(pos) = text[i..].find("api.") {
            let at = i + pos;
            let boundary = at == 0 || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_');
            let mut j = at + 4;
            while j < b.len()
                && (b[j].is_ascii_lowercase() || b[j].is_ascii_digit() || b[j] == b'_')
            {
                j += 1;
            }
            if boundary && j > at + 4 && j < b.len() && b[j] == b'(' && !b[at + 4].is_ascii_digit()
            {
                out.push(text[at + 4..j].to_string());
            }
            i = at + 4;
        }
        out
    }
}

#[test]
fn every_ui_call_is_a_ledger_method_and_every_registered_method_is_called() {
    let used = ui_calls();
    let sigs: std::collections::BTreeSet<String> = vx_shell::dispatch::SIGNATURES
        .iter()
        .map(|s| s.name.to_string())
        .collect();
    assert_eq!(
        used.difference(&sigs).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "UI calls methods the ledger lacks"
    );
    assert_eq!(
        sigs.difference(&used).collect::<Vec<_>>(),
        Vec::<&String>::new(),
        "ledger methods never used by the UI"
    );
    for m in vx_shell::registered_methods() {
        assert!(
            used.contains(*m),
            "{m} is registered but the UI never calls it"
        );
    }
}

#[test]
fn the_app_registers_exactly_registered_methods() {
    let d = tempfile::tempdir().unwrap();
    let ctx = test_ctx(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let mut names = app.registry.names();
    names.sort();
    assert_eq!(names, vx_shell::registered_methods());
}

#[test]
fn shim_defines_every_method_and_parses_messages() {
    let js = vx_shell::shim::init_script(&["app_info", "get_config"]);
    assert!(
        js.contains(r#"["app_info","get_config"]"#)
            && js.contains("pywebviewready")
            && js.contains("pywebview-drag-region")
    );
    use vx_shell::shim::{parse_message, Message};
    assert_eq!(parse_message(r#"{"drag":true}"#), Some(Message::Drag));
    assert_eq!(
        parse_message(r#"{"id":3,"method":"get_config","args":[1,null]}"#),
        Some(Message::Call {
            id: 3,
            method: "get_config".into(),
            args: vec![json!(1), Value::Null]
        })
    );
    assert_eq!(
        parse_message(r#"{"id":3,"method":"get-config","args":[]}"#),
        None
    );
    let reply =
        vx_shell::dispatch::dispatch(&vx_core::bridge::Registry::new(), "__proto__", vec![]);
    assert_eq!(reply["error"]["code"], "missing");
    assert_eq!(parse_message("nope"), None);
    let ev = vx_shell::shim::event_script("task", &json!({"m": "é</script>"}));
    assert_eq!(
        ev,
        format!(
            "window.__vx_emit&&window.__vx_emit(\"task\",{{\"m\": \"{}u00e9</script>\"}})",
            '\\'
        )
    );
}

#[test]
fn argument_count_errors_match_python() {
    let mut o = match Oracle::start() {
        Some(o) => o,
        None => return,
    };
    let d = tempfile::tempdir().unwrap();
    let ctx = test_ctx(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    for (method, args) in [
        ("get_config", json!([1])),
        ("get_config", json!([1, 2])),
        ("set_config", json!([])),
        ("get_log_tail", json!([1, 2])),
        ("window_resize", json!([1000])),
        ("window_resize", json!([])),
        ("report_ui_error", json!([])),
        ("cancel_task", json!(["a", "b"])),
    ] {
        let py = o.call(json!({"op": "bridge_arity", "method": method, "args": args}));
        let rs =
            vx_shell::dispatch::dispatch(&app.registry, method, args.as_array().unwrap().clone());
        assert_eq!(rs, py, "{method} {args}");
    }
}

#[test]
fn golden_recordings_match_for_core_methods() {
    // tests/golden_bridge/<method>.json, recorded from Python on a fresh data dir; volatile values normalised.
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let ctx = test_ctx(Some(home.clone())).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let home_s = home.to_string_lossy().to_string();
    fn norm(v: &Value, home: &str) -> Value {
        match v {
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, x)| {
                        let t = [
                            "started", "finished", "created", "updated", "time", "at", "ts",
                            "mtime",
                        ]
                        .contains(&k.as_str())
                            && x.is_number();
                        (k.clone(), if t { json!("<time>") } else { norm(x, home) })
                    })
                    .collect(),
            ),
            Value::Array(a) => Value::Array(a.iter().map(|x| norm(x, home)).collect()),
            Value::String(s) => Value::String(s.replace(home, "<HOME>")),
            other => other.clone(),
        }
    }
    let skip_happy = ["app_info", "get_log_tail", "list_tasks"]; // machine- and run-specific data (compared by shape below)
    for m in [
        "app_info",
        "get_config",
        "set_config",
        "get_paths",
        "get_log_tail",
        "list_tasks",
        "cancel_task",
        "report_ui_error",
        "window_action",
        "window_resize",
        "open_folder",
    ] {
        let path = vx_core::testing::repo_root().join(format!("tests/golden_bridge/{m}.json"));
        let cases: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for c in cases {
            let label = c["case"].as_str().unwrap();
            if label.starts_with("happy") && skip_happy.contains(&m) {
                continue;
            }
            let got = norm(
                &vx_shell::dispatch::dispatch(
                    &app.registry,
                    m,
                    c["args"].as_array().unwrap().clone(),
                ),
                &home_s,
            );
            assert_eq!(got, c["response"], "{m} {label}");
        }
    }
    let info = vx_shell::dispatch::dispatch(&app.registry, "app_info", vec![]);
    let keys: Vec<&String> = info["data"].as_object().unwrap().keys().collect();
    let path = vx_core::testing::repo_root().join("tests/golden_bridge/app_info.json");
    let golden: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let want: Vec<&String> = golden[0]["response"]["data"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(keys, want);
}

#[test]
fn ui_server_serves_modules_and_blocks_traversal_and_foreign_hosts() {
    use std::io::{Read, Write};
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ui = vx_core::testing::repo_root().join("vortexmc/ui");
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("0123456789abcdef.png"), b"png").unwrap();
    let shots_dir = d.path().to_path_buf();
    let src = vx_shell::uiserver::Sources {
        media_dir: Some(d.path().to_path_buf()),
        shots: Some(Arc::new(move |iid, f| {
            (iid == "i1" && f == "0123456789abcdef.png").then(|| shots_dir.join(f))
        })),
        ..Default::default()
    };
    let server = vx_shell::uiserver::UiServer::start(rt.handle(), ui, src).unwrap();
    let port: u16 = server.base.rsplit(':').next().unwrap().parse().unwrap();
    let get = |path: &str, host: &str| -> (u16, String, String) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let code = out[9..12].parse().unwrap();
        let (head, body) = out.split_once("\r\n\r\n").unwrap_or((&out, ""));
        (code, head.to_lowercase(), body.to_string())
    };
    let h = "127.0.0.1";
    assert_eq!(get("/index.html", h).0, 200);
    let (code, head, _) = get("/js/app.js", h);
    assert!(code == 200 && head.contains("content-type: text/javascript"));
    assert!(
        head.contains("content-security-policy: default-src 'none'")
            && head.contains("x-frame-options: deny")
    );
    assert!(
        head.contains("cache-control: no-cache")
            && head.contains("referrer-policy: no-referrer")
            && head.contains("x-content-type-options: nosniff")
    );
    assert!(get("/css/base.css", h).1.contains("content-type: text/css"));
    assert_eq!(get("/js/", h).0, 404);
    assert_eq!(get("/js", h).0, 301);
    assert!([400, 403, 404].contains(&get("/..%2f..%2fapi.py", h).0));
    assert!([400, 403, 404].contains(&get("/%2e%2e/api.py", h).0));
    assert_eq!(get("/index.html", "evil.example").0, 403);
    assert_eq!(get("/index.html", "localhost:1234").0, 200);
    assert_eq!(get("/media/0123456789abcdef.png", h).0, 200);
    assert_eq!(get("/media/../config.json", h).0, 404);
    assert_eq!(get("/media/notahash.png", h).0, 404);
    assert_eq!(
        get(
            &format!("/shots/{}/i1/0123456789abcdef.png", server.token),
            h
        )
        .0,
        200
    );
    assert_eq!(get("/shots/wrong/i1/0123456789abcdef.png", h).0, 404);
    assert_eq!(get("/icon?u=https://cdn.modrinth.com/x.png", h).0, 404);
}

#[test]
fn the_ui_server_serves_icons_and_refuses_cross_site_asks() {
    use std::io::{Read, Write};
    let png = vec![0x89u8, b'P', b'N', b'G'];
    let t = tempfile::tempdir().unwrap();
    let p2 = png.clone();
    let cache = Arc::new(vx_net::icon_cache::IconCache::with_fetcher(
        t.path(),
        Arc::new(move |_| Ok((200, "image/png".into(), p2.clone()))),
    ));
    let c = cache.clone();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let src = vx_shell::uiserver::Sources {
        icons: Some(Arc::new(move |u: &str| c.get(u))),
        ..Default::default()
    };
    let server = vx_shell::uiserver::UiServer::start(
        rt.handle(),
        vx_core::testing::repo_root().join("vortexmc/ui"),
        src,
    )
    .unwrap();
    let port: u16 = server.base.rsplit(':').next().unwrap().parse().unwrap();
    let get = |path: &str, extra: &str| -> (u16, String, Vec<u8>) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra}Connection: close\r\n\r\n"
        )
        .unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        let text = String::from_utf8_lossy(&out).to_string();
        let split = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (
            text[9..12].parse().unwrap(),
            text[..split].to_lowercase(),
            out[split + 4..].to_vec(),
        )
    };
    let (code, head, body) = get(
        "/icon?u=https://cdn.modrinth.com/data/P7dR8mSH/icon.png",
        "",
    );
    assert_eq!((code, body), (200, png));
    assert!(
        head.contains("content-type: image/png") && head.contains("cache-control: max-age=86400")
    );
    assert_eq!(get("/icon?u=https://evil.example/a.png", "").0, 404);
    assert_eq!(get("/icon", "").0, 404);
    assert_eq!(
        get(
            "/icon?u=https://cdn.modrinth.com/data/P7dR8mSH/icon.png",
            "Sec-Fetch-Site: cross-site\r\n"
        )
        .0,
        403
    );
}

/// Like Python's conftest: Microsoft sign-in off unless a test turns it on, and never the real keychain.
fn test_ctx(
    home: Option<std::path::PathBuf>,
) -> vx_core::VxResult<std::sync::Arc<vx_core::context::AppContext>> {
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    vx_core::context::AppContext::create(home)
}

/// The validation answers Python gave for every phase 5 handler (wrong types, bad ids, missing instance) must come back
/// byte for byte; the happy paths depend on disk state and are covered by the crates' ported tests.
#[test]
fn golden_validation_cases_match_for_phase5_and_6_methods() {
    let d = tempfile::tempdir().unwrap();
    let ctx = test_ctx(Some(d.path().join("home"))).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let mut methods: Vec<&str> = vx_content::bridge::METHODS.to_vec();
    methods.extend(vx_game::loaders::bridge::METHODS);
    methods.extend(vx_content::content::bridge::METHODS);
    methods.extend(vx_health::bridge::METHODS);
    methods.extend(vx_import::bridge::METHODS);
    methods.extend(vx_content::modpack::bridge::METHODS);
    methods.extend(vx_health::services::METHODS);
    let mut checked = 0;
    let mut bad = vec![];
    for m in methods {
        let path = vx_core::testing::repo_root().join(format!("tests/golden_bridge/{m}.json"));
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
        for c in cases {
            let label = c["case"].as_str().unwrap();
            // the install_* handlers refuse bad options before they touch anything: those "happy" inputs are recorded too
            let option_checks = label.starts_with("happy")
                && matches!(
                    m,
                    "install_source_import" | "install_instance_import" | "install_modpack"
                );
            if !label.starts_with("validation") && !label.starts_with("missing") && !option_checks {
                continue;
            }
            let got = vx_shell::dispatch::dispatch(
                &app.registry,
                m,
                c["args"].as_array().unwrap().clone(),
            );
            checked += 1;
            if got != c["response"] {
                bad.push(format!(
                    "{m} {label}\n   got  {got}\n   want {}",
                    c["response"]
                ));
            }
        }
    }
    assert!(checked > 20, "only {checked} golden cases ran");
    assert!(
        bad.is_empty(),
        "{} of {checked} differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// test_hardening_runtime.py::test_the_launcher_starts_with_a_damaged_health_cache
#[test]
fn the_launcher_starts_with_a_damaged_health_cache() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("health.db"),
        b"this is not a database".repeat(400),
    )
    .unwrap();
    let ctx = test_ctx(Some(home)).unwrap();
    let app = vx_shell::app::App::build(ctx);
    let got = vx_core::envelope(app.registry.get("app_info").unwrap()(
        &vx_core::bridge::Args::new(vec![]),
    ));
    assert_eq!(got["ok"], true, "{got}");
}
