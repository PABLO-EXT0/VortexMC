//! Zip members must not unpack more real bytes than their declared size (M1/M6 in the review).
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use vx_core::security::{check_zip, extract_member, hash_file, open_zip, safe_extract, ZipLimits};

fn deflated() -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)
}

/// Overwrite the little-endian u32 at `field` bytes past the first header starting with `sig`.
fn rewrite(bytes: &mut [u8], sig: &[u8], field: usize, value: u32) {
    let at = bytes
        .windows(sig.len())
        .position(|w| w == sig)
        .expect("header present");
    bytes[at + field..at + field + 4].copy_from_slice(&value.to_le_bytes());
}

/// A one-member zip whose real (deflated) data is `real`, but whose headers declare `declared` uncompressed bytes
/// (and, when given, `declared_csize` compressed bytes). The CRC still matches the real data, as an attacker would set it.
fn lying_zip(
    dir: &Path,
    member: &str,
    real: &[u8],
    declared: u32,
    declared_csize: Option<u32>,
) -> PathBuf {
    let p = dir.join("lying.zip");
    let mut w = zip::ZipWriter::new(File::create(&p).unwrap());
    w.start_file(member, deflated()).unwrap();
    w.write_all(real).unwrap();
    w.finish().unwrap();
    let mut bytes = std::fs::read(&p).unwrap();
    rewrite(&mut bytes, b"PK\x01\x02", 24, declared); // central: uncompressed size
    rewrite(&mut bytes, b"PK\x03\x04", 22, declared); // local: uncompressed size
    if let Some(c) = declared_csize {
        rewrite(&mut bytes, b"PK\x01\x02", 20, c); // central: compressed size
        rewrite(&mut bytes, b"PK\x03\x04", 18, c); // local: compressed size
    }
    std::fs::write(&p, bytes).unwrap();
    p
}

fn honest_zip(dir: &Path, entries: &[(&str, Vec<u8>)]) -> PathBuf {
    let p = dir.join("honest.zip");
    let mut w = zip::ZipWriter::new(File::create(&p).unwrap());
    for (name, data) in entries {
        w.start_file(*name, deflated()).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
    p
}

#[test]
fn member_with_more_real_data_than_declared_is_refused() {
    let d = tempfile::tempdir().unwrap();
    // 64 KiB of zeros deflates to about 70 bytes, so the ratio check passes; the declared size is 10
    let p = lying_zip(d.path(), "bomb.bin", &vec![0u8; 64 * 1024], 10, None);
    let mut z = open_zip(&p).unwrap();
    let entries = check_zip(&mut z, &ZipLimits::default()).unwrap();
    let out = d.path().join("out/bomb.bin");
    let err = extract_member(&mut z, &entries[0], &out, 512 * 1024 * 1024).unwrap_err();
    assert_eq!(err.code, "validation");
    assert!(
        err.message.contains("larger than it claims"),
        "{}",
        err.message
    );
    assert!(
        !out.exists(),
        "a refused member must not leave a file behind"
    );

    let dest = d.path().join("unpacked");
    assert!(safe_extract(&p, &dest).is_err());
}

#[test]
fn member_with_less_real_data_than_declared_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = lying_zip(d.path(), "short.txt", b"hello", 10, None);
    let mut z = open_zip(&p).unwrap();
    let entries = check_zip(&mut z, &ZipLimits::default()).unwrap();
    let out = d.path().join("short.txt");
    assert!(extract_member(&mut z, &entries[0], &out, 1024).is_err());
    assert!(!out.exists());
}

#[test]
fn small_member_is_held_to_the_ratio_check() {
    // Declared 4 KiB from 1 compressed byte is 4096:1, which the 1 MiB exemption used to let through.
    let d = tempfile::tempdir().unwrap();
    let p = lying_zip(d.path(), "tiny.txt", &vec![0u8; 4096], 4096, Some(1));
    let err = check_zip(&mut open_zip(&p).unwrap(), &ZipLimits::default()).unwrap_err();
    assert!(err.message.contains("suspiciously well"), "{}", err.message);
}

#[test]
fn honest_archive_still_extracts_with_the_right_digest() {
    let d = tempfile::tempdir().unwrap();
    let data = b"hello".repeat(200);
    let p = honest_zip(d.path(), &[("a.txt", data.clone())]);
    let mut z = open_zip(&p).unwrap();
    let entries = check_zip(&mut z, &ZipLimits::default()).unwrap();
    let out = d.path().join("out/a.txt");
    let digest = extract_member(&mut z, &entries[0], &out, 512 * 1024 * 1024).unwrap();
    assert_eq!(digest, hash_file(&out, "sha1").unwrap());
    assert_eq!(std::fs::read(&out).unwrap(), data);

    let dest = d.path().join("all");
    safe_extract(&p, &dest).unwrap();
    assert_eq!(std::fs::read(dest.join("a.txt")).unwrap(), data);
}

#[test]
fn real_bytes_count_against_the_archive_total_across_members() {
    let d = tempfile::tempdir().unwrap();
    let p = honest_zip(d.path(), &[("a.bin", vec![7u8; 700])]);
    let mut z = open_zip(&p).unwrap();
    let limits = ZipLimits {
        max_total: 1000,
        ..ZipLimits::default()
    };
    let entries = check_zip(&mut z, &limits).unwrap();
    let first = d.path().join("first.bin");
    extract_member(&mut z, &entries[0], &first, 1024).unwrap();
    // 700 real bytes are already counted, so a second 700-byte pass would go past the 1000-byte total
    let second = d.path().join("second.bin");
    let err = extract_member(&mut z, &entries[0], &second, 1024).unwrap_err();
    assert!(err.message.contains("too much data"), "{}", err.message);
    assert!(!second.exists());
}
