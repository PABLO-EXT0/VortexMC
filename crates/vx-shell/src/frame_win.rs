//! Windows implementation; calls run on Slint's UI thread.

use super::{toggled_maximized, Edge};
use slint::winit_030::{
    winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::ResizeDirection,
    },
    WinitWindowAccessor,
};
use slint::Window;
use windows_sys::Win32::{
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE},
    UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
        WS_SYSMENU, WS_THICKFRAME,
    },
};

const DWMWCP_DONOTROUND: u32 = 1;
const DWMWCP_ROUND: u32 = 2;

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
    window.with_winit_window(|native| {
        native.set_decorations(false);
        if let Ok(handle) = native.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                let hwnd = handle.hwnd.get() as _;
                apply_frame_style(hwnd, native.is_maximized());
            }
        }
    });
}

fn apply_frame_style(hwnd: windows_sys::Win32::Foundation::HWND, maximized: bool) {
    // Keep the native sizing frame for Aero Snap and DWM shadow while restored. A maximized
    // window must have neither a resize border nor rounded corners.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let mut style = (style & !WS_CAPTION as isize)
            | WS_MINIMIZEBOX as isize
            | WS_MAXIMIZEBOX as isize
            | WS_SYSMENU as isize;
        if maximized {
            style &= !(WS_THICKFRAME as isize);
        } else {
            style |= WS_THICKFRAME as isize;
        }
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );

        let preference = if maximized {
            DWMWCP_DONOTROUND
        } else {
            DWMWCP_ROUND
        };
        // Windows 10 does not support this corner attribute; DWM returns a failure code, which
        // is intentionally ignored so the native window continues to work with square corners.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&preference as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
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
    let maximized = toggled_maximized(window.is_maximized());
    window.set_maximized(maximized);
    window.with_winit_window(|native| {
        if let Ok(handle) = native.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                apply_frame_style(handle.hwnd.get() as _, maximized);
            }
        }
    });
}

pub(super) fn minimize(window: &Window) {
    window.set_minimized(true);
}

pub(super) fn close(window: &Window) {
    window.hide();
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
