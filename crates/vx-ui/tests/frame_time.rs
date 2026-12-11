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
fn measure(
    name: &str,
    h: &Headless,
    frames: usize,
    setup: impl FnOnce(&Headless),
) -> Vec<Duration> {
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
    assert!(
        p95 <= P95_BUDGET,
        "[{name}] p95 {p95:?} over budget {P95_BUDGET:?}"
    );
    t
}

#[test]
fn popups_opening_render_within_budget() {
    let h = Headless::new(1100, 800).unwrap();
    for menu in [true, false] {
        measure(
            if menu { "menu open" } else { "dialog open" },
            &h,
            30,
            |h| {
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
            },
        );
    }
}

/// Stage 3b: a card grid with the pointer sweeping across it, with the tilt on and off (the same scene). The tilt
/// redraws a card on every move, so it stays only while it costs no more than 25% plus 2 ms over the plain hover rise.
/// To drop it, set `Motion.tilt` to `false` in motion.slint.
#[test]
fn card_tilt_costs_little_over_plain_hover() {
    use slint::platform::WindowEvent;
    use vx_ui::shell::ui::{ICard, ICardRow};
    let h = Headless::new(1100, 800).unwrap();
    let w = h.window();
    let p95 = |tilt: bool| {
        h.show(&json!({}), "instances");
        let d = w.global::<IData>();
        d.set_empty(false);
        d.set_no_match(false);
        d.set_many(true);
        d.set_view_index(0);
        d.set_card_width(300.0);
        d.set_card_height(174.0);
        let card = |k: &str| ICard {
            key: k.into(),
            name: k.into(),
            play_enabled: true,
            ..Default::default()
        };
        let rows: Vec<ICardRow> = (0..3)
            .map(|r| ICardRow {
                cards: std::rc::Rc::new(slint::VecModel::from(
                    (0..3).map(|c| card(&format!("{r}{c}"))).collect::<Vec<_>>(),
                ))
                .into(),
            })
            .collect();
        d.set_card_rows(std::rc::Rc::new(slint::VecModel::from(rows)).into());
        w.global::<Motion>().set_enter(true);
        w.global::<Motion>().set_tilt(tilt);
        h.frame();
        let frames = 60;
        let mut t: Vec<Duration> = (0..frames)
            .map(|i| {
                let f = i as f32;
                w.window().dispatch_event(WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(
                        300.0 + (f * 13.0) % 600.0,
                        250.0 + (f * 7.0) % 300.0,
                    ),
                });
                std::thread::sleep(Duration::from_millis(8));
                let start = Instant::now();
                h.frame();
                start.elapsed()
            })
            .collect();
        t.sort();
        t[frames * 95 / 100]
    };
    let (plain, tilted) = (p95(false), p95(true));
    eprintln!("frame time [card hover]: p95 plain {plain:?}, tilted {tilted:?}");
    assert!(
        tilted <= plain.mul_f32(1.25) + Duration::from_millis(2),
        "tilt p95 {tilted:?} vs plain {plain:?}"
    );
}
