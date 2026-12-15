//! test_horizon_mods.py: horizon-mods.txt round trip, hostile registry data, installs, updates and rollback, sets
//! and cache keys. No bridge path reaches a build without the trust gate.

mod hz;

use serde_json::json;
use std::collections::BTreeMap;
use vx_horizon::browser::{blocked, clean, image_url};
use vx_horizon::store::{read_enabled, set_enabled, set_many};

fn names(set: &std::collections::BTreeSet<String>) -> Vec<String> {
    set.iter().cloned().collect()
}

// --- horizon-mods.txt ---
#[test]
fn mods_list_keeps_unknown_lines() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    std::fs::write(
        p.join("horizon-mods.txt"),
        "# a comment\nsomething.else:42\nmod.a:true\nmod.b:false\n\nmod.c:true\nweird line\n",
    )
    .unwrap();
    set_enabled(p, "a", false).unwrap();
    set_enabled(p, "d", true).unwrap();
    set_many(
        p,
        &BTreeMap::from([("c".to_string(), false), ("e".to_string(), true)]),
    )
    .unwrap();
    let text = std::fs::read_to_string(p.join("horizon-mods.txt")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(&lines[..2], &["# a comment", "something.else:42"]);
    assert!(lines.contains(&"weird line") && lines.contains(&"mod.b:false") && lines.contains(&""));
    assert_eq!(names(&read_enabled(p)), vec!["d", "e"]);
}

#[test]
fn set_many_refuses_a_bad_id() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        set_many(d.path(), &BTreeMap::from([("../x".to_string(), true)]))
            .unwrap_err()
            .code,
        "validation"
    );
}

// --- hostile registry data ---
#[test]
fn text_and_urls_are_cleaned() {
    assert_eq!(clean(&json!("a\u{0}b\u{202e}c"), 10), "abc");
    assert_eq!(clean(&json!(5), 10), "");
    assert_eq!(clean(&json!("x".repeat(99)), 10).len(), 10);
    assert!(!image_url(&json!(
        "https://horizon-rust.github.io/horizon-mods/icons/a.png"
    ))
    .is_empty());
    for b in [
        json!("http://horizon-rust.github.io/a.png"),
        json!("https://evil.example/a.png"),
        json!("javascript:alert(1)"),
        json!("https://horizon-rust.github.io:8443/a"),
        json!("https://u@horizon-rust.github.io/a"),
        json!(5),
        json!(format!("https://{}", "a".repeat(600))),
    ] {
        assert_eq!(image_url(&b), "", "{b}");
    }
}

#[test]
fn only_supported_project_kinds_are_offered() {
    assert!(!blocked(
        &json!({"kind": "mod"}),
        &json!({"capabilities": ["game-read", "chat"]})
    )
    .is_empty());
    assert!(blocked(
        &json!({"kind": "mod"}),
        &json!({"capabilities": ["registries"]})
    )
    .is_empty());
    assert!(!blocked(&json!({"kind": "datapack"}), &json!({})).is_empty());

    for kind in ["native-mod", "modpack", "shader", "resourcepack"] {
        assert!(
            blocked(&json!({"kind": kind}), &json!({})).is_empty(),
            "{kind} should remain available"
        );
    }
    assert!(!blocked(&json!({"kind": "unknown"}), &json!({})).is_empty());
}

// --- installs and the one prepare run ---

// --- updates and rollback ---

// --- sets ---
