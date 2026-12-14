//! `Motion.rich`, the switch behind the added motion: only the VortexMC layout, set to Animated, without reduced motion.
#![cfg(feature = "gui")]

use serde_json::json;
use slint::ComponentHandle;
use vx_ui::shell::ui::{IData, Motion, Theme, U6Data, U4};
use vx_ui::shell_layout::Headless;

/// Run the clock on until everything has come to rest. Timers fire in a frame's update and what they change (the tab
/// highlight's first report, then its glide) shows in the frames after, so one wait is not enough.
fn settle(h: &Headless) {
    for _ in 0..3 {
        h.advance(500);
        h.frame();
    }
}

/// Show `route` the way the app does: `Headless::show` only draws the chrome, and the page outlet (`PagesU4`) makes a
/// page when `U4.route` names it, so without this no Home or Servers page is ever made and nothing can arrive.
fn go(h: &Headless, ui: &serde_json::Value, route: &str) -> vx_ui::glass::Pixels {
    h.window().global::<U4>().set_route(route.into());
    h.show(ui, route)
}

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

/// Motionless: menus, dialogs and the toast show up in place, as under reduced motion. Fades stay, so movement is read as
/// the pixels that change against the closed picture: every early frame may only change pixels the settled one changes too
/// (a faded copy in place), never pixels outside it.
#[test]
fn motionless_popups_do_not_move_and_the_toast_starts_off_its_place() {
    let h = Headless::new(1100, 800).unwrap();
    h.freeze();
    let w = h.window();
    let changed = |a: &[u8], b: &[u8]| -> Vec<bool> {
        a.chunks(4).zip(b.chunks(4)).map(|(x, y)| x != y).collect()
    };
    // `open` shows the popup and returns (the closed picture, early frames, the settled picture)
    let run = |ui: &serde_json::Value, kind: u8| {
        h.show(ui, "home");
        w.global::<Motion>().set_enter(true);
        let (d, u) = (w.global::<IData>(), w.global::<U6Data>());
        d.set_dialog_open(false);
        d.set_pmenu_open(false);
        u.set_toast_open(false);
        // the toast belongs to the U6 host, which the real window shows on its pages and a headless one does not
        w.set_u6_visible(kind == 2);
        settle(&h);
        let closed = h.frame().data.to_vec();
        match kind {
            0 => {
                d.set_pmenu_ax(300.0);
                d.set_pmenu_ay(100.0);
                d.set_pmenu_aw(100.0);
                d.set_pmenu_ah(32.0);
                d.set_pmenu_open(true);
            }
            1 => d.set_dialog_open(true),
            _ => {
                u.set_toast_message("Saved".into());
                u.set_toast_open(true);
            }
        }
        let mut early = vec![h.frame().data.to_vec()];
        for _ in 0..8 {
            h.advance(10);
            early.push(h.frame().data.to_vec());
        }
        settle(&h);
        (closed, early, h.frame().data.to_vec())
    };
    let still = json!({"motion_mode": "motionless"});
    for kind in 0..3u8 {
        let (closed, early, settled) = run(&still, kind);
        let end = changed(&closed, &settled);
        for f in &early {
            let moved = changed(&closed, f)
                .iter()
                .zip(&end)
                .filter(|(a, b)| **a && !**b)
                .count();
            assert_eq!(moved, 0, "Motionless popup {kind} moved");
        }
    }
    // the toast (kind 2) leaves the right edge: the first frame that shows it has its leftmost pixel more than 24px right of its resting one
    // only the bottom right corner, where the toast lives: anything else that changes is not the toast
    let left = |a: &[u8], b: &[u8]| {
        changed(a, b)
            .iter()
            .enumerate()
            .filter(|(i, c)| **c && i % 1100 >= 500 && i / 1100 >= 650)
            .map(|(i, _)| i % 1100)
            .min()
            .unwrap_or(1100)
    };
    let (closed, early, settled) = run(&json!({}), 2);
    let rest = left(&closed, &settled);
    let lefts: Vec<usize> = early.iter().map(|f| left(&closed, f)).collect();
    let start = lefts
        .iter()
        .copied()
        .find(|l| *l < 1100)
        .unwrap_or_else(|| {
            panic!("the toast never showed: leftmost per frame {lefts:?}, rests at {rest}")
        });
    assert!(
        start > rest + 24,
        "toast starts at {start}, rests at {rest}: leftmost per frame {lefts:?}"
    );
}

