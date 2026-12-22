//! Panic hook (M8): every panic, on any thread, goes to the launcher log with a backtrace, and a
//! `crash-<stamp>.txt` is written to the logs folder. Release Windows builds have no stderr, so the file is the trace.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Installs the hook. The hook that was there before still runs, so the panic still reaches stderr.
pub fn install(logs_dir: &Path) {
    let dir = logs_dir.to_path_buf();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = format!("{info}\nthread: {name}\n\n{backtrace}");
        let text = vx_core::security::redact_text(&report, &[]);
        tracing::error!(target: "vortexmc", "panic on thread {name}: {info}");
        match write_crash_file(&dir, &text) {
            Ok(path) => {
                tracing::error!(target: "vortexmc", "crash report written to {}", path.display())
            }
            Err(e) => tracing::error!(target: "vortexmc", "could not write the crash report: {e}"),
        }
        previous(info);
    }));
}

/// Crash files kept in the logs folder; the oldest go first.
const KEEP_CRASH_FILES: usize = 20;

/// `crash-<unix millis>.txt` in `dir`; the folder is created if it is missing. Older crash files beyond
/// `KEEP_CRASH_FILES` are removed, so a panic loop cannot fill the disk.
fn write_crash_file(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let path = dir.join(format!("crash-{stamp}.txt"));
    std::fs::write(&path, text)?;
    prune(dir, KEEP_CRASH_FILES);
    Ok(path)
}

/// Removes the oldest `crash-<millis>.txt` files so that at most `keep` remain. Other files are left alone.
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut crashes: Vec<(u128, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.to_owned();
            let stamp = name
                .strip_prefix("crash-")?
                .strip_suffix(".txt")?
                .parse()
                .ok()?;
            Some((stamp, path))
        })
        .collect();
    crashes.sort();
    let excess = crashes.len().saturating_sub(keep);
    for (_, path) in crashes.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_file_lands_in_the_logs_folder() {
        let dir = std::env::temp_dir().join(format!("vx-crash-test-{}", std::process::id()));
        let path = write_crash_file(&dir, "boom").unwrap();
        assert!(path.starts_with(&dir));
        assert!(path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("crash-"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "boom");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_newest_crash_files_are_kept() {
        let dir = std::env::temp_dir().join(format!("vx-crash-prune-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for stamp in 1..=25u32 {
            std::fs::write(dir.join(format!("crash-{stamp}.txt")), "x").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "keep me").unwrap();
        prune(&dir, KEEP_CRASH_FILES);
        assert!(!dir.join("crash-5.txt").exists());
        assert!(dir.join("crash-6.txt").exists());
        assert!(dir.join("crash-25.txt").exists());
        assert!(dir.join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
