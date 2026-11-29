//! Port of test_ui_wiring.py: static checks on the UI against the Rust backend. The JS parses, every backend method is used
//! by the UI and every UI call has a backend method (the mock backend defines them all too), assets and imports resolve, and
//! no UI file passes 400 lines. (The server and boot-query cases are in shell.rs and appearance_api.rs.)

use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn ui() -> PathBuf {
    vx_core::testing::repo_root().join("vortexmc/ui")
}

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.push(p);
        }
    }
}

/// vendored libraries are not our code
fn js_files() -> Vec<PathBuf> {
    let mut v = vec![];
    walk(&ui(), "js", &mut v);
    v.retain(|f| {
        !f.strip_prefix(ui())
            .unwrap()
            .components()
            .any(|c| c.as_os_str() == "vendor")
    });
    v.sort();
    v
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap()
}

/// What the web UI has to call and mock: every registered method but the native UI's own.
fn methods() -> BTreeSet<String> {
    vx_shell::registered_methods()
        .iter()
        .filter(|s| !vx_content::content::bridge::NATIVE_ONLY.contains(s))
        .map(|s| s.to_string())
        .collect()
}

fn ui_calls() -> BTreeSet<String> {
    let re = Regex::new(r"\bapi\.([a-z_][a-z0-9_]*)\(").unwrap();
    let mut used = BTreeSet::new();
    for f in js_files() {
        if f.file_name().unwrap() != "mock.js" {
            used.extend(re.captures_iter(&read(&f)).map(|c| c[1].to_string()));
        }
    }
    used
}

#[test]
fn every_backend_method_is_used_by_ui_and_vice_versa() {
    let (m, used) = (methods(), ui_calls());
    let missing: Vec<_> = used.difference(&m).collect();
    assert!(
        missing.is_empty(),
        "UI calls missing backend methods: {missing:?}"
    );
    let unused: Vec<_> = m.difference(&used).collect();
    assert!(
        unused.is_empty(),
        "Backend methods never used by UI: {unused:?}"
    );
}

#[test]
fn mock_implements_every_method() {
    // a feature's methods may live in its own mock file
    let mut files = vec![];
    walk(&ui().join("js"), "js", &mut files);
    let mock: String = files
        .iter()
        .filter(|f| f.file_name().unwrap().to_string_lossy().starts_with("mock"))
        .map(|f| read(f))
        .collect();
    for name in methods() {
        assert!(
            Regex::new(&format!(r"(?m)^\s+{name}:"))
                .unwrap()
                .is_match(&mock),
            "mock.js lacks {name}"
        );
    }
}

#[test]
fn js_parses() {
    if std::process::Command::new("node")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("node is not installed: skipped");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let files = js_files();
    assert!(files.len() > 300, "{} files", files.len());
    // one `node --check` per file, a few at a time; preboot.js is a classic script, the rest are modules
    for chunk in files.chunks(8) {
        let mut running = vec![];
        for (i, f) in chunk.iter().enumerate() {
            let suffix = if f.file_name().unwrap() == "preboot.js" {
                "js"
            } else {
                "mjs"
            };
            let copy = d.path().join(format!("x{i}.{suffix}"));
            std::fs::write(&copy, read(f)).unwrap();
            running.push((
                f,
                std::process::Command::new("node")
                    .arg("--check")
                    .arg(&copy)
                    .output()
                    .unwrap(),
            ));
        }
        for (f, out) in running {
            assert!(
                out.status.success(),
                "{}: {}",
                f.display(),
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
}

#[test]
fn html_and_route_references_exist() {
    let html = read(&ui().join("index.html"));
    for c in Regex::new(r#"(?:src|href)="([^#"][^"]*)""#)
        .unwrap()
        .captures_iter(&html)
    {
        assert!(
            ui().join(&c[1]).is_file(),
            "index.html references missing {}",
            &c[1]
        );
    }
    let routes = read(&ui().join("js/routes.js"));
    for c in Regex::new(r"import\('(\./[^']+)'\)")
        .unwrap()
        .captures_iter(&routes)
    {
        assert!(
            ui().join("js").join(&c[1]).is_file(),
            "routes.js imports missing {}",
            &c[1]
        );
    }
    let from = Regex::new(r"from '(\.[^']+)'").unwrap();
    for f in js_files() {
        for c in from.captures_iter(&read(&f)) {
            assert!(
                f.parent()
                    .unwrap()
                    .join(&c[1])
                    .canonicalize()
                    .is_ok_and(|p| p.is_file()),
                "{} imports missing {}",
                f.display(),
                &c[1]
            );
        }
    }
}

#[test]
fn replace_children_never_gets_a_bare_null() {
    // replaceChildren(null) renders the text "null", unlike h() which skips it.
    let re = Regex::new(r"(?s)replaceChildren\(.*?\);").unwrap();
    for f in js_files() {
        let text = read(&f);
        for m in re.find_iter(&text) {
            // stop at the first line that starts a new statement at column 0, like the Python lookahead
            let block = m
                .as_str()
                .split("\n")
                .enumerate()
                .take_while(|(i, l)| *i == 0 || l.starts_with(char::is_whitespace) || l.is_empty())
                .map(|(_, l)| l)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                !block.contains(": null") || block.contains(".filter(Boolean)"),
                "{}: {}",
                f.display(),
                &block[..block.len().min(80)]
            );
        }
    }
}

#[test]
fn files_stay_under_400_lines() {
    // the UI's own files (the Python sources this test also counted go away at cutover)
    let mut files = vec![];
    walk(&ui(), "js", &mut files);
    walk(&ui(), "css", &mut files);
    for f in files {
        if f.components()
            .any(|c| c.as_os_str() == "vendor" || c.as_os_str() == "dist")
        {
            continue;
        }
        assert!(read(&f).lines().count() <= 400, "{}", f.display());
    }
}
