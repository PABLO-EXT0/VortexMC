//! tests/test_horizon_shots.py: Horizon screenshots. Ids not paths, hostile files, caps, live changes, delete and undo,
//! latest, thumbnails, zip export.

mod hz;

use hz::{err, ok, Fx};
use serde_json::{json, Value};
use std::path::PathBuf;
use vx_content::screenshots::shot_id;
#[cfg(unix)]
use vx_core::imagecheck::{image_facts, MAX_BYTES};
use vx_core::imagecheck::{parse_head, MAX_SIDE};

struct BoxT {
    _d: tempfile::TempDir,
    app: vx_shell::app::App,
    fx: Fx,
    iid: String,
    folder: PathBuf,
}

/// the `box` fixture: a Horizon instance with its screenshots folder
fn boxed() -> Option<BoxT> {
    let fx = Fx::start()?;
    let d = tempfile::tempdir().unwrap();
    let app = hz::app(&d.path().join("home"));
    let made = app
        .launch
        .instances
        .create(vx_game::instances::CreateSpec {
            name: &json!("H"),
            mc_version: "26.3",
            memory_mb: &json!(4096),
            kind: "horizon",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false,
        })
        .unwrap();
    let iid = made["id"].as_str().unwrap().to_string();
    let folder = app
        .launch
        .instances
        .game_dir(&iid)
        .unwrap()
        .join("screenshots");
    std::fs::create_dir_all(&folder).unwrap();
    Some(BoxT {
        _d: d,
        app,
        fx,
        iid,
        folder,
    })
}

macro_rules! boxed {
    () => {
        match boxed() {
            Some(b) => b,
            None => return,
        }
    };
}

impl BoxT {
    fn png(&self, w: u32, h: u32) -> Vec<u8> {
        hz::unb64(&self.fx.call("worldfx", "png", json!([w, h]), json!({})))
    }
    fn list(&self) -> Vec<Value> {
        ok(&self.app, "list_screenshots", json!([self.iid]))
            .as_array()
            .unwrap()
            .clone()
    }
    fn shots(&self) -> &vx_content::screenshots::Screenshots {
        &self.app.content.screenshots
    }
}

fn jpeg(w: u16, h: u16) -> Vec<u8> {
    let mut v = b"\xff\xd8\xff\xe0\x00\x04\x00\x00\xff\xc0\x00\x0b\x08".to_vec();
    v.extend(h.to_be_bytes());
    v.extend(w.to_be_bytes());
    v.extend(b"\x01\x01\x11\x00");
    v.extend([0u8; 8]);
    v.extend(b"\xff\xd9");
    v
}

fn ihdr(w: u32, h: u32, tail: usize) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend(13u32.to_be_bytes());
    v.extend(b"IHDR");
    v.extend(w.to_be_bytes());
    v.extend(h.to_be_bytes());
    v.extend(b"\x08\x06\0\0\0");
    v.extend(vec![0u8; tail]);
    v
}

#[test]
fn horizon_lists_its_own_folder() {
    let b = boxed!();
    std::fs::write(b.folder.join("2026-11-05_20.00.00.png"), b.png(1920, 1080)).unwrap();
    let rows = b.list();
    assert_eq!(
        rows.iter().map(|r| r["name"].clone()).collect::<Vec<_>>(),
        vec![json!("2026-11-05_20.00.00.png")]
    );
    assert_eq!(rows[0]["width"], 1920);
}

#[test]
fn bridge_takes_ids_never_paths() {
    let b = boxed!();
    std::fs::write(b.folder.join("a.png"), b.png(16, 9)).unwrap();
    std::fs::write(b.folder.parent().unwrap().join("secret.png"), b.png(16, 9)).unwrap();
    for bad in [
        json!("a.png"),
        json!("../secret.png"),
        json!("/etc/passwd"),
        json!("z".repeat(24)),
        json!("0".repeat(24)),
        json!(""),
        Value::Null,
        json!(5),
        json!(["a.png"]),
    ] {
        err(&b.app, "delete_screenshot", json!([b.iid, bad]));
        assert!(b.shots().served(&b.iid, &vx_content::pystr(&bad)).is_none());
    }
    assert!(b.folder.join("a.png").is_file());
    assert_eq!(
        b.shots().file(&b.iid, &json!(shot_id("a.png"))).unwrap(),
        b.folder.join("a.png")
    );
}

