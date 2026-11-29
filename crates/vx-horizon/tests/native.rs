//! tests/test_horizon_native.py: reading files, signatures, the registry and build planning. Nothing here compiles or
//! runs a mod.

#[path = "../../vx-net/tests/fake/mod.rs"]
mod fake;
#[path = "../../vx-shell/tests/hz/fx.rs"]
mod fxio;

use fxio::Fx;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_horizon::build as hb;
use vx_horizon::buildenv::{parse_progress, scrubbed_env};
use vx_horizon::bundle::{self, Native};
use vx_horizon::minisign;
use vx_horizon::pipeline::{repin, sync, Builder};
use vx_horizon::store::{read_enabled, set_enabled, ModStore};
use vx_horizon::toolchain::{host_target, linux_command, linux_gaps, Toolchain, ToolchainManager};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const MIX: &str = "cccccccccccccccccccccccccccccccccccccccc";

macro_rules! fx {
    () => {
        match Fx::start() {
            Some(f) => f,
            None => return,
        }
    };
}

fn write_zip(path: &Path, entries: &[(&str, &str)]) -> PathBuf {
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap();
    path.to_path_buf()
}

fn native(id: &str, horizon: &str, hooks: Option<i64>, mixins: &str) -> Native {
    Native {
        id: id.into(),
        version: "1".into(),
        game: "26.3".into(),
        horizon: horizon.into(),
        mixins: mixins.into(),
        hooks,
        crates: false,
        unsupported: vec![],
    }
}

fn read(p: &Path) -> vx_core::VxResult<bundle::Info> {
    bundle::read_file(p)
}

fn bad(p: &Path, needle: &str) {
    let e = read(p).unwrap_err();
    assert_eq!(e.code, "bad_mod_file", "{}", e.message);
    assert!(
        needle.is_empty() || needle.split('|').any(|n| e.message.contains(n)),
        "{} lacks {needle}",
        e.message
    );
}

fn tmp() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

// --- reading files ---
#[test]
fn a_good_bundle_reads() {
    let fx = fx!();
    let d = tmp();
    let info = read(&fx.hnmod(&d.path().join("zoom.hnmod"), json!({"hooks": 2}))).unwrap();
    let n = info.native.as_ref().unwrap();
    assert_eq!(
        (
            info.kind.as_str(),
            info.id.as_str(),
            n.horizon.as_str(),
            n.hooks
        ),
        ("native", "zoom", A, Some(2))
    );
    assert_eq!(info.sha256.len(), 64);
}

#[test]
fn zip_slip_paths_are_refused() {
    let fx = fx!();
    let d = tmp();
    for name in [
        "../evil.rs",
        "mixins/zoom/../../evil.rs",
        "/etc/passwd",
        "mixins\\zoom\\x.rs",
        "C:/evil.rs",
        "mixins/zoom//x.rs",
        "mixins/zoom/./x.rs",
    ] {
        let p = fx.hnmod(
            &d.path().join("bad.hnmod"),
            json!({"extra": {name: "fn evil() {}"}}),
        );
        bad(&p, "");
    }
}

