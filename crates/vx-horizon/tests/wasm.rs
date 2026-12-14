//! WebAssembly .hmod files install after their sha512 checks out; native source bundles get the new-format message.

use serde_json::json;
use sha2::{Digest, Sha512};
use std::io::Write;
use std::path::{Path, PathBuf};
use vx_horizon::store::ModStore;

fn zip(path: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
    let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, body) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap();
    path.to_path_buf()
}

const WASM: &[u8] = b"\0asm\x01\0\0\0";

fn sha(b: &[u8]) -> String {
    Sha512::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn wasm_mod(dir: &Path, sha512: &str) -> PathBuf {
    let toml = format!(
        "id = \"zoom\"\nname = \"Zoom\"\nversion = \"3.0.3\"\ncapabilities = [\"registries\"]\n[wasm]\nsha512 = \"{sha512}\"\ntoolchain = \"1\"\n"
    );
    zip(
        &dir.join("zoom-3.0.3.hmod"),
        &[
            ("horizon-mod.toml", toml.as_bytes()),
            ("mod.wasm", WASM),
            ("src/lib.rs", b"fn main() {}"),
            ("assets/zoom/lang/en_us.json", b"{}"),
        ],
    )
}

#[test]
fn a_wasm_mod_with_a_matching_sha512_installs() {
    let d = tempfile::tempdir().unwrap();
    let f = wasm_mod(d.path(), &sha(WASM));
    let store = ModStore::new(d.path().join("game"));
    let info = store.add(&f, &json!({}), "zoom-3.0.3.hmod").unwrap();
    assert_eq!(info.id, "zoom");
    assert_eq!(info.manifest["wasm"]["toolchain"], "1");
}

#[test]
fn a_wasm_mod_with_the_wrong_sha512_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let f = wasm_mod(d.path(), &sha(b"other"));
    let e = vx_horizon::bundle::read_file(&f).unwrap_err();
    assert!(e.message.contains("sha512"), "{}", e.message);
}

fn wasm_toml(dir: &Path, wasm_table: &str) -> PathBuf {
    let toml =
        format!("id = \"zoom\"\nversion = \"3.0.3\"\n[wasm]\n{wasm_table}toolchain = \"1\"\n");
    zip(
        &dir.join("z.hmod"),
        &[("horizon-mod.toml", toml.as_bytes()), ("mod.wasm", WASM)],
    )
}

#[test]
fn a_wasm_mod_without_a_string_sha512_is_refused() {
    let d = tempfile::tempdir().unwrap();
    for table in ["", "sha512 = 1\n", "sha512 = \"abc\"\n"] {
        let e = vx_horizon::bundle::read_file(&wasm_toml(d.path(), table)).unwrap_err();
        assert!(e.message.contains("sha512"), "{table}: {}", e.message);
    }
}

#[test]
fn a_native_source_bundle_gets_the_new_format_message() {
    let d = tempfile::tempdir().unwrap();
    let f = zip(
        &d.path().join("n.hmod"),
        &[
            (
                "horizon-mod.toml",
                b"id = \"n\"\nversion = \"1\"\n[native]\nx = 1\n",
            ),
            ("Cargo.toml", b"[package]"),
            ("src/lib.rs", b""),
        ],
    );
    let e = vx_horizon::bundle::read_file(&f).unwrap_err();
    assert!(e.message.contains("new format"), "{}", e.message);
}

#[test]
fn code_without_a_wasm_table_and_content_only_mods_keep_their_rules() {
    let d = tempfile::tempdir().unwrap();
    let toml: &[u8] = b"id = \"c\"\nversion = \"1\"\n";
    let code = zip(
        &d.path().join("c.hmod"),
        &[("horizon-mod.toml", toml), ("mod.wasm", WASM)],
    );
    let e = vx_horizon::bundle::read_file(&code).unwrap_err();
    assert!(e.message.contains("unexpected"), "{}", e.message);
    let ok = zip(
        &d.path().join("ok.hmod"),
        &[("horizon-mod.toml", toml), ("assets/a.json", b"{}")],
    );
    assert_eq!(vx_horizon::bundle::read_file(&ok).unwrap().id, "c");
}
