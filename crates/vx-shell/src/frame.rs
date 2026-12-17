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

#[cfg(any(windows, unix))]
pub fn minimize(window: &slint::Window) {
    platform::minimize(window)
}

#[cfg(any(windows, unix))]
pub fn close(window: &slint::Window) {
    platform::close(window)
}
