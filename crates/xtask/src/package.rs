//! `cargo xtask package [--app-only]`: the release build (replaces packaging/build.py). Stages `dist/VortexMC/` (the
//! executable, `assets/` with the icons, the licenses), then, where this machine can: the portable archive, the Windows installer
//! (Inno Setup) or the Linux AppImage. Nothing here signs or uploads anything.

use std::path::{Path, PathBuf};
use std::process::Command;

/// `VORTEX_CF_PROXY_URL` when it names an address; CI passes it empty when the repository variable is missing.
fn proxy_override(value: Option<String>) -> Option<String> {
    value
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
}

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

/// The native-UI build: no `ui/` folder, no JS bundle, no WebView2 in the installer. The window icons travel as `assets/`.
pub fn package(root: &Path, app_only: bool, profile: &str) -> Result<(), String> {
    if profile.is_empty()
        || !profile
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!("bad --profile {profile:?}"));
    }
    let version = vx_core::release_info::VERSION;
    let dist = root.join("dist");
    let app = dist.join("VortexMC");
    let cargo = std::env::var("CARGO").unwrap_or("cargo".into());

    // The Home card's bundled notes come from CHANGELOG.md; they are compiled into the executable.
    crate::whatsnew::run(root, false)?;

    let mut build = Command::new(&cargo);
    build
        .args([
            "build",
            "--profile",
            profile,
            "--locked",
            "-p",
            "vx-shell",
            "--bin",
            "vortexmc",
            "--no-default-features",
            "--features",
            "native",
        ])
        .current_dir(root);
    // An optional other CurseForge proxy (proxy/); without it release_info's built-in address stays. Not a secret.
    match proxy_override(std::env::var("VORTEX_CF_PROXY_URL").ok()) {
        Some(u) => {
            build.env("VORTEX_BUILD_CF_PROXY_URL", u);
            println!("CurseForge proxy: from VORTEX_CF_PROXY_URL.");
        }
        None => println!("CurseForge proxy: the built-in one."),
    }
    run(&mut build)?;

    let _ = std::fs::remove_dir_all(&app);
    let (built, shipped) = exe_names();
    std::fs::create_dir_all(&app).map_err(|e| e.to_string())?;
    std::fs::copy(
        root.join("target").join(profile).join(built),
        app.join(shipped),
    )
    .map_err(|e| format!("{profile} build missing: {e}"))?;
    // the window and tray icons; the pages, scripts and styles are compiled into the executable
    for icon in ["vortexmc.png", "vortexmc.ico"] {
        std::fs::create_dir_all(app.join("assets")).map_err(|e| e.to_string())?;
        std::fs::copy(
            root.join("packaging/icons").join(icon),
            app.join("assets").join(icon),
        )
        .map_err(|e| format!("{icon}: {e}"))?;
    }
    copy_tree(
        &root.join("THIRD_PARTY_LICENSES"),
        &app.join("THIRD_PARTY_LICENSES"),
    )?;
    std::fs::copy(root.join("LICENSE"), app.join("LICENSE")).map_err(|e| e.to_string())?;
    // the licences of the Rust crates linked into the executable (generated with cargo-about, see about.toml)
    std::fs::copy(
        root.join("THIRD_PARTY_LICENSES.md"),
        app.join("THIRD_PARTY_LICENSES.md"),
    )
    .map_err(|e| format!("THIRD_PARTY_LICENSES.md: {e}"))?;
    let mut made = vec![app.clone()];

    if !app_only {
        made.push(archive(&dist, version)?);
        if let Some(extra) = installer(root, &dist, version)? {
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

fn installer(root: &Path, dist: &Path, version: &str) -> Result<Option<PathBuf>, String> {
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

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_proxy_variable_keeps_the_built_in_address() {
        for v in [None, Some(""), Some("  ")] {
            assert_eq!(super::proxy_override(v.map(String::from)), None);
        }
        assert_eq!(
            super::proxy_override(Some(" https://x.test ".into())).as_deref(),
            Some("https://x.test")
        );
    }
}
