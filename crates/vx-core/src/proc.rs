//! Child processes (core/proc.py, core/relaunch.py): what they inherit, and how to stop one with everything it started.

use std::collections::HashMap;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

pub const SECRET_PREFIXES: &[&str] = &["VORTEX_", "VORTEXMC_"];

/// The environment for games, installers and helpers: VortexMC's own keys stay here.
pub fn child_env_from(env: impl IntoIterator<Item = (String, String)>) -> HashMap<String, String> {
    env.into_iter()
        .filter(|(k, _)| {
            !SECRET_PREFIXES
                .iter()
                .any(|p| k.to_uppercase().starts_with(p))
        })
        .collect()
}

pub fn child_env() -> HashMap<String, String> {
    child_env_from(std::env::vars_os().map(|(k, v)| {
        (
            k.to_string_lossy().into_owned(),
            v.to_string_lossy().into_owned(),
        )
    }))
}

/// Apply `child_env` to a command (clears the inherited environment first).
pub fn with_child_env(cmd: &mut Command) -> &mut Command {
    cmd.env_clear().envs(child_env())
}

/// Python's `spawn_flags()`: its own process group (so the whole tree can be stopped), no console window on Windows.
pub fn spawn_flags(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }
    cmd
}

/// Signal the process group a child leads (`spawn_flags` made it, so its pid is the group id). 0 would signal the
/// launcher's own group and 1 or a number that wraps negative something else entirely, so those are refused.
#[cfg(unix)]
pub fn signal_group(pid: u32, sig: i32) -> bool {
    match i32::try_from(pid) {
        Ok(group) if group > 1 => unsafe { libc::killpg(group, sig) == 0 },
        _ => false,
    }
}

#[cfg(windows)]
fn taskkill(pid: u32, force: bool) {
    let mut c = Command::new("taskkill");
    c.arg("/T");
    if force {
        c.arg("/F");
    }
    c.args(["/PID", &pid.to_string()]);
    spawn_flags(&mut c);
    let _ = c.output();
}

/// Ask a process and its children to stop. Needs `spawn_flags` at start so the group exists.
pub fn terminate_tree(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    #[cfg(unix)]
    signal_group(child.id(), libc::SIGTERM);
    #[cfg(windows)]
    taskkill(child.id(), false);
}

/// Stop a process and its children now.
pub fn kill_tree(child: &mut Child) {
    #[cfg(unix)]
    signal_group(child.id(), libc::SIGKILL);
    #[cfg(windows)]
    if matches!(child.try_wait(), Ok(None)) {
        taskkill(child.id(), true);
    }
    let _ = child.kill();
}

fn wait_timeout(child: &mut Child, t: Duration) -> bool {
    let end = Instant::now() + t;
    while Instant::now() < end {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Ask first, force after `grace`, and always reap it.
pub fn stop_tree(child: &mut Child, grace: Duration) {
    terminate_tree(child);
    if !wait_timeout(child, grace) {
        kill_tree(child);
        if !wait_timeout(child, Duration::from_secs(5)) {
            tracing::warn!("Process {} did not stop", child.id());
        }
    }
}

/// The command that starts this launcher again with the arguments it was started with (a Rust build is always
/// "frozen": the executable itself).
pub fn relaunch_command(argv: &[String], executable: &str) -> Vec<String> {
    std::iter::once(executable.to_string())
        .chain(argv.iter().skip(1).cloned())
        .collect()
}

/// Start a fresh copy of VortexMC (after the data folder changed). Argument lists only, never a shell.
pub fn start_new_copy() -> crate::error::VxResult<()> {
    let argv: Vec<String> = std::env::args().collect();
    // Inside an AppImage, current_exe() points into the mount that disappears when this process exits (or the file
    // that was replaced by an update). APPIMAGE names the AppImage file itself.
    let exe = match std::env::var_os("APPIMAGE") {
        Some(appimage) if !appimage.is_empty() => appimage.to_string_lossy().into_owned(),
        _ => std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| argv[0].clone()),
    };
    let cmd = relaunch_command(&argv, &exe);
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    spawn_flags(&mut c);
    c.spawn().map(|_| ()).map_err(|e| {
        crate::error::VxError::error(format!(
            "Could not start VortexMC again: {e}. Close it and open it yourself."
        ))
    })
}