#[test]
fn hostile_files_are_not_listed_or_served() {
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "html.png",
            [b"<script>alert(1)</script>".to_vec(), vec![b'x'; 40]].concat(),
        ),
        ("empty.png", vec![]),
        ("svg.jpg", b"<svg onload=alert(1)>".to_vec()),
        ("jpeg-as.png", jpeg(16, 9)),
        ("png-as.jpg", Vec::new()), // filled below with worldfx.png()
        ("huge.png", ihdr(MAX_SIDE + 1, 4, 20)),
        ("bomb.png", ihdr(16000, 16000, 20)),
        ("zero.png", ihdr(0, 0, 0)),
        ("badjpeg.jpg", b"\xff\xd8\xff\xe0\x00\x01".to_vec()),
    ];
    for (name, body) in cases {
        let b = boxed!();
        let body = if name == "png-as.jpg" {
            b.png(16, 9)
        } else {
            body
        };
        std::fs::write(b.folder.join(name), body).unwrap();
        assert!(b.list().is_empty(), "{name}");
        assert!(b.shots().served(&b.iid, &shot_id(name)).is_none(), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn size_cap_and_links() {
    let b = boxed!();
    let big = b.folder.join("big.png");
    std::fs::write(&big, b.png(16, 9)).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&big)
        .unwrap()
        .set_len(MAX_BYTES + 1)
        .unwrap();
    assert!(image_facts(&big, None).is_none());
    let out = b._d.path().join("outside.png");
    std::fs::write(&out, b.png(16, 9)).unwrap();
    std::os::unix::fs::symlink(&out, b.folder.join("link.png")).unwrap();
    std::fs::create_dir_all(b.folder.join("debug")).unwrap();
    std::fs::write(b.folder.join("debug/atlas.png"), b.png(16, 9)).unwrap();
    assert!(b.list().is_empty());
}

#[test]
fn a_picture_being_written_waits_then_appears() {
    let b = boxed!();
    // the service with a clock the test moves (Python sets `_clock` on the live one)
    let now = std::sync::Arc::new(std::sync::Mutex::new(1000.0));
    let mut shots = vx_content::screenshots::Screenshots::new(
        b.app.launch.instances.clone(),
        b.app.content.trash.clone(),
        None,
    );
    let n2 = now.clone();
    shots.clock = Box::new(move || *n2.lock().unwrap());
    let path = b.folder.join("new.png");
    let full = b.png(16, 9);
    std::fs::write(&path, &full[..full.len() - 12]).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(999))
        .unwrap();
    assert!(shots.list(&b.iid, 1000).unwrap().is_empty());
    *now.lock().unwrap() = 2000.0;
    assert_eq!(shots.list(&b.iid, 1000).unwrap().len(), 1); // never finished: shown anyway after a while, the browser copes
}

#[test]
fn live_add_changes_the_signature() {
    let b = boxed!();
    let first = ok(&b.app, "screenshots_signature", json!([b.iid]));
    assert_eq!(ok(&b.app, "screenshots_signature", json!([b.iid])), first);
    std::fs::write(b.folder.join("b.png"), b.png(16, 9)).unwrap();
    let second = ok(&b.app, "screenshots_signature", json!([b.iid]));
    assert_ne!(second, first);
    assert_eq!(b.list().len(), 1);
}

#[test]
fn delete_goes_to_trash_with_its_hdr_copy_and_undo_brings_both() {
    let b = boxed!();
    std::fs::write(b.folder.join("a.png"), b.png(16, 9)).unwrap();
    std::fs::write(b.folder.join("a-hdr.png"), b.png(16, 9)).unwrap();
    let rows = b.list();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["hdr"], true);
    let ids = ok(&b.app, "delete_screenshot", json!([b.iid, rows[0]["id"]]));
    assert_eq!(ids.as_array().unwrap().len(), 2);
    assert_eq!(std::fs::read_dir(&b.folder).unwrap().count(), 0);
    for i in ids.as_array().unwrap() {
        ok(&b.app, "restore_trash", json!([i]));
    }
    let mut names: Vec<String> = std::fs::read_dir(&b.folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["a-hdr.png", "a.png"]);
}

#[test]
fn an_orphan_hdr_copy_is_listed() {
    let b = boxed!();
    std::fs::write(b.folder.join("a-hdr.png"), b.png(16, 9)).unwrap();
    assert_eq!(
        b.list()
            .iter()
            .map(|r| r["name"].clone())
            .collect::<Vec<_>>(),
        vec![json!("a-hdr.png")]
    );
}

