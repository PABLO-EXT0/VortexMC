//! File helpers (core/fsutil.py): atomic writes, JSON with a last-good copy, contained paths.

use crate::error::{VxError, VxResult};
use crate::pyjson;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const BACKUP: &str = ".bak";
const REPLACE_TRIES: u32 = 5;

/// `path.with_name(path.name + suffix)`
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Python's `str(OSError)`: `[Errno 13] Permission denied: '/path'`.
pub fn os_error(e: &std::io::Error, path: &Path) -> String {
    match e.raw_os_error() {
        Some(code) => {
            let text = e.to_string();
            let strerror = text.split(" (os error").next().unwrap_or(&text);
            format!("[Errno {code}] {strerror}: '{}'", path.display())
        }
        None => e.to_string(),
    }
}

fn temp(path: &Path) -> PathBuf {
    with_suffix(
        path,
        &format!(".{}.tmp", &uuid::Uuid::new_v4().simple().to_string()[..8]),
    )
}

/// rename, waiting out the moment an antivirus or indexer holds a new file open on Windows.
pub fn replace_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match std::fs::rename(src, dst) {
            Err(e)
                if e.kind() == std::io::ErrorKind::PermissionDenied
                    && cfg!(windows)
                    && attempt < REPLACE_TRIES - 1 =>
            {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(100 * u64::from(attempt)));
            }
            other => return other,
        }
    }
}

fn commit(path: &Path, tmp: &Path, data: &[u8], mode: u32) -> std::io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let mut f = opts.open(tmp)?;
    f.write_all(data)?;
    f.flush()?;
    f.sync_all()?;
    drop(f);
    replace_file(tmp, path)?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = sync_dir(dir); // the swap is done; a filesystem that refuses a directory fsync is not an error
    }
    Ok(())
}

/// Push a directory's entries (a rename in it) to disk. Unix only: Windows has no directory fsync.
pub fn sync_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(dir)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Ok(())
    }
}

/// Write, push to disk, then swap in one step: a crash leaves the old file or the new one, never half of either.
pub fn write_bytes_mode(path: &Path, data: &[u8], mode: u32) -> VxResult<()> {
    let tmp = temp(path);
    let result = path
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| commit(path, &tmp, data, mode));
    result.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        VxError::fs(format!("Could not save {name}: {}", os_error(&e, &tmp)))
    })
}

pub fn write_bytes(path: &Path, data: &[u8]) -> VxResult<()> {
    write_bytes_mode(path, data, 0o666)
}

/// Only the current user can read it, from the first byte (POSIX modes).
pub fn write_private(path: &Path, data: &[u8]) -> VxResult<()> {
    write_bytes_mode(path, data, 0o600)
}

/// Atomic `json.dumps(data, indent=2)`. With `backup`, the file being replaced is kept as `<name>.bak`.
pub fn write_json(path: &Path, data: &Value, backup: bool) -> VxResult<()> {
    if backup && read_json(path).is_some() {
        if let Err(e) = std::fs::copy(path, with_suffix(path, BACKUP)) {
            tracing::warn!("Could not keep a backup of {}: {e}", path.display());
        }
    }
    write_bytes(path, pyjson::dumps_indent2(data).as_bytes())
}

/// Parsed JSON, or None if the file is missing or unreadable.
pub fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Like read_json, but a damaged or missing file falls back to its .bak copy, which is then put back in place.
pub fn read_json_backup(path: &Path) -> Option<Value> {
    if let Some(v) = read_json(path) {
        return Some(v);
    }
    let saved = read_json(&with_suffix(path, BACKUP))?;
    tracing::warn!(
        "{} was unreadable; restored the last good copy",
        path.display()
    );
    if let Err(e) = write_json(path, &saved, false) {
        tracing::warn!("Could not put {} back: {}", path.display(), e.message);
    }
    Some(saved)
}

/// Join a path taken from downloaded metadata, refusing anything that escapes root, also through a link.
pub fn inside(root: &Path, relative: &str) -> VxResult<PathBuf> {
    let rel = relative.replace('\\', "/");
    let parts: Vec<&str> = rel.split('/').collect();
    let unsafe_ = || VxError::validation(format!("Unsafe path in metadata: {relative}"));
    if rel.is_empty() || rel.starts_with('/') || parts.contains(&"..") || parts[0].contains(':') {
        return Err(unsafe_());
    }
    let path = parts
        .iter()
        .filter(|p| !p.is_empty() && **p != ".")
        .fold(root.to_path_buf(), |p, part| p.join(part));
    if !crate::security::is_inside(&path, root) {
        return Err(unsafe_());
    }
    Ok(path)
}

/// Free and total bytes of the disk holding `path`. A folder that does not exist yet reports the disk it
/// would be created on (the nearest existing ancestor). None where the platform call fails.
pub fn disk_usage(path: &Path) -> Option<(u64, u64)> {
    let probe = path
        .ancestors()
        .find(|p| !p.as_os_str().is_empty() && p.exists())?;
    platform_usage(probe)
}

/// Bytes this user may still write to the disk holding `path` (see [`disk_usage`]).
pub fn free_bytes(path: &Path) -> Option<u64> {
    disk_usage(path).map(|(free, _)| free)
}

#[cfg(unix)]
fn platform_usage(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let fr = s.f_frsize as u64;
    Some((
        (s.f_bavail as u64).saturating_mul(fr),
        (s.f_blocks as u64).saturating_mul(fr),
    ))
}

#[cfg(windows)]
fn platform_usage(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: `wide` is NUL-terminated and both out-pointers are valid for the call; the total-free
    // pointer is optional and passed as null.
    let ok =
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0).then_some((free, total))
}

#[cfg(not(any(unix, windows)))]
fn platform_usage(_path: &Path) -> Option<(u64, u64)> {
    None
}

#[cfg(test)]
mod disk_tests {
    use super::*;

    #[test]
    fn missing_folder_reports_its_nearest_existing_disk() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("not").join("yet").join("made");
        // Other tests write to the same disk in parallel, so free space can move between calls.
        // The total is fixed; free space only needs to agree within a tolerance.
        const FREE_TOLERANCE: u64 = 256 * 1024 * 1024;
        let here = disk_usage(dir.path()).expect("existing folder has a disk");
        let there = disk_usage(&deep).expect("missing folder resolves to its nearest disk");
        assert_eq!(
            there.1, here.1,
            "both paths should report the same disk total"
        );
        assert!(
            there.0.abs_diff(here.0) <= FREE_TOLERANCE,
            "free space {} vs {} differs by more than the tolerance",
            there.0,
            here.0
        );
        let free = free_bytes(&deep).expect("missing folder resolves to its nearest disk");
        assert!(
            free.abs_diff(here.0) <= FREE_TOLERANCE,
            "free_bytes {} vs {} differs by more than the tolerance",
            free,
            here.0
        );
        assert!(here.1 >= here.0);
    }
}
