//! Window position (L5): the saved spot is restored only when a monitor still holds the title-bar grab strip, and
//! the position is read back in logical pixels for saving.

use slint::winit_030::winit;

/// The strip of the window that must stay on a monitor, in logical pixels (the title bar's grab area).
const GRAB: (f64, f64) = (120.0, 48.0);

/// True when the grab strip at logical (x, y) lies fully inside one monitor. Each monitor is (x, y, width, height)
/// in logical pixels.
pub fn on_a_monitor(x: f64, y: f64, monitors: &[(f64, f64, f64, f64)]) -> bool {
    monitors.iter().any(|&(mx, my, mw, mh)| {
        mx <= x && x + GRAB.0 <= mx + mw && my <= y && y + GRAB.1 <= my + mh
    })
}

/// Moves the window to the saved logical spot when it is still on a monitor. Otherwise the OS places it.
pub fn restore(window: &winit::window::Window, saved: (i64, i64)) {
    let monitors: Vec<(f64, f64, f64, f64)> = window
        .available_monitors()
        .map(|m| {
            let scale = m.scale_factor();
            let at = m.position().to_logical::<f64>(scale);
            let size = m.size().to_logical::<f64>(scale);
            (at.x, at.y, size.width, size.height)
        })
        .collect();
    let (x, y) = (saved.0 as f64, saved.1 as f64);
    if on_a_monitor(x, y, &monitors) {
        window.set_outer_position(winit::dpi::LogicalPosition::new(x, y));
    }
}

/// The window's outer position in logical pixels; None where the platform does not report one (Wayland).
pub fn logical_position(window: &winit::window::Window) -> Option<(f64, f64)> {
    let scale = window.scale_factor();
    let at = window.outer_position().ok()?.to_logical::<f64>(scale);
    Some((at.x, at.y))
}

#[cfg(test)]
mod tests {
    use super::on_a_monitor;

    const ONE: [(f64, f64, f64, f64); 1] = [(0.0, 0.0, 1920.0, 1080.0)];

    #[test]
    fn a_spot_on_the_monitor_is_kept() {
        assert!(on_a_monitor(100.0, 100.0, &ONE));
    }

    #[test]
    fn a_spot_off_every_monitor_is_dropped() {
        assert!(!on_a_monitor(-500.0, 100.0, &ONE));
        assert!(
            !on_a_monitor(1850.0, 100.0, &ONE),
            "grab strip would hang off the right edge"
        );
        assert!(on_a_monitor(
            -1500.0,
            100.0,
            &[(-1920.0, 0.0, 1920.0, 1080.0), (0.0, 0.0, 1920.0, 1080.0)]
        ));
    }
}
