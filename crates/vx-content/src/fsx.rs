//! Small file-tree helpers shared by trash, backups and world copy (trash.py: tree_size, remove_tree, _move).

use std::fs;
use std::path::Path;
use vx_core::{VxError, VxResult};

pub const SIZE_STOP: u64 = 1 << 50;

/// Bytes in a file or folder. Links are not followed. Stops counting once `stop_after` is passed.
pub fn tree_size(path: &Path, stop_after: u64) -> u64 {
    let md = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if !md.is_dir() {
        return md.len();
    }
    let (mut total, mut stack) = (0u64, vec![path.to_path_buf()]);
    while let Some(dir) = stack.pop() {
        if let Ok(rd) = fs::read_dir(&dir) {
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    stack.push(e.path());
                } else if let Ok(m) = e.metadata() {
                    total += m.len();
                }
            }
        }
        if total > stop_after {
            return total;
        }
    }
    total
}

fn make_writable(path: &Path) {
    if let Ok(md) = fs::symlink_metadata(path) {
        let mut p = md.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        let _ = fs::set_permissions(path, p);
        #[cfg(unix)]
        if md.is_dir() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
        }
    }
    if let Ok(rd) = fs::read_dir(path) {
        for e in rd.flatten() {
            if e.file_type().map(|t| !t.is_symlink()).unwrap_or(false) {
                make_writable(&e.path());
            }
        }
    }
}

/// Delete a file or folder for good, clearing read-only flags when needed.
pub fn remove_tree(path: &Path) -> VxResult<()> {
    let md = fs::symlink_metadata(path);
    match md {
        Ok(m) if m.is_dir() => {
            if fs::remove_dir_all(path).is_err() {
                make_writable(path);
                let _ = fs::remove_dir_all(path);
            }
        }
        Ok(_) => {
            let _ = fs::remove_file(path);
        }
        Err(_) => {}
    }
    if fs::symlink_metadata(path).is_ok() {
        return Err(VxError::fs(format!(
            "Could not remove {}",
            path.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default()
        )));
    }
    Ok(())
}

pub fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    let md = fs::symlink_metadata(src)?;
    if md.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(src, dst).map(|_| ())
    }
}

/// `os.replace`, then copy-and-delete across disks.
pub fn mv(src: &Path, dst: &Path) -> std::io::Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_tree(src, dst)?;
    if fs::symlink_metadata(src)?.is_dir() {
        fs::remove_dir_all(src)
    } else {
        fs::remove_file(src)
    }
}
