//! Unix implementation using Slint's pinned winit backend.

use super::{toggled_maximized, Edge};
use slint::winit_030::{winit::window::ResizeDirection, WinitWindowAccessor};
use slint::Window;

fn resize_direction(edge: Edge) -> ResizeDirection {
    match edge {
        Edge::North => ResizeDirection::North,
        Edge::South => ResizeDirection::South,
        Edge::East => ResizeDirection::East,
        Edge::West => ResizeDirection::West,
        Edge::NorthEast => ResizeDirection::NorthEast,
        Edge::NorthWest => ResizeDirection::NorthWest,
        Edge::SouthEast => ResizeDirection::SouthEast,
        Edge::SouthWest => ResizeDirection::SouthWest,
    }
}

pub(super) fn setup(window: &Window) {
    window.with_winit_window(|native| native.set_decorations(false));
}

pub(super) fn start_drag(window: &Window) {
    window.with_winit_window(|native| {
        let _ = native.drag_window();
    });
}

pub(super) fn start_resize(window: &Window, edge: Edge) {
    window.with_winit_window(|native| {
        let _ = native.drag_resize_window(resize_direction(edge));
    });
}

pub(super) fn toggle_maximize(window: &Window) {
    window.set_maximized(toggled_maximized(window.is_maximized()));
}

/// Nothing to do on Unix: the compositor places windows, so they never open over the taskbar.
pub(super) fn keep_in_work_area(_window: &Window, _share: f64) {}

pub(super) fn minimize(window: &Window) {
    window.set_minimized(true);
}

pub(super) fn close(window: &Window) {
    let _ = window.hide();
}

/// Reports the maximised state. Nothing to re-apply on Unix: the compositor owns the frame.
pub(super) fn sync_state(window: &Window) -> bool {
    window
        .with_winit_window(|native| native.is_maximized())
        .unwrap_or_else(|| window.is_maximized())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_resize_edges() {
        assert_eq!(resize_direction(Edge::North), ResizeDirection::North);
        assert_eq!(resize_direction(Edge::South), ResizeDirection::South);
        assert_eq!(resize_direction(Edge::East), ResizeDirection::East);
        assert_eq!(resize_direction(Edge::West), ResizeDirection::West);
        assert_eq!(
            resize_direction(Edge::NorthEast),
            ResizeDirection::NorthEast
        );
        assert_eq!(
            resize_direction(Edge::NorthWest),
            ResizeDirection::NorthWest
        );
        assert_eq!(
            resize_direction(Edge::SouthEast),
            ResizeDirection::SouthEast
        );
        assert_eq!(
            resize_direction(Edge::SouthWest),
            ResizeDirection::SouthWest
        );
    }
}
