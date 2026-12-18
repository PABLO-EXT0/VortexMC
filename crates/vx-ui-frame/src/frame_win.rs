//! Windows implementation; calls run on Slint's UI thread.

use super::{toggled_maximized, Edge};
use slint::winit_030::{
    winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::{ResizeDirection, Window as NativeWindow},
    },
    WinitWindowAccessor,
};
use slint::Window;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE,
        },
        Gdi::ScreenToClient,
    },
    UI::{
        Controls::MARGINS,
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GetClientRect, GetWindowLongPtrW, IsZoomed, SetWindowLongPtrW, SetWindowPos,
            ShowWindow, GWL_STYLE, HTMAXBUTTON, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
            WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
        },
    },
};

const DWMWCP_DONOTROUND: u32 = 1;
const DWMWCP_ROUND: u32 = 2;
const SNAP_SUBCLASS_ID: usize = 1;
// Caption geometry in logical px. Mirrors caption-windows.slint: three 67 px buttons, 86 px high,
// flush with the window's right edge.
const BUTTON_WIDTH: f64 = 67.0;
const HEADER_HEIGHT: f64 = 86.0;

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

fn hwnd_of(native: &NativeWindow) -> Option<HWND> {
    match native.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

pub(super) fn setup(window: &Window) {
    window.with_winit_window(|native| {
        native.set_decorations(false);
        if let Some(hwnd) = hwnd_of(native) {
            // Snap Layouts: the maximise button answers WM_NCHITTEST with HTMAXBUTTON (see snap_subclass).
            unsafe { SetWindowSubclass(hwnd, Some(snap_subclass), SNAP_SUBCLASS_ID, 0) };
            apply_frame_style(hwnd, native.is_maximized());
        }
    });
}

/// Re-applies the frame after an OS-driven maximise or restore (Win+Up, Aero Snap, title-bar
/// double-click). Returns the maximised state so the UI can follow it.
pub(super) fn sync_state(window: &Window) -> bool {
    window
        .with_winit_window(|native| {
            let maximized = native.is_maximized();
            if let Some(hwnd) = hwnd_of(native) {
                apply_frame_style(hwnd, maximized);
            }
            maximized
        })
        .unwrap_or(false)
}

fn apply_frame_style(hwnd: HWND, maximized: bool) {
    // Keep the native sizing frame for Aero Snap while restored. A maximized window must have
    // neither a resize border nor rounded corners. Winit may restore styles of its own, so the
    // desired style is recomputed from the live bits every time instead of being cached.
    unsafe {
        let current = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let mut style = (current & !WS_CAPTION) | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU;
        if maximized {
            style &= !WS_THICKFRAME;
        } else {
            style |= WS_THICKFRAME;
        }
        if style != current {
            SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }

        let preference = if maximized {
            DWMWCP_DONOTROUND
        } else {
            DWMWCP_ROUND
        };
        // Windows 10 has no corner preference and DWM returns a failure code. That is ignored on
        // purpose: the window keeps square corners there.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&preference as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        // A one-pixel glass margin gives the frameless window its DWM shadow; none when maximised.
        let margin = if maximized { 0 } else { 1 };
        let margins = MARGINS {
            cxLeftWidth: margin,
            cxRightWidth: margin,
            cyTopHeight: margin,
            cyBottomHeight: margin,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// True when a point, relative to the client area's top-left in physical px, is over the caption's
/// maximise button. The button is the middle of the three caption buttons at the right edge.
fn maximize_hit(x: i32, y: i32, window_width: i32, scale: f64) -> bool {
    let x = x as f64 / scale;
    let y = y as f64 / scale;
    let width = window_width as f64 / scale;
    (0.0..HEADER_HEIGHT).contains(&y)
        && (width - 2.0 * BUTTON_WIDTH..width - BUTTON_WIDTH).contains(&x)
}

unsafe extern "system" fn snap_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            // Screen coordinates, signed 16-bit each, packed into lparam.
            let mut point = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            let mut client = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if ScreenToClient(hwnd, &mut point) != 0 && GetClientRect(hwnd, &mut client) != 0 {
                let scale = GetDpiForWindow(hwnd).max(96) as f64 / 96.0;
                if maximize_hit(point.x, point.y, client.right - client.left, scale) {
                    return HTMAXBUTTON as LRESULT;
                }
            }
        }
        // The system would draw and track a classic caption button that does not exist here.
        // Handle the click ourselves: toggle on release, swallow the press.
        WM_NCLBUTTONDOWN if wparam == HTMAXBUTTON as WPARAM => return 0,
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as WPARAM => {
            let command = if IsZoomed(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            };
            ShowWindow(hwnd, command);
            return 0;
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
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
        if let Some(hwnd) = hwnd_of(native) {
            apply_frame_style(hwnd, maximized);
        }
    });
}

pub(super) fn minimize(window: &Window) {
    window.set_minimized(true);
}

pub(super) fn close(window: &Window) {
    let _ = window.hide();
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

    #[test]
    fn maximize_hit_covers_only_the_maximize_button() {
        // 1920 px window at 100%: the maximise button spans x 1786..1853 and y 0..86.
        assert!(maximize_hit(1786, 0, 1920, 1.0));
        assert!(maximize_hit(1852, 85, 1920, 1.0));
        assert!(!maximize_hit(1785, 10, 1920, 1.0));
        assert!(!maximize_hit(1853, 10, 1920, 1.0));
        assert!(!maximize_hit(1800, 86, 1920, 1.0));
        assert!(!maximize_hit(1800, -1, 1920, 1.0));
        // 150% scaling: the same logical geometry in physical pixels.
        assert!(maximize_hit(2679, 0, 2880, 1.5));
        assert!(!maximize_hit(2678, 0, 2880, 1.5));
    }
}
