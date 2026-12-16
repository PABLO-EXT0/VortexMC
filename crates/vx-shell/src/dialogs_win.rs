//! Native Windows Common Item Dialog for file, folder, and save picks.
use super::{parse_type, Kind};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use vx_core::{VxError, VxResult};
use windows::core::{HRESULT, PCWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

struct Apartment;

impl Apartment {
    fn new() -> windows::core::Result<Self> {
        // SAFETY: initializes this thread. The guard calls CoUninitialize exactly once on success,
        // after any dialogs created on this apartment have been released.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        }
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matches a successful CoInitializeEx on the same thread.
        unsafe { CoUninitialize() };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn filters(types: &[&str]) -> Vec<(Vec<u16>, Vec<u16>)> {
    types
        .iter()
        .filter_map(|t| {
            let (label, patterns) = parse_type(t);
            (!patterns.is_empty()).then(|| (wide(&label), wide(&patterns.join(";"))))
        })
        .collect()
}

fn new_dialog(kind: Kind<'_>, _apartment: &Apartment) -> windows::core::Result<IFileDialog> {
    let save = matches!(kind, Kind::Save(..));
    let clsid = if save {
        &FileSaveDialog
    } else {
        &FileOpenDialog
    };
    // SAFETY: the calling thread has an STA; these documented CLSIDs implement IFileDialog.
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(clsid, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
        match kind {
            Kind::Folder => options |= FOS_PICKFOLDERS | FOS_PATHMUSTEXIST,
            Kind::OpenFile(_) => options |= FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST,
            Kind::Save(..) => options |= FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST,
        }
        dialog.SetOptions(options)?;
        let save_type;
        let types = match kind {
            Kind::OpenFile(types) => types,
            Kind::Folder => &[],
            Kind::Save(_, label) => {
                save_type = [label];
                &save_type
            }
        };
        let filters = filters(types);
        let specs: Vec<_> = filters
            .iter()
            .map(|(label, pattern)| COMDLG_FILTERSPEC {
                pszName: PCWSTR(label.as_ptr()),
                pszSpec: PCWSTR(pattern.as_ptr()),
            })
            .collect();
        if !specs.is_empty() {
            // SetFileTypes copies the strings; their buffers remain valid through the call.
            dialog.SetFileTypes(&specs)?;
        }
        if let Kind::Save(name, _) = kind {
            dialog.SetFileName(PCWSTR(wide(name).as_ptr()))?;
        }
        Ok(dialog)
    }
}

fn cancelled(code: HRESULT) -> bool {
    code == HRESULT::from_win32(ERROR_CANCELLED.0)
}

fn foreground_owner() -> Option<HWND> {
    // SAFETY: the foreground HWND and process id are read-only. Never make another program modal.
    unsafe {
        let hwnd = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        (pid == std::process::id()).then_some(hwnd)
    }
}

fn choose_sta(kind: Kind<'_>) -> windows::core::Result<Option<PathBuf>> {
    let apartment = Apartment::new()?;
    let dialog = new_dialog(kind, &apartment)?;
    // SAFETY: the dialog is live on this apartment. SIGDN_FILESYSPATH returns a NUL-terminated
    // COM allocation; copy its UTF-16 (including non-ASCII names) before freeing it.
    unsafe {
        match dialog.Show(foreground_owner()) {
            Ok(()) => {}
            Err(e) if cancelled(e.code()) => return Ok(None),
            Err(e) => return Err(e),
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let result = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.0.cast()));
        Ok(Some(result))
    }
}

pub(super) fn choose(kind: Kind<'_>) -> VxResult<Option<PathBuf>> {
    // The bridge may run on a COM MTA or a worker reused by other code. Keep dialog ownership and
    // initialization on a fresh STA thread and keep the Slint UI thread free to pump messages.
    let unavailable = |e: &dyn std::fmt::Display| {
        VxError::validation(format!("Choosing a file is not available here. ({e})"))
    };
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("vx-file-dialog".into())
            .spawn_scoped(scope, move || choose_sta(kind))
            .map_err(|e| unavailable(&e))?
            .join()
            .map_err(|_| unavailable(&"Windows file dialog did not finish"))?
            .map_err(|e| unavailable(&e))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::E_FAIL;

    #[test]
    fn native_common_dialog_configures_each_kind_without_showing_a_window() {
        let apartment = Apartment::new().unwrap();
        for (kind, flag) in [
            (Kind::OpenFile(&["Images (*.png;*.jpg)"]), FOS_FILEMUSTEXIST),
            (
                Kind::OpenFile(&["Minecraft skin (*.png)"]),
                FOS_FILEMUSTEXIST,
            ),
            (Kind::Folder, FOS_PICKFOLDERS),
            (Kind::Save("a'b.zip", "Zip (*.zip)"), FOS_OVERWRITEPROMPT),
        ] {
            let dialog = new_dialog(kind, &apartment).unwrap();
            let options = unsafe { dialog.GetOptions() }.unwrap();
            assert!(options.contains(flag | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR));
        }
    }

    #[test]
    fn multiple_extensions_and_cancel_stay_distinct_from_errors() {
        assert_eq!(
            filters(&["Images (*.png;*.jpg)", "All files (*.*)"]),
            [
                (wide("Images"), wide("*.png;*.jpg")),
                (wide("All files"), wide("*.*"))
            ],
        );
        assert!(cancelled(HRESULT::from_win32(1223)));
        assert!(!cancelled(E_FAIL));
    }

    #[test]
    #[ignore = "interactive Windows smoke test: dismiss the PNG picker without choosing a file"]
    fn native_player_skin_picker_smoke_test() {
        assert_eq!(
            choose(Kind::OpenFile(&["Minecraft skin (*.png)"])).unwrap(),
            None
        );
    }
}
