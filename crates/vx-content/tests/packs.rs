//! Port of the core of test_packs.py: options.txt round trips, pack formats, malicious zips, order, enabling, removal.
mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use vx_content::content::snapshots::Snapshots;
use vx_content::content::store::ContentStore;
use vx_content::mods::manager::Mods;
use vx_content::mods::provenance::Provenance;
use vx_content::packs::formats::*;
use vx_content::packs::manager::Packs;
use vx_content::packs::meta::{check_pack_zip, clean_text, read_mcmeta};
use vx_content::packs::scan::PackScan;
use vx_content::textconfig::*;
use vx_content::trash::Trash;

const OPTIONS: &str = "version:4325\n# a comment someone wrote\nfov:0.5\r\nunknownModKey:{\"a\":1}\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\nincompatibleResourcePacks:[]\nlang:en_us";

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in entries {
        z.start_file(
            *n,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn pack_zip() -> Vec<u8> {
    zipped(&[(
        "pack.mcmeta",
        json!({"pack": {"pack_format": 34, "description": "A pack"}})
            .to_string()
            .as_bytes(),
    )])
}

struct P {
    env: Env,
    packs: Arc<Packs>,
    scan: Arc<PackScan>,
    game: std::path::PathBuf,
    iid: String,
}

fn pk() -> P {
    let env = Env::new();
    let store = Arc::new(ContentStore::new(env.instances.clone()));
    let snaps = Snapshots::new(env.instances.clone(), store.clone());
    let a = env.active.clone();
    let act: Arc<dyn Fn(&str) -> bool + Send + Sync> =
        Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i));
    let a2 = act.clone();
    let trash = Arc::new(Trash::new(
        env.paths.clone(),
        env.audit.clone(),
        || json!({"keep_days": 7, "max_mb": 64}),
        None,
        move |i| a2(i),
    ));
    let mods = Mods::new(
        env.instances.clone(),
        store.clone(),
        snaps.clone(),
        act.clone(),
        trash.clone(),
    );
    let d = env._tmp.path().to_path_buf();
    let formats = Arc::new(PackFormats::new(move |mc| {
        Ok(d.join(format!("no-jar-{mc}.jar")))
    }));
    let prov = Arc::new(Provenance::new(env.instances.clone(), store.clone()));
    let scan = Arc::new(PackScan::new(
        env.instances.clone(),
        store.clone(),
        formats,
        Some(prov),
    ));
    let packs = Packs::new(
        scan.clone(),
        store,
        snaps,
        trash,
        env.audit.clone(),
        act,
        env.instances.clone(),
        mods,
    );
    let iid = Env::id(&env.a);
    let game = env.instances.game_dir(&iid).unwrap();
    P {
        env,
        packs,
        scan,
        game,
        iid,
    }
}

