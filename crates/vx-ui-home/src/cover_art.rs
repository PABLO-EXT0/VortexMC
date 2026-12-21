//! Cover art for instances without a picture of their own. Each id is mapped by a stable hash onto one of the
//! bundled wallpapers, so the same instance always gets the same cover, and the decode reuses the wallpaper bytes
//! and the cover-fit path that `builtin:<name>` covers use. No blur: the card wants the picture as it is.

use std::collections::HashMap;
use std::sync::Mutex;
use vx_ui_skin::cover::{CoverError, Picture};

/// The bundled wallpapers a generated cover can be, in the order the hash indexes them. Each name is also a
/// `builtin:<name>` cover.
pub const BUNDLED: [&str; 4] = ["aurora", "lakeside", "tropical-cove", "windmill-dusk"];

/// The encoded bytes of a bundled wallpaper by name. `None` for an unknown name.
pub fn bundled_bytes(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "aurora" => include_bytes!("../../vx-home/assets/wallpapers/aurora.webp"),
        "lakeside" => include_bytes!("../../vx-home/assets/wallpapers/lakeside.webp"),
        "tropical-cove" => include_bytes!("../../vx-home/assets/wallpapers/tropical-cove.webp"),
        "windmill-dusk" => include_bytes!("../../vx-home/assets/wallpapers/windmill-dusk.webp"),
        _ => return None,
    })
}

/// FNV-1a, then a splitmix finaliser so short ids spread evenly over every wallpaper.
/// Std's hasher is randomly seeded per process, so it is not used here.
fn seed_hash(seed: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let mut z = h;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The bundled wallpaper name an instance id gets as its generated cover. Same id, same name, on every run.
pub fn cover_name_for(id: &str) -> &'static str {
    BUNDLED[(seed_hash(id) % BUNDLED.len() as u64) as usize]
}

type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// Generated pictures keyed by (scene, width, height). Many instances share the same four scenes.
type CoverCache = HashMap<(String, u32, u32), Pixels>;

static CACHE: Mutex<Option<CoverCache>> = Mutex::new(None);

/// Cover-fits the bundled wallpaper `name` to `size` (centre crop, no blur).
fn decode(name: &str, size: (u32, u32)) -> Option<Pixels> {
    let bytes = bundled_bytes(name)?;
    let decoded =
        vx_ui_skin::wallpaper::load_blurred_bytes(&format!("builtin:{name}"), bytes, size, 0)?;
    Some(Pixels::clone_from_slice(
        &decoded.rgba,
        decoded.width,
        decoded.height,
    ))
}

/// The generated cover for an instance id, fitted to `size`. Each scene is shared at a given size.
/// Safe on a worker thread: the result is plain pixels, wrapped for Slint by `Picture::into_image`.
pub fn picture(id: &str, size: (u32, u32)) -> Picture {
    named(cover_name_for(id), size)
}

/// Reuse the same pixels for generated and explicitly selected built-in covers.
/// These are small card images, separate from the single window blur buffer.
pub(crate) fn named(name: &str, size: (u32, u32)) -> Picture {
    let (w, h) = (size.0.max(1), size.1.max(1));
    let source = format!("builtin:{name}");
    let key = (name.to_owned(), w, h);
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    let pixels = match cache.get(&key) {
        Some(hit) => Ok(hit.clone()),
        None => match decode(name, (w, h)) {
            Some(fresh) => {
                // Bound the number of canvas variants retained even after repeated size changes.
                if cache.len() >= BUNDLED.len() * 4 {
                    if let Some(old) = cache.keys().next().cloned() {
                        cache.remove(&old);
                    }
                }
                cache.insert(key, fresh.clone());
                Ok(fresh)
            }
            None => Err(CoverError::Unreadable),
        },
    };
    Picture { source, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_name_has_bytes_and_decodes() {
        for name in BUNDLED {
            assert!(bundled_bytes(name).is_some(), "{name} has no bytes");
            let pixels = decode(name, (64, 40)).expect("wallpaper decodes");
            assert_eq!((pixels.width(), pixels.height()), (64, 40));
        }
        assert!(bundled_bytes("not-a-wallpaper").is_none());
    }

    #[test]
    fn name_is_stable_for_an_id() {
        assert_eq!(cover_name_for("inst-alpha"), cover_name_for("inst-alpha"));
        // Pinned value: a change here means every existing instance would switch cover.
        assert_eq!(cover_name_for("northstar"), "windmill-dusk");
    }

    #[test]
    fn every_wallpaper_is_chosen_by_some_id() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..400 {
            seen.insert(cover_name_for(&format!("instance-{i}")));
        }
        assert_eq!(seen.len(), BUNDLED.len(), "chosen: {seen:?}");
    }

    #[test]
    fn picture_is_cached_sized_and_deterministic() {
        let a = picture("sky-factory", (279, 398));
        let b = picture("sky-factory", (279, 398));
        assert_eq!(a.source, b.source);
        let (pa, pb) = (a.pixels.expect("generated"), b.pixels.expect("generated"));
        assert_eq!((pa.width(), pa.height()), (279, 398));
        assert!(pa.as_slice() == pb.as_slice());
        assert!(pa
            .as_slice()
            .iter()
            .any(|v| v.r != 0 || v.g != 0 || v.b != 0));
    }

    #[test]
    fn picture_fills_any_requested_size_with_opaque_pixels() {
        for size in [(540, 398), (416, 158), (56, 56), (1, 1), (0, 0)] {
            let p = picture("lakeside", size).pixels.expect("generated");
            let expected = (size.0.max(1), size.1.max(1));
            assert_eq!((p.width(), p.height()), expected);
            assert!(p.as_slice().iter().all(|px| px.a == 0xFF));
        }
    }
}
