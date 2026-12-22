//! Ports of test_content_rules.py and test_content_install.py (the cases that ran against the Python fake server were removed).
mod contentfx;
use serde_json::{json, Value};
use vx_content::content::modrinth::build_facets;
use vx_content::content::types::*;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn curseforge_worlds_are_the_maps_class_and_link_to_the_publisher() {
    use vx_content::content::curseforge::{class_id, hit};
    assert_eq!(class_id("world"), 17);
    assert_eq!(check_kind(&json!("world")).unwrap(), "world");
    assert_eq!(target_dir("world"), None);
    assert!(loaders_for("world", "fabric").is_empty());
    let world = hit(
        &json!({
            "id": 42, "slug": "castle", "name": "Castle",
            "links": {"websiteUrl": "https://www.curseforge.com/minecraft/worlds/castle"},
            "allowModDistribution": true
        }),
        "world",
    );
    assert_eq!(world["kind"], "world");
    assert_eq!(world["manual"], true);
    assert!(page_host_ok(&world["page"]));
}

#[test]
fn facets_and_loader_rules() {
    let f =
        |k, m, l: &[&str], c| serde_json::from_str::<Value>(&build_facets(k, m, &s(l), c)).unwrap();
    assert_eq!(
        f("mod", "1.21.1", &["quilt", "fabric"], "adventure"),
        json!([
            ["project_type:mod"],
            ["versions:1.21.1"],
            ["categories:quilt", "categories:fabric"],
            ["categories:adventure"]
        ])
    );
    assert_eq!(
        f("datapack", "", &[], ""),
        json!([["project_type:mod"], ["categories:datapack"]])
    );
    assert_eq!(loaders_for("mod", "quilt"), ["quilt", "fabric"]);
    assert!(loaders_for("shader", "fabric").is_empty());
}

#[test]
fn pick_best_prefers_release_then_loader_then_newest() {
    let v = |id: &str, ch: &str, date: &str, loaders: &[&str], ok: bool| json!({"id": id, "channel": ch, "date": date, "loaders": loaders, "mc_versions": ["1.21.1"], "downloadable": ok});
    let id = |x: Option<Value>| x.map(|v| v["id"].as_str().unwrap().to_string());
    let fab = s(&["fabric"]);
    assert_eq!(
        id(pick_best(
            &[
                v("old", "release", "2026-01", &["fabric"], true),
                v("new", "release", "2026-02", &["fabric"], true),
                v("beta", "beta", "2026-03", &["fabric"], true)
            ],
            "1.21.1",
            &fab
        ))
        .as_deref(),
        Some("new")
    );
    assert_eq!(
        id(pick_best(
            &[
                v("beta", "beta", "2026-03", &["fabric"], true),
                v("alpha", "alpha", "2026-04", &["fabric"], true)
            ],
            "1.21.1",
            &fab
        ))
        .as_deref(),
        Some("beta")
    );
    assert_eq!(
        id(pick_best(
            &[
                v("fab", "release", "2026-05", &["fabric"], true),
                v("quilt", "release", "2026-01", &["quilt"], true)
            ],
            "1.21.1",
            &s(&["quilt", "fabric"])
        ))
        .as_deref(),
        Some("quilt")
    );
    assert_eq!(
        id(pick_best(
            &[
                v("nodl", "release", "2026-05", &["fabric"], false),
                v("dl", "release", "2026-01", &["fabric"], true)
            ],
            "1.21.1",
            &fab
        ))
        .as_deref(),
        Some("dl")
    );
    assert!(pick_best(
        &[v("x", "release", "2026-01", &["forge"], true)],
        "1.21.1",
        &fab
    )
    .is_none());
    assert!(pick_best(
        &[v("x", "release", "2026-01", &["fabric"], true)],
        "1.20",
        &fab
    )
    .is_none());
}

#[test]
fn hit_compatibility_uses_exact_build_pairs_when_known() {
    let cf = json!({"builds": [["1.20.1", "forge"], ["1.21.1", "fabric"]]});
    assert_eq!(hit_compatible(&cf, "1.21.1", &s(&["fabric"])), Some(true));
    assert_eq!(hit_compatible(&cf, "1.21.1", &s(&["forge"])), Some(false));
    assert_eq!(
        hit_compatible(
            &json!({"mc_versions": ["1.21.1"], "loaders": ["fabric"]}),
            "1.21.1",
            &s(&["forge"])
        ),
        Some(false)
    );
    assert_eq!(hit_compatible(&json!({"mc_versions": []}), "", &[]), None);
}

