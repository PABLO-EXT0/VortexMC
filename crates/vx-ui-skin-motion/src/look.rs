//! Where the figure looks (spring-followed head and body) and how its gestures time out. Pure: no rendering.
use crate::motion::{step_spring, Spring, SpringState};

const HEAD: Spring = Spring {
    k: 144.0,
    c: 24.0,
    m: 1.0,
};
const BODY: Spring = Spring {
    k: 49.0,
    c: 14.0,
    m: 1.0,
};

pub const HEAD_TURN: f64 = 0.7;

fn soft(x: f64) -> f64 {
    (x * 1.4) / (0.4 + x.abs())
}

/// Where the figure looks, from the cursor (`cx`, `cy`), the figure's box `rect` (left, top, width, height) and the window.
pub fn look_target(cx: f64, cy: f64, rect: (f64, f64, f64, f64), win: (f64, f64)) -> (f64, f64) {
    let ex = rect.0 + rect.2 / 2.0;
    let ey = rect.1 + rect.3 * 0.2; // eye line: the head is the top fifth of the figure
    let rx_ = ex.max(win.0 - ex).max(1.0);
    let ry_ = ey.max(win.1 - ey).max(1.0);
    let nx = ((cx - ex) / rx_).clamp(-1.0, 1.0);
    let ny = ((cy - ey) / ry_).clamp(-1.0, 1.0);
    (soft(nx) * MAX_YAW, soft(ny) * MAX_PITCH)
}

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub yaw: SpringState,
    pub pitch: SpringState,
    pub body: SpringState,
    pub tyaw: f64,
    pub tpitch: f64,
}

pub fn step_look(s: &mut Look, dt: f64) {
    step_spring(&mut s.yaw, s.tyaw, dt, HEAD);
    step_spring(&mut s.pitch, s.tpitch, dt, HEAD);
    step_spring(&mut s.body, s.tyaw * BODY_SHARE, dt, BODY);
}

pub fn look_settled(s: &Look) -> bool {
    [
        (s.yaw, s.tyaw),
        (s.pitch, s.tpitch),
        (s.body, s.tyaw * BODY_SHARE),
    ]
    .iter()
    .all(|(v, to)| (v.x - to).abs() < REST && v.v.abs() < REST)
}

// ---- gestures.js --------------------------------------------------------------------------------------------------

pub const WAVE_MS: f64 = 1600.0;
/// 0 at the ends of the wave, 1 in the middle: the arm goes up, swings, comes down.
pub fn wave_envelope(t: f64) -> f64 {
    (t.min(1.0 - t) * 5.0).min(1.0)
}

/// What a press and release on the figure mean: a clean click (under 6 px, under 320 ms) waits 240 ms for a second one.
pub const CLICK_PX: f64 = 6.0;
pub const CLICK_MS: f64 = 320.0;
pub const DOUBLE_MS: f64 = 240.0;
pub fn is_clean_click(dx: f64, dy: f64, held_ms: f64) -> bool {
    dx.hypot(dy) < CLICK_PX && held_ms < CLICK_MS
}

pub fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

// ---- look.js ------------------------------------------------------------------------------------------------------

pub const MAX_YAW: f64 = 1.22; // about 70 degrees
pub const MAX_PITCH: f64 = 0.61; // about 35 degrees
pub const BODY_SHARE: f64 = 0.32; // how much of the turn the body takes
const REST: f64 = 0.002;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_follows_the_cursor_with_a_soft_edge() {
        let rect = (400.0, 200.0, 200.0, 400.0);
        let (y0, p0) = look_target(500.0, 280.0, rect, (1100.0, 800.0));
        assert!(
            y0.abs() < 1e-9 && p0.abs() < 1e-9,
            "cursor on the eyes: no turn"
        );
        let (y, _) = look_target(1100.0, 280.0, rect, (1100.0, 800.0));
        assert!((y - MAX_YAW).abs() < 1e-9, "the far edge is a full turn");
        let (yl, _) = look_target(-50.0, 280.0, rect, (1100.0, 800.0));
        assert!(yl < 0.0);
        let mut s = Look {
            tyaw: 0.8,
            ..Look::default()
        };
        for _ in 0..240 {
            step_look(&mut s, 1.0 / 60.0);
        }
        assert!(
            look_settled(&s)
                && (s.yaw.x - 0.8).abs() < 0.01
                && (s.body.x - 0.8 * BODY_SHARE).abs() < 0.01
        );
    }

    #[test]
    fn gestures() {
        assert!(
            is_clean_click(2.0, 2.0, 100.0)
                && !is_clean_click(10.0, 0.0, 100.0)
                && !is_clean_click(1.0, 1.0, 400.0)
        );
        assert_eq!(wave_envelope(0.0), 0.0);
        assert_eq!(wave_envelope(0.5), 1.0);
        assert!(wave_envelope(0.1) < 1.0 && (wave_envelope(0.9) - wave_envelope(0.1)).abs() < 1e-9);
    }
}
