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
// Where chrome/ctl.slint puts the maximise button, in design px from the window's top right corner. The design canvas
// is 1920x1080 and is fitted to the window.
const DESIGN: (f64, f64) = (1920.0, 1080.0);
const MAXIMIZE_FROM_RIGHT: std::ops::Range<f64> = 73.0..120.0;
const MAXIMIZE_FROM_TOP: std::ops::Range<f64> = 22.0..69.0;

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

/// True when a point, relative to the client area's top-left in physical px, is over the maximise button.
fn maximize_hit((x, y): (i32, i32), (width, height): (i32, i32)) -> bool {
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (w / DESIGN.0).min(h / DESIGN.1);
    scale > 0.0
        && MAXIMIZE_FROM_TOP.contains(&(f64::from(y) / scale))
        && MAXIMIZE_FROM_RIGHT.contains(&((w - f64::from(x)) / scale))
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
                let size = (client.right - client.left, client.bottom - client.top);
                if maximize_hit((point.x, point.y), size) {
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
        // On the design canvas the button spans x 1800..1847 and y 22..69.
        let canvas = (1920, 1080);
        assert!(maximize_hit((1801, 22), canvas));
        assert!(maximize_hit((1847, 68), canvas));
        assert!(!maximize_hit((1799, 40), canvas));
        assert!(!maximize_hit((1848, 40), canvas));
        assert!(!maximize_hit((1820, 20), canvas));
        // A window 1.5 times as large: everything is drawn 1.5 times as large.
        assert!(maximize_hit((2730, 60), (2880, 1620)));
        assert!(!maximize_hit((2690, 60), (2880, 1620)));
    }
}
