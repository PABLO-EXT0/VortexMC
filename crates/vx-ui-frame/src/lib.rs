//! Platform window-frame controls for the native Slint UI.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Edge {
    /// Convert the string values emitted by the Slint resize handles.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "north" => Some(Self::North),
            "south" => Some(Self::South),
            "east" => Some(Self::East),
            "west" => Some(Self::West),
            "north-east" => Some(Self::NorthEast),
            "north-west" => Some(Self::NorthWest),
            "south-east" => Some(Self::SouthEast),
            "south-west" => Some(Self::SouthWest),
            _ => None,
        }
    }
}

pub(crate) fn toggled_maximized(current: bool) -> bool {
    !current
}

/// Fits a rectangle inside an area. Both are (left, top, right, bottom). Width and height are each capped to the
/// area's size times `share`, then the rectangle is shifted, not resized, so that it lies inside the area.
#[cfg(any(windows, test))]
fn fit_in_area(
    rect: (i32, i32, i32, i32),
    area: (i32, i32, i32, i32),
    share: f64,
) -> (i32, i32, i32, i32) {
    let (left, top, right, bottom) = rect;
    let (area_left, area_top, area_right, area_bottom) = area;
    let max_width = (f64::from(area_right - area_left) * share) as i32;
    let max_height = (f64::from(area_bottom - area_top) * share) as i32;
    let width = (right - left).min(max_width);
    let height = (bottom - top).min(max_height);
    let x = left.clamp(area_left, (area_right - width).max(area_left));
    let y = top.clamp(area_top, (area_bottom - height).max(area_top));
    (x, y, x + width, y + height)
}

#[cfg(test)]
mod tests {
    use super::{toggled_maximized, Edge};

    #[test]
    fn maps_all_slint_resize_edge_names() {
        let cases = [
            ("north", Edge::North),
            ("south", Edge::South),
            ("east", Edge::East),
            ("west", Edge::West),
            ("north-east", Edge::NorthEast),
            ("north-west", Edge::NorthWest),
            ("south-east", Edge::SouthEast),
            ("south-west", Edge::SouthWest),
        ];
        for (name, edge) in cases {
            assert_eq!(Edge::from_name(name), Some(edge));
        }
        assert_eq!(Edge::from_name("center"), None);
    }

    #[test]
    fn toggles_maximized_state() {
        assert!(toggled_maximized(false));
        assert!(!toggled_maximized(true));
    }
}

#[cfg(windows)]
#[path = "frame_win.rs"]
mod platform;
#[cfg(unix)]
#[path = "frame_linux.rs"]
mod platform;

#[cfg(any(windows, unix))]
pub fn setup(window: &slint::Window) {
    platform::setup(window)
}

#[cfg(any(windows, unix))]
pub fn start_drag(window: &slint::Window) {
    platform::start_drag(window)
}

#[cfg(any(windows, unix))]
pub fn start_resize(window: &slint::Window, edge: Edge) {
    platform::start_resize(window, edge)
}

#[cfg(any(windows, unix))]
pub fn toggle_maximize(window: &slint::Window) {
    platform::toggle_maximize(window)
}

/// Call from the window's resize handler. Re-applies the frame look (corners and shadow margin)
/// after an OS-driven maximise or restore (Win+Up, Aero Snap, title-bar double-click) and returns
/// the maximised state, so the UI can update its maximise glyph and resize edges.
#[cfg(any(windows, unix))]
pub fn sync_state(window: &slint::Window) -> bool {
    platform::sync_state(window)
}

/// Keeps the restored window clear of the taskbar. The restored size is capped to `share` of the
/// work area of its monitor, and the window is moved, not resized, to lie inside that area. On
/// Unix this does nothing: the compositor places windows.
#[cfg(any(windows, unix))]
pub fn keep_in_work_area(window: &slint::Window, share: f64) {
    platform::keep_in_work_area(window, share)
}

#[cfg(any(windows, unix))]
pub fn minimize(window: &slint::Window) {
    platform::minimize(window)
}

#[cfg(any(windows, unix))]
pub fn close(window: &slint::Window) {
    platform::close(window)
}

#[cfg(test)]
mod fit_tests {
    use super::fit_in_area;

    #[test]
    fn caps_size_to_share_and_keeps_position() {
        assert_eq!(
            fit_in_area((64, 64, 1984, 1144), (0, 0, 1920, 1020), 0.92),
            (64, 64, 1830, 1002)
        );
    }

    #[test]
    fn leaves_a_window_inside_the_area_unchanged() {
        assert_eq!(
            fit_in_area((100, 100, 700, 500), (0, 0, 1920, 1020), 0.92),
            (100, 100, 700, 500)
        );
    }

    #[test]
    fn shifts_a_window_hanging_over_the_bottom_up_keeping_its_size() {
        assert_eq!(
            fit_in_area((100, 900, 500, 1080), (0, 0, 1920, 1020), 0.92),
            (100, 840, 500, 1020)
        );
    }

    #[test]
    fn respects_an_area_with_a_non_zero_origin() {
        // Taskbar at the left: the work area starts at x = 60.
        assert_eq!(
            fit_in_area((0, 100, 400, 500), (60, 0, 1920, 1080), 0.92),
            (60, 100, 460, 500)
        );
    }
}
