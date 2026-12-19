//! The Windows taskbar button's progress bar and error flash (`ITaskbarList3`). Other platforms show progress
//! elsewhere (Linux through the Unity launcher entry), so there this does nothing.

use vx_ui_slint::AppWindow;

/// Shows `state` (normal, indeterminate, paused, error or none) with `fraction` (0 to 1) on the window's taskbar button.
#[cfg(windows)]
pub fn show(window: &AppWindow, state: &str, fraction: f64) {
    use slint::winit_030::{
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
        WinitWindowAccessor,
    };
    use slint::ComponentHandle;
    let hwnd = window
        .window()
        .with_winit_window(|win| match win.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        })
        .flatten();
    if let Some(hwnd) = hwnd {
        set_state(hwnd, state, fraction);
    }
}

#[cfg(not(windows))]
pub fn show(_window: &AppWindow, _state: &str, _fraction: f64) {}

#[cfg(windows)]
fn set_state(hwnd: isize, state: &str, fraction: f64) {
    use windows::core::Result;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        ITaskbarList3, TaskbarList, TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL,
        TBPF_PAUSED,
    };
    // SAFETY: COM is initialised on this UI thread for the call and undone only if this call initialised it. The
    // taskbar list and the window handle are used here and nowhere else.
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let list: Result<ITaskbarList3> =
            CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER);
        if let Ok(list) = list {
            if list.HrInit().is_ok() {
                let hwnd = HWND(hwnd as *mut std::ffi::c_void);
                let flag = match state {
                    "normal" => TBPF_NORMAL,
                    "indeterminate" => TBPF_INDETERMINATE,
                    "paused" => TBPF_PAUSED,
                    "error" => TBPF_ERROR,
                    _ => TBPF_NOPROGRESS,
                };
                let _ = list.SetProgressState(hwnd, flag);
                if matches!(state, "normal" | "paused" | "error") {
                    let done = (fraction.clamp(0.0, 1.0) * 1000.0).round() as u64;
                    let _ = list.SetProgressValue(hwnd, done, 1000);
                }
            }
        }
        if initialised {
            CoUninitialize();
        }
    }
}
