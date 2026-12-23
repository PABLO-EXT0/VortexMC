//! Windows implementation; calls run on Slint's UI thread.

use super::{fit_in_area, toggled_maximized, Edge};
use slint::winit_030::{
    winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::{ResizeDirection, Window as NativeWindow},
    },
    WinitWindowAccessor,
};
use slint::Window;
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::{
        Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE,
        },
        Gdi::{
            GetMonitorInfoW, InvalidateRect, MonitorFromWindow, MONITORINFO,
            MONITOR_DEFAULTTONEAREST,
        },
    },
    UI::{
        Controls::MARGINS,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GetWindowLongPtrW, GetWindowPlacement, SetWindowLongPtrW, SetWindowPlacement,
            GWL_STYLE, WINDOWPLACEMENT, WM_NCACTIVATE, WM_NCPAINT, WM_SETICON, WM_SETTEXT,
            WS_VISIBLE,
        },
    },
};

const DWMWCP_DONOTROUND: u32 = 1;
const DWMWCP_ROUND: u32 = 2;
const FRAME_SUBCLASS_ID: usize = 1;
// Undocumented theme messages that paint the classic caption and frame. The client area covers the whole window, so
// there is nothing for them to paint.
const WM_NCUAHDRAWCAPTION: u32 = 0x00AE;
const WM_NCUAHDRAWFRAME: u32 = 0x00AF;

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

thread_local! {
    /// The (hwnd, maximised) pair the frame look was last applied for. Calls all run on the UI thread.
    static APPLIED: Cell<Option<(isize, bool)>> = const { Cell::new(None) };
}

fn hwnd_of(native: &NativeWindow) -> Option<HWND> {
    match native.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

/// Sets the frame look and the window subclass. The window usually does not exist yet at setup, because Slint
/// creates the winit window when the UI is shown, so this often does nothing. `sync_state`, called on a timer, does
/// the install.
pub(super) fn setup(window: &Window) {
    window.with_winit_window(|native| {
        native.set_decorations(false);
        apply_frame(native, native.is_maximized());
    });
}

/// Re-applies the frame look after an OS-driven maximise or restore (Win+Up, Aero Snap, title-bar
/// double-click). Returns the maximised state so the UI can follow it. This is also where the subclass is installed
/// once the window exists.
pub(super) fn sync_state(window: &Window) -> bool {
    window
        .with_winit_window(|native| {
            let maximized = native.is_maximized();
            apply_frame(native, maximized);
            maximized
        })
        .unwrap_or(false)
}

/// Sets the frame look on the window: the subclass, the corner preference and the DWM shadow margin.
///
/// If the window is not the one last applied to (first time, or Slint recreated it), the subclass is installed and
/// the client area is invalidated, so anything Windows painted over it before is redrawn. The corner preference and
/// margins are set again only when the (hwnd, maximised) pair changes.
///
/// The window styles are never edited here: no WS_CAPTION, WS_THICKFRAME or other caption or sizing style. They
/// belong to winit, which sets them when it creates the window. Toggling WS_CAPTION or WS_THICKFRAME by hand turns off
/// DWM's frame rendering, so Windows paints an old-style title bar over the client area, and changing styles
/// mid-maximise disturbs the maximise transition. winit already makes the client area of an undecorated window cover
/// the whole window (WM_NCCALCSIZE). The one bit that is changed is WS_VISIBLE, and only inside `without_painting`,
/// for the length of one DefSubclassProc call; it is restored before that returns.
fn apply_frame(native: &NativeWindow, maximized: bool) {
    let Some(hwnd) = hwnd_of(native) else {
        return;
    };
    let key = hwnd as isize;
    let previous = APPLIED.with(Cell::get);
    if previous.map(|(stored, _)| stored) != Some(key) {
        unsafe {
            SetWindowSubclass(hwnd, Some(frame_subclass), FRAME_SUBCLASS_ID, 0);
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
    if previous != Some((key, maximized)) {
        set_frame_look(hwnd, maximized);
    }
    APPLIED.with(|applied| applied.set(Some((key, maximized))));
}

fn set_frame_look(hwnd: HWND, maximized: bool) {
    unsafe {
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

        // A one-pixel glass margin at the bottom gives the frameless window its DWM shadow. Only the bottom: a top
        // margin would let DWM draw a caption. It stays when maximised too: with no margin at all, Windows painted the
        // classic caption over the launcher. The app's own opaque pixels cover the line.
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

/// Moves the restored position of the window into the work area of its monitor, shrunk to `share` of it. Returns
/// early on any failed call.
pub(super) fn keep_in_work_area(window: &Window, share: f64) {
    window.with_winit_window(|native| {
        if let Some(hwnd) = hwnd_of(native) {
            fit_restored_position(hwnd, share);
        }
    });
}

fn fit_restored_position(hwnd: HWND, share: f64) -> Option<()> {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) == 0 {
            return None;
        }

        // rcNormalPosition is in workspace coordinates: screen coordinates minus the offset of the work area from
        // the monitor. The work area is converted the same way before fitting.
        let offset_x = info.rcWork.left - info.rcMonitor.left;
        let offset_y = info.rcWork.top - info.rcMonitor.top;
        let work = info.rcWork;
        let area = (
            work.left - offset_x,
            work.top - offset_y,
            work.right - offset_x,
            work.bottom - offset_y,
        );
        let normal = placement.rcNormalPosition;
        let rect = (normal.left, normal.top, normal.right, normal.bottom);
        let fitted = fit_in_area(rect, area, share);
        if fitted != rect {
            placement.rcNormalPosition = RECT {
                left: fitted.0,
                top: fitted.1,
                right: fitted.2,
                bottom: fitted.3,
            };
            if SetWindowPlacement(hwnd, &placement) == 0 {
                return None;
            }
        }
        Some(())
    }
}

/// Runs `call`, a DefSubclassProc call, with WS_VISIBLE cleared, so that DefWindowProc does not paint the classic
/// caption. Windows paints it for WM_NCACTIVATE, WM_SETTEXT and WM_SETICON while the window is visible, and the
/// caption it paints lands on the top of the launcher. WS_VISIBLE is set again only if it was set before, and the
/// style is read again afterwards, so a value changed by the call is not written back stale.
unsafe fn without_painting(hwnd: HWND, call: impl FnOnce() -> LRESULT) -> LRESULT {
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    let was_visible = style & (WS_VISIBLE as isize) != 0;
    if was_visible {
        SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_VISIBLE as isize));
    }
    let result = call();
    if was_visible {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_VISIBLE as isize);
    }
    result
}

unsafe extern "system" fn frame_subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        // The client area covers the whole window, so there is nothing outside it to paint.
        WM_NCPAINT => return 0,
        // These theme messages paint the classic caption and frame, which do not exist here.
        WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => return 0,
        // lparam -1: DefWindowProc must not repaint the caption. winit still sees the message, for focus.
        WM_NCACTIVATE => {
            return without_painting(hwnd, || DefSubclassProc(hwnd, msg, wparam, -1));
        }
        // DefWindowProc paints the caption for these too, so they run without painting as well.
        WM_SETTEXT | WM_SETICON => {
            return without_painting(hwnd, || DefSubclassProc(hwnd, msg, wparam, lparam));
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
    window.with_winit_window(|native| apply_frame(native, maximized));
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
}
