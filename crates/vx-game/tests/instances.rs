//! Ports of test_instance_icons.py and the instance parts of test_accounts_instances.py, plus risky_settings.
use base64::Engine;
use serde_json::{json, Map, Value};
use vx_game::instances::{icons, risky, CreateSpec, Instances};

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in data {
        c ^= *b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
    let mut v = (body.len() as u32).to_be_bytes().to_vec();
    let mut tail = kind.to_vec();
    tail.extend(body);
    v.extend(&tail);
    v.extend(crc32(&tail).to_be_bytes());
    v
}

fn png(w: u32, h: u32) -> Vec<u8> {
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;
    let mut rows = vec![];
    for _ in 0..h {
        rows.extend([0u8]);
        for _ in 0..w {
            rows.extend([0x10, 0x80, 0xd0, 0xff]);
        }
    }
    let mut z = ZlibEncoder::new(vec![], Compression::default());
    z.write_all(&rows).unwrap();
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(chunk(b"IHDR", &ihdr));
    out.extend(chunk(b"IDAT", &z.finish().unwrap()));
    out.extend(chunk(b"IEND", b""));
    out
}

fn b64(d: &[u8]) -> Value {
    json!(base64::engine::general_purpose::STANDARD.encode(d))
}

fn make(i: &Instances, name: &str) -> Value {
    i.create(CreateSpec {
        name: &json!(name),
        mc_version: "1.20.1",
        memory_mb: &json!(4096),
        kind: "vanilla",
        loader: "",
        loader_version: "",
        channel: "nightly",
        fast: false,
    })
    .unwrap()
}

fn patch(k: &str, v: Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert(k.into(), v);
    m
}

#[test]
fn keys_are_checked_and_the_two_sets_do_not_overlap() {
    assert_eq!(icons::check_key(&json!("")).unwrap(), "");
    assert_eq!(icons::check_key(&Value::Null).unwrap(), "");
    for k in ["star", "workbench", "custom"] {
        assert_eq!(icons::check_key(&json!(k)).unwrap(), k);
    }
    for bad in [
        json!("../x"),
        json!("custom:Pic"),
        json!("STAR"),
        json!(1),
        json!("star "),
        json!("evil"),
    ] {
        assert!(icons::check_key(&bad).is_err(), "{bad}");
    }
    assert!(icons::GLYPHS.iter().all(|g| !icons::BLOCKS.contains(g)));
}

#[test]
fn a_bad_picture_is_refused_and_nothing_is_written() {
    let d = tempfile::tempdir().unwrap();
    let big = json!(b64(&png(16, 16)).as_str().unwrap().repeat(5000));
    for bad in [
        json!("!!notbase64"),
        b64(&[b"GIF89a".to_vec(), vec![b'x'; 40]].concat()),
        b64(&png(512, 512)),
        json!(""),
        big,
        json!(7),
    ] {
        assert_eq!(icons::save(d.path(), &bad).unwrap_err().code, "validation");
    }
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn a_picture_is_stored_under_a_fixed_name_and_read_back() {
    let d = tempfile::tempdir().unwrap();
    icons::save(d.path(), &b64(&png(16, 16))).unwrap();
    let names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(names, ["icon.png"]);
    assert!(icons::data_url(d.path()).starts_with("data:image/png;base64,"));
    icons::remove(d.path());
    assert_eq!(icons::data_url(d.path()), "");
}

#[test]
fn the_instance_keeps_its_icon_and_custom_needs_a_picture() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let i = make(&s, "Alpha");
    let id = i["id"].as_str().unwrap();
    assert_eq!(
        s.update(id, &patch("icon", json!("flame"))).unwrap()["icon"],
        "flame"
    );
    assert_eq!(s.get(id).unwrap()["icon"], "flame");
    assert!(s.update(id, &patch("icon", json!("custom"))).is_err());
    assert_eq!(
        s.set_icon_picture(id, &b64(&png(16, 16))).unwrap()["icon"],
        "custom"
    );
    assert!(s.icon_picture(id).starts_with("data:image/png"));
    assert_eq!(
        s.update(id, &patch("icon", json!("star"))).unwrap()["icon"],
        "star"
    );
    assert!(!s.icon_picture(id).is_empty());
    s.delete(id).unwrap();
    assert!(!d.path().join(id).exists());
}

#[test]
fn rename_changes_the_display_name_only_and_settings_are_validated() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let i = make(&s, "Alpha");
    let id = i["id"].as_str().unwrap();
    let got = s.update(id, &patch("name", json!("Beta"))).unwrap();
    assert!(
        got["name"] == "Beta"
            && got["id"] == id
            && d.path().join(id).is_dir()
            && s.game_dir(id).unwrap().is_dir()
    );
    for bad in [json!(""), json!("  "), json!("x".repeat(65))] {
        assert!(s.update(id, &patch("name", bad)).is_err());
    }
    assert!(s
        .update(id, &patch("memory_mb", json!(100)))
        .unwrap_err()
        .message
        .contains("from 512 to 262144"));
    assert!(s.update(id, &patch("memory_mb", json!(4096.5))).is_err());
    assert!(s.update(id, &patch("width", json!(100))).is_err());
    assert_eq!(
        s.update(id, &patch("width", Value::Null)).unwrap()["width"],
        0
    );
    assert!(s
        .update(id, &patch("jvm_args", json!("-Xmx1G 'unclosed")))
        .unwrap_err()
        .message
        .starts_with("JVM arguments:"));
    assert!(s
        .update(id, &patch("nope", json!(1)))
        .unwrap_err()
        .message
        .contains("Unknown instance setting"));
    assert!(s.get("../x").is_err());
    assert_eq!(s.get("missing-1").unwrap_err().code, "not_found");
}

