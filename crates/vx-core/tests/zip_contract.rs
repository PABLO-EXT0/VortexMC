//! Phase 1's archive check against Python's `check_zip`, on hand-built archives (the `zip` crate cannot write two entries
//! with one name, so the bytes are made here). Covers the duplicate-entry vector that the old reader could not see.
use serde_json::{json, Value};
use vx_core::security::{check_zip, open_zip, ZipLimits};
use vx_core::testing::Oracle;

fn crc32(b: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for x in b {
        c ^= *x as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            }
        }
    }
    !c
}

/// A zip with stored entries: (name bytes, data, flags, external attributes)
fn build(entries: &[(&[u8], &[u8], u16, u32)]) -> Vec<u8> {
    let (mut out, mut central) = (vec![], vec![]);
    for (name, data, flags, attr) in entries {
        let off = out.len() as u32;
        let crc = crc32(data);
        out.extend(b"PK\x03\x04");
        out.extend([20, 0]);
        out.extend(flags.to_le_bytes());
        out.extend([0, 0, 0, 0, 0, 0]);
        out.extend(crc.to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend([0, 0]);
        out.extend(*name);
        out.extend(*data);
        central.extend(b"PK\x01\x02");
        central.extend([20, 3, 20, 0]);
        central.extend(flags.to_le_bytes());
        central.extend([0, 0, 0, 0, 0, 0]);
        central.extend(crc.to_le_bytes());
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((name.len() as u16).to_le_bytes());
        central.extend([0, 0, 0, 0, 0, 0, 0, 0]);
        central.extend(attr.to_le_bytes());
        central.extend(off.to_le_bytes());
        central.extend(*name);
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0, 0]);
    out
}

#[test]
fn check_zip_equals_python_including_duplicate_entries() {
    let Some(mut py) = Oracle::start() else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let plain = 0o100644u32 << 16;
    let link = 0o120777u32 << 16;
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "fine",
            build(&[(b"a/b.txt", b"1", 0, plain), (b"c.txt", b"2", 0, plain)]),
        ),
        (
            "duplicate-exact",
            build(&[
                (b"mods/a.jar", b"1", 0, plain),
                (b"mods/a.jar", b"2", 0, plain),
            ]),
        ),
        (
            "duplicate-case",
            build(&[
                (b"mods/Dup.jar", b"1", 0, plain),
                (b"mods/dup.jar", b"2", 0, plain),
            ]),
        ),
        (
            "duplicate-backslash",
            build(&[
                (b"mods\\b.jar", b"1", 0, plain),
                (b"mods/b.jar", b"2", 0, plain),
            ]),
        ),
        (
            "duplicate-three",
            build(&[
                (b"x", b"1", 0, plain),
                (b"y", b"2", 0, plain),
                (b"x", b"3", 0, plain),
            ]),
        ),
        ("traversal", build(&[(b"../evil", b"1", 0, plain)])),
        ("absolute", build(&[(b"/abs", b"1", 0, plain)])),
        ("encrypted", build(&[(b"a", b"1", 1, plain)])),
        ("link", build(&[(b"l", b"target", 0, link)])),
        (
            "dir-then-file",
            build(&[(b"d/", b"", 0, plain), (b"d/f", b"1", 0, plain)]),
        ),
        ("empty", build(&[])),
    ];
    for (name, bytes) in cases {
        let p = d.path().join(format!("{name}.zip"));
        std::fs::write(&p, &bytes).unwrap();
        let want = py.call(json!({"op": "check_zip", "path": p.to_string_lossy()}));
        let got: Value =
            match open_zip(&p).and_then(|mut z| check_zip(&mut z, &ZipLimits::default())) {
                Ok(v) => json!({"ok": v.iter().map(|e| e.raw_name.clone()).collect::<Vec<_>>()}),
                Err(e) => json!({"err": {"code": e.code, "message": e.message}}),
            };
        assert_eq!(got["ok"], want["ok"], "{name}");
        if want.get("err").is_some() {
            assert_eq!(got["err"]["message"], want["err"]["message"], "{name}");
        }
    }
}