#[test]
fn unsafe_file_names_are_refused_and_hosts_are_checked() {
    for name in [
        "../x.jar",
        "a/b.jar",
        "a\\b.jar",
        ".hidden.jar",
        "x.exe",
        "x.jar.",
        "CON.jar",
        "x:y.jar",
        "",
        "x.jar ",
        ".jar",
    ] {
        assert_eq!(
            safe_filename(&json!(name)).unwrap_err().code,
            "validation",
            "{name:?}"
        );
    }
    assert_eq!(
        safe_filename(&json!("../x.jar")).unwrap_err().message,
        "The site sent an unsafe file name: '../x.jar'"
    );
    assert_eq!(
        safe_filename(&json!("Good-1.0.JAR")).unwrap(),
        "Good-1.0.JAR"
    );
    assert!(
        download_host_ok(&json!("https://cdn.modrinth.com/data/x/y.jar"))
            && download_host_ok(&json!("https://edge.forgecdn.net/files/1/2/a.jar"))
    );
    assert!(
        !download_host_ok(&json!("http://cdn.modrinth.com/x.jar"))
            && !download_host_ok(&json!("https://evilmodrinth.com/x.jar"))
    );
    assert!(
        !download_host_ok(&json!("https://modrinth.com.evil.example/x.jar"))
            && !download_host_ok(&Value::Null)
    );
    assert!(
        page_host_ok(&json!("https://www.curseforge.com/minecraft/mc-mods/x"))
            && !page_host_ok(&json!("https://example.com/"))
    );
    assert_eq!(
        check_ref(&json!("a/b"), "project id").unwrap_err().message,
        "Bad project id"
    );
    assert_eq!(
        check_num(&json!("12x"), "file id").unwrap_err().code,
        "validation"
    );
}

/// modrinth.hit: the project page link is `https://modrinth.com/<kind>/<slug>`, the slug falls back to the project id,
/// and a hit with neither has no link (modrinth.py `PAGE_TYPE`).
#[test]
fn modrinth_hit_links_to_the_project_page() {
    use vx_content::content::modrinth::hit;
    for kind in ["mod", "modpack", "resourcepack", "shader", "datapack"] {
        let h = hit(&json!({"slug": "sodium", "project_id": "AANobbMI"}), kind);
        assert_eq!(h["page"], format!("https://modrinth.com/{kind}/sodium"));
        assert_eq!(h["kind"], kind);
    }
    let by_id = hit(&json!({"project_id": "AANobbMI"}), "mod");
    assert_eq!(by_id["page"], "https://modrinth.com/mod/AANobbMI");
    assert_eq!(by_id["slug"], "AANobbMI");
    assert_eq!(hit(&json!({}), "mod")["page"], "");
}

/// test_hardening_runtime.py::test_old_leftovers_in_tmp_are_swept_and_new_work_is_not
#[test]
fn old_leftovers_in_tmp_are_swept_and_new_work_is_not() {
    use std::time::{Duration, SystemTime};
    let d = tempfile::tempdir().unwrap();
    let (old, fresh, other) = (
        d.path().join("content-old"),
        d.path().join("content-new"),
        d.path().join("keep-me"),
    );
    for p in [&old, &fresh, &other] {
        std::fs::create_dir(p).unwrap();
        std::fs::write(p.join("f"), "x").unwrap();
    }
    std::fs::write(d.path().join("modpack-old.zip"), "x").unwrap();
    let day = Duration::from_secs(86400);
    let set = |p: &std::path::Path, t: SystemTime| {
        std::fs::File::open(p).unwrap().set_modified(t).unwrap()
    };
    let now = SystemTime::now();
    for p in [&old, &other, &d.path().join("modpack-old.zip")] {
        set(p, now - day * 2);
    }
    vx_content::services::sweep_tmp(d.path(), now);
    assert!(!old.exists() && !d.path().join("modpack-old.zip").exists());
    assert!(fresh.exists(), "new work stays");
    assert!(other.exists(), "only our own prefixes are swept");
}

#[test]
fn horizon_instances_take_only_resource_packs_and_shaders_from_the_sites() {
    assert!(horizon_takes("resourcepack"));
    assert!(horizon_takes("shader"));
    for kind in ["mod", "datapack", "modpack", "world", "bogus", ""] {
        assert!(!horizon_takes(kind), "{kind} must stay refused on Horizon");
    }
}
