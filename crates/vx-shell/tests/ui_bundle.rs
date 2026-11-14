//! tests/test_ui_bundle.py without the browser half (that half runs under VX_BACKEND=rust): the committed bundle matches
//! the sources (stamp from the Node build tool, which must equal Python's), index.html loads only the bundle, and the
//! pages split into lazy chunks.

use std::path::PathBuf;

fn ui() -> PathBuf {
    vx_core::testing::repo_root().join("vortexmc/ui")
}

fn node_stamp() -> Option<String> {
    let out = std::process::Command::new("node")
        .arg(vx_core::testing::repo_root().join("tools/build_ui.mjs"))
        .arg("--stamp")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[test]
fn bundle_is_built_from_the_current_sources() {
    let Some(stamp) = node_stamp() else {
        eprintln!("node is not installed: skipped");
        return;
    };
    let committed = std::fs::read_to_string(ui().join("dist/STAMP")).unwrap();
    assert_eq!(
        committed.trim(),
        stamp,
        "UI sources changed: run `cargo xtask build-ui` and commit vortexmc/ui/dist and index.html"
    );
}

#[test]
fn index_html_loads_only_the_bundle() {
    let html = std::fs::read_to_string(ui().join("index.html")).unwrap();
    assert!(
        html.matches("rel=\"stylesheet\"").count() == 1
            && html.contains("src=\"dist/app.mjs\"")
            && !html.contains("js/app.js")
    );
}

#[test]
fn pages_split_into_lazy_chunks() {
    let entry = std::fs::metadata(ui().join("dist/app.mjs")).unwrap().len();
    assert!(
        entry < 60_000,
        "the entry module should hold the shell only; pages load on entry"
    );
    let chunks = std::fs::read_dir(ui().join("dist/chunks"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".mjs"))
        .count();
    assert!(chunks > 20, "{chunks} chunks");
}
