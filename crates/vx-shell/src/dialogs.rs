//! The system file and folder dialogs behind the bridge's picker slots (pywebview's `create_file_dialog`). Each one is the
//! platform's own dialog run as a child process, so no GUI toolkit is linked: zenity on Linux, a PowerShell Windows
//! Forms dialog on Windows, osascript on macOS. Arguments are a list, never a shell string. A dialog that is closed
//! answers `None`; a computer with no dialog says so in the words the Python build uses when it has no window
//! ("Choosing a file is not available here."). Inside Flatpak, and on Linux without zenity, the XDG portal is asked
//! instead (portal.rs).

use crate::app::App;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use vx_core::{VxError, VxResult};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Platform {
    Linux,
    Windows,
    Mac,
}

pub fn this_platform() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Mac
    } else {
        Platform::Linux
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Kind<'a> {
    OpenFile(&'a [&'a str]),
    Folder,
    Save(&'a str, &'a str),
}

/// A pywebview file type: `"Label (*.a;*.b)"` -> ("Label", ["*.a", "*.b"]).
pub fn parse_type(t: &str) -> (String, Vec<String>) {
    match (t.rfind('('), t.rfind(')')) {
        (Some(a), Some(b)) if a < b => (
            t[..a].trim().to_string(),
            t[a + 1..b]
                .split(';')
                .map(|g| g.trim().to_string())
                .filter(|g| !g.is_empty())
                .collect(),
        ),
        _ => (t.trim().to_string(), vec!["*".into()]),
    }
}

/// The program and arguments for one dialog on `platform`.
pub fn command(platform: Platform, kind: Kind) -> (String, Vec<String>) {
    let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match platform {
        Platform::Linux => {
            let mut args = strings(&["--file-selection"]);
            match kind {
                Kind::Folder => args.push("--directory".into()),
                Kind::Save(name, _) => {
                    args.extend(strings(&["--save", "--confirm-overwrite"]));
                    args.push(format!("--filename={name}"));
                }
                Kind::OpenFile(types) => {
                    for t in types {
                        let (label, globs) = parse_type(t);
                        args.push(format!("--file-filter={label} | {}", globs.join(" ")));
                    }
                }
            }
            ("zenity".into(), args)
        }
        Platform::Windows => {
            let script = match kind {
                Kind::Folder => "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.SelectedPath) }".to_string(),
                Kind::OpenFile(types) => {
                    let filter = types.iter().map(|t| { let (l, g) = parse_type(t); format!("{l} ({})|{}", g.join(";"), g.join(";")) }).collect::<Vec<_>>().join("|");
                    format!("[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = '{}'; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}", filter.replace('\'', "''"))
                }
                Kind::Save(name, label) => {
                    let (l, g) = parse_type(label);
                    format!("Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.FileName = '{}'; $d.Filter = '{} ({})|{}'; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}", name.replace('\'', "''"), l.replace('\'', "''"), g.join(";"), g.join(";"))
                }
            };
            (
                "powershell".into(),
                vec![
                    "-NoProfile".into(),
                    "-STA".into(),
                    "-Command".into(),
                    script,
                ],
            )
        }
        Platform::Mac => {
            let script = match kind {
                Kind::Folder => "POSIX path of (choose folder)".to_string(),
                Kind::OpenFile(_) => "POSIX path of (choose file)".to_string(),
                Kind::Save(name, _) => format!(
                    "POSIX path of (choose file name default name \"{}\")",
                    name.replace(['"', '\\'], "")
                ),
            };
            ("osascript".into(), vec!["-e".into(), script])
        }
    }
}

/// What the dialog printed: the chosen path, or None when it was closed.
pub fn chosen(stdout: &str) -> Option<PathBuf> {
    let line = stdout.trim_end_matches(['\r', '\n']);
    (!line.is_empty()).then(|| PathBuf::from(line))
}

