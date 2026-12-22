//! Custom skin files for the Skin page: the native file dialog and the PNG check that runs before a file is sent on.
//! Both calls block, so the shell runs them on a worker thread and never on the UI thread.
use base64::Engine;
use std::path::{Path, PathBuf};

/// Largest file the picker reads. The backend checks its own limits again on upload.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A checked file, ready for `upload_skin`: its name for the page and its PNG as base64.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickedSkin {
    pub name: String,
    pub data: String,
}

/// Reads the PNG header and returns the size when it is a 64x64 or 64x32 skin. The error text is shown as is.
pub fn check_skin_png(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 24 || !bytes.starts_with(PNG_SIGNATURE) || &bytes[12..16] != b"IHDR" {
        return Err("A skin must be a PNG image".into());
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap_or_default());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap_or_default());
    if matches!((w, h), (64, 64) | (64, 32)) {
        Ok((w, h))
    } else {
        Err(format!(
            "A skin must be 64x64 or 64x32 pixels, this one is {w}x{h}"
        ))
    }
}

/// Opens the system file dialog. Only *.png files are offered.
/// Ok(None) means the user cancelled. Err means no file chooser could be opened at all.
pub fn pick_png_file() -> Result<Option<PathBuf>, String> {
    #[cfg(target_os = "linux")]
    {
        let started = std::time::Instant::now();
        let picked = png_dialog().pick_file();
        if picked.is_some() || started.elapsed() >= std::time::Duration::from_millis(400) {
            Ok(picked)
        } else {
            // rfd gave up at once, so no portal dialog was shown. Try the common file choosers instead.
            pick_with_helper_program()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(png_dialog().pick_file())
    }
}

fn png_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_title("Choose a skin")
        .add_filter("PNG image", &["png", "PNG"])
}

/// Runs zenity, then kdialog. A non-zero exit means the user cancelled.
#[cfg(target_os = "linux")]
fn pick_with_helper_program() -> Result<Option<PathBuf>, String> {
    let zenity = std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Choose a skin",
            "--file-filter=PNG image | *.png *.PNG",
        ])
        .output();
    if let Ok(output) = zenity {
        return Ok(helper_output_path(&output));
    }
    let kdialog = std::process::Command::new("kdialog")
        .args(["--getopenfilename", ".", "*.png *.PNG|PNG image"])
        .output();
    if let Ok(output) = kdialog {
        return Ok(helper_output_path(&output));
    }
    Err("No file chooser is available. Install xdg-desktop-portal or zenity.".into())
}

#[cfg(target_os = "linux")]
fn helper_output_path(output: &std::process::Output) -> Option<PathBuf> {
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

/// Wraps bytes that are already a checked skin PNG, as a pending file (the screenshot tour seeds one this way).
pub fn picked_from_bytes(name: &str, bytes: &[u8]) -> PickedSkin {
    PickedSkin {
        name: name.to_string(),
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
    }
}

/// Reads a picked file and checks it as a skin.
pub fn load_picked_skin(path: &Path) -> Result<PickedSkin, String> {
    let len = std::fs::metadata(path)
        .map_err(|_| "That file could not be read".to_string())?
        .len();
    if len > MAX_FILE_BYTES {
        return Err("That file is too large for a skin".into());
    }
    let bytes = std::fs::read(path).map_err(|_| "That file could not be read".to_string())?;
    check_skin_png(&bytes)?;
    Ok(PickedSkin {
        name: path
            .file_name()
            .map_or_else(|| "skin.png".into(), |n| n.to_string_lossy().into_owned()),
        data: base64::engine::general_purpose::STANDARD.encode(&bytes),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(w: u32, h: u32) -> Vec<u8> {
        let mut v = PNG_SIGNATURE.to_vec();
        v.extend([0, 0, 0, 13]);
        v.extend(b"IHDR");
        v.extend(w.to_be_bytes());
        v.extend(h.to_be_bytes());
        v.extend([8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn only_64_by_64_and_64_by_32_skins_pass() {
        assert_eq!(check_skin_png(&header(64, 64)), Ok((64, 64)));
        assert_eq!(check_skin_png(&header(64, 32)), Ok((64, 32)));
        assert_eq!(
            check_skin_png(&header(128, 128)),
            Err("A skin must be 64x64 or 64x32 pixels, this one is 128x128".into())
        );
        assert_eq!(
            check_skin_png(&header(32, 64)),
            Err("A skin must be 64x64 or 64x32 pixels, this one is 32x64".into())
        );
    }

    #[test]
    fn anything_that_is_not_a_png_is_refused_with_the_png_message() {
        let not_png = b"GIF89a-----------------".to_vec();
        assert_eq!(
            check_skin_png(&not_png),
            Err("A skin must be a PNG image".into())
        );
        assert_eq!(
            check_skin_png(&header(64, 64)[..20]),
            Err("A skin must be a PNG image".into())
        );
        let mut no_ihdr = header(64, 64);
        no_ihdr[12..16].copy_from_slice(b"IDAT");
        assert_eq!(
            check_skin_png(&no_ihdr),
            Err("A skin must be a PNG image".into())
        );
    }

    #[test]
    fn a_missing_file_says_it_could_not_be_read() {
        let missing = std::env::temp_dir().join("vx-no-such-skin-9f2c.png");
        assert_eq!(
            load_picked_skin(&missing),
            Err("That file could not be read".into())
        );
    }
}