#[test]
fn a_symlink_entry_is_refused() {
    let fx = fx!();
    let d = tmp();
    let path = fx.hnmod(&d.path().join("bad.hnmod"), json!({}));
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    let mut w = zip::ZipWriter::new_append(f).unwrap();
    w.add_symlink(
        "mixins/zoom/link.rs",
        "/etc/passwd",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    w.finish().unwrap();
    bad(&path, "link");
}

#[test]
fn files_outside_the_rules_are_refused() {
    let fx = fx!();
    let d = tmp();
    for name in [
        "mixins/other/x.rs",
        "build.sh",
        "mixins/zoom/run.sh",
        "mixins/zoom/a/b/script.py",
        "mod.wasm",
        "mixins/zoom/lib.so",
    ] {
        bad(
            &fx.hnmod(&d.path().join("bad.hnmod"), json!({"extra": {name: "x"}})),
            "unexpected",
        );
    }
}

#[test]
fn a_duplicate_path_is_refused_even_by_case() {
    let fx = fx!();
    let d = tmp();
    bad(
        &fx.hnmod(
            &d.path().join("bad.hnmod"),
            json!({"extra": {"mixins/zoom/A.rs": "a", "mixins/zoom/a.rs": "b"}}),
        ),
        "twice",
    );
}

#[test]
fn size_caps() {
    let fx = fx!();
    let d = tmp();
    let many: serde_json::Map<String, Value> = (0..=bundle::MAX_NATIVE_ENTRIES)
        .map(|i| (format!("mixins/zoom/f{i}.rs"), json!("")))
        .collect();
    bad(
        &fx.hnmod(&d.path().join("many.hnmod"), json!({"extra": many})),
        "too many",
    );
    let path = fx.hnmod(&d.path().join("bomb.hnmod"), json!({}));
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    let mut w = zip::ZipWriter::new_append(f).unwrap();
    w.start_file(
        "mixins/zoom/data/big.bin",
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated),
    )
    .unwrap();
    w.write_all(&vec![0u8; 65 * 1024 * 1024]).unwrap();
    w.finish().unwrap();
    bad(&path, "too much|bomb");
}

#[test]
fn manifest_rules() {
    let fx = fx!();
    let d = tmp();
    for change in [
        json!({"id": "../x"}),
        json!({"id": "Zoom"}),
        json!({"horizon": "main"}),
        json!({"horizon": "A".repeat(40)}),
        json!({"mixins": "abc"}),
        json!({"schema": 2}),
        json!({"hooks": 0}),
        json!({"hooks": true}),
        json!({"surprise": 1}),
        json!({"version": ""}),
    ] {
        bad(
            &fx.hnmod(&d.path().join("bad.hnmod"), json!({"manifest": change})),
            "",
        );
    }
}

#[test]
fn the_two_manifests_must_agree() {
    let d = tmp();
    let native_json = json!({"schema": 1, "id": "zoom", "version": "1", "game": "26.3", "horizon": A, "mixins": MIX}).to_string();
    let toml = format!(
        "[mod]\nid = \"zoom\"\nversion = \"1\"\n[compatibility]\nhorizon_revision = \"{B}\"\n"
    );
    let p = write_zip(
        &d.path().join("bad.hnmod"),
        &[
            ("horizon-native.json", &native_json),
            ("mixins/zoom/horizon-mixin.toml", &toml),
        ],
    );
    bad(&p, "different Horizon commits");
}

#[test]
fn unsupported_tables_are_named_and_not_installed() {
    let fx = fx!();
    let d = tmp();
    let path = fx.hnmod(
        &d.path().join("trait.hnmod"),
        json!({"mixin_extra": "[api]\npath = \"api\"\n"}),
    );
    assert_eq!(
        read(&path).unwrap().native.unwrap().unsupported,
        vec!["a trait mod ([api])"]
    );
    let e = ModStore::new(d.path().join("game"))
        .add(&path, &json!({"source": "local"}), "")
        .unwrap_err();
    assert!(e.code == "bad_mod_file" && e.message.contains("cannot build yet"));
}

#[test]
fn unpack_only_writes_inside() {
    let fx = fx!();
    let d = tmp();
    let path = fx.hnmod(
        &d.path().join("zoom.hnmod"),
        json!({"extra": {"mixins/zoom/data/a.txt": "hello"}}),
    );
    bundle::unpack_native(&path, &d.path().join("out")).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.path().join("out/mixins/zoom/data/a.txt")).unwrap(),
        "hello"
    );
}

