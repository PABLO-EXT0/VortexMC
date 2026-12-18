//! Small damped springs used by the CPU skin figure's idle pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub k: f64,
    pub c: f64,
    pub m: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub x: f64,
    pub v: f64,
}
/// Integrate a damped spring with bounded substeps.
pub fn step_spring(st: &mut SpringState, target: f64, dt: f64, s: Spring) {
    let mut left = dt.min(0.25);
    while left > 0.0 {
        let h = left.min(1.0 / 120.0);
        let a = (-s.k * (st.x - target) - s.c * st.v) / s.m;
        st.v += a * h;
        st.x += st.v * h;
        left -= h;
    }
}

// ---- figure pose timing (pure functions of time, so they can be unit-tested) --------------------------------------

use std::f64::consts::TAU;

/// One full breath (rise and fall) in milliseconds.
pub const BREATH_MS: f64 = 3200.0;
/// Peak torso lift of a breath, in output pixels.
pub const BREATH_PX: f64 = 1.0;
/// Arm and leg swing while the figure idles: slow and small.
pub const IDLE_SWING: f64 = 0.09;
/// Phase rate of the idle swing (radians per ms): one swing about every 5.6 s.
pub const IDLE_RATE: f64 = 0.0011;
/// Arm and leg swing of the walk cycle, shown while the pointer is over the figure.
pub const WALK_SWING: f64 = 0.5;
/// Phase rate of the walk cycle (radians per ms): one stride about every 2 s.
pub const WALK_RATE: f64 = 0.0032;
/// Two full waves of the raised arm across the whole wave gesture.
pub const WAVES: f64 = 2.0;
/// Peak wag of the raised arm, in radians.
pub const WAG: f64 = 0.22;
/// How long the old picture takes to fade into a new skin, in milliseconds.
pub const FADE_MS: f64 = 300.0;

/// The breath as a value in -1..1 at `now` (ms): 0 at the start, +1 at the top of the breath.
pub fn breath(now: f64) -> f64 {
    (now * TAU / BREATH_MS).sin()
}

/// Lift of the torso in output pixels at `now` (ms), + = down: rises and falls by `BREATH_PX`.
pub fn breath_px(now: f64) -> f64 {
    -breath(now) * BREATH_PX
}

/// Swing amplitude (radians) for a walk share `walk` in 0..=1 (0 = idle, 1 = walking).
pub fn swing_amp(walk: f64) -> f64 {
    IDLE_SWING + (WALK_SWING - IDLE_SWING) * walk.clamp(0.0, 1.0)
}

/// Phase rate (radians per ms) for a walk share `walk` in 0..=1.
pub fn swing_rate(walk: f64) -> f64 {
    IDLE_RATE + (WALK_RATE - IDLE_RATE) * walk.clamp(0.0, 1.0)
}

/// The wag of the raised arm at `t` (0..1 across the wave): two full waves, no drift.
pub fn wave_swing(t: f64) -> f64 {
    (t * TAU * WAVES).sin() * WAG
}

/// Smoothstep from 0 to 1 over `t` in 0..=1 (clamped): the share of the new picture in a crossfade.
pub fn crossfade(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod pose_timing {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn breath_rises_and_falls_once_per_period() {
        assert!(near(breath(0.0), 0.0));
        assert!(near(breath(BREATH_MS / 4.0), 1.0));
        assert!(near(breath(BREATH_MS / 2.0), 0.0));
        assert!(near(breath(3.0 * BREATH_MS / 4.0), -1.0));
        assert!(near(breath(BREATH_MS), 0.0));
        // one pixel at most, and down (positive) when the breath is at its low point
        assert!(near(breath_px(3.0 * BREATH_MS / 4.0), BREATH_PX));
        assert!(breath_px(BREATH_MS / 4.0) < 0.0);
    }

    #[test]
    fn idle_swing_is_slow_and_small_and_walking_is_full() {
        assert!(swing_amp(0.0) < 0.1 && swing_amp(0.0) > 0.0);
        assert!(near(swing_amp(1.0), WALK_SWING));
        assert!(near(swing_amp(2.0), WALK_SWING), "the share is clamped");
        assert!(swing_rate(0.0) < swing_rate(1.0));
        assert!(near(swing_rate(1.0), WALK_RATE));
    }

    #[test]
    fn the_wave_wags_two_full_times_then_returns_to_rest() {
        // sin(2 * 2 * pi * t): peaks at 1/8 and 5/8, troughs at 3/8 and 7/8, zero at the ends and at 1/4, 1/2, 3/4
        assert!(near(wave_swing(0.0), 0.0));
        assert!(near(wave_swing(0.125), WAG));
        assert!(near(wave_swing(0.25), 0.0));
        assert!(near(wave_swing(0.375), -WAG));
        assert!(near(wave_swing(0.5), 0.0));
        assert!(near(wave_swing(0.625), WAG));
        assert!(near(wave_swing(0.75), 0.0));
        assert!(near(wave_swing(0.875), -WAG));
        assert!(near(wave_swing(1.0), 0.0));
        let crossings = (1..400)
            .map(|i| wave_swing(i as f64 / 400.0))
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|w| w[0].signum() != w[1].signum() && w[0] != 0.0)
            .count();
        assert_eq!(
            crossings, 3,
            "two full waves: three zero crossings inside one gesture"
        );
    }

    #[test]
    fn the_crossfade_starts_and_ends_on_the_pictures() {
        assert!(near(crossfade(0.0), 0.0));
        assert!(near(crossfade(1.0), 1.0));
        assert!(near(crossfade(0.5), 0.5));
        assert!(near(crossfade(-1.0), 0.0) && near(crossfade(3.0), 1.0));
        const _: () = assert!(FADE_MS <= 320.0, "no animation longer than ~320 ms");
    }
}
