//! Pictures of the instance pages: a mod's own icon (from its jar), screenshot tiles. Decoded at display size on worker
//! threads (the RAM budget), cached in a bounded LRU of raw pixels, never kept at full size. The decode functions are pure
//! so they are tested without a window.

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub const ICON_SIDE: u32 = 64;
pub const TILE_SIDE: u32 = 480;
/// Largest file the decoder opens (a screenshot of a big monitor is a few MB).
pub const MAX_FILE: u64 = 64 * 1024 * 1024;
/// Decoded pictures kept: 256 icons of 64 px are 4 MB; tiles are bounded separately by `screenshots::TILE_CACHE`.
pub const ICON_CACHE: usize = 256;

#[derive(Clone)]
pub struct Decoded {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// Decode `bytes` and shrink to at most `side` on the long edge (never enlarged). Refuses absurd dimensions.
pub fn decode_bytes(bytes: &[u8], side: u32) -> Option<Decoded> {
    let mut r = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    r.limits(limits);
    let img = r.decode().ok()?;
    let img = if img.width().max(img.height()) > side {
        img.thumbnail(side, side)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some(Decoded {
        w: rgba.width(),
        h: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

pub fn decode_file(path: &Path, side: u32) -> Option<Decoded> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    decode_bytes(&std::fs::read(path).ok()?, side)
}

/// shots_thumbs.js `make`: a JPEG of the given width at quality 0.8, base64 for `put_screenshot_thumb`.
pub fn jpeg_thumb_base64(bytes: &[u8], width: u32, quality: f32) -> Option<String> {
    use base64::Engine;
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > width {
        img.resize(width, u32::MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, (quality * 100.0) as u8);
    img.to_rgb8().write_with_encoder(enc).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(out))
}

/// A mod's own picture read from its jar (Fabric, Quilt, Forge, NeoForge, legacy `mcmod.info`, `pack.png`), at icon size.
pub fn mod_icon(jar: &Path) -> Option<Decoded> {
    let (bytes, _, _) = vx_content::mods::icons::jar_icon(jar)?;
    decode_bytes(&bytes, ICON_SIDE)
}

/// Where a mod's jar and an instance's screenshots live (`instances/<id>/minecraft/...`). The id is checked: a path
/// segment, never a path.
pub fn game_dir(data_dir: &Path, instance: &str) -> Option<PathBuf> {
    let ok = !instance.is_empty()
        && instance.len() <= 64
        && instance
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| data_dir.join("instances").join(instance).join("minecraft"))
}

/// A path the instance's own files can have: relative, no `..`, no absolute or drive part.
pub fn inside(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with(['/', '\\'])
        && !rel.contains(':')
        && !rel.split(['/', '\\']).any(|p| p == ".." || p.is_empty())
}

pub fn jar_path(data_dir: &Path, instance: &str, rel: &str) -> Option<PathBuf> {
    inside(rel).then(|| game_dir(data_dir, instance).map(|g| g.join(rel)))?
}

pub fn shot_path(data_dir: &Path, instance: &str, name: &str) -> Option<PathBuf> {
    let plain = inside(name) && !name.contains(['/', '\\']);
    plain.then(|| game_dir(data_dir, instance).map(|g| g.join("screenshots").join(name)))?
}

/// A bounded LRU keyed by string: `get` refreshes, `put` drops the oldest past the cap.
pub struct Lru<T> {
    cap: usize,
    map: HashMap<String, T>,
    order: VecDeque<String>,
}

impl<T> Lru<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }
    pub fn get(&mut self, k: &str) -> Option<&T> {
        if self.map.contains_key(k) {
            self.order.retain(|x| x != k);
            self.order.push_back(k.into());
        }
        self.map.get(k)
    }
    pub fn peek(&self, k: &str) -> Option<&T> {
        self.map.get(k)
    }
    pub fn put(&mut self, k: &str, v: T) {
        self.order.retain(|x| x != k);
        self.order.push_back(k.into());
        self.map.insert(k.into(), v);
        while self.order.len() > self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
    }
    pub fn len(&self) -> usize {
        self.map.len()
    }
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }
}

