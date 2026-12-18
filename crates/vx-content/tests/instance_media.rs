use std::fs::{create_dir_all, write, File};
use std::time::{Duration, SystemTime};
use vx_content::instance_media::media_facts;

fn stamp(p: &std::path::Path, secs: u64) {
    File::open(p)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

#[test]
fn counts_and_cover_follow_newest_screenshot_then_newest_world_icon() {
    let t = tempfile::tempdir().unwrap();
    let shots = t.path().join("screenshots");
    create_dir_all(&shots).unwrap();
    for (name, at) in [("a.png", 100), ("b.png", 300), ("c.png", 200)] {
        write(shots.join(name), b"x").unwrap();
        stamp(&shots.join(name), at);
    }
    for (name, at) in [("Old", 10), ("New", 20)] {
        let w = t.path().join("saves").join(name);
        create_dir_all(&w).unwrap();
        write(w.join("icon.png"), b"x").unwrap();
        stamp(&w, at);
    }
    let v = media_facts(t.path());
    assert_eq!(
        (v["world_count"].as_u64(), v["screenshot_count"].as_u64()),
        (Some(2), Some(3))
    );
    assert_eq!(v["cover"], shots.join("b.png").to_string_lossy().as_ref());

    std::fs::remove_dir_all(&shots).unwrap();
    let v = media_facts(t.path());
    assert_eq!(v["screenshot_count"], 0);
    assert_eq!(
        v["cover"],
        t.path()
            .join("saves/New/icon.png")
            .to_string_lossy()
            .as_ref()
    );
    assert_eq!(
        media_facts(&t.path().join("missing"))["cover"],
        serde_json::Value::Null
    );
}
