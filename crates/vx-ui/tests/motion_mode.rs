//! `Motion.rich`, the switch behind the added motion: only the VortexMC layout, set to Animated, without reduced motion.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::ComponentHandle;
use vx_ui::shell::ui::{IData, Motion, Theme};
use vx_ui::shell_layout::Headless;

#[test]
fn rich_motion_needs_the_vortex_layout_animated_mode_and_motion_allowed() {
    let h = Headless::new(1100, 800).unwrap();
    let rich = |ui: serde_json::Value| {
        h.show(&ui, "home");
        h.window().global::<Motion>().get_rich()
    };
    // a config from before the setting existed counts as Animated
    assert!(rich(json!({})));
    assert!(rich(json!({"layout": "vortex", "motion_mode": "animated"})));
    assert!(!rich(json!({"motion_mode": "motionless"})));
    assert!(!rich(
        json!({"motion_mode": "animated", "reduced_motion": true})
    ));
    for layout in ["prismlayout", "xmcllayout", "critlayout", "leatherlayout"] {
        assert!(
            !rich(json!({"layout": layout, "motion_mode": "animated"})),
            "{layout}"
        );
    }
    // Lite keeps it on, at half the duration
    assert!(rich(json!({"lite": true})));
    assert_eq!(h.window().global::<Theme>().get_dur_3(), 110);
    // Motionless leaves the existing fades alone
    assert!(!rich(json!({"motion_mode": "motionless"})));
    assert_eq!(h.window().global::<Theme>().get_dur_3(), 220);

    // the gliding highlight comes to rest exactly where the still one is drawn (the headless platform is one per thread,
    // so this stays in the same test)
    let bar = |ui: &serde_json::Value, route: &str| {
        h.show(ui, route);
        h.show(ui, route); // `changed` handlers run after the first frame
        std::thread::sleep(std::time::Duration::from_millis(400));
        h.show_full(ui, route).data[..1100 * 56 * 4].to_vec()
    };
    let still = json!({"motion_mode": "motionless"});
    let (home, instances) = (bar(&still, "home"), bar(&still, "instances"));
    assert!(home != instances, "the highlight is in the top 56 px");
    assert!(bar(&json!({}), "home") == home, "highlight at first sight");
    assert!(
        bar(&json!({}), "instances") == instances,
        "highlight after a glide"
    );

    // frames in time: after a tab change the highlight is seen between its two resting places, not only at the ends
    let top = |p: vx_ui::glass::Pixels| p.data[..1100 * 56 * 4].to_vec();
    let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(x, y)| x != y).count();
    let run = |ui: &serde_json::Value| {
        let _ = bar(ui, "home");
        let mut seen = vec![top(h.show(ui, "instances"))];
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            seen.push(top(h.frame()));
        }
        let trace: Vec<(usize, usize)> = seen
            .iter()
            .map(|f| (diff(f, &home), diff(f, &instances)))
            .collect();
        let between = trace.iter().filter(|(a, b)| *a > 0 && *b > 0).count();
        (between, trace.last().unwrap().1, trace)
    };
    let (between, last, trace) = run(&json!({}));
    eprintln!("glide frames (differs from home, from instances): {trace:?}");
    assert!(between >= 3, "the highlight jumped: {trace:?}");
    assert_eq!(last, 0, "the glide ends on the resting picture: {trace:?}");
    let (between, last, trace) = run(&still);
    assert!(
        between == 0 && last == 0,
        "Motionless must not glide: {trace:?}"
    );
}

/// Stage 5: a menu and a dialog open with an offset (10px / 8px) that closes over the arrival, only with Motion.rich.
/// The offset is read as a picture: the first frame differs from the settled one, and under reduced motion it does not.
#[test]
fn popups_open_offset_with_rich_motion_and_settle_at_rest() {
    let h = Headless::new(1100, 800).unwrap();
    let w = h.window();
    // (first frame differs from the settled one, the settled one holds still)
    let open = |ui: serde_json::Value, menu: bool| {
        let (d, m) = (w.global::<IData>(), w.global::<IData>());
        h.show(&ui, "home");
        w.global::<Motion>().set_enter(true);
        d.set_dialog_open(false);
        m.set_pmenu_open(false);
        h.frame();
        if menu {
            m.set_pmenu_ax(300.0);
            m.set_pmenu_ay(100.0);
            m.set_pmenu_aw(100.0);
            m.set_pmenu_ah(32.0);
            m.set_pmenu_open(true);
        } else {
            d.set_dialog_open(true);
        }
        let first = h.frame().data;
        std::thread::sleep(std::time::Duration::from_millis(400));
        let settled = h.frame().data;
        (first != settled, settled == h.frame().data)
    };
    for menu in [true, false] {
        assert_eq!(open(json!({}), menu), (true, true), "rich, menu: {menu}");
        assert_eq!(
            open(json!({"reduced_motion": true}), menu),
            (false, true),
            "reduced, menu: {menu}"
        );
    }
}
