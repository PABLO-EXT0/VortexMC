//! `Motion.rich`, the switch behind the added motion: only the VortexMC layout, set to Animated, without reduced motion.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::ComponentHandle;
use vx_ui::shell::ui::{Motion, Theme};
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
}