/// Stage 1: a new page slides in ~10px from the right while it fades, only with Motion.rich. The slide is measured as a
/// displacement: per frame, the shift (in px) that best lines the page's vertical edges up with the settled page's.
#[test]
fn pages_slide_in_only_with_rich_motion() {
    let h = Headless::new(1100, 800).unwrap();
    h.freeze();
    let w = h.window();
    let (width, top) = (1100usize, 1100 * 56 * 4);
    // how strongly each column is an edge: summed colour steps to the next column, below the top bar
    let edges = |f: &[u8]| -> Vec<u64> {
        let rows = f[top..].chunks(width * 4).collect::<Vec<_>>();
        (0..width - 1)
            .map(|x| {
                rows.iter()
                    .map(|r| {
                        (0..3)
                            .map(|c| r[x * 4 + c].abs_diff(r[x * 4 + 4 + c]) as u64)
                            .sum::<u64>()
                    })
                    .sum()
            })
            .collect()
    };
    // None while nothing of the page is visible yet (opacity 0)
    let shift = |f: &[u8], rest: &[u64]| -> Option<usize> {
        let g = edges(f);
        let dot = |s: usize| (s..g.len()).map(|x| g[x] * rest[x - s]).sum::<u64>();
        let best = (0..=14).max_by_key(|s| (dot(*s), 14 - *s)).unwrap();
        (dot(best) > 0).then_some(best)
    };
    let shifts = |ui: &serde_json::Value| {
        go(&h, ui, "home");
        w.global::<Motion>().set_enter(true);
        settle(&h);
        let mut frames = vec![go(&h, ui, "servers").data];
        for _ in 0..8 {
            h.advance(10);
            frames.push(h.frame().data);
        }
        settle(&h);
        let rest = edges(&h.frame().data);
        let mut v = frames.iter().map(|f| shift(f, &rest)).collect::<Vec<_>>();
        v.push(shift(&h.frame().data, &rest)); // settled, past the animation
        v
    };
    let rich = shifts(&json!({}));
    let settled = rich.last().copied().flatten();
    let seen: Vec<usize> = rich[..rich.len() - 1].iter().flatten().copied().collect();
    assert!(
        seen.first().is_some_and(|s| *s >= 4),
        "rich: the page does not start displaced to the right: {rich:?}"
    );
    assert!(
        seen.windows(2).all(|p| p[1] <= p[0]) && settled == Some(0),
        "rich: the page does not move monotonically to rest: {rich:?}"
    );
    for (name, ui) in [
        ("Motionless", json!({"motion_mode": "motionless"})),
        ("reduced", json!({"reduced_motion": true})),
    ] {
        let v = shifts(&ui);
        // the first frame is the page's very first layout (and near-transparent), not a slide: Slide's offset is 0 off
        // rich motion, so judge the frames after it
        assert!(
            v[1..].iter().flatten().all(|s| *s == 0),
            "{name} slid: {v:?}"
        );
    }
}

/// Instance cards: with rich motion a hovered card rises and brightens its edge and the Play disc slides up; under
/// Motionless or reduced motion the card only changes its fill. Measured as the pixels a hover changes once settled.
#[test]
fn cards_rise_on_hover_only_with_rich_motion() {
    use slint::platform::WindowEvent;
    use vx_ui::shell::ui::{ICard, ICardRow};
    let h = Headless::new(1100, 800).unwrap();
    h.freeze();
    let w = h.window();
    let at = |x: f32, y: f32| {
        w.window().dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
        h.advance(350);
        h.frame().data
    };
    let changed = |ui: serde_json::Value| {
        h.show(&ui, "instances");
        let d = w.global::<IData>();
        // the Instances page shows by `IData.page`, which the real app sets from its snapshot
        d.set_page("instances".into());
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
        let row = ICardRow {
            cards: std::rc::Rc::new(slint::VecModel::from(vec![card("a"), card("b"), card("c")]))
                .into(),
        };
        d.set_card_rows(std::rc::Rc::new(slint::VecModel::from(vec![row])).into());
        w.global::<Motion>().set_enter(true);
        settle(&h);
        let rest = at(5.0, 795.0);
        let mut n = 0;
        for (x, y) in [
            (400.0, 250.0),
            (400.0, 330.0),
            (700.0, 250.0),
            (700.0, 330.0),
            (700.0, 410.0),
        ] {
            let hot = at(x, y);
            n += hot
                .chunks(4)
                .zip(rest.chunks(4))
                .filter(|(a, b)| a != b)
                .count();
            at(5.0, 795.0);
        }
        n
    };
    let (rich, still, reduced) = (
        changed(json!({})),
        changed(json!({"motion_mode": "motionless"})),
        changed(json!({"reduced_motion": true})),
    );
    assert!(
        rich > still,
        "rich: the card did not move ({rich} vs {still})"
    );
    assert_eq!(
        still, reduced,
        "Motionless and reduced motion must hover alike"
    );
}