#[test]
fn other_kinds() {
    let d = tmp();
    let p = d.path();
    let content = write_zip(
        &p.join("c.hmod"),
        &[
            (
                "horizon-mod.toml",
                "id = \"blocks\"\nversion = \"1\"\ncapabilities = [\"registries\"]\n",
            ),
            ("assets/blocks/a/b.json", "{}"),
        ],
    );
    assert_eq!(read(&content).unwrap().kind, "content");
    assert_eq!(
        read(&write_zip(
            &p.join("s.hshader"),
            &[
                ("horizon-shaders.toml", "id = \"glow\"\nversion = \"1\"\n"),
                ("a.wgsl", "")
            ]
        ))
        .unwrap()
        .kind,
        "shader"
    );
    bad(
        &write_zip(
            &p.join("n.hmod"),
            &[("horizon-native.json", "{}"), ("horizon-mod.toml", "")],
        ),
        "native code",
    );
    bad(
        &write_zip(
            &p.join("x.hmod"),
            &[
                ("horizon-mod.toml", "id = \"a\"\nversion = \"1\"\n"),
                ("run.sh", ""),
            ],
        ),
        "unexpected",
    );
    std::fs::write(p.join("junk.hnmod"), b"not a zip").unwrap();
    bad(&p.join("junk.hnmod"), "not a readable");
}

#[test]
fn pack_overrides_are_limited() {
    let d = tmp();
    let head = "format = 1\nid = \"cozy\"\nversion = \"1\"\n";
    assert_eq!(
        read(&write_zip(
            &d.path().join("ok.hpack"),
            &[
                ("horizon-modpack.toml", head),
                ("overrides/options.txt", "")
            ]
        ))
        .unwrap()
        .kind,
        "pack"
    );
    bad(
        &write_zip(
            &d.path().join("bad.hpack"),
            &[
                ("horizon-modpack.toml", head),
                ("overrides/horizon-native-mods/evil.hnmod", ""),
            ],
        ),
        "may not",
    );
}

#[cfg(unix)]
#[test]
fn a_folder_becomes_a_checked_file() {
    let d = tmp();
    let src = d.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("horizon-mixin.toml"),
        format!(
            "[mod]\nid = \"dev\"\nversion = \"1\"\n[compatibility]\nhorizon_revision = \"{A}\"\n"
        ),
    )
    .unwrap();
    std::fs::write(src.join("hook.rs"), "fn hook() {}").unwrap();
    let info = bundle::pack_folder(&src, &d.path().join("dev.hnmod"), MIX).unwrap();
    assert_eq!(
        (info.id.as_str(), info.native.unwrap().mixins.as_str()),
        ("dev", MIX)
    );
    std::os::unix::fs::symlink("/etc/passwd", src.join("link.rs")).unwrap();
    let e = bundle::pack_folder(&src, &d.path().join("dev2.hnmod"), MIX).unwrap_err();
    assert!(e.code == "bad_mod_file" && e.message.contains("link"));
}

// --- horizon-mods.txt ---
#[test]
fn enable_list_keeps_other_lines() {
    let d = tmp();
    std::fs::write(
        d.path().join("horizon-mods.txt"),
        "# note\nmod.a:true\nother:1\nmod.b:false\n",
    )
    .unwrap();
    set_enabled(d.path(), "c", true).unwrap();
    set_enabled(d.path(), "a", false).unwrap();
    let text = std::fs::read_to_string(d.path().join("horizon-mods.txt")).unwrap();
    assert_eq!(
        read_enabled(d.path()).into_iter().collect::<Vec<_>>(),
        vec!["c"]
    );
    assert!(text.contains("# note") && text.contains("other:1"));
}

#[test]
fn store_places_files_and_toggles() {
    let fx = fx!();
    let d = tmp();
    let store = ModStore::new(d.path().join("game"));
    store
        .add(
            &fx.hnmod(&d.path().join("x.hnmod"), json!({})),
            &json!({"source": "local"}),
            "",
        )
        .unwrap();
    assert!(d
        .path()
        .join("game/horizon-native-mods/zoom.hnmod")
        .is_file());
    assert_eq!(
        store
            .enabled_native()
            .unwrap()
            .iter()
            .map(|(_, n, _)| n.id.clone())
            .collect::<Vec<_>>(),
        vec!["zoom"]
    );
    store
        .toggle("horizon-native-mods/zoom.hnmod", false)
        .unwrap();
    assert!(store.enabled_native().unwrap().is_empty());
    for b in [
        "../x.hnmod",
        "horizon-native-mods/../../x.hnmod",
        "instance.json",
        "horizon-native-mods/a/b.hnmod",
    ] {
        assert!(store.toggle(b, true).is_err(), "{b}");
    }
}

