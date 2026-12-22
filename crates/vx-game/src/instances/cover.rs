//! The picture a player chose for an instance card: vortex-cover.png in the instance folder, used while the instance
//! data says "cover": "custom". The file is kept as it was picked (no re-encode: the image crate is not a dependency
//! of this crate), with text and camera metadata removed from PNG and JPEG files.

use std::path::{Path, PathBuf};
use vx_core::imagecheck::{parse_head, strip_metadata, JPEG_HEAD};
use vx_core::{VxError, VxResult};

pub const CUSTOM: &str = "custom";
pub const FILE: &str = "vortex-cover.png";
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

fn is_webp(head: &[u8]) -> bool {
    head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP"
}

/// Copy the player's picture into the instance folder. Only a regular file (not a link or a folder) of PNG, JPEG or
/// WebP bytes is accepted. The write goes to a temporary file first and is then renamed over the old cover.
pub fn copy_in(folder: &Path, src: &Path) -> VxResult<()> {
    let meta = std::fs::symlink_metadata(src)
        .map_err(|_| VxError::validation("That picture could not be read"))?;
    if !meta.is_file() {
        return Err(VxError::validation(
            "Choose a picture file, not a folder or a link",
        ));
    }
    if meta.len() == 0 || meta.len() > MAX_BYTES {
        return Err(VxError::validation("A picture can be up to 32 MB"));
    }
    let data =
        std::fs::read(src).map_err(|_| VxError::validation("That picture could not be read"))?;
    let head = &data[..data.len().min(JPEG_HEAD)];
    let clean = match parse_head(head) {
        Some(_) => strip_metadata(&data)
            .ok_or_else(|| VxError::validation("That picture file is damaged"))?,
        None if is_webp(head) => data,
        None => return Err(VxError::validation("Choose a PNG, JPEG or WebP picture")),
    };
    let tmp = folder.join(format!("{FILE}.{:08x}.tmp", rand::random::<u32>()));
    let r = std::fs::write(&tmp, &clean).and_then(|_| std::fs::rename(&tmp, folder.join(FILE)));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(VxError::fs(format!("Could not save the picture: {e}")));
    }
    Ok(())
}

/// The stored cover when it exists as a regular file.
pub fn path_in(folder: &Path) -> Option<PathBuf> {
    let p = folder.join(FILE);
    std::fs::symlink_metadata(&p)
        .ok()
        .filter(|m| m.is_file())
        .map(|_| p)
}

/// Delete the stored cover; a missing file is not an error.
pub fn remove(folder: &Path) -> VxResult<()> {
    match std::fs::remove_file(folder.join(FILE)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(VxError::fs(format!("Could not remove the picture: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v.extend_from_slice(&[0; 4]); // IHDR's CRC (not checked here)
        v.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB`\x82");
        v
    }

    #[test]
    fn copies_a_real_png_and_refuses_other_files() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("pick.png");
        std::fs::write(&src, png(640, 360)).unwrap();
        copy_in(t.path(), &src).unwrap();
        assert_eq!(path_in(t.path()), Some(t.path().join(FILE)));

        let text = t.path().join("notes.png");
        std::fs::write(&text, b"not an image at all").unwrap();
        assert!(copy_in(t.path(), &text).is_err());
        assert!(copy_in(t.path(), t.path()).is_err());
        assert_eq!(path_in(t.path()), Some(t.path().join(FILE)));
    }

    #[test]
    fn remove_is_idempotent() {
        let t = tempfile::tempdir().unwrap();
        assert!(remove(t.path()).is_ok());
        assert_eq!(path_in(t.path()), None);
    }
}