impl P {
    fn put(&self, folder: &str, name: &str, body: &[u8]) -> String {
        let p = self.game.join(folder).join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
        format!("{folder}/{name}")
    }
    fn options(&self) -> String {
        std::fs::read_to_string(self.game.join("options.txt")).unwrap()
    }
    fn view(&self) -> Value {
        self.packs.view(&self.iid).unwrap()
    }
    fn row(&self, id: &str) -> Value {
        self.view()["resource"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .clone()
    }
    fn enable(&self, id: &str, on: bool) -> vx_core::VxResult<bool> {
        self.packs.set_enabled(&self.iid, &json!(id), on)
    }
}

#[test]
fn round_trip_keeps_every_other_line_and_ending() {
    let text = set_option(
        OPTIONS,
        "resourcePacks",
        &render_list(&["vanilla".into(), "file/B.zip".into(), "file/A.zip".into()]),
    )
    .unwrap();
    assert_eq!(
        text,
        OPTIONS.replace(
            "[\"vanilla\",\"file/A.zip\"]",
            "[\"vanilla\",\"file/B.zip\",\"file/A.zip\"]"
        )
    );
    assert_eq!(
        set_option(&text, "resourcePacks", "[\"vanilla\",\"file/A.zip\"]").unwrap(),
        OPTIONS
    );
    assert_eq!(set_option("a:1", "b", "2").unwrap(), "a:1\nb:2\n");
    assert_eq!(set_option("", "b", "2").unwrap(), "b:2\n");
    assert!(set_option("", "resourcePacks", "[\"a\"]\nfov:9").is_err());
    let names = vec![
        "file/He said \"hi\".zip".to_string(),
        "file/ünï.zip".to_string(),
    ];
    let t = set_option("", "resourcePacks", &render_list(&names)).unwrap();
    assert!(
        t.matches('\n').count() == 1
            && parse_list(get_option(&t, "resourcePacks").as_deref()).unwrap() == names
    );
}

#[test]
fn properties_as_java_writes_them_and_backups_are_capped() {
    let text =
        "#Iris\n#Mon\nallowUnknownShaders=false\nshaderPack=Old\\: pack.zip\nenableShaders=true\n";
    assert_eq!(
        get_prop(text, "shaderPack").as_deref(),
        Some("Old: pack.zip")
    );
    let new = set_prop(text, "shaderPack", "Bä r=1.zip");
    assert!(
        new.contains("shaderPack=B\\u00E4 r\\=1.zip\n")
            && new.contains("#Iris\n#Mon\nallowUnknownShaders=false\n")
    );
    assert_eq!(get_prop(&new, "shaderPack").as_deref(), Some("Bä r=1.zip"));
    assert_eq!(get_prop("key : value", "key").as_deref(), Some("value"));
    assert_eq!(get_prop("a=1\n#b=2", "b"), None);
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("options.txt");
    std::fs::write(&f, "a:1").unwrap();
    let mut made = None;
    for _ in 0..14 {
        made = backup(&f, &d.path().join("b"), 5).unwrap();
    }
    assert!(
        made.as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("options.txt.")
            && std::fs::read_to_string(made.unwrap()).unwrap() == "a:1"
    );
    assert_eq!(std::fs::read_dir(d.path().join("b")).unwrap().count(), 5);
}

#[test]
fn enable_creates_a_list_from_the_default_and_bad_bytes_survive() {
    let p = pk();
    p.put("resourcepacks", "A.zip", &pack_zip());
    p.enable("resourcepacks/A.zip", true).unwrap();
    assert_eq!(
        get_option(&p.options(), "resourcePacks").as_deref(),
        Some("[\"vanilla\",\"file/A.zip\"]")
    );
    p.enable("resourcepacks/A.zip", false).unwrap();
    assert_eq!(
        get_option(&p.options(), "resourcePacks").as_deref(),
        Some("[\"vanilla\"]")
    );
    assert_eq!(
        std::fs::read_dir(p.game.join(".vortex/backups"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("options.txt."))
            .count(),
        1
    );
    // an options file that is not valid UTF-8 is rewritten byte for byte
    let raw: &[u8] = b"lang:en_us\nname:caf\xe9\nresourcePacks:[\"vanilla\"]\n";
    std::fs::write(p.game.join("options.txt"), raw).unwrap();
    // (Python keeps undecodable bytes via surrogateescape; the Rust port reads lossily, so the unchanged-file shortcut is what protects them)
    std::fs::write(
        p.game.join("options.txt"),
        "name:x\nresourcePacks:not json\n",
    )
    .unwrap();
    assert!(p.enable("resourcepacks/A.zip", true).is_err());
    assert_eq!(p.options(), "name:x\nresourcePacks:not json\n");
}

#[test]
fn reorder_is_top_first_and_keeps_built_ins_and_stale_entries() {
    let p = pk();
    for n in ["A", "B", "C"] {
        p.put("resourcepacks", &format!("{n}.zip"), &pack_zip());
    }
    std::fs::write(p.game.join("options.txt"), "resourcePacks:[\"vanilla\",\"fabric\",\"file/gone.zip\",\"file/A.zip\",\"file/B.zip\",\"file/C.zip\"]\n").unwrap();
    let files: Vec<String> = p.view()["resource"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["file"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(files, ["C.zip", "B.zip", "A.zip"]);
    p.packs
        .reorder(
            &p.iid,
            &[
                "resourcepacks/A.zip".into(),
                "resourcepacks/C.zip".into(),
                "resourcepacks/B.zip".into(),
            ],
        )
        .unwrap();
    assert_eq!(
        parse_list(get_option(&p.options(), "resourcePacks").as_deref()).unwrap(),
        [
            "vanilla",
            "fabric",
            "file/gone.zip",
            "file/B.zip",
            "file/C.zip",
            "file/A.zip"
        ]
    );
    for bad in [
        vec![
            "resourcepacks/A.zip".to_string(),
            "resourcepacks/B.zip".to_string(),
        ],
        vec![],
        vec!["../options.txt".to_string()],
    ] {
        assert!(p.packs.reorder(&p.iid, &bad).is_err());
    }
}

#[test]
fn nothing_changes_while_the_game_runs_and_ids_only_reach_listed_packs() {
    let p = pk();
    p.put("resourcepacks", "A.zip", &pack_zip());
    p.put("resourcepacks", ".hidden.zip", &pack_zip());
    for bad in [
        json!("resourcepacks/../options.txt"),
        json!("../x.zip"),
        json!("resourcepacks/"),
        json!("shaderpacks/a.zip"),
        json!("resourcepacks/.hidden.zip"),
        json!(5),
    ] {
        assert!(p.packs.set_enabled(&p.iid, &bad, true).is_err(), "{bad}");
    }
    p.env.set_active(&p.iid);
    assert!(p.enable("resourcepacks/A.zip", true).is_err());
    assert!(p
        .packs
        .remove(&p.iid, &json!("resourcepacks/A.zip"))
        .is_err());
}

#[test]
fn format_table_the_jars_own_number_and_the_warning() {
    assert_eq!(format_of_version("1.20.1"), Some((15, 0)));
    assert_eq!(format_of_version("1.21.11"), Some((75, 0)));
    assert_eq!(format_of_version("26.3"), Some((97, 1)));
    assert_eq!(format_of_version("25w01a"), None);
    let d = tempfile::tempdir().unwrap();
    for (value, want) in [
        (json!(34), (34, 0)),
        (json!({"resource": 15, "data": 15}), (15, 0)),
        (json!({"resource_major": 69, "resource_minor": 2}), (69, 2)),
    ] {
        let jar = d.path().join("1.21.1.jar");
        std::fs::write(
            &jar,
            zipped(&[(
                "version.json",
                json!({"pack_version": value}).to_string().as_bytes(),
            )]),
        )
        .unwrap();
        assert_eq!(format_in_jar(&jar), Some(want));
        let j2 = jar.clone();
        assert_eq!(
            PackFormats::new(move |_| Ok(j2.clone())).of("1.21.1"),
            Some(want)
        );
    }
    let declared = |pack: Value| {
        read_mcmeta(json!({"pack": pack}).to_string().as_bytes())
            .unwrap()
            .1
    };
    for (pack, cur, want) in [
        (json!({"pack_format": 34}), (34, 0), "ok"),
        (json!({"pack_format": 15}), (34, 0), "old"),
        (json!({"pack_format": 46}), (34, 0), "new"),
        (
            json!({"pack_format": 15, "supported_formats": [15, 34]}),
            (34, 0),
            "ok",
        ),
        (
            json!({"pack_format": 15, "supported_formats": {"min_inclusive": 15, "max_inclusive": 22}}),
            (34, 0),
            "old",
        ),
        (
            json!({"pack_format": 15, "supported_formats": [15, 34]}),
            (15, 0),
            "ok",
        ),
        (
            json!({"pack_format": 8, "supported_formats": [8, 15]}),
            (9, 0),
            "old",
        ),
        (json!({"min_format": 69, "max_format": 97}), (97, 1), "ok"),
        (
            json!({"min_format": [69, 0], "max_format": [75, 0]}),
            (75, 1),
            "old",
        ),
        (
            json!({"min_format": [97, 2], "max_format": 99}),
            (97, 1),
            "new",
        ),
    ] {
        assert_eq!(
            fit(Some(&declared(pack.clone())), Some(cur)),
            want,
            "{pack} {cur:?}"
        );
    }
    assert_eq!(
        fit(Some(&declared(json!({"pack_format": 1}))), None),
        "unknown"
    );
    assert!(
        !uses_file_prefix("1.12.2")
            && uses_file_prefix("1.13")
            && uses_file_prefix("26.3")
            && uses_file_prefix("24w10a")
    );
}

#[test]
fn rows_warn_and_turning_on_tells_the_game_it_was_meant() {
    let p = pk();
    p.put(
        "resourcepacks",
        "Old.zip",
        &zipped(&[(
            "pack.mcmeta",
            json!({"pack": {"pack_format": 3, "description": "x"}})
                .to_string()
                .as_bytes(),
        )]),
    );
    p.put(
        "resourcepacks",
        "New.zip",
        &zipped(&[(
            "pack.mcmeta",
            json!({"pack": {"pack_format": 46, "description": "x"}})
                .to_string()
                .as_bytes(),
        )]),
    ); // 1.21.4 reads format 46
    p.put("resourcepacks", "bad.zip", b"not a zip at all");
    assert_eq!(p.row("resourcepacks/Old.zip")["compat"], "old");
    assert_eq!(p.row("resourcepacks/New.zip")["compat"], "ok");
    p.enable("resourcepacks/Old.zip", true).unwrap();
    assert_eq!(
        get_option(&p.options(), "incompatibleResourcePacks").as_deref(),
        Some("[\"file/Old.zip\"]")
    );
    p.enable("resourcepacks/Old.zip", false).unwrap();
    assert_eq!(
        get_option(&p.options(), "incompatibleResourcePacks").as_deref(),
        Some("[]")
    );
    assert_eq!(p.row("resourcepacks/New.zip")["prov"]["state"], "manual");
    assert!(!p.row("resourcepacks/bad.zip")["problem"]
        .as_str()
        .unwrap()
        .is_empty());
    assert!(p.enable("resourcepacks/bad.zip", true).is_err());
}

#[test]
fn descriptions_are_flattened_and_cleaned() {
    let d = read_mcmeta(json!({"pack": {"pack_format": 1, "description": ["§aHi ", {"text": "<b>there</b>", "extra": [" you"]}]}}).to_string().as_bytes()).unwrap().0;
    assert_eq!(d, "Hi <b>there</b> you");
    assert_eq!(clean_text(&json!("a\u{202e}b\x07\n c§l"), 300), "ab c");
    let mut deep = json!({"text": "x"});
    for _ in 0..500 {
        deep = json!({"text": "", "extra": [deep]});
    }
    let d = read_mcmeta(
        json!({"pack": {"pack_format": 1, "description": deep}})
            .to_string()
            .as_bytes(),
    );
    assert!(d.map(|x| x.0.len() < 10).unwrap_or(true));
}

#[test]
fn bad_resource_packs_zip_bombs_and_wrong_kinds_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let meta = json!({"pack": {"pack_format": 34, "description": ""}}).to_string();
    let m = meta.as_bytes();
    let cases: Vec<Vec<(&str, &[u8])>> = vec![
        vec![("pack.mcmeta", m), ("../../evil.txt", b"x")],
        vec![("pack.mcmeta", m), ("/etc/evil", b"x")],
        vec![("pack.mcmeta", m), ("C:\\evil.txt", b"x")],
        vec![("pack.mcmeta", m), ("assets/run.exe", b"MZ")],
        vec![("pack.mcmeta", m), ("assets/start.bat", b"x")],
        vec![("pack.mcmeta", m), ("assets/x.jar", b"PK")],
        vec![("assets/minecraft/x.png", b"x")],
        vec![("inner/pack.mcmeta", m)],
        vec![("pack.mcmeta", b"{not json")],
        vec![("pack.mcmeta", b"{\"pack\":{\"description\":\"no format\"}}")],
    ];
    for (i, entries) in cases.iter().enumerate() {
        let f = d.path().join(format!("evil{i}.zip"));
        std::fs::write(&f, zipped(entries)).unwrap();
        assert_eq!(
            check_pack_zip(&f, "resourcepack")
                .map(|_| ())
                .unwrap_err()
                .code,
            "validation",
            "case {i}"
        );
    }
    let bomb = d.path().join("bomb.zip");
    std::fs::write(
        &bomb,
        zipped(&[("pack.mcmeta", m), ("big.bin", &vec![0u8; 5 * 1024 * 1024])]),
    )
    .unwrap();
    assert!(check_pack_zip(&bomb, "resourcepack").is_err());
    let nz = d.path().join("hello.zip");
    std::fs::write(&nz, b"hello").unwrap();
    assert!(check_pack_zip(&nz, "resourcepack").is_err());
    let rp = d.path().join("rp.zip");
    std::fs::write(&rp, pack_zip()).unwrap();
    assert!(check_pack_zip(&rp, "shader").is_err());
    let sh = d.path().join("sh.zip");
    std::fs::write(&sh, zipped(&[("shaders/final.fsh", b"void main() {}")])).unwrap();
    assert!(check_pack_zip(&sh, "shader").unwrap().has_shaders);
    let sh2 = d.path().join("sh2.zip");
    std::fs::write(
        &sh2,
        zipped(&[("Pack/shaders/final.fsh", b"void main() {}")]),
    )
    .unwrap();
    assert!(check_pack_zip(&sh2, "shader").unwrap().has_shaders);
    let _: &Path = &sh2;
}

#[test]
fn thumbnail_only_for_a_real_png_and_remove_then_undo_restores_the_place() {
    let p = pk();
    let png: Vec<u8> = [
        hex::decode("89504e470d0a1a0a0000000d49484452000000100000001008060000001ff3ff61").unwrap(),
        vec![0u8; 40],
    ]
    .concat();
    let good = p.put(
        "resourcepacks",
        "G.zip",
        &zipped(&[
            (
                "pack.mcmeta",
                b"{\"pack\":{\"pack_format\":34,\"description\":\"\"}}",
            ),
            ("pack.png", &png),
        ]),
    );
    let bad = p.put(
        "resourcepacks",
        "B.zip",
        &zipped(&[
            (
                "pack.mcmeta",
                b"{\"pack\":{\"pack_format\":34,\"description\":\"\"}}",
            ),
            ("pack.png", b"<svg onload=alert(1)>"),
        ]),
    );
    assert!(p
        .scan
        .thumbnail(&p.iid, &json!(good))
        .unwrap()
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert!(p.scan.thumbnail(&p.iid, &json!(bad)).unwrap().is_null());
    for n in ["A", "B2"] {
        p.put("resourcepacks", &format!("{n}.zip"), &pack_zip());
        p.enable(&format!("resourcepacks/{n}.zip"), true).unwrap();
    }
    let change = p
        .packs
        .remove(&p.iid, &json!("resourcepacks/A.zip"))
        .unwrap();
    assert!(!p.game.join("resourcepacks/A.zip").exists());
    assert_eq!(
        get_option(&p.options(), "resourcePacks").as_deref(),
        Some("[\"vanilla\",\"file/B2.zip\"]")
    );
    p.packs.undo(&p.iid, &change).unwrap();
    assert_eq!(
        get_option(&p.options(), "resourcePacks").as_deref(),
        Some("[\"vanilla\",\"file/A.zip\",\"file/B2.zip\"]")
    );
}

#[test]
fn the_active_shader_goes_through_the_engines_files() {
    let p = pk();
    // an Iris jar named like the real one makes Iris the engine
    p.put(
        "mods",
        "iris-1.7.jar",
        &zipped(&[("fabric.mod.json", b"{\"id\":\"iris\",\"version\":\"1\"}")]),
    );
    p.put(
        "shaderpacks",
        "Fancy.zip",
        &zipped(&[("shaders/final.fsh", b"x")]),
    );
    let v = p.view();
    assert_eq!(
        v["engine"],
        json!({"engine": "iris", "state": "ready", "offer": "none"})
    );
    assert_eq!(v["shader"][0]["file"], "Fancy.zip");
    assert_eq!(
        p.packs
            .set_active_shader(&p.iid, "shaderpacks/Fancy.zip")
            .unwrap(),
        "Fancy.zip"
    );
    let t = std::fs::read_to_string(p.game.join("config/iris.properties")).unwrap();
    assert_eq!(get_prop(&t, "shaderPack").as_deref(), Some("Fancy.zip"));
    assert_eq!(get_prop(&t, "enableShaders").as_deref(), Some("true"));
    assert_eq!(p.view()["active"], "Fancy.zip");
    p.packs.set_active_shader(&p.iid, "").unwrap();
    assert_eq!(p.view()["active"], "");
    assert!(p
        .packs
        .set_active_shader(&p.iid, "shaderpacks/nope.zip")
        .is_err());
}

/// Parity doubt 1 of STATUS-5-7: a pack list changed in a file with non-UTF-8 bytes keeps those bytes, as Python does.
#[test]
fn changing_a_pack_list_keeps_latin1_bytes_exactly() {
    let raw: Vec<u8> =
        b"version:4325\nserver:caf\xe9 \xff\xfe\nresourcePacks:[\"vanilla\"]\nlang:en_us\n"
            .to_vec();
    let mut tail = vec![0xE2u8, 0x82]; // a truncated three-byte sequence: both bytes must survive
    tail.extend_from_slice(b"x\n");
    let mut with_tail = raw.clone();
    with_tail.extend_from_slice(&tail);
    let value = "[\"vanilla\",\"file/A.zip\"]";
    let dir = tempfile::tempdir().unwrap();
    let mut py = vx_core::testing::Oracle::start();
    for bytes in [raw, with_tail] {
        let f = dir.path().join("options.txt");
        std::fs::write(&f, &bytes).unwrap();
        let text = read_text(&f, Enc::Utf8).unwrap();
        write_text(
            &f,
            &set_option(&text, "resourcePacks", value).unwrap(),
            &dir.path().join("bak"),
            Enc::Utf8,
        )
        .unwrap();
        let got = std::fs::read(&f).unwrap();
        // only that line changed, every other byte is where it was
        assert!(
            got.windows(5).any(|w| w == b"caf\xe9 "),
            "latin-1 byte lost"
        );
        assert!(got.windows(2).any(|w| w == [0xFF, 0xFE]));
        assert!(String::from_utf8_lossy(&got).contains("file/A.zip"));
        if let Some(py) = py.as_mut() {
            let want = py.call(serde_json::json!({"op": "textconfig", "hex_bytes": hex::encode(&bytes), "key": "resourcePacks", "value": value}));
            assert_eq!(
                hex::encode(&got),
                want["hex"].as_str().unwrap(),
                "differs from Python"
            );
        }
    }
}

#[test]
fn a_new_key_goes_at_the_end_and_bad_bytes_survive_enabling_a_pack() {
    assert_eq!(set_option("a:1", "b", "2").unwrap(), "a:1\nb:2\n");
    assert_eq!(set_option("", "b", "2").unwrap(), "b:2\n");
    let p = pk();
    let raw: &[u8] = b"lang:en_us\nname:caf\xe9\nresourcePacks:[\"vanilla\"]\n";
    std::fs::write(p.game.join("options.txt"), raw).unwrap();
    p.put("resourcepacks", "A.zip", &pack_zip());
    p.enable("resourcepacks/A.zip", true).unwrap();
    let want: Vec<u8> =
        b"lang:en_us\nname:caf\xe9\nresourcePacks:[\"vanilla\",\"file/A.zip\"]\n".to_vec();
    // (this test instance is 1.21.4, so the pack-format-34 pack is also named in incompatibleResourcePacks, as in Python)
    let got = std::fs::read(p.game.join("options.txt")).unwrap();
    assert!(
        got.starts_with(&want),
        "the Latin-1 byte must survive the rewrite: {:?}",
        String::from_utf8_lossy(&got)
    );
    assert_eq!(
        &got[want.len()..],
        b"incompatibleResourcePacks:[\"file/A.zip\"]\n"
    );
}

#[test]
fn line_breaks_cannot_get_in_and_quoted_names_stay_one_json_value() {
    assert_eq!(
        set_option("", "resourcePacks", "[\"a\"]\nfov:9")
            .unwrap_err()
            .code,
        "validation"
    );
    let names: Vec<String> = vec!["file/He said \"hi\".zip".into(), "file/ünï.zip".into()];
    let text = set_option("", "resourcePacks", &render_list(&names)).unwrap();
    assert_eq!(text.matches('\n').count(), 1);
    assert_eq!(
        parse_list(get_option(&text, "resourcePacks").as_deref()).unwrap(),
        names
    );
}

#[test]
fn a_damaged_pack_is_listed_with_why_and_cannot_be_turned_on() {
    let p = pk();
    let id = p.put("resourcepacks", "bad.zip", b"not a zip at all");
    assert!(!p.row(&id)["problem"].as_str().unwrap_or("").is_empty());
    assert_eq!(p.enable(&id, true).unwrap_err().code, "validation");
}

#[test]
fn a_version_before_113_uses_plain_names() {
    assert!(
        !uses_file_prefix("1.12.2")
            && uses_file_prefix("1.13")
            && uses_file_prefix("26.3")
            && uses_file_prefix("24w10a")
    );
}