#[test]
fn a_broken_file_that_is_on_stops_the_build_and_is_listed() {
    let fx = fx!();
    let d = tmp();
    let store = ModStore::new(d.path().join("game"));
    store
        .add(
            &fx.hnmod(&d.path().join("x.hnmod"), json!({})),
            &json!({"source": "local"}),
            "",
        )
        .unwrap();
    std::fs::write(
        d.path().join("game/horizon-native-mods/zoom.hnmod"),
        b"garbage",
    )
    .unwrap();
    assert!(vx_core::bridge::truthy(&store.rows()[0]["error"]));
    assert_eq!(store.enabled_native().unwrap_err().code, "bad_mod_file");
}

// --- minisign ---
#[test]
fn signature_verifies() {
    let fx = fx!();
    let key = minisign::read_key(&fx.call("nativefx", "public_key", json!([]), json!({}))).unwrap();
    for prehashed in [true, false] {
        assert_eq!(
            minisign::check(
                b"file",
                &json!(fx.minisig(b"file", json!({"prehashed": prehashed}))),
                &key
            )
            .unwrap(),
            "timestamp:1"
        );
    }
}

#[test]
fn bad_signatures_fail() {
    let fx = fx!();
    let key = minisign::read_key(&fx.call("nativefx", "public_key", json!([]), json!({}))).unwrap();
    let good = fx.minisig(b"file", json!({}));
    let fails = |data: &[u8], sig: Value, needle: &str| {
        let e = minisign::check(data, &sig, &key).unwrap_err();
        assert_eq!(e.code, "bad_signature");
        assert!(e.message.contains(needle), "{}", e.message);
    };
    fails(b"other", json!(good), "");
    fails(
        b"file",
        json!(fx.minisig(b"file", json!({"key_id": {"b64": fxio::b64(b"87654321")}}))),
        "different key",
    );
    fails(
        b"file",
        json!(good.replace("timestamp:1", "timestamp:2")),
        "trusted comment",
    );
    fails(
        b"file",
        json!(fx.minisig(b"file", json!({"seed": {"b64": fxio::b64(&[1u8; 32])}}))),
        "",
    );
    for junk in [json!(""), json!("x\ny"), Value::Null, json!(5)] {
        fails(b"file", junk, "");
    }
}

// --- planning ---
#[test]
fn mismatch_names_mods_and_commits() {
    let e = hb::resolve_commit(
        &[
            native("zoom", A, None, MIX),
            native("minimap", B, None, MIX),
            native("hud", A, None, MIX),
        ],
        &|| Ok("x".into()),
        "",
        None,
        "",
    )
    .unwrap_err();
    assert_eq!(e.code, "commit_mismatch");
    assert!(
        e.message.contains("zoom") && e.message.contains("minimap") && e.message.contains(&A[..7])
    );
    assert_eq!(
        Value::Object(e.details.clone())["groups"],
        json!([{"commit": &A[..7], "mods": ["hud", "zoom"]}, {"commit": &B[..7], "mods": ["minimap"]}])
    );
}

#[test]
fn hook_mods_do_not_pin() {
    assert_eq!(
        hb::resolve_commit(
            &[native("zoom", A, None, MIX), native("hud", B, Some(1), MIX)],
            &|| Ok("x".into()),
            "",
            None,
            ""
        )
        .unwrap(),
        A
    );
    assert_eq!(
        hb::resolve_commit(
            &[native("hud", B, Some(1), MIX)],
            &|| Ok("game".into()),
            "",
            None,
            ""
        )
        .unwrap(),
        "game"
    );
}

