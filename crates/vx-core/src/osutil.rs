//! Small cross-platform helpers (core/osutil.py): open a folder or a web page, total RAM.

use crate::error::{VxError, VxResult};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const OPENER_WAIT: Duration = Duration::from_secs(3);

/// True inside the Flatpak sandbox, where updates, file dialogs and host build tools work differently.
pub fn in_flatpak() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists())
}

/// The environment for the player's own desktop programs: VortexMC's keys stay out, and an AppImage's bundled
/// library path is put back to the player's own value.
pub fn desktop_env() -> std::collections::HashMap<String, String> {
    let mut env = crate::proc::child_env();
    if std::env::var_os("APPIMAGE").is_some() {
        match env.remove("LD_LIBRARY_PATH_ORIG") {
            Some(orig) if !orig.is_empty() => {
                env.insert("LD_LIBRARY_PATH".into(), orig);
            }
            _ => {
                env.remove("LD_LIBRARY_PATH");
            }
        }
    }
    env
}

fn openers(path: &str) -> Vec<Vec<String>> {
    if cfg!(target_os = "macos") {
        return vec![vec!["open".into(), path.into()]];
    }
    let which = |name: &str| {
        std::env::var_os("PATH").and_then(|p| {
            std::env::split_paths(&p)
                .map(|d| d.join(name))
                .find(|f| f.is_file())
        })
    };
    [vec!["xdg-open", path], vec!["gio", "open", path]]
        .into_iter()
        .filter_map(|c| {
            which(c[0]).map(|exe| {
                std::iter::once(exe.to_string_lossy().into_owned())
                    .chain(c[1..].iter().map(|s| s.to_string()))
                    .collect()
            })
        })
        .collect()
}

/// True once the opener handed the folder over (exit 0) or is still running it.
fn run_opener(cmd: &[String]) -> std::io::Result<bool> {
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_clear()
        .envs(desktop_env());
    crate::proc::spawn_flags(&mut c);
    let mut child = c.spawn()?;
    let end = Instant::now() + OPENER_WAIT;
    while Instant::now() < end {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                tracing::warn!("{} exited with {:?}", cmd[0], status.code());
            }
            return Ok(status.success());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(true)
}

/// Open a folder or file in the OS file manager. Fails loudly (with the path) instead of silently doing nothing.
pub fn open_path(path: &Path) -> VxResult<()> {
    if !path.exists() {
        return Err(VxError::not_found(format!(
            "Folder does not exist: {}",
            path.display()
        )));
    }
    let shown = path.display().to_string();
    if cfg!(windows) {
        let mut c = Command::new("explorer");
        c.arg(path);
        crate::proc::spawn_flags(&mut c);
        return c.spawn().map(|_| ()).map_err(|e| {
            VxError::error(format!(
                "Could not open the folder automatically ({e}). Path: {shown}"
            ))
        });
    }
    let mut reason = "no file manager opener (xdg-open or gio) was found".to_string();
    for cmd in openers(&shown) {
        match run_opener(&cmd) {
            Ok(true) => return Ok(()),
            Ok(false) => {
                let name = Path::new(&cmd[0])
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                reason = format!("{name} could not start the file manager");
            }
            Err(e) => reason = e.to_string(),
        }
    }
    Err(VxError::error(format!(
        "Could not open the folder automatically ({reason}). Path: {shown}"
    )))
}

/// Open a web page in the player's own browser.
pub fn open_url(url: &str) -> VxResult<()> {
    let cmd: Vec<String> = if cfg!(windows) {
        vec![
            "rundll32".into(),
            "url.dll,FileProtocolHandler".into(),
            url.into(),
        ]
    } else {
        match openers(url).into_iter().next() {
            Some(c) => c,
            None => {
                return Err(VxError::error(format!(
                    "Could not open the browser. Go to {url}"
                )))
            }
        }
    };
    match run_opener(&cmd) {
        Ok(true) => Ok(()),
        Ok(false) => Err(VxError::error(format!(
            "Could not open the browser. Go to {url}"
        ))),
        Err(e) => Err(VxError::error(format!(
            "Could not open the browser ({e}). Go to {url}"
        ))),
    }
}

/// Physical RAM in MB, or None when the system will not say.
pub fn total_memory_mb() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
        return line
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
            .map(|kb| kb / 1024);
    }
    if cfg!(target_os = "macos") {
        let out = Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()?;
        return String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .ok()
            .map(|b| b / (1024 * 1024));
    }
    #[cfg(windows)]
    {
        let out = Command::new("wmic")
            .args(["ComputerSystem", "get", "TotalPhysicalMemory", "/value"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let v = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("TotalPhysicalMemory="))?
            .trim()
            .parse::<u64>()
            .ok()?;
        return Some(v / (1024 * 1024)).filter(|v| *v > 0);
    }
    #[allow(unreachable_code)]
    None
}
