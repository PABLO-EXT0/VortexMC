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

// --- test_security_center.py: redaction, outside addresses, the allowlist, archive limits ------------------------
#[test]
fn every_secret_shape_is_masked() {
    use vx_core::security::{forget_secrets, redact_counted, redact_text, register_secret};
    for (raw, secret) in [
        ("access_token=abcdef1234567890abcdef", "abcdef1234567890abcdef"),
        ("Authorization: Bearer abc.def.ghi-123456789", "abc.def.ghi-123456789"),
        ("--accessToken eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1r_wW1gFWFOEjXk", "eyJhbGciOiJIUzI1NiJ9"),
        ("mail me at someone@example.com", "someone@example.com"),
        ("https://example.com/x?api_key=SECRETVALUE123456", "SECRETVALUE123456"),
        ("client_secret: hunter2hunter2", "hunter2hunter2"),
    ] {
        let (out, n) = redact_counted(raw, &[]);
        assert!(!out.contains(secret) && n >= 1, "{raw} -> {out}");
    }
    register_secret("my-very-private-value-42");
    assert!(!redact_text("odd place: my-very-private-value-42!", &[]).contains("my-very-private"));
    forget_secrets();
    assert!(!redact_text("Setting user: Notch joined", &["Notch"]).contains("Notch"));
    let paths = redact_text(
        r"C:\Users\pablo\AppData\Roaming\x and /home/pablo/.local",
        &[],
    );
    assert!(!paths.contains("pablo"), "{paths}");
    let sha1 = "a".repeat(40);
    let plain = redact_text(&format!("hash {sha1} for mod lumen-1.4.0.jar"), &[]);
    assert!(plain.contains(&sha1) && plain.contains("lumen-1.4.0.jar"));
}

#[test]
fn outside_addresses_and_download_lookalikes_are_refused() {
    use vx_core::security::external_host;
    for bad in [
        "http://example.com/x",
        "https://user:pw@example.com/",
        "https://localhost/x",
        "https://[::1]/",
        "javascript:alert(1)",
        "https://exa mple.com",
        "https://127.0.0.1/x",
        "file:///etc/passwd",
        "https://xn--e1afmkfd.com/",
        "",
    ] {
        assert_eq!(
            external_host(bad).unwrap_err().code,
            "validation",
            "{bad:?}"
        );
    }
    assert_eq!(
        external_host("https://example.com/a?b=1").unwrap(),
        "example.com"
    );
}

#[test]
fn hostile_member_names_and_archive_limits_are_refused() {
    use std::io::Write;
    use vx_core::security::{check_zip, open_zip, safe_join, ZipLimits};
    let t = tempfile::tempdir().unwrap();
    let make = |entries: &[(&str, Vec<u8>)]| {
        let p = t.path().join("a.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (name, body) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(body).unwrap();
        }
        w.finish().unwrap();
        open_zip(&p).unwrap()
    };
    for name in [
        "../evil.txt",
        "a/../../evil.txt",
        "/abs/evil.txt",
        "C:/evil.txt",
        "a\\..\\..\\evil.txt",
    ] {
        let mut z = make(&[(name, b"x".to_vec())]);
        assert!(check_zip(&mut z, &ZipLimits::default()).is_err(), "{name}");
    }
    let many: Vec<(String, Vec<u8>)> = (0..12).map(|i| (format!("f{i}.txt"), vec![b'x'])).collect();
    let many: Vec<(&str, Vec<u8>)> = many.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    let lim = |f: fn(&mut ZipLimits)| {
        let mut l = ZipLimits::default();
        f(&mut l);
        l
    };
    assert!(check_zip(&mut make(&many), &lim(|l| l.max_files = 10)).is_err());
    let mut big = make(&[("big.bin", vec![0; 5000])]);
    assert!(check_zip(&mut big, &lim(|l| l.max_total = 1000)).is_err());
    assert!(check_zip(&mut big, &lim(|l| l.max_member = 1000)).is_err());
    assert_eq!(
        safe_join(t.path(), "mods/a.jar").unwrap(),
        t.path().join("mods").join("a.jar")
    );
    for bad in ["../x", "mods/../../x", "/etc/passwd"] {
        assert!(safe_join(t.path(), bad).is_err(), "{bad}");
    }
}

#[test]
fn check_zip_accepts_backslash_directory_entries() {
    let d = tempfile::tempdir().unwrap();
    let p = zip_at(
        d.path(),
        &[("config\\", Vec::new()), ("config\\a.txt", b"1".to_vec())],
    );
    let files = check_zip(&mut open_zip(&p).unwrap(), &ZipLimits::default()).unwrap();
    let names: Vec<_> = files.iter().map(|f| f.name.clone()).collect();
    assert_eq!(names, vec!["config/a.txt".to_string()]);
}