#[test]
fn the_play_log_keeps_recent_sessions_only() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let id = make(&s, "Log")["id"].as_str().unwrap().to_string();
    assert!(s.recent_play().is_empty()); // counted from when the log was added: old totals are not invented
    std::fs::write(d.path().join("playtime.json"), "[[1000, 50]]").unwrap();
    s.record_play(&id, 90.0);
    s.record_play(&id, 0.4);
    let log = s.recent_play();
    assert_eq!(log.iter().map(|(_, secs)| *secs).collect::<Vec<_>>(), [90]);
    assert_eq!(s.list().1, Vec::<String>::new()); // the log file is not a broken instance
    std::fs::write(d.path().join("playtime.json"), "{broken").unwrap();
    s.record_play(&id, 10.0);
    assert_eq!(s.recent_play().len(), 1);
}

#[test]
fn create_list_and_play_stats() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let a = make(&s, "Alpha Pack!");
    assert!(a["id"].as_str().unwrap().starts_with("alpha-pack-"));
    let b = make(&s, "Beta");
    s.record_play(b["id"].as_str().unwrap(), 90.0);
    s.record_play(b["id"].as_str().unwrap(), 30.0);
    let got = s.get(b["id"].as_str().unwrap()).unwrap();
    assert!(
        got["sessions"] == 2
            && got["playtime_s"] == 120
            && got["longest_session_s"] == 90
            && got["last_played"].is_f64()
    );
    std::fs::create_dir_all(d.path().join("broken")).unwrap();
    std::fs::write(d.path().join("broken/instance.json"), "{nope").unwrap();
    let (found, broken) = s.list();
    assert_eq!(found[0]["name"], "Beta");
    assert_eq!(broken, ["broken"]);
    assert!(s
        .create(CreateSpec {
            name: &json!(""),
            mc_version: "1",
            memory_mb: &json!(4096),
            kind: "vanilla",
            loader: "",
            loader_version: "",
            channel: "nightly",
            fast: false
        })
        .is_err());
    let h = s
        .create(CreateSpec {
            name: &json!("H"),
            mc_version: "26.3",
            memory_mb: &json!(4096),
            kind: "horizon",
            loader: "",
            loader_version: "",
            channel: "native",
            fast: false,
        })
        .unwrap();
    assert!(
        h["horizon_channel"] == "native"
            && h["horizon_build"] == ""
            && h["horizon_auto_update"] == false
    );
    // a pre-channel horizon instance settles once: mods mean Native
    let old = make(&s, "Old");
    let oid = old["id"].as_str().unwrap();
    let mut raw = old.clone();
    raw["type"] = json!("horizon");
    vx_core::fsutil::write_json(&d.path().join(oid).join("instance.json"), &raw, false).unwrap();
    std::fs::create_dir_all(s.game_dir(oid).unwrap().join("horizon-mods")).unwrap();
    std::fs::write(s.game_dir(oid).unwrap().join("horizon-mods/a.hmod"), b"x").unwrap();
    assert_eq!(s.get(oid).unwrap()["horizon_channel"], "native");
    assert_eq!(
        vx_core::fsutil::read_json(&d.path().join(oid).join("instance.json")).unwrap()
            ["horizon_channel"],
        "native"
    );
}

#[test]
fn risky_settings_need_a_yes_and_clearing_never_asks() {
    let cur = json!({"java_path": "", "jvm_args": ""});
    let p = |k: &str, v: &str| patch(k, json!(v));
    let e = risky::require_confirmed(&p("java_path", "/opt/j/bin/java"), &cur, false).unwrap_err();
    assert_eq!(e.code, "confirm_required");
    assert_eq!(e.to_value()["details"]["risks"][0]["field"], "java_path");
    assert!(risky::require_confirmed(&p("java_path", "/opt/j/bin/java"), &cur, true).is_ok());
    assert!(
        risky::require_confirmed(&p("java_path", ""), &json!({"java_path": "/x"}), false)
            .unwrap()
            .is_empty()
    );
    assert!(
        risky::require_confirmed(&p("java_path", "/x"), &json!({"java_path": "/x"}), false)
            .unwrap()
            .is_empty()
    );
    let r = risky::assess(&p("jvm_args", "-Xmx2G -javaagent:/tmp/a.jar"), &cur);
    assert_eq!(r[0]["level"], "red");
    assert_eq!(r[0]["args"][0]["arg"], "-javaagent:/tmp/a.jar");
    assert_eq!(
        risky::assess(&p("jvm_args", "-Xmx2G"), &cur)[0]["level"],
        "amber"
    );
}

// --- test_hardening.py: instance files ----------------------------------------------------------------------------
#[test]
fn id_checks_do_not_accept_a_trailing_newline() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    assert!(s.dir("abc").is_ok());
    assert!(s.dir("abc\n").is_err());
}

#[test]
fn a_damaged_instance_comes_back() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let data = make(&s, "World");
    let id = data["id"].as_str().unwrap();
    s.update(id, &patch("memory_mb", json!(2048))).unwrap();
    let file = d.path().join(id).join("instance.json");
    std::fs::write(&file, "{").unwrap();
    assert_eq!(s.get(id).unwrap()["id"], id);
    let again: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(again["id"], id, "the good copy was written back");
}

#[test]
fn odd_values_in_instance_files_do_not_break_the_list() {
    let d = tempfile::tempdir().unwrap();
    let s = Instances::new(d.path());
    let a = make(&s, "A");
    let mut odd = a.clone();
    odd["last_played"] = json!("soon");
    odd["name"] = json!(5);
    std::fs::write(
        d.path()
            .join(a["id"].as_str().unwrap())
            .join("instance.json"),
        odd.to_string(),
    )
    .unwrap();
    make(&s, "B");
    assert_eq!(s.list().0.len(), 2);
}
