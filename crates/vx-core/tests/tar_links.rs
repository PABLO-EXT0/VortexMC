//! Tar links must not reach outside the extraction root, including through links earlier in the same archive.

use std::path::Path;
use vx_core::security::safe_extract;

enum E<'a> {
    Dir,
    File(&'a [u8]),
    Link(&'a str),
    Hard(&'a str),
}

fn make_tar(path: &Path, entries: &[(&str, E)]) {
    let mut b = tar::Builder::new(std::fs::File::create(path).unwrap());
    for (name, e) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_mode(0o644);
        match e {
            E::Dir => {
                h.set_entry_type(tar::EntryType::Directory);
                h.set_mode(0o755);
                h.set_size(0);
                b.append_data(&mut h, name, std::io::empty()).unwrap();
            }
            E::File(data) => {
                h.set_entry_type(tar::EntryType::Regular);
                h.set_size(data.len() as u64);
                b.append_data(&mut h, name, *data).unwrap();
            }
            E::Link(target) => {
                h.set_entry_type(tar::EntryType::Symlink);
                h.set_size(0);
                b.append_link(&mut h, name, target).unwrap();
            }
            E::Hard(target) => {
                h.set_entry_type(tar::EntryType::Link);
                h.set_size(0);
                b.append_link(&mut h, name, target).unwrap();
            }
        }
    }
    b.finish().unwrap();
}

/// Extracts `entries` into a fresh `out` folder under `dir`; returns the folder and the result.
fn extract(dir: &Path, entries: &[(&str, E)]) -> (std::path::PathBuf, bool) {
    let archive = dir.join("runtime.tar");
    make_tar(&archive, entries);
    let out = dir.join("out");
    let ok = safe_extract(&archive, &out).is_ok();
    (out, ok)
}

#[test]
fn link_through_an_earlier_link_cannot_climb_out() {
    // `x` is the root itself, so `x/../sibling` is the folder beside the root. The old check resolved `x` as a
    // plain name and accepted it.
    let dir = tempfile::tempdir().unwrap();
    let (out, ok) = extract(
        dir.path(),
        &[("x", E::Link(".")), ("b", E::Link("x/../sibling"))],
    );
    assert!(!ok);
    assert!(std::fs::symlink_metadata(out.join("b")).is_err());
}

#[test]
fn later_link_cannot_turn_an_earlier_dotdot_into_an_escape() {
    // `b` steps through `y` as a folder, then `y` is made a link to the root, which changes where `b` leads.
    let dir = tempfile::tempdir().unwrap();
    let (_, ok) = extract(dir.path(), &[("b", E::Link("y/../z")), ("y", E::Link("."))]);
    assert!(!ok);
}

#[test]
fn file_cannot_replace_an_earlier_link() {
    let dir = tempfile::tempdir().unwrap();
    let (_, ok) = extract(dir.path(), &[("a", E::Link(".")), ("a", E::File(b"data"))]);
    assert!(!ok);
}

#[test]
fn hard_link_through_an_escaping_link_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (_, ok) = extract(
        dir.path(),
        &[("x", E::Link(".")), ("h", E::Hard("x/../../etc/passwd"))],
    );
    assert!(!ok);
}

#[test]
fn absolute_and_climbing_links_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (_, abs) = extract(dir.path(), &[("abs", E::Link("/etc/passwd"))]);
    assert!(!abs);
    let dir2 = tempfile::tempdir().unwrap();
    let (_, up) = extract(dir2.path(), &[("up", E::Link("../outside"))]);
    assert!(!up);
}

#[test]
fn ordinary_links_inside_the_archive_still_extract() {
    let dir = tempfile::tempdir().unwrap();
    let (out, ok) = extract(
        dir.path(),
        &[
            ("lib", E::Dir),
            ("lib/real.so", E::File(b"payload")),
            ("bin", E::Dir),
            ("bin/tool", E::Link("../lib/real.so")),
            ("alias", E::Link("bin/tool")),
        ],
    );
    assert!(ok);
    // Windows cannot follow a file symlink whose target uses '/' separators, so only Unix
    // (where tar archives with symlinks are actually used) reads through the links.
    #[cfg(unix)]
    {
        assert_eq!(std::fs::read(out.join("alias")).unwrap(), b"payload");
        assert_eq!(
            std::fs::read_link(out.join("bin/tool")).unwrap(),
            Path::new("../lib/real.so")
        );
    }
    #[cfg(not(unix))]
    let _ = out;
}

#[test]
fn directory_entries_with_trailing_slashes_extract() {
    // GNU tar and Adoptium JDK archives store directories as `jdk/` and the root as `./`.
    let dir = tempfile::tempdir().unwrap();
    let (out, ok) = extract(
        dir.path(),
        &[
            ("./", E::Dir),
            ("jdk/", E::Dir),
            ("jdk/bin/", E::Dir),
            ("jdk/bin/java", E::File(b"x")),
        ],
    );
    assert!(ok);
    assert!(out.join("jdk/bin/java").is_file());
}
