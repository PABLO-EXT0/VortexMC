//! Stage 0 measuring: renders an animation frame by frame, times each render, prints p50/p95/max and asserts p95 stays in budget.
//! A later stage reuses it for another scene by calling `measure` with its own setup closure.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::ComponentHandle;
use std::time::{Duration, Instant};
use vx_ui::shell::ui::{IData, Motion};
use vx_ui::shell_layout::Headless;

/// p95 budget per frame; a regression guard for headless software rendering on a CI runner, not real GPU frame time.
const P95_BUDGET: Duration = Duration::from_millis(100);

/// Runs `setup` (which starts the animation), then renders `frames` frames 8 ms apart (the sleep is not timed, so the
/// animation advances) and returns the sorted render times. Prints p50/p95/max under `name` and asserts p95 <= `P95_BUDGET`.
fn measure(name: &str, h: &Headless, frames: usize, setup: impl FnOnce(&Headless)) -> Vec<Duration> {
    setup(h);
    let mut t: Vec<Duration> = (0..frames)
        .map(|_| {
            std::thread::sleep(Duration::from_millis(8));
            let start = Instant::now();
            h.frame();
            start.elapsed()
        })
        .collect();
    t.sort();
    let (p50, p95, max) = (t[frames / 2], t[frames * 95 / 100], t[frames - 1]);
    eprintln!("frame time [{name}]: p50 {p50:?}, p95 {p95:?}, max {max:?} over {frames} frames");
    assert!(p95 <= P95_BUDGET, "[{name}] p95 {p95:?} over budget {P95_BUDGET:?}");
    t
}

#[test]
fn popups_opening_render_within_budget() {
    let h = Headless::new(1100, 800).unwrap();
    for menu in [true, false] {
        measure(if menu { "menu open" } else { "dialog open" }, &h, 30, |h| {
            let (w, d) = (h.window(), h.window().global::<IData>());
            h.show(&json!({}), "home");
            w.global::<Motion>().set_enter(true);
            d.set_dialog_open(false);
            d.set_pmenu_open(false);
            h.frame();
            if menu {
                d.set_pmenu_ax(300.0);
                d.set_pmenu_ay(100.0);
                d.set_pmenu_aw(100.0);
                d.set_pmenu_ah(32.0);
                d.set_pmenu_open(true);
            } else {
                d.set_dialog_open(true);
            }
        });
    }
}
