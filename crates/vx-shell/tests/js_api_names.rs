//! Phase 11: the JS must never call a backend method the Rust app does not register. A static scan of vortexmc/ui/js for
//! `api.<name>(` (the proxy in api.js turns every property into a bridge call) against `registered_methods()`. The mock
//! backend (mock*.js, mocks/) only defines names, so it is not scanned; the other direction (a Rust method the UI never
//! calls) is fine: the ledger covers every Python bridge method.

use std::collections::BTreeSet;
use std::path::Path;

fn js_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if p.is_dir() {
            if name != "dist" && name != "mocks" {
                js_files(&p, out);
            }
        } else if name.ends_with(".js") && !name.starts_with("mock") {
            out.push(p);
        }
    }
}

/// Every `api.<name>(` outside comments and strings that merely mention it is close enough: a false name here fails the
/// test loudly and gets a one-line allowance below.
fn called_names(src: &str) -> BTreeSet<String> {
    let re = regex::Regex::new(r"\bapi\.([a-z][a-z0-9_]*)\(").unwrap();
    let mut out = BTreeSet::new();
    for line in src.lines() {
        let code = line.split("//").next().unwrap_or("");
        for c in re.captures_iter(code) {
            // `window.pywebview.api.x(` and `this.api.x(` are the same bridge; `.api.` after another word is fine too
            out.insert(c[1].to_string());
        }
    }
    out
}

#[test]
fn every_api_name_the_js_calls_has_a_rust_handler() {
    let ui = vx_core::testing::repo_root().join("vortexmc/ui/js");
    let mut files = vec![];
    js_files(&ui, &mut files);
    assert!(
        files.len() > 100,
        "the scan found only {} files",
        files.len()
    );
    let have: BTreeSet<&str> = vx_shell::registered_methods().iter().copied().collect();
    let mut missing: Vec<String> = vec![];
    let mut seen = BTreeSet::new();
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        for name in called_names(&src) {
            seen.insert(name.clone());
            if !have.contains(name.as_str()) {
                missing.push(format!(
                    "{name} (in {})",
                    f.strip_prefix(&ui).unwrap().display()
                ));
            }
        }
    }
    assert!(
        seen.len() > 150,
        "the scan found only {} api names",
        seen.len()
    );
    missing.sort();
    assert!(
        missing.is_empty(),
        "the UI calls api names with no Rust handler:\n{}",
        missing.join("\n")
    );
}

#[test]
fn the_scan_itself_finds_names_and_skips_comments() {
    let got = called_names("await api.get_config();\n// api.not_real()\nconst x = window.pywebview.api.app_info();\nfoo.api_thing(1)");
    assert_eq!(
        got.into_iter().collect::<Vec<_>>(),
        ["app_info", "get_config"]
    );
}