#[test]
fn newest_mixins_wins() {
    let dates: HashMap<String, String> = [
        ("1".repeat(40), "2026-01-01T00:00:00Z".to_string()),
        ("2".repeat(40), "2026-03-01T00:00:00Z".to_string()),
    ]
    .into();
    let get = |r: &str| Ok(dates.get(r).cloned().unwrap_or_default());
    let mods = [
        native("a", A, None, &"1".repeat(40)),
        native("b", A, None, &"2".repeat(40)),
    ];
    assert_eq!(hb::resolve_mixins(&mods, &get).unwrap(), "2".repeat(40));
    assert_eq!(hb::resolve_mixins(&[], &get).unwrap(), hb::MIXINS_DEFAULT);
}

#[test]
fn cache_key_covers_everything_and_ignores_order() {
    let p = |a: &str, b: &str| (a.to_string(), b.to_string());
    let ab = [p("a", "1"), p("b", "2")];
    let base = hb::cache_key(A, MIX, "1.99.1", "performance", &ab);
    assert_eq!(
        base,
        hb::cache_key(A, MIX, "1.99.1", "performance", &[p("b", "2"), p("a", "1")])
    );
    let others = [
        hb::cache_key(B, MIX, "1.99.1", "performance", &ab),
        hb::cache_key(A, A, "1.99.1", "performance", &ab),
        hb::cache_key(A, MIX, "1.99.2", "performance", &ab),
        hb::cache_key(A, MIX, "1.99.1", "release", &ab),
        hb::cache_key(A, MIX, "1.99.1", "performance", &[p("a", "1"), p("b", "3")]),
        hb::cache_key(A, MIX, "1.99.1", "performance", &[p("a", "1")]),
    ];
    assert!(!others.contains(&base));
    assert_eq!(
        others
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        others.len()
    );
    assert!(hb::VERSION.is_match(&hb::version_name(A, &base)));
}

#[test]
fn record_compares_exact_hashes() {
    let d = tmp();
    std::fs::write(
        d.path().join(hb::RECORD),
        json!({"mods": [{"id": "a", "sha256": "1"}]}).to_string(),
    )
    .unwrap();
    std::fs::write(d.path().join(".installed"), "").unwrap();
    let record = hb::read_record(d.path());
    let p = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert!(hb::record_matches(record.as_ref(), &[p("a", "1")]));
    assert!(
        !hb::record_matches(record.as_ref(), &[p("a", "2")])
            && !hb::record_matches(record.as_ref(), &[])
            && !hb::record_matches(None, &[p("a", "1")])
    );
}

#[test]
fn a_mods_crate_may_not_add_packages() {
    let base = "[[package]]\nname = \"serde\"\nversion = \"1\"\nsource = \"registry+x\"\nchecksum = \"a\"\n";
    assert!(hb::locked_crates_only(
        base,
        &format!("{base}[[package]]\nname = \"local\"\nversion = \"1\"\n")
    )
    .unwrap()
    .is_empty());
    assert_eq!(hb::locked_crates_only(base, &format!("{base}[[package]]\nname = \"evil\"\nversion = \"9\"\nsource = \"registry+x\"\nchecksum = \"b\"\n")).unwrap(), vec!["evil 9"]);
}

#[test]
fn hooks_version_is_read() {
    assert_eq!(
        hb::hooks_in("pub(crate) const NATIVE_HOOKS_API: u32 = 412;"),
        Some(412)
    );
    assert_eq!(hb::hooks_in("nothing"), None);
}

// --- tools ---
#[test]
fn cargo_output_is_parsed() {
    assert_eq!(
        parse_progress("   Compiling tokio v1.2.3"),
        Some((Some("tokio".into()), None))
    );
    assert_eq!(
        parse_progress("    Building [=====>  ] 120/384: horizon"),
        Some((None, Some((120, 384))))
    );
    assert_eq!(parse_progress("warning: unused"), None);
}

