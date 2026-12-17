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

/// Call from the window's resize handler. Re-applies the frame after an OS-driven maximise or
/// restore (Win+Up, Aero Snap, title-bar double-click) and returns the maximised state, so the
/// UI can update its maximise glyph and resize edges.
#[cfg(any(windows, unix))]
pub fn sync_state(window: &slint::Window) -> bool {
    platform::sync_state(window)
}

#[cfg(any(windows, unix))]
pub fn minimize(window: &slint::Window) {
    platform::minimize(window)
}

#[cfg(any(windows, unix))]
pub fn close(window: &slint::Window) {
    platform::close(window)
}
