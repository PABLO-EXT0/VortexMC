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

/// `crash-<unix millis>.txt` in `dir`; the folder is created if it is missing.
fn write_crash_file(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let path = dir.join(format!("crash-{stamp}.txt"));
    std::fs::write(&path, text)?;
    Ok(path)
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
}