#[test]
fn environment_is_an_allow_list() {
    let d = tmp();
    let t = d.path();
    let chain = Toolchain {
        dir: t.join("rust"),
    };
    let environ: HashMap<String, String> = [
        ("PATH", "/home/me/.cargo/bin:/usr/bin"),
        ("HOME", "/home/me"),
        ("GITHUB_TOKEN", "s"),
        ("VORTEX_CF_API_KEY", "s"),
        ("AWS_SECRET_ACCESS_KEY", "s"),
        ("SSH_AUTH_SOCK", "/s"),
        ("DBUS_SESSION_BUS_ADDRESS", "x"),
        ("GNOME_KEYRING_CONTROL", "/k"),
        ("RUSTFLAGS", "-C evil"),
        ("RUSTC_WRAPPER", "evil"),
        ("DISPLAY", ":0"),
        ("HTTPS_PROXY", "http://user:pw@proxy:1"),
        ("CARGO_BUILD_JOBS", "4"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    let env = scrubbed_env(
        &t.join("h"),
        &t.join("t"),
        &t.join("c"),
        &chain,
        true,
        Some(&environ),
        &[],
    );
    for name in [
        "GITHUB_TOKEN",
        "VORTEX_CF_API_KEY",
        "AWS_SECRET_ACCESS_KEY",
        "SSH_AUTH_SOCK",
        "DBUS_SESSION_BUS_ADDRESS",
        "GNOME_KEYRING_CONTROL",
        "RUSTFLAGS",
        "RUSTC_WRAPPER",
        "DISPLAY",
        "HTTPS_PROXY",
    ] {
        assert!(!env.contains_key(name), "{name}");
    }
    assert!(
        !env["PATH"].contains("/home/me")
            && env["HOME"] == t.join("h").to_string_lossy()
            && env["CARGO_BUILD_JOBS"] == "4"
    );
    let proxy: HashMap<String, String> =
        [("HTTPS_PROXY".to_string(), "http://proxy:1".to_string())].into();
    let offline = scrubbed_env(t, t, t, &chain, false, Some(&proxy), &[]);
    assert!(!offline.contains_key("HTTPS_PROXY") && offline["CARGO_NET_OFFLINE"] == "true");
    assert_eq!(
        scrubbed_env(t, t, t, &chain, true, Some(&proxy), &[])["HTTPS_PROXY"],
        "http://proxy:1"
    );
}

#[test]
fn hosts_and_linux_gaps() {
    assert_eq!(
        host_target("linux", "x86_64"),
        Some("x86_64-unknown-linux-gnu")
    );
    assert_eq!(host_target("win32", "AMD64"), Some("x86_64-pc-windows-gnu"));
    assert_eq!(host_target("darwin", "arm64"), Some("aarch64-apple-darwin"));
    assert_eq!(host_target("darwin", "x86_64"), None);
    assert_eq!(host_target("win32", "arm64"), None);
    assert!(
        linux_command("ID=ubuntu\nID_LIKE=debian\n").contains("apt")
            && linux_command("ID=fedora").contains("dnf")
            && linux_command("ID=solus").is_empty()
    );
    let gaps = linux_gaps(&|argv: &[&str]| argv[0] == "cc", "ID=ubuntu").unwrap();
    assert!(
        gaps["missing"]
            .as_array()
            .unwrap()
            .contains(&json!("pkg-config"))
            && gaps["command"].as_str().unwrap().contains("sudo apt")
    );
    assert!(linux_gaps(&|_: &[&str]| true, "ID=ubuntu").is_none());
}

fn downloader() -> Arc<vx_net::downloader::Downloader> {
    Arc::new(vx_net::downloader::Downloader::new(
        Arc::new(|| 4),
        None,
        None,
    ))
}

fn quiet() -> Arc<vx_core::tasks::Task> {
    vx_core::tasks::Task::detached("t", vx_core::events::EventBus::default())
}

#[test]
fn toolchain_unpacks_components_and_checks_hashes() {
    let Some(server) = fake::FakeServer::start() else {
        return;
    };
    let d = tmp();
    let t = d.path();
    let mut raw = Vec::new();
    {
        let gz = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::default());
        let mut b = tar::Builder::new(gz);
        for name in [
            "rustc-1.99.1-x/rustc/bin/rustc",
            "rustc-1.99.1-x/rustc/manifest.in",
            "rustc-1.99.1-x/install.sh",
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(4);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, name, &b"rust"[..]).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap();
    }
    server.file("/dist/rustc-1.99.1-x86_64-unknown-linux-gnu.tar.gz", &raw);
    let make = |root: &str, sha: String| {
        let mut m = ToolchainManager::new(t.join(root), downloader());
        *m.target.lock().unwrap() = Some("x86_64-unknown-linux-gnu".into());
        m.dist = format!("{}/dist", server.base);
        m.hosts = vec![(
            "x86_64-unknown-linux-gnu".into(),
            vec![("rustc".into(), sha)],
        )];
        m
    };
    let manager = make("rust", fxio::sha256(&raw));
    let task = quiet();
    let chain = manager.install(&vx_horizon::Span::whole(&task)).unwrap();
    assert_eq!(
        std::fs::read_to_string(chain.dir.join("bin/rustc")).unwrap(),
        "rust"
    );
    assert!(!chain.dir.join("manifest.in").exists() && !chain.dir.join("install.sh").exists());
    assert_eq!(manager.installed(), Some(chain));
    let bad = make("rust2", "0".repeat(64));
    assert!(bad.install(&vx_horizon::Span::whole(&task)).is_err());
    assert!(bad.installed().is_none());
}

#[test]
fn commit_archive_must_be_that_commit() {
    let fx = fx!();
    let Some(server) = fake::FakeServer::start() else {
        return;
    };
    let d = tmp();
    let t = d.path();
    let chains = Arc::new(ToolchainManager::new(t.join("rust"), downloader()));
    let mut builder = Builder::new(t.join("native"), downloader(), chains);
    builder.archive_url = format!("{}/{{repo}}/{{commit}}.tar.gz", server.base);
    std::fs::create_dir_all(t.join("native/tmp")).unwrap();
    fx.call(
        "nativefx",
        "commit_archive",
        json!([format!("horizon-{A}"), A, {"path": t.join("good.tgz").to_string_lossy()}]),
        json!({}),
    );
    server.file(
        &format!("/x/h/{A}.tar.gz"),
        &std::fs::read(t.join("good.tgz")).unwrap(),
    );
    let task = quiet();
    let span = vx_horizon::Span::whole(&task);
    let tree = builder
        .commit_tree("x/h", A, &t.join("native/source").join(A), &span)
        .unwrap();
    assert!(tree.join("Cargo.toml").is_file());
    assert_eq!(
        std::fs::read_to_string(tree.join(".horizon-revision")).unwrap(),
        A
    );
    server.file(
        &format!("/x/h/{B}.tar.gz"),
        &std::fs::read(t.join("good.tgz")).unwrap(),
    );
    let e = builder
        .commit_tree("x/h", B, &t.join("native/source").join(B), &span)
        .unwrap_err();
    assert!(e.code == "validation" && e.message.contains("not commit"));
    assert!(!t.join("native/source").join(B).exists());
}

#[test]
fn repin_changes_only_the_pin() {
    let d = tmp();
    std::fs::write(
        d.path().join("horizon-mixin.toml"),
        format!("[mod]\nid = \"a\"\n[compatibility]\nhorizon_revision = \"{A}\"\n"),
    )
    .unwrap();
    repin(d.path(), B).unwrap();
    assert!(std::fs::read_to_string(d.path().join("horizon-mixin.toml"))
        .unwrap()
        .contains(&format!("horizon_revision = \"{B}\"")));
}

#[test]
fn sync_keeps_unchanged_file_times() {
    let d = tmp();
    let (a, b) = (d.path().join("a"), d.path().join("b"));
    std::fs::create_dir_all(a.join("x")).unwrap();
    std::fs::write(a.join("x/one.rs"), "1").unwrap();
    std::fs::write(a.join("two.rs"), "2").unwrap();
    sync(&a, &b).unwrap();
    filetime::set_file_mtime(b.join("x/one.rs"), filetime::FileTime::from_unix_time(1, 0)).unwrap();
    std::fs::write(a.join("two.rs"), "3").unwrap();
    std::fs::write(b.join("stale.rs"), "old").unwrap();
    sync(&a, &b).unwrap();
    let mt = std::fs::metadata(b.join("x/one.rs"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(
        mt,
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(1)
    );
    assert_eq!(std::fs::read_to_string(b.join("two.rs")).unwrap(), "3");
    assert!(!b.join("stale.rs").exists());
}

/// The Windows path: Rust's components, then MinGW-w64 from its pinned zip, checked by SHA-256 like the rest. A
/// toolchain without gcc.exe never counts as installed.
#[test]
fn windows_toolchain_adds_mingw_from_its_pinned_zip() {
    let Some(server) = fake::FakeServer::start() else {
        return;
    };
    let d = tmp();
    let t = d.path();
    let mut comp = Vec::new();
    {
        let gz = flate2::write::GzEncoder::new(&mut comp, flate2::Compression::default());
        let mut b = tar::Builder::new(gz);
        let mut h = tar::Header::new_gnu();
        h.set_size(4);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, "rustc-1.99.1-x/rustc/bin/rustc.exe", &b"rust"[..])
            .unwrap();
        b.into_inner().unwrap().finish().unwrap();
    }
    let mut mingw = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut mingw);
        w.start_file(
            "mingw64/bin/gcc.exe",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        w.write_all(b"gcc").unwrap();
        w.finish().unwrap();
    }
    let mingw = mingw.into_inner();
    server.file("/dist/rustc-1.99.1-x86_64-pc-windows-gnu.tar.gz", &comp);
    server.file("/mingw.zip", &mingw);
    let mut m = ToolchainManager::new(t.join("rust"), downloader());
    *m.target.lock().unwrap() = Some("x86_64-pc-windows-gnu".into());
    m.dist = format!("{}/dist", server.base);
    m.mingw_url = format!("{}/mingw.zip", server.base);
    m.mingw_sha256 = fxio::sha256(&mingw);
    m.hosts = vec![(
        "x86_64-pc-windows-gnu".into(),
        vec![("rustc".into(), fxio::sha256(&comp))],
    )];
    let task = quiet();
    let chain = m.install(&vx_horizon::Span::whole(&task)).unwrap();
    assert!(chain.mingw_bin().join("gcc.exe").is_file() && m.installed().is_some());
    std::fs::remove_file(chain.mingw_bin().join("gcc.exe")).unwrap();
    assert!(m.installed().is_none());
    m.mingw_sha256 = "0".repeat(64);
    let again = ToolchainManager {
        root: t.join("rust3"),
        ..m
    };
    assert!(again.install(&vx_horizon::Span::whole(&task)).is_err());
}

#[test]
fn inside_flatpak_the_gaps_point_to_the_sdk_the_manifest_builds_against() {
    let gaps = linux_gaps(&|_: &[&str]| false, "ID=ubuntu").unwrap();
    let got = vx_horizon::toolchain::flatpak_gaps(gaps.clone());
    assert_eq!(got["missing"], gaps["missing"]);
    assert_eq!(
        got["command"],
        "flatpak run --devel space.vortexmc.VortexMC"
    );
    let manifest = include_str!("../../../packaging/flatpak/space.vortexmc.VortexMC.yml");
    let branch = manifest
        .split_once("runtime-version: '")
        .and_then(|(_, rest)| rest.split_once('\''))
        .unwrap()
        .0;
    let message = got["message"].as_str().unwrap();
    assert!(message.contains(&format!("org.freedesktop.Sdk//{branch}")));
}
