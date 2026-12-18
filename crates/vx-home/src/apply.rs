//! Apply a verified update (update_apply.py). Called only with a file whose size, sha256 and signed manifest have all
//! been checked. Windows: run the per-user installer (never elevated). Linux AppImage: swap the running file atomically.
//! Anything else: leave the file in the updates folder and say so. Argument lists only, never a shell.

use crate::manifest::update_error;
use serde_json::{json, Value};
use std::path::Path;
use vx_core::VxResult;

pub const INSTALLER_ARGS: [&str; 4] = [
    "/SILENT",
    "/SUPPRESSMSGBOXES",
    "/CLOSEAPPLICATIONS",
    "/NORESTART",
];

/// What starts the Windows installer. A parameter so a test never runs one.
pub type Spawn<'a> = &'a dyn Fn(&Path, &[&str]) -> std::io::Result<()>;

pub fn apply(
    kind: &str,
    staged: &Path,
    appimage: Option<&str>,
    windows: bool,
    spawn: Spawn,
) -> VxResult<Value> {
    if kind == "installer" && windows {
        spawn(staged, &INSTALLER_ARGS)
            .map_err(|e| update_error(format!("Could not start the installer: {e}")))?;
        return Ok(json!({"result": "installer_started"}));
    }
    if kind == "appimage" {
        let target = Path::new(appimage.unwrap_or(""));
        let named = target
            .file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase().ends_with(".appimage"));
        let fresh = target.with_file_name(format!(
            "{}.update",
            target.file_name().unwrap_or_default().to_string_lossy()
        ));
        // `os.access(parent, W_OK)`: can a new file be made next to the app file?
        let writable = named && target.is_file() && {
            let ok = std::fs::File::create(&fresh).is_ok();
            let _ = std::fs::remove_file(&fresh);
            ok
        };
        if writable {
            let swap = || -> std::io::Result<()> {
                std::fs::copy(staged, &fresh)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&fresh, std::fs::Permissions::from_mode(0o755))?;
                }
                std::fs::File::open(&fresh)?.sync_all()?; // the new bytes and mode are on disk before the rename
                vx_core::fsutil::replace_file(&fresh, target)?;
                let dir = target
                    .parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let _ = vx_core::fsutil::sync_dir(dir); // best effort, as in write_bytes
                Ok(())
            };
            if let Err(e) = swap() {
                let _ = std::fs::remove_file(&fresh);
                return Err(update_error(format!("Could not replace the app file: {e}")));
            }
            return Ok(json!({"result": "replaced", "path": target.to_string_lossy()}));
        }
    }
    Ok(json!({"result": "downloaded", "path": staged.to_string_lossy()}))
}

/// The real spawn: detached, so the installer outlives this process.
pub fn spawn_installer(path: &Path, args: &[&str]) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(path);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    }
    cmd.spawn().map(|_| ())
}