/// The local zone's offset from UTC in seconds (Unix: `localtime_r`; elsewhere 0).
pub fn local_offset(now: i64) -> i64 {
    #[cfg(unix)]
    {
        // SAFETY: `localtime_r` writes only into the `tm` we pass and reads the plain integer `now`.
        unsafe {
            let t: libc::time_t = now as libc::time_t;
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&t, &mut tm).is_null() {
                return 0;
            }
            tm.tm_gmtoff as i64
        }
    }
    #[cfg(not(unix))]
    {
        let _ = now;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn decodes_at_display_size_and_never_enlarges() {
        let d = decode_bytes(&png(1920, 1080), TILE_SIDE).unwrap();
        assert_eq!((d.w, d.h), (480, 270));
        assert_eq!(d.rgba.len(), (480 * 270 * 4) as usize);
        let small = decode_bytes(&png(16, 16), ICON_SIDE).unwrap();
        assert_eq!((small.w, small.h), (16, 16));
        assert!(decode_bytes(b"not a picture", 64).is_none());
    }

    #[test]
    fn a_big_picture_costs_only_its_thumbnail() {
        let d = decode_bytes(&png(4000, 3000), ICON_SIDE).unwrap();
        assert!(d.rgba.len() <= (ICON_SIDE * ICON_SIDE * 4) as usize);
    }

    #[test]
    fn thumbnails_are_jpeg_base64() {
        use base64::Engine;
        let b = jpeg_thumb_base64(&png(1000, 500), 480, 0.8).unwrap();
        let raw = base64::engine::general_purpose::STANDARD.decode(b).unwrap();
        assert_eq!(&raw[..3], b"\xff\xd8\xff");
        let back = decode_bytes(&raw, 1000).unwrap();
        assert_eq!((back.w, back.h), (480, 240));
    }

    #[test]
    fn a_jars_picture_is_read_through_the_backend_reader() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let jar = dir.path().join("m.jar");
        let f = std::fs::File::create(&jar).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("fabric.mod.json", o).unwrap();
        z.write_all(br#"{"schemaVersion":1,"id":"m","icon":"assets/m/icon.png"}"#)
            .unwrap();
        z.start_file("assets/m/icon.png", o).unwrap();
        z.write_all(&png(256, 256)).unwrap();
        z.finish().unwrap();
        let d = mod_icon(&jar).unwrap();
        assert_eq!((d.w, d.h), (64, 64));
        // a jar without a picture is "no picture", not an error
        let empty = dir.path().join("e.jar");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&empty).unwrap());
        z.start_file("x.txt", o).unwrap();
        z.finish().unwrap();
        assert!(mod_icon(&empty).is_none());
    }

    #[test]
    fn paths_stay_inside_the_instance() {
        let d = Path::new("/data");
        assert_eq!(
            game_dir(d, "abc-1").unwrap(),
            Path::new("/data/instances/abc-1/minecraft")
        );
        assert!(
            game_dir(d, "../x").is_none()
                && game_dir(d, "").is_none()
                && game_dir(d, "a/b").is_none()
        );
        assert!(jar_path(d, "i", "mods/a.jar").is_some());
        for bad in [
            "../a.jar",
            "/etc/passwd",
            "mods/../../x",
            "C:\\x",
            "mods//a",
            "",
        ] {
            assert!(jar_path(d, "i", bad).is_none(), "{bad}");
        }
        assert!(shot_path(d, "i", "2024.png").is_some());
        assert!(
            shot_path(d, "i", "../2024.png").is_none() && shot_path(d, "i", "a/b.png").is_none()
        );
    }

    #[test]
    fn lru_is_bounded_and_refreshes() {
        let mut c = Lru::new(3);
        for i in 0..10 {
            c.put(&format!("k{i}"), i);
        }
        assert_eq!(c.len(), 3);
        assert!(c.peek("k9").is_some() && c.peek("k0").is_none());
        c.get("k7");
        c.put("new", 1);
        assert!(c.peek("k7").is_some() && c.peek("k8").is_none());
    }

    #[test]
    fn the_offset_is_a_plausible_zone() {
        assert!(local_offset(1_700_000_000).abs() <= 14 * 3600);
    }
}
