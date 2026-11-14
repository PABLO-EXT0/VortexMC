//! Port of test_security.py: paths, hosts, archives.
use std::io::Write;
use vx_core::security::*;

fn zip_at(dir: &std::path::Path, entries: &[(&str, Vec<u8>)]) -> std::path::PathBuf {
    let p = dir.join("z.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    for (n, d) in entries {
        z.start_file(
            *n,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap();
    p
}

#[test]
fn safe_relative_refuses_and_normalizes() {
    let long = format!("a/{}", "n".repeat(300));
    for bad in [
        "../x",
        "a/../../x",
        "/etc/passwd",
        "C:/x",
        "C:\\x",
        "a//b",
        "a/./b",
        "",
        "con.txt",
        "a/aux",
        "a/b.",
        "a/b ",
        "a/b?.jar",
        "x\0y",
        long.as_str(),
    ] {
        assert_eq!(
            safe_relative(bad).unwrap_err().code,
            "validation",
            "{bad:?}"
        );
    }
    assert_eq!(safe_relative("mods\\a.jar").unwrap(), "mods/a.jar");
}

#[test]
fn hosts_and_executable_names() {
    let h = ["cdn.modrinth.com"];
    assert!(host_in("https://cdn.modrinth.com/x", &h));
    assert!(!host_in("http://cdn.modrinth.com/x", &h));
    assert!(!host_in("https://cdn.modrinth.com.evil.io/x", &h));
    assert!(!host_in("https://evilcdn.modrinth.com.x/", &h));
    assert!(
        is_executable_name("a/Run.BAT")
            && !is_executable_name("mods/a.jar")
            && !is_executable_name("kubejs/a.js")
    );
}

#[test]
fn check_zip_rejects_duplicates_symlinks_and_bombs() {
    let d = tempfile::tempdir().unwrap();
    let run = |p: &std::path::Path, lim: &ZipLimits| check_zip(&mut open_zip(p).unwrap(), lim);
    let p = zip_at(d.path(), &[("a", b"1".to_vec()), ("A", b"2".to_vec())]);
    assert!(run(&p, &ZipLimits::default()).is_err());
    let l = d.path().join("l.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&l).unwrap());
    z.add_symlink("link", "target", zip::write::SimpleFileOptions::default())
        .unwrap();
    z.finish().unwrap();
    assert!(run(&l, &ZipLimits::default()).is_err());
    let p = zip_at(d.path(), &[("bomb.bin", vec![0u8; 50 * 1024 * 1024])]);
    assert!(run(&p, &ZipLimits::default()).is_err());
    let p = zip_at(d.path(), &[("a", b"1".to_vec()), ("b", b"2".to_vec())]);
    assert!(run(
        &p,
        &ZipLimits {
            max_files: 1,
            ..ZipLimits::default()
        }
    )
    .is_err());
}

#[test]
fn extract_member_streams_hashes_and_caps() {
    let d = tempfile::tempdir().unwrap();
    let p = zip_at(d.path(), &[("a.txt", b"hello".repeat(100))]);
    let mut z = open_zip(&p).unwrap();
    let info = check_zip(&mut z, &ZipLimits::default()).unwrap().remove(0);
    let out = d.path().join("out/a.txt");
    let digest = extract_member(&mut z, &info, &out, MAX_MEMBER_BYTES).unwrap();
    assert_eq!(digest, hash_file(&out, "sha1").unwrap());
    let b = d.path().join("out/b.txt");
    assert_eq!(
        extract_member(&mut z, &info, &b, 10).unwrap_err().code,
        "validation"
    );
    assert!(!b.exists());
    assert_eq!(
        read_member(&mut z, "a.txt", 1000).unwrap(),
        b"hello".repeat(100)
    );
    assert!(read_member(&mut z, "a.txt", 10).is_err());
}

/// `git archive` starts with a pax global header naming the commit (GitHub's source downloads too). Python's tarfile
/// reads it as metadata; it must not count as an unsafe member.
#[test]
fn a_pax_global_header_is_metadata_not_a_member() {
    let d = tempfile::tempdir().unwrap();
    let archive = d.path().join("a.tar");
    {
        let mut b = tar::Builder::new(std::fs::File::create(&archive).unwrap());
        let body = b"30 comment=0123456789abcdef01\n";
        let mut g = tar::Header::new_ustar();
        g.set_entry_type(tar::EntryType::XGlobalHeader);
        g.set_size(body.len() as u64);
        g.set_cksum();
        b.append_data(&mut g, "pax_global_header", &body[..])
            .unwrap();
        let mut h = tar::Header::new_ustar();
        h.set_size(2);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, "top/Cargo.toml", &b"[]"[..]).unwrap();
        b.finish().unwrap();
    }
    vx_core::security::safe_extract(&archive, &d.path().join("out")).unwrap();
    assert_eq!(
        std::fs::read(d.path().join("out/top/Cargo.toml")).unwrap(),
        b"[]"
    );
    assert!(!d.path().join("out/pax_global_header").exists());
}
