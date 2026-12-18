use std::fs::{create_dir_all, write, File};
use std::time::{Duration, SystemTime};
use vx_content::instance_media::{media_facts, MIN_COVER_WIDTH};

/// A PNG header of the given size: enough for the byte check, which reads no pixels.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0]);
    v.extend_from_slice(b"\x00\x00\x00\x00IEND\xaeB`\x82");
    v
}

fn stamp(p: &std::path::Path, secs: u64) {
    File::open(p)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

#[test]
fn cover_is_the_newest_wide_screenshot_and_worlds_never_stand_in() {
    let t = tempfile::tempdir().unwrap();
    let shots = t.path().join("screenshots");
    create_dir_all(&shots).unwrap();
    for (name, w, at) in [
        ("a.png", 640, 100),
        ("b.png", 640, 300),
        ("c.png", 640, 200),
    ] {
        write(shots.join(name), png(w, 360)).unwrap();
        stamp(&shots.join(name), at);
    }
    // the newest file is not an image: it is counted but never the cover
    write(shots.join("d.png"), b"not an image").unwrap();
    stamp(&shots.join("d.png"), 400);
    // the newest real picture is too small for a card: it is counted, never the cover
    write(shots.join("e.png"), png(320, 180)).unwrap();
    stamp(&shots.join("e.png"), 500);
    for (name, at) in [("Old", 10), ("New", 20)] {
        let w = t.path().join("saves").join(name);
        create_dir_all(&w).unwrap();
        write(w.join("icon.png"), png(64, 64)).unwrap();
        write(w.join("level.dat"), b"x").unwrap();
        stamp(&w, at);
    }
    // a folder without level.dat, and a hidden staging folder, are not worlds
    create_dir_all(t.path().join("saves/Half")).unwrap();
    create_dir_all(t.path().join("saves/.vortex-transfer-0a1b2c3d")).unwrap();
    let v = media_facts(t.path());
    assert_eq!(
        (v["world_count"].as_u64(), v["screenshot_count"].as_u64()),
        (Some(2), Some(5))
    );
    assert_eq!(v["cover"], shots.join("b.png").to_string_lossy().as_ref());

    // no usable screenshot: the world icon is too small to be a cover, so there is none
    std::fs::remove_dir_all(&shots).unwrap();
    let v = media_facts(t.path());
    assert_eq!(v["screenshot_count"], 0);
    assert_eq!(v["cover"], serde_json::Value::Null);
    assert_eq!(
        media_facts(&t.path().join("missing"))["cover"],
        serde_json::Value::Null
    );
}

#[test]
fn a_small_screenshot_is_not_used_as_the_cover() {
    let t = tempfile::tempdir().unwrap();
    let shots = t.path().join("screenshots");
    create_dir_all(&shots).unwrap();
    write(shots.join("small.png"), png(MIN_COVER_WIDTH - 1, 270)).unwrap();
    stamp(&shots.join("small.png"), 100);
    let v = media_facts(t.path());
    assert_eq!(v["screenshot_count"], 1);
    assert_eq!(v["cover"], serde_json::Value::Null);

    // exactly the minimum width is wide enough
    write(shots.join("edge.png"), png(MIN_COVER_WIDTH, 270)).unwrap();
    stamp(&shots.join("edge.png"), 200);
    assert_eq!(
        media_facts(t.path())["cover"],
        shots.join("edge.png").to_string_lossy().as_ref()
    );
}
