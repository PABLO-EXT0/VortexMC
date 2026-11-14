//! The Fast mode half of test_perf.py (catalog, install, refusals, hash mismatch), against the Python fake Modrinth.
#[path = "../../vx-content/tests/contentfx/mod.rs"]
#[allow(dead_code)]
mod contentfx;
use contentfx::*;
use serde_json::json;
use std::sync::Arc;
use vx_core::events::EventBus;
use vx_core::tasks::Task;
use vx_health::fast_mode::{FastMode, CURATED};

fn task() -> Arc<Task> {
    Task::detached("t", EventBus::new())
}

fn publish_fast(w: &World, slugs: &[&str], mc: &str) {
    for (n, slug) in slugs.iter().enumerate() {
        let pid: String = slug.to_uppercase().chars().take(6).collect();
        let body = [jar(), vec![n as u8]].concat();
        let vid = format!("v{slug}");
        let name = format!("{slug}-1.0.jar");
        let mut v = mver(&vid, &pid, "1.0", &w.server.base);
        v.mc = vec![mc];
        v.body = body.clone();
        v.filename = Some(name.as_str());
        w.server.file(
            &format!("/v2/project/{slug}/version"),
            &j(json!([v.json()])),
        );
        w.server.file(&format!("/cdn/{name}"), &body);
    }
}

fn fast(w: &World) -> FastMode {
    let a = w.active.clone();
    FastMode {
        content: w.content.clone(),
        instances: w.instances.clone(),
        is_active: Arc::new(move |i| a.lock().unwrap().iter().any(|x| x == i)),
    }
}

fn world() -> Option<World> {
    Some(build(fake::FakeServer::start()?, true))
}

#[test]
fn catalog_marks_available_and_missing_and_hides_other_versions() {
    let Some(w) = world() else { return };
    publish_fast(&w, &["sodium", "lithium"], "1.21.1");
    let rows = fast(&w)
        .catalog("1.21.1", w.instance["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r["slug"].as_str().unwrap())
            .collect::<Vec<_>>(),
        CURATED.iter().map(|c| c.0).collect::<Vec<_>>()
    );
    let by = |s: &str| rows.iter().find(|r| r["slug"] == s).unwrap().clone();
    assert!(by("sodium")["available"] == true && by("sodium")["version"] == "1.0");
    assert!(
        by("modernfix")["available"] == false
            && !by("modernfix")["reason"].as_str().unwrap().is_empty()
    );
    assert!(rows.iter().all(|r| r["installed"] == false));
    // builds for another Minecraft version are not offered
    let w2 = world().unwrap(); // a new world: the first one has the answers cached
    publish_fast(&w2, &["sodium", "lithium"], "1.20.1");
    assert!(fast(&w2)
        .catalog("1.21.1", "")
        .unwrap()
        .iter()
        .all(|r| r["available"] == false));
}

#[test]
fn install_adds_available_mods_reports_the_rest_and_does_nothing_twice() {
    let Some(w) = world() else { return };
    publish_fast(&w, &["sodium", "lithium"], "1.21.1");
    let iid = w.instance["id"].as_str().unwrap().to_string();
    let t = task();
    let res = fast(&w).install(&iid, None, &t).unwrap();
    let mut added: Vec<&str> = res["added"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    added.sort();
    assert_eq!(
        (added, res["files"].clone()),
        (vec!["Lithium", "Sodium"], json!(2))
    );
    let mut skipped: Vec<&str> = res["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["slug"].as_str().unwrap())
        .collect();
    skipped.sort();
    assert_eq!(
        skipped,
        [
            "entityculling",
            "ferrite-core",
            "immediatelyfast",
            "modernfix"
        ]
    );
    let mods = w.instances.game_dir(&iid).unwrap().join("mods");
    let mut names: Vec<String> = std::fs::read_dir(&mods)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["lithium-1.0.jar", "sodium-1.0.jar"]);
    assert!(
        t.message().contains("2 performance mods, 4 skipped") || t.message().contains("Added 2"),
        "{}",
        t.message()
    );
    let again = fast(&w).install(&iid, None, &task()).unwrap();
    assert_eq!(
        (again["added"].clone(), again["files"].clone()),
        (json!([]), json!(0))
    );
    // only what was chosen
    let w2 = world().unwrap();
    publish_fast(&w2, &["sodium", "lithium"], "1.21.1");
    let only = fast(&w2)
        .install(
            w2.instance["id"].as_str().unwrap(),
            Some(&["lithium".to_string()]),
            &task(),
        )
        .unwrap();
    assert_eq!(
        (only["added"].clone(), only["skipped"].clone()),
        (json!(["Lithium"]), json!([]))
    );
}

#[test]
fn install_refuses_wrong_instances_and_a_hash_mismatch_installs_nothing() {
    let Some(w) = world() else { return };
    publish_fast(&w, &["sodium", "lithium"], "1.21.1");
    for (loader, kind, mc) in [("", "vanilla", "1.21.1"), ("quilt", "vanilla", "1.21.1")] {
        let inst = make_instance(&w.instances, "X", loader, kind, mc);
        assert_eq!(
            fast(&w)
                .install(inst["id"].as_str().unwrap(), None, &task())
                .unwrap_err()
                .code,
            "validation",
            "{loader}"
        );
    }
    let iid = w.instance["id"].as_str().unwrap().to_string();
    w.active.lock().unwrap().push(iid.clone());
    assert_eq!(
        fast(&w).install(&iid, None, &task()).unwrap_err().code,
        "validation"
    );
    w.active.lock().unwrap().clear();
    w.server.file("/cdn/lithium-1.0.jar", &lib()); // not what Modrinth's hash says
    assert!(fast(&w).install(&iid, None, &task()).is_err());
    let mods = w.instances.game_dir(&iid).unwrap().join("mods");
    assert!(!mods.exists() || std::fs::read_dir(&mods).unwrap().count() == 0);
}