/// Stage 4: the Home tiles arrive (fade and rise, one after another) only with Motion.rich, and settle at rest. Read as a
/// picture: a page just opened differs from the settled one, and under reduced motion it is already the settled one.
#[test]
fn home_tiles_arrive_with_rich_motion_and_settle_at_rest() {
    let h = Headless::new(1100, 800).unwrap();
    h.freeze();
    let w = h.window();
    // below the top bar, whose gliding highlight moves with any route change
    let top = 1100 * 56 * 4;
    let arrive = |ui: serde_json::Value| {
        go(&h, &ui, "servers");
        w.global::<Motion>().set_enter(true);
        settle(&h);
        let mut frames = vec![go(&h, &ui, "home").data[top..].to_vec()];
        for _ in 0..4 {
            h.advance(30);
            frames.push(h.frame().data[top..].to_vec());
        }
        settle(&h);
        let settled = h.frame().data[top..].to_vec();
        // per frame: pixels that still differ from the settled picture
        let left: Vec<usize> = frames
            .iter()
            .map(|f| {
                f.chunks(4)
                    .zip(settled.chunks(4))
                    .filter(|(a, b)| a != b)
                    .count()
            })
            .collect();
        ((left[0] > 0, settled == h.frame().data[top..]), left)
    };
    let (rich, trace) = arrive(json!({}));
    assert_eq!(
        rich,
        (true, true),
        "rich: pixels off the settled picture per frame {trace:?}"
    );
    let (reduced, trace) = arrive(json!({"reduced_motion": true}));
    assert_eq!(
        reduced,
        (false, true),
        "reduced: pixels off the settled picture per frame {trace:?}"
    );
}

/// Stage 6: when the game starts, the running panel fades in and the Play button holds its fill for a beat. That is read
/// as a picture: the first frame after the switch to "running" differs from the settled one only with Motion.rich.
#[test]
fn pressing_play_fades_in_the_running_panel_only_with_rich_motion() {
    let h = Headless::new(1100, 800).unwrap();
    let w = h.window();
    let start = |ui: serde_json::Value| {
        let u = w.global::<U4>();
        h.show(&ui, "home");
        w.global::<Motion>().set_enter(true);
        u.set_home_has_instance(true);
        u.set_launch_phase("preparing".into());
        u.set_panel_kind("preparing".into());
        u.set_launch_fill(1.0);
        std::thread::sleep(std::time::Duration::from_millis(400));
        h.frame();
        u.set_launch_phase("running".into());
        u.set_panel_kind("running".into());
        let first = h.frame().data;
        std::thread::sleep(std::time::Duration::from_millis(600));
        let settled = h.frame().data;
        (first != settled, settled == h.frame().data)
    };
    assert_eq!(start(json!({})), (true, true), "rich");
    assert_eq!(
        start(json!({"reduced_motion": true})),
        (false, true),
        "reduced"
    );
    assert_eq!(
        start(json!({"motion_mode": "motionless"})),
        (false, true),
        "motionless"
    );
}

/// Stage 6: after Play is pressed ("idle" -> "preparing") the button's label slides and fades in over a few frames
/// with Motion.rich, and is simply there (one picture, no frames in between) otherwise. The frozen clock is moved by
/// `advance`, so every frame is named in the message.
#[test]
fn the_play_label_slides_to_preparing_only_with_rich_motion() {
    let h = Headless::new(1100, 800).unwrap();
    let w = h.window();
    let press = |ui: serde_json::Value| {
        let u = w.global::<U4>();
        h.show(&ui, "home");
        w.global::<Motion>().set_enter(true);
        u.set_home_has_instance(true);
        u.set_launch_phase("idle".into());
        settle(&h);
        u.set_launch_phase("preparing".into());
        u.set_launch_step("Preparing".into());
        let mut frames = vec![h.frame().data];
        for _ in 0..8 {
            h.advance(10); // the slide is 150ms on a fast-out curve: 30ms steps leave only ~2 visibly different pictures
            frames.push(h.frame().data);
        }
        let mut distinct: Vec<usize> = (1..frames.len())
            .filter(|&i| frames[i] != frames[i - 1])
            .collect();
        distinct.dedup();
        distinct
    };
    let rich = press(json!({}));
    assert!(rich.len() >= 3, "rich: frames that changed {rich:?}");
    let reduced = press(json!({"reduced_motion": true}));
    assert!(
        reduced.len() <= 1,
        "reduced: frames that changed {reduced:?}"
    );
    let still = press(json!({"motion_mode": "motionless"}));
    assert!(
        still.len() <= 1,
        "motionless: frames that changed {still:?}"
    );
}