fn run(kind: Kind) -> VxResult<Option<PathBuf>> {
    // the Flatpak runtime has no zenity: ask the desktop through the file chooser portal
    #[cfg(target_os = "linux")]
    if vx_core::osutil::in_flatpak() {
        return crate::portal::choose(kind);
    }
    let (program, args) = command(this_platform(), kind);
    run_program(&program, &args, || {
        // no zenity (a KDE desktop, say): the desktop's own dialog through the portal
        #[cfg(target_os = "linux")]
        return crate::portal::choose(kind);
        #[cfg(not(target_os = "linux"))]
        Err(VxError::validation(format!(
            "Choosing a file is not available here. ({program} was not found)"
        )))
    })
}

/// Run one dialog program; `missing` answers instead when it is not installed.
pub fn run_program(
    program: &str,
    args: &[String],
    missing: impl FnOnce() -> VxResult<Option<PathBuf>>,
) -> VxResult<Option<PathBuf>> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    vx_core::proc::with_child_env(&mut cmd);
    let out = match cmd.output() {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return missing(),
        Err(e) => {
            return Err(VxError::validation(format!(
                "Choosing a file is not available here. ({program}: {e})"
            )))
        }
    };
    // zenity and kdialog exit 1 when the dialog is closed; any other failure is a real one
    if !out.status.success() && out.status.code() != Some(1) {
        return Err(VxError::validation(
            "Choosing a file is not available here.",
        ));
    }
    Ok(chosen(&String::from_utf8_lossy(&out.stdout)))
}

pub fn open_file(types: &[&str]) -> VxResult<Option<PathBuf>> {
    run(Kind::OpenFile(types))
}
pub fn open_folder() -> VxResult<Option<PathBuf>> {
    run(Kind::Folder)
}
pub fn save_file(name: &str, label: &str) -> VxResult<Option<PathBuf>> {
    run(Kind::Save(name, label))
}

const ALL: &str = "All files (*.*)";

/// The file types the Python build offers for each pack kind (api_packs.py `PICK`).
pub fn pack_types(kind: &str) -> &'static [&'static str] {
    match kind {
        "shader" => &["Shader packs (*.zip;*.hshader)", ALL],
        _ => &["Resource packs (*.zip)", ALL],
    }
}

/// What the appearance imports accept; None for an unknown kind.
pub fn appearance_types(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "background" => Some(&["Images (*.png;*.jpg;*.jpeg;*.webp;*.gif)", ALL]),
        "theme" => Some(&["Theme files (*.json)", ALL]),
        "player-skin" => Some(&["Minecraft skin (*.png)"]),
        _ => None,
    }
}

/// Wire every picker slot once the window exists (Python's `api._window = window`).
pub fn install(app: &App) {
    let folder: Arc<dyn Fn() -> VxResult<Option<PathBuf>> + Send + Sync> = Arc::new(open_folder);
    *app.home.pick_folder.lock().unwrap() = Some(folder.clone());
    *app.imports.pick_folder.lock().unwrap() = Some(folder);
    *app.home.pick_file.lock().unwrap() = Some(Arc::new(open_file));
    *app.imports.pick_zip.lock().unwrap() =
        Some(Arc::new(|| open_file(&["Instance zip (*.zip)", ALL])));
    *app.content.pick_modpack.lock().unwrap() =
        Some(Arc::new(|| open_file(&["Modpacks (*.mrpack;*.zip)", ALL])));
    *app.content.pick_pack.lock().unwrap() = Some(Arc::new(|kind| open_file(pack_types(kind))));
    *app.content.save_dialog.lock().unwrap() = Some(Arc::new(save_file));
    *app.horizon.open_dialog.lock().unwrap() = Some(Arc::new(|kind, types| {
        if kind == "folder" {
            open_folder()
        } else {
            let mut all: Vec<&str> = types.to_vec();
            if !all.contains(&ALL) {
                all.push(ALL);
            }
            open_file(&all)
        }
    }));
}
