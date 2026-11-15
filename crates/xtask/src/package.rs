//! `cargo xtask package [--app-only]`: the release build (replaces packaging/build.py). Stages `dist/VortexMC/` (the
//! executable, `ui/` beside it, the licenses), then, where this machine can: the portable archive, the Windows installer
//! (Inno Setup) or the Linux AppImage. Nothing here signs or uploads anything.

use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(cmd: &mut Command) -> Result<(), String> {
    println!("+ {cmd:?}");
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{cmd:?} failed: {s}")),
        Err(e) => Err(format!("could not run {cmd:?}: {e}")),
    }
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)
                .map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

/// Where the `vortexmc` executable of a release build lands, and what the shipped file is called.
fn exe_names() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("vortexmc.exe", "VortexMC.exe")
    } else {
        ("vortexmc", "VortexMC")
    }
}

/// `native`: the native-UI build (`--no-default-features --features native`): no webview library, no `ui/` folder, no JS bundle,
/// no WebView2 in the installer. The window icons travel as `assets/`.
pub fn package(root: &Path, app_only: bool, native: bool) -> Result<(), String> {
    let version = vx_core::release_info::VERSION;
    let dist = root.join("dist");
    let app = dist.join("VortexMC");
    let cargo = std::env::var("CARGO").unwrap_or("cargo".into());

    // The Home card's bundled notes come from CHANGELOG.md; the UI bundle from its sources.
    let py = std::env::var("VX_PYTHON")
        .unwrap_or(if cfg!(windows) { "python" } else { "python3" }.into());
    run(Command::new(py)
        .arg("packaging/sync_whatsnew.py")
        .current_dir(root))?;
    if !native {
        run(Command::new("node")
            .arg("tools/build_ui.mjs")
            .current_dir(root))?;
    }

    let mut build = Command::new(&cargo);
    build
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "vx-shell",
            "--bin",
            "vortexmc",
        ])
        .current_dir(root);
    if native {
        build.args(["--no-default-features", "--features", "native"]);
    }
    // CI's secret name; the build bakes it in as release_info::CURSEFORGE_API_KEY. Never printed.
    match std::env::var("VORTEX_CF_API_KEY") {
        Ok(k) if !k.trim().is_empty() => {
            build.env("VORTEX_BUILD_CF_API_KEY", k.trim());
            println!("CurseForge key: included from VORTEX_CF_API_KEY.");
        }
        _ => println!("VORTEX_CF_API_KEY is not set: this build has no CurseForge key (CurseForge search shows 'not configured')."),
    }
    run(&mut build)?;

    let _ = std::fs::remove_dir_all(&app);
    let (built, shipped) = exe_names();
    std::fs::create_dir_all(&app).map_err(|e| e.to_string())?;
    std::fs::copy(root.join("target/release").join(built), app.join(shipped))
        .map_err(|e| format!("release build missing: {e}"))?;
    if native {
        // the window and tray icons; the pages, scripts and styles are compiled into the executable
        for icon in ["vortexmc.png", "vortexmc.ico"] {
            std::fs::create_dir_all(app.join("assets")).map_err(|e| e.to_string())?;
            std::fs::copy(
                root.join("vortexmc/ui/assets").join(icon),
                app.join("assets").join(icon),
            )
            .map_err(|e| format!("{icon}: {e}"))?;
        }
    } else {
        copy_tree(&root.join("vortexmc/ui"), &app.join("ui"))?;
    }
    copy_tree(
        &root.join("THIRD_PARTY_LICENSES"),
        &app.join("THIRD_PARTY_LICENSES"),
    )?;
    std::fs::copy(root.join("LICENSE"), app.join("LICENSE")).map_err(|e| e.to_string())?;
    let mut made = vec![app.clone()];

    if !app_only {
        made.push(archive(&dist, version)?);
        if let Some(extra) = installer(root, &dist, version, native)? {
            made.push(extra);
        }
    }
    println!("\nBuilt:");
    for p in made {
        println!("  {}", p.strip_prefix(root).unwrap_or(&p).display());
    }
    Ok(())
}

/// `.zip` on Windows, `.tar.gz` on Linux, made by the system's `tar` (bsdtar on Windows writes zip with `-a`).
fn archive(dist: &Path, version: &str) -> Result<PathBuf, String> {
    let (plat, ext) = if cfg!(windows) {
        ("windows-x64", "zip")
    } else {
        ("linux-x64", "tar.gz")
    };
    let out = dist.join(format!("VortexMC-{version}-{plat}-portable.{ext}"));
    run(Command::new("tar")
        .arg("-a")
        .arg("-c")
        .arg("-f")
        .arg(&out)
        .arg("-C")
        .arg(dist)
        .arg("VortexMC"))?;
    Ok(out)
}

fn installer(
    root: &Path,
    dist: &Path,
    version: &str,
    native: bool,
) -> Result<Option<PathBuf>, String> {
    if cfg!(windows) {
        let known = [
            r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            r"C:\Program Files\Inno Setup 6\ISCC.exe",
        ];
        let Some(iscc) = known
            .iter()
            .map(PathBuf::from)
            .find(|p| p.exists())
            .or_else(|| Some("ISCC".into()))
        else {
            return Ok(None);
        };
        // e.g. signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a $f  (packaging/README.md, Signing)
        let sign = std::env::var("VORTEX_SIGN_COMMAND").unwrap_or_default();
        let mut cmd = Command::new(iscc);
        if !sign.is_empty() {
            cmd.arg("/DSign").arg(format!("/Ssigntool={sign}"));
        }
        if native {
            cmd.arg("/DNative");
        }
        cmd.arg(format!("/DAppVersion={version}"))
            .arg(format!("/DRoot={}", root.display()));
        run(cmd.arg(root.join("packaging/windows/vortexmc.iss")))?;
        Ok(Some(dist.join(format!("VortexMC-{version}-setup.exe"))))
    } else if cfg!(target_os = "linux") {
        if Command::new("appimagetool")
            .arg("--version")
            .output()
            .is_err()
        {
            println!("appimagetool not found on PATH: skipping the AppImage (github.com/AppImage/appimagetool).");
            return Ok(None);
        }
        run(Command::new("bash")
            .arg(root.join("packaging/linux/build_appimage.sh"))
            .arg(version)
            .arg(dist)
            .arg(root))?;
        Ok(Some(
            dist.join(format!("VortexMC-{version}-x86_64.AppImage")),
        ))
    } else {
        Ok(None)
    }
}
