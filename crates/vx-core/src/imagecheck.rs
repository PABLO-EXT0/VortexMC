//! What an image file really is, from its bytes (core/imagecheck.py). No pixels are decoded.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const MAX_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_SIDE: u32 = 16384;
pub const MAX_PIXELS: u64 = 1 << 27;
pub const HEAD: usize = 64 * 1024;
/// How far a JPEG's frame header is searched for. Phone and camera JPEGs carry EXIF, ICC and XMP segments that can
/// run past `HEAD`, so the walk must reach the frame header after them.
pub const JPEG_HEAD: usize = 4 * 1024 * 1024;
pub const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
pub const PNG_END: &[u8] = b"\x00\x00\x00\x00IEND\xaeB`\x82";
const JPEG_SOF: &[u8] = &[
    0xC0, 0xC1, 0xC2, 0xC3, 0xC5, 0xC6, 0xC7, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageFacts {
    pub kind: &'static str,
    pub width: u32,
    pub height: u32,
    pub complete: bool,
}

fn sane(w: u32, h: u32) -> bool {
    0 < w && w <= MAX_SIDE && 0 < h && h <= MAX_SIDE && u64::from(w) * u64::from(h) <= MAX_PIXELS
}

fn be16(d: &[u8], at: usize) -> u32 {
    u32::from(u16::from_be_bytes([d[at], d[at + 1]]))
}

fn jpeg_size(d: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    while at + 9 < d.len() {
        if d[at] != 0xFF {
            return None;
        }
        let marker = d[at + 1];
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if JPEG_SOF.contains(&marker) {
            return Some((be16(d, at + 7), be16(d, at + 5)));
        }
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        let len = be16(d, at + 2) as usize;
        if len < 2 {
            return None;
        }
        at += 2 + len;
    }
    None
}

/// (kind, width, height) from a file's first bytes, or None.
pub fn parse_head(head: &[u8]) -> Option<(&'static str, u32, u32)> {
    if head.len() >= 24 && &head[..8] == PNG_MAGIC && &head[12..16] == b"IHDR" {
        let w = u32::from_be_bytes(head[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(head[20..24].try_into().unwrap());
        return sane(w, h).then_some(("png", w, h));
    }
    if head.len() >= 3 && head[..3] == [0xff, 0xd8, 0xff] {
        let (w, h) = jpeg_size(head)?;
        return sane(w, h).then_some(("jpeg", w, h));
    }
    None
}

pub fn image_facts(path: &Path, size: Option<u64>) -> Option<ImageFacts> {
    let size = match size {
        Some(s) => s,
        None => std::fs::metadata(path).ok()?.len(),
    };
    if !(0 < size && size <= MAX_BYTES) {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(HEAD);
    (&mut f).take(HEAD as u64).read_to_end(&mut head).ok()?;
    let (kind, w, h) = match parse_head(&head) {
        Some(found) => found,
        None if head.starts_with(&[0xff, 0xd8, 0xff]) => {
            f.seek(SeekFrom::Start(0)).ok()?;
            head.clear();
            (&mut f)
                .take(JPEG_HEAD as u64)
                .read_to_end(&mut head)
                .ok()?;
            parse_head(&head)?
        }
        None => return None,
    };
    f.seek(SeekFrom::Start(size.saturating_sub(PNG_END.len() as u64)))
        .ok()?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail).ok()?;
    let complete = if kind == "png" {
        tail.ends_with(PNG_END)
    } else {
        let end = tail
            .iter()
            .rposition(|b| *b != 0)
            .map(|i| &tail[..=i])
            .unwrap_or(&[]);
        end.ends_with(&[0xff, 0xd9])
    };
    Some(ImageFacts {
        kind,
        width: w,
        height: h,
        complete,
    })
}

const PNG_KEEP: &[&[u8]] = &[b"IHDR", b"PLTE", b"tRNS", b"IDAT", b"IEND"];

fn strip_png(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG_MAGIC.to_vec();
    let mut at = PNG_MAGIC.len();
    while at + 12 <= d.len() {
        let len = u32::from_be_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        let end = at.checked_add(12)?.checked_add(len)?;
        if end > d.len() {
            return None;
        }
        let kind = &d[at + 4..at + 8];
        if PNG_KEEP.contains(&kind) {
            out.extend_from_slice(&d[at..end]);
        }
        if kind == b"IEND" {
            return Some(out);
        }
        at = end;
    }
    None
}

fn strip_jpeg(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = d[..2].to_vec();
    let mut at = 2;
    while at + 4 <= d.len() {
        if d[at] != 0xFF {
            return None;
        }
        let marker = d[at + 1];
        if marker == 0xFF {
            at += 1;
            continue;
        }
        if marker == 0xDA {
            out.extend_from_slice(&d[at..]);
            return Some(out);
        }
        let size = be16(d, at + 2) as usize;
        if size < 2 || at + 2 + size > d.len() {
            return None;
        }
        if !((0xE1..=0xEF).contains(&marker) || marker == 0xFE) {
            out.extend_from_slice(&d[at..at + 2 + size]);
        }
        at += 2 + size;
    }
    None
}

/// The same picture without text, EXIF, XMP or colour profile chunks. None if not a whole PNG or JPEG.
pub fn strip_metadata(data: &[u8]) -> Option<Vec<u8>> {
    let (kind, _, _) = parse_head(&data[..data.len().min(JPEG_HEAD)])?;
    if kind == "png" {
        strip_png(data)
    } else {
        strip_jpeg(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG whose two APP1 segments (EXIF-sized) push the frame header past the first 64 KiB.
    fn big_metadata_jpeg() -> Vec<u8> {
        let mut d = vec![0xff, 0xd8];
        for _ in 0..2 {
            d.extend([0xff, 0xe1]);
            d.extend(0xFFFFu16.to_be_bytes());
            d.extend(vec![0u8; 0xFFFD]);
        }
        // SOF0: 256 rows by 512 columns, three components.
        d.extend([
            0xff, 0xc0, 0x00, 0x11, 8, 0x01, 0x00, 0x02, 0x00, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11,
            1,
        ]);
        // Start of scan, a little entropy-coded data, then end of image.
        d.extend([
            0xff, 0xda, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3f, 0x00, 0x12, 0x34,
        ]);
        d.extend([0xff, 0xd9]);
        d
    }

    #[test]
    fn jpeg_with_large_metadata_is_accepted() {
        let data = big_metadata_jpeg();
        assert!(data.len() > HEAD);
        assert!(parse_head(&data[..HEAD]).is_none());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("phone.jpg");
        std::fs::write(&path, &data).unwrap();
        let facts = image_facts(&path, None).unwrap();
        assert_eq!((facts.kind, facts.width, facts.height), ("jpeg", 512, 256));
        assert!(facts.complete);
        assert!(strip_metadata(&data).is_some());
    }
}