#[test]
fn bulk_delete_is_all_or_nothing_on_a_bad_id() {
    let b = boxed!();
    std::fs::write(b.folder.join("a.png"), b.png(16, 9)).unwrap();
    let good = b.list()[0]["id"].clone();
    err(
        &b.app,
        "delete_screenshots",
        json!([b.iid, [good, "f".repeat(24)]]),
    );
    assert!(b.folder.join("a.png").is_file());
    err(&b.app, "delete_screenshots", json!([b.iid, []]));
    err(&b.app, "delete_screenshots", json!([b.iid, "x"]));
    ok(&b.app, "delete_screenshots", json!([b.iid, [good]]));
    assert!(!b.folder.join("a.png").exists());
}

#[test]
fn latest_is_the_newest_and_the_home_pin_is_gone() {
    let b = boxed!();
    assert!(b.shots().latest(&b.iid).unwrap().is_none());
    std::fs::write(b.folder.join("old.png"), b.png(16, 9)).unwrap();
    std::fs::File::options()
        .write(true)
        .open(b.folder.join("old.png"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(100))
        .unwrap();
    std::fs::write(b.folder.join("new.png"), b.png(16, 9)).unwrap();
    assert_eq!(
        b.shots().latest(&b.iid).unwrap().unwrap()["name"],
        "new.png"
    );
    // The Home picture pin went with the hero picture: a screenshot becomes the app background through set_background.
    let names = vx_shell::registered_methods();
    assert!(
        !names.contains(&"set_screenshot_wallpaper")
            && !names.contains(&"get_screenshot_wallpaper")
    );
}

#[test]
fn thumbnails_are_checked_and_cached_in_the_data_folder() {
    let b = boxed!();
    std::fs::write(b.folder.join("a.png"), b.png(16, 9)).unwrap();
    let sid = shot_id("a.png");
    for bad in [
        json!("not base64!"),
        json!(hz::b64(&b.png(16, 9))),
        json!(hz::b64(&jpeg(4000, 4000))),
        json!(hz::b64(&vec![b'x'; 400000])),
        json!(5),
    ] {
        err(&b.app, "put_screenshot_thumb", json!([b.iid, sid, bad]));
    }
    ok(
        &b.app,
        "put_screenshot_thumb",
        json!([b.iid, sid, hz::b64(&jpeg(480, 270))]),
    );
    assert_eq!(b.list()[0]["thumb"], true);
    let found = b.shots().served(&b.iid, &format!("{sid}.thumb")).unwrap();
    assert!(found.is_file() && found.starts_with(b.app.ctx.paths.cache_dir()));
    err(
        &b.app,
        "put_screenshot_thumb",
        json!([b.iid, "../x", hz::b64(&jpeg(16, 9))]),
    );
    std::fs::write(b.folder.join("a.png"), b.png(32, 32)).unwrap(); // the file changed: the old thumbnail no longer counts
    assert_eq!(b.list()[0]["thumb"], false);
}

#[test]
fn export_zip_cleans_names() {
    let b = boxed!();
    std::fs::write(b.folder.join("ok name.png"), b.png(16, 9)).unwrap();
    std::fs::write(b.folder.join("ev il%$&.png"), b.png(16, 9)).unwrap();
    let out = b._d.path().join("shots.zip");
    let ids: Vec<Value> = b
        .shots()
        .list(&b.iid, 1000)
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(b.shots().export_zip(&b.iid, &json!(ids), &out).unwrap(), 2);
    let z = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let names: Vec<String> = z.file_names().map(String::from).collect();
    assert!(names
        .iter()
        .all(|n| !n.contains('/') && !n.contains('\\') && !n.starts_with('.')));
    assert_eq!(
        names.iter().collect::<std::collections::HashSet<_>>().len(),
        2
    );
    assert!(b
        .shots()
        .export_zip(&b.iid, &json!(["f".repeat(24)]), &b._d.path().join("x.zip"))
        .is_err());
    assert!(!b._d.path().join("x.zip").exists());
}

#[test]
fn save_needs_a_window() {
    let b = boxed!();
    std::fs::write(b.folder.join("a.png"), b.png(16, 9)).unwrap();
    let sid = shot_id("a.png");
    err(&b.app, "save_screenshot_as", json!([b.iid, sid]));
    err(&b.app, "export_screenshots", json!([b.iid, [sid]]));
}

#[test]
fn head_parser_reads_real_shapes() {
    let Some(fx) = Fx::start() else { return };
    let png = hz::unb64(&fx.call("worldfx", "png", json!([7, 5]), json!({})));
    assert_eq!(parse_head(&png), Some(("png", 7, 5)));
    assert_eq!(parse_head(&jpeg(7, 5)), Some(("jpeg", 7, 5)));
    assert_eq!(
        parse_head(&[b"GIF89a".as_slice(), &[0u8; 30]].concat()),
        None
    );
}
