//! The hostile-archive corpus: every archive below must be refused by the instance-zip review with the SAME error code and
//! message as Python (tools/rust_ledger/py_oracle.py `zip_review`), and an install attempt on it must create nothing.
//! The archives are written byte by byte (tests/common `raw_zip`) so they can lie about sizes, carry link attributes,
//! set the encrypted flag and use names no zip library would write.

mod common;
use common::*;
use serde_json::{json, Value};
use vx_core::testing::Oracle;

fn jar(name: &str) -> E {
    e(name, b"PK")
}

fn many(n: usize) -> Vec<E> {
    (0..n)
        .map(|i| e(&format!("minecraft/mods/m{i}.jar"), b""))
        .collect()
}

fn bomb() -> E {
    let x = e("minecraft/mods/bomb.bin", &vec![0u8; 64 * 1024 * 1024]).deflated();
    assert!(
        x.size.unwrap() as u64 > 1000 * x.data.len() as u64,
        "the bomb must exceed the ratio cap"
    );
    x
}

fn with(extra: Vec<E>) -> Vec<u8> {
    let mut v = good_instance();
    v.extend(extra);
    raw_zip(&v)
}

fn corpus() -> Vec<(&'static str, Vec<u8>)> {
    // --- traversal and absolute paths
    let mut c: Vec<(&'static str, Vec<u8>)> =
        vec![("slip_dotdot_root", with(vec![e("../evil.txt", b"x")]))];
    c.push((
        "slip_dotdot_inside_game",
        with(vec![e("minecraft/../../evil.txt", b"x")]),
    ));
    c.push((
        "slip_deep_dotdot",
        with(vec![e("minecraft/mods/../../../x", b"x")]),
    ));
    c.push((
        "slip_backslash",
        with(vec![e("minecraft\\..\\..\\evil.txt", b"x")]),
    ));
    c.push(("absolute_unix", with(vec![e("/abs/evil.txt", b"x")])));
    c.push(("absolute_windows_drive", with(vec![e("C:/evil.txt", b"x")])));
    c.push((
        "absolute_windows_drive_backslash",
        with(vec![e("C:\\Users\\x\\evil.txt", b"x")]),
    ));
    c.push((
        "unc_path",
        with(vec![e("\\\\server\\share\\evil.txt", b"x")]),
    ));
    c.push((
        "dot_component",
        with(vec![e("minecraft/./mods/a.jar", b"x")]),
    ));
    c.push((
        "empty_component",
        with(vec![e("minecraft//mods/a.jar", b"x")]),
    ));
    c.push(("absolute_directory_entry", with(vec![e("/abs/", b"")])));
    c.push(("dotdot_directory_entry", with(vec![e("../up/", b"")])));
    // --- links
    c.push((
        "symlink_to_etc",
        with(vec![e("minecraft/saves/World/link", b"/etc").link()]),
    ));
    c.push((
        "symlink_to_parent",
        with(vec![e("minecraft/mods/up", b"..").link()]),
    ));
    // --- duplicates and flags
    c.push((
        "duplicate_exact",
        with(vec![
            jar("minecraft/mods/a.jar"),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    c.push((
        "duplicate_case",
        with(vec![
            jar("minecraft/mods/Dup.jar"),
            jar("minecraft/mods/dup.jar"),
        ]),
    ));
    c.push((
        "duplicate_after_backslash",
        with(vec![
            jar("minecraft/mods\\b.jar"),
            jar("minecraft/mods/b.jar"),
        ]),
    ));
    c.push((
        "encrypted",
        with(vec![jar("minecraft/mods/secret.jar").flags(1)]),
    ));
    // --- Windows names and characters
    for (label, name) in [
        ("device_con", "minecraft/mods/CON.jar"),
        ("device_aux_dir", "minecraft/aux/x.txt"),
        ("device_com1", "minecraft/config/com1.txt"),
        ("device_nul_upper", "minecraft/NUL"),
        ("device_lpt9", "minecraft/mods/LPT9.cfg"),
        ("trailing_dot", "minecraft/mods/a.jar."),
        ("trailing_space", "minecraft/mods/a.jar "),
        ("char_lt", "minecraft/mods/a<b>.jar"),
        ("char_colon", "minecraft/mods/a:b.jar"),
        ("char_question", "minecraft/mods/q?.jar"),
        ("char_pipe", "minecraft/mods/a|b.jar"),
        ("char_control", "minecraft/mods/a\u{1}b.jar"),
    ] {
        c.push((label, with(vec![jar(name)])));
    }
    c.push(("empty_name_after_nul", with(vec![jar("\0minecraft/x")])));
    c.push((
        "path_too_long",
        with(vec![jar(&format!(
            "minecraft/mods/{}.jar",
            "a".repeat(260)
        ))]),
    ));
    c.push((
        "component_too_long",
        with(vec![jar(&format!(
            "minecraft/mods/{}.jar",
            "b".repeat(210)
        ))]),
    ));
    // --- bombs and caps
    c.push(("ratio_bomb", with(vec![bomb()])));
    let mut huge = e("minecraft/mods/huge.bin", b"x").deflated();
    huge.size = Some(0x8000_0000);
    c.push(("member_declared_2gib", with(vec![huge])));
    let mut total = good_instance();
    total.extend((0..7).map(|i| {
        e(&format!("minecraft/mods/big{i}.bin"), &vec![1u8; 1_200_000]).declared(1 << 30, 1_200_000)
    }));
    c.push(("total_over_6gib", raw_zip(&total)));
    c.push(("too_many_files", raw_zip(&many(50_001))));
    // --- VortexMC's own folder
    c.push((
        "reserved_vortex_folder",
        with(vec![e("minecraft/.vortex/content.json", b"{}")]),
    ));
    c.push((
        "reserved_vortex_folder_case",
        with(vec![e("minecraft/.VorteX/x", b"x")]),
    ));
    // --- unreadable or oversized descriptions
    c.push((
        "instance_json_broken",
        raw_zip(&[
            e("instance.json", b"{not json"),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    c.push((
        "instance_json_bad_utf8",
        raw_zip(&[
            e("instance.json", &[0xff, 0xfe, 0x00]),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    c.push((
        "instance_json_too_large",
        raw_zip(&[
            e("instance.json", &vec![b' '; 300 * 1024]),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    c.push((
        "instance_json_bad_crc",
        raw_zip(&[
            e("instance.json", b"{}").bad_crc(),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    c.push((
        "mmc_pack_broken",
        raw_zip(&[e("mmc-pack.json", b"[[["), jar("minecraft/mods/a.jar")]),
    ));
    c.push((
        "mmc_pack_bad_utf8",
        raw_zip(&[
            e("mmc-pack.json", &[0xc3, 0x28]),
            jar("minecraft/mods/a.jar"),
        ]),
    ));
    // --- not an instance at all
    c.push(("no_game_files", raw_zip(&[e("readme.txt", b"hello")])));
    c.push(("empty_archive", raw_zip(&[])));
    c.push(("only_a_directory", raw_zip(&[e("minecraft/", b"")])));
    c.push((
        "game_folder_without_files",
        raw_zip(&[e("minecraft/", b""), e("instance.json", b"{}")]),
    ));
    c.push(("not_a_zip", b"this is not a zip file at all".to_vec()));
    let ok = raw_zip(&good_instance());
    c.push(("truncated_zip", ok[..ok.len() - 30].to_vec()));
    c.push(("zero_bytes", vec![]));
    c
}

fn shape(r: vx_core::VxResult<Value>) -> Value {
    match r {
        Ok(mut v) => {
            v["handle"] = json!("h"); // Python's oracle uses a fixed handle
            json!({"ok": v})
        }
        Err(e) => json!({"err": {"code": e.code, "message": e.message}}),
    }
}

#[test]
fn every_hostile_archive_is_refused_with_pythons_error() {
    let Some(mut oracle) = Oracle::start() else {
        return;
    };
    let env = Env::new();
    let dir = tempfile::tempdir().unwrap();
    let items = corpus();
    assert!(
        items.len() >= 25,
        "the corpus must hold at least 25 archives, has {}",
        items.len()
    );
    let mut bad = vec![];
    for (label, bytes) in &items {
        let path = dir.path().join(format!("{label}.zip"));
        std::fs::write(&path, bytes).unwrap();
        let want = oracle
            .call(json!({"op": "zip_review", "path": path.to_string_lossy(), "name": "evil.zip"}));
        assert!(
            want.get("err").is_some(),
            "{label}: Python must refuse it, got {want}"
        );
        let picked = env.files.from_disk(&path).unwrap();
        let handle = picked["handle"].as_str().unwrap().to_string();
        let got = shape(env.zip.review(&handle));
        if got != want {
            bad.push(format!("{label}: {}", differing(&got, &want)));
        }
        // an install attempt on the same handle creates nothing and leaves no scratch folder behind
        let options = serde_json::Map::from_iter([
            ("accept_programs".to_string(), json!(true)),
            ("mc_version".to_string(), json!("1.21.1")),
        ]);
        assert!(
            env.zip.prepare_install(&handle, &options).is_err(),
            "{label}: install must refuse too"
        );
        assert_eq!(
            env.instance_dirs(),
            Vec::<String>::new(),
            "{label}: an instance appeared"
        );
        assert_eq!(
            env.tmp_leftovers(),
            Vec::<String>::new(),
            "{label}: scratch left behind"
        );
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ:\n{}",
        bad.len(),
        items.len(),
        bad.join("\n")
    );
}

#[test]
fn the_reference_instance_zip_is_accepted_so_the_corpus_is_not_refusing_everything() {
    let Some(mut oracle) = Oracle::start() else {
        return;
    };
    let env = Env::new();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("good.zip");
    std::fs::write(&path, raw_zip(&good_instance())).unwrap();
    let want = oracle
        .call(json!({"op": "zip_review", "path": path.to_string_lossy(), "name": "good.zip"}));
    assert!(want.get("ok").is_some(), "{want}");
    let handle = env.files.from_disk(&path).unwrap()["handle"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(shape(env.zip.review(&handle)), want);
}

/// Archives that look odd but that Python accepts (it neutralises them): Rust must accept them the same way.
#[test]
fn odd_but_neutralised_archives_are_accepted_like_python() {
    let Some(mut oracle) = Oracle::start() else {
        return;
    };
    let env = Env::new();
    let dir = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        // a NUL ends the name: this is the file mods/a, nothing else
        ("nul_byte", with(vec![jar("minecraft/mods/a\0b.jar")])),
        // a directory entry that claims to be a link has no files to unpack
        ("link_flag_on_directory", with(vec![e("minecraft/saves/", b"").link()])),
        // programs are allowed through review (the person is asked), they are not hostile by themselves
        ("program_in_game_folder", with(vec![e("minecraft/run.sh", b"#!/bin/sh"), e("minecraft/Evil.exe", b"MZ")])),
        // non-ASCII without the UTF-8 flag is read as cp437, exactly like Python
        ("cp437_name", with(vec![e("minecraft/mods/caf\u{c3}\u{a9}.jar", b"x")])),
        ("one_top_folder", raw_zip(&[e("Pack/minecraft/mods/a.jar", b"x"), e("Pack/instance.json", br#"{"name":"Wrapped","mc_version":"1.20.1"}"#)])),
        ("prism_layout", raw_zip(&[e("mmc-pack.json", br#"{"formatVersion":1,"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"47.3.0"},{"uid":"com.x.thing"}]}"#),
            e("instance.cfg", b"name=From Prism\nOverrideJavaLocation=true\nJavaPath=/evil/java\nPreLaunchCommand=rm -rf /\nOverrideJavaArgs=true\nJvmArgs=-Xmx1G -javaagent:evil.jar\n"), e(".minecraft/options.txt", b"x")])),
        ("bare_game_folder", raw_zip(&[e("mods/a.jar", b"x"), e("saves/W/level.dat", b"x")])),
    ];
    let mut bad = vec![];
    for (label, bytes) in &cases {
        let path = dir.path().join(format!("{label}.zip"));
        std::fs::write(&path, bytes).unwrap();
        let want = oracle.call(json!({"op": "zip_review", "path": path.to_string_lossy(), "name": format!("{label}.zip")}));
        let handle = env.files.from_disk(&path).unwrap()["handle"]
            .as_str()
            .unwrap()
            .to_string();
        let got = shape(env.zip.review(&handle));
        if got != want {
            bad.push(format!("{label}: {}", differing(&got, &want)));
        }
        assert!(
            want.get("ok").is_some(),
            "{label}: Python must accept it, got {want}"
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The keys that differ, with both values: a short failure message.
fn differing(a: &Value, b: &Value) -> String {
    match (a.as_object(), b.as_object()) {
        (Some(x), Some(y)) if x.len() == 1 && y.len() == 1 && x.keys().eq(y.keys()) => {
            let k = x.keys().next().unwrap();
            differing(&x[k], &y[k])
        }
        (Some(x), Some(y)) => x
            .keys()
            .chain(y.keys())
            .filter(|k| x.get(*k) != y.get(*k))
            .map(|k| {
                format!(
                    "{k}: rust {} / python {}",
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null)
                )
            })
            .collect::<Vec<_>>()
            .join("; "),
        _ => format!("rust {a} / python {b}"),
    }
}
