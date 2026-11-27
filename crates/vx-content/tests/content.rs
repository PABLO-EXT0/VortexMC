//! Ports of test_content_rules.py and test_content_install.py against the Python fake Modrinth/CurseForge server.
mod contentfx;
use contentfx::*;
use serde_json::{json, Value};
use vx_content::content::modrinth::build_facets;
use vx_content::content::types::*;

macro_rules! world {
    () => {{
        let s = match fake::FakeServer::start() {
            Some(s) => s,
            None => return,
        };
        build(s, true)
    }};
    (strict) => {{
        let s = match fake::FakeServer::start() {
            Some(s) => s,
            None => return,
        };
        build(s, false)
    }};
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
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

#[test]
fn search_merges_dedupes_and_sends_the_right_params() {
    let w = world!();
    let sv = &w.server;
    sv.file("/v2/search", &j(json!({"hits": [modrinth_hit("AAA", "alpha"), modrinth_hit("ZZZ", "zeta")], "total_hits": 2})));
    sv.file("/v1/mods/search", &j(json!({"data": [cf_mod(7, "alpha", &[("1.21.1", 4)]), cf_mod(8, "other", &[("1.21.1", 4)])], "pagination": {"totalCount": 2}})));
    let res = search(&w, |a| a.query = "alp".into()).unwrap();
    let slugs: Vec<(String, String)> = res["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["source"].as_str().unwrap().into(),
                h["slug"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert!(
        slugs.contains(&("modrinth".into(), "alpha".into()))
            && !slugs.contains(&("curseforge".into(), "alpha".into()))
    );
    assert_eq!(
        res["hits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|h| h["slug"] == "alpha")
            .unwrap()["also"],
        json!(["curseforge"])
    );
    assert!(res["errors"] == json!([]) && res["has_more"] == false);
    let seen = sv.seen();
    let q = |p: &str| -> std::collections::HashMap<String, String> {
        url::Url::parse(&format!("http://x{p}"))
            .unwrap()
            .query_pairs()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let m = q(&seen
        .iter()
        .find(|(p, _)| p.starts_with("/v2/search"))
        .unwrap()
        .0);
    assert_eq!(m["limit"], "10");
    assert_eq!(
        serde_json::from_str::<Value>(&m["facets"]).unwrap()[1],
        json!(["versions:1.21.1"])
    );
    let (cp, ch) = seen
        .iter()
        .find(|(p, _)| p.starts_with("/v1/mods/search"))
        .unwrap();
    let c = q(cp);
    assert_eq!(
        (
            c["classId"].as_str(),
            c["gameId"].as_str(),
            c["gameVersion"].as_str(),
            c["modLoaderType"].as_str(),
            c["searchFilter"].as_str()
        ),
        ("6", "432", "1.21.1", "4", "alp")
    );
    assert!(
        ch["x-api-key"].is_null(),
        "the client never sends an API key"
    );
}

#[test]
fn search_without_a_key_failures_and_incompatible_marking() {
    let w = world!();
    w.cf_key.lock().unwrap().clear();
    w.server.file(
        "/v2/search",
        &j(json!({"hits": [modrinth_hit("AAA", "alpha")], "total_hits": 1})),
    );
    let res = search(&w, |_| {}).unwrap();
    assert!(
        res["hits"].as_array().unwrap().len() == 1 && res["errors"][0]["code"] == "not_configured"
    );
    assert!(!w.server.seen().iter().any(|(p, _)| p.starts_with("/v1/")));
    let only_cf = search(&w, |a| a.sources = s(&["curseforge"])).unwrap();
    assert!(only_cf["hits"] == json!([]) && only_cf["errors"][0]["source"] == "curseforge");
    // one source failing does not lose the other
    *w.cf_key.lock().unwrap() = "secret-key".into();
    w.server.faults("/v1/mods/search", json!([500, 500]));
    let res = search(&w, |a| a.query = "x".into()).unwrap();
    assert_eq!(
        res["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["source"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["modrinth"]
    );
    assert!(res["errors"][0]["source"] == "curseforge" && res["errors"][0]["code"] == "network");
    // incompatible results are marked, not hidden, when asked
    w.server.faults("/v1/mods/search", json!([]));
    w.server.file("/v1/mods/search", &j(json!({"data": [cf_mod(9, "legacy", &[("1.12.2", 1)])], "pagination": {"totalCount": 1}})));
    let res = search(&w, |a| {
        a.show_incompatible = true;
        a.query = "y".into()
    })
    .unwrap();
    let by: Vec<(String, Value)> = res["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| (h["slug"].as_str().unwrap().into(), h["compatible"].clone()))
        .collect();
    assert!(
        by.contains(&("alpha".into(), json!(true)))
            && by.contains(&("legacy".into(), json!(false)))
    );
    let strict = search(&w, |a| a.query = "z".into()).unwrap();
    assert!(strict["hits"]
        .as_array()
        .unwrap()
        .iter()
        .all(|h| h["compatible"] == true));
}

#[test]
fn paging_and_totals() {
    let w = world!();
    w.server.file(
        "/v2/search",
        &j(json!({"hits": [modrinth_hit("AAA", "alpha")], "total_hits": 40})),
    );
    w.server.file("/v1/mods/search", &j(json!({"data": [cf_mod(7, "alpha", &[("1.21.1", 4)])], "pagination": {"totalCount": 5}})));
    let res = search(&w, |a| a.page = 1).unwrap();
    assert!(res["has_more"] == true && res["total"] == 45);
    let offs: Vec<String> = w
        .server
        .seen()
        .iter()
        .filter(|(p, _)| p.contains("search"))
        .map(|(p, _)| {
            let u = url::Url::parse(&format!("http://x{p}")).unwrap();
            u.query_pairs()
                .find(|(k, _)| {
                    k == if p.contains("/v2/") {
                        "offset"
                    } else {
                        "index"
                    }
                })
                .unwrap()
                .1
                .to_string()
        })
        .collect();
    assert_eq!(offs, ["10", "10"]);
}

fn game(w: &World) -> std::path::PathBuf {
    w.instances
        .game_dir(w.instance["id"].as_str().unwrap())
        .unwrap()
}
fn listing(w: &World) -> Vec<Value> {
    w.content
        .store
        .listing(w.instance["id"].as_str().unwrap())
        .unwrap()
}
fn plan(w: &World, source: &str, pid: &str, kind: &str, vid: &str) -> vx_core::VxResult<Value> {
    w.content.plan(
        w.instance["id"].as_str().unwrap(),
        source,
        pid,
        kind,
        vid,
        "",
    )
}
fn codes(p: &Value) -> Vec<String> {
    p["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["code"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn plan_picks_newest_release_and_resolves_required_dependencies() {
    let w = world!();
    publish_alpha(&w, vec![("BBB", None, "required")]);
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert!(p["ok"] == true && p["problems"] == json!([]));
    let got: Vec<(String, String, String, String)> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["role"].as_str().unwrap().into(),
                i["project_id"].as_str().unwrap().into(),
                i["version"].as_str().unwrap().into(),
                i["action"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("main".into(), "AAA".into(), "2.0".into(), "install".into()),
            (
                "dependency".into(),
                "BBB".into(),
                "1.0".into(),
                "install".into()
            )
        ]
    );
    assert_eq!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["title"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["Alpha", "Beta Lib"]
    );
    assert_eq!(
        p["bytes"].as_u64().unwrap() as usize,
        jar().len() + lib().len()
    );
}

#[test]
fn install_downloads_verifies_records_and_cleans_up() {
    let w = world!();
    publish_alpha(&w, vec![("BBB", None, "required")]);
    let p = install(&w).unwrap();
    assert!(p["ok"] == true);
    assert_eq!(
        std::fs::read(game(&w).join("mods/AAA-2.0.jar")).unwrap(),
        jar()
    );
    assert_eq!(
        std::fs::read(game(&w).join("mods/BBB-1.0.jar")).unwrap(),
        lib()
    );
    let rows = listing(&w);
    let row = |pid: &str| {
        rows.iter()
            .find(|r| r["project_id"] == pid)
            .unwrap()
            .clone()
    };
    assert!(
        row("AAA")["role"] == "main"
            && row("BBB")["role"] == "dependency"
            && row("AAA")["sha1"] == sha1(&jar()).as_str()
    );
    assert!(
        row("AAA")["present"] == true
            && row("AAA")["loader"] == "fabric"
            && row("AAA")["mc_version"] == "1.21.1"
    );
    assert!(std::fs::read_dir(w.ctx.paths.tmp_dir())
        .unwrap()
        .flatten()
        .all(|e| !e.file_name().to_string_lossy().starts_with("content-")));
    let again = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert_eq!(
        again["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["action"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["skip", "skip"]
    );
}

#[test]
fn installing_another_version_replaces_the_old_file_keeps_dependencies_and_can_be_undone() {
    let w = world!();
    publish_alpha(&w, vec![("BBB", None, "required")]);
    install(&w).unwrap();
    let mut old = mver("a1", "AAA", "1.0", &w.server.base);
    old.body = jar()[..777].to_vec();
    old.deps = vec![("BBB", None, "required")];
    w.server.file("/v2/version/a1", &j(old.json()));
    w.server.file("/cdn/AAA-1.0.jar", &jar()[..777]);
    let p = plan(&w, "modrinth", "AAA", "mod", "a1").unwrap();
    let first = &p["items"][0];
    assert!(
        first["version_id"] == "a1"
            && first["action"] == "replace"
            && first["replaces"] == "mods/AAA-2.0.jar"
    );
    assert!(p["problems"] == json!([]) && p["items"][1]["action"] == "skip");
    let iid = w.instance["id"].as_str().unwrap();
    let task = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new());
    w.content
        .install(
            iid,
            "modrinth",
            "AAA",
            "mod",
            "a1",
            "",
            false,
            &task,
            "Switched Alpha",
        )
        .unwrap();
    assert!(
        game(&w).join("mods/AAA-1.0.jar").is_file()
            && !game(&w).join("mods/AAA-2.0.jar").exists()
            && game(&w).join("mods/BBB-1.0.jar").is_file()
    );
    assert_eq!(
        listing(&w)
            .iter()
            .filter(|r| r["project_id"] == "AAA")
            .map(|r| r["version"].clone())
            .collect::<Vec<_>>(),
        [json!("1.0")]
    );
    let hist = w.content.snapshots.list(iid).unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!(
        w.content
            .snapshots
            .undo(iid, hist[0]["id"].as_str().unwrap())
            .unwrap(),
        "Switched Alpha"
    );
    assert!(
        game(&w).join("mods/AAA-2.0.jar").is_file() && !game(&w).join("mods/AAA-1.0.jar").exists()
    );
    assert_eq!(
        listing(&w)
            .iter()
            .find(|r| r["project_id"] == "AAA")
            .unwrap()["version"],
        "2.0"
    );
}

#[test]
fn a_turned_off_mod_stays_off_after_it_is_replaced() {
    let w = world!();
    publish_alpha(&w, vec![]);
    install(&w).unwrap();
    std::fs::rename(
        game(&w).join("mods/AAA-2.0.jar"),
        game(&w).join("mods/AAA-2.0.jar.disabled"),
    )
    .unwrap();
    let mut old = mver("a1", "AAA", "1.0", &w.server.base);
    old.body = jar()[..777].to_vec();
    w.server.file("/v2/version/a1", &j(old.json()));
    w.server.file("/cdn/AAA-1.0.jar", &jar()[..777]);
    run_install(&w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    assert!(
        game(&w).join("mods/AAA-1.0.jar.disabled").is_file()
            && !game(&w).join("mods/AAA-1.0.jar").exists()
            && !game(&w).join("mods/AAA-2.0.jar.disabled").exists()
    );
}

#[test]
fn plan_problems_unknown_version_failed_download_and_force() {
    let w = world!();
    publish_alpha(&w, vec![("BBB", None, "required")]);
    let p = plan(&w, "modrinth", "AAA", "mod", "nope");
    // an unknown version id is a blocking problem (the site answers 404)
    assert!(
        p.as_ref()
            .map(|p| p["ok"] == false && p["problems"][0]["code"] == "no_version")
            .unwrap_or(false),
        "{p:?}"
    );
    w.server.file("/cdn/BBB-1.0.jar", b"tampered bytes");
    assert!(install(&w).unwrap_err().is_network());
    assert!(
        !game(&w).join("mods").exists()
            || std::fs::read_dir(game(&w).join("mods")).unwrap().count() == 0
    );
    assert!(listing(&w).is_empty());
}

#[test]
fn missing_dependency_build_is_a_warning_that_needs_force() {
    let w = world!();
    publish_alpha(&w, vec![("CCC", None, "required")]);
    let mut c1 = mver("c1", "CCC", "1.0", &w.server.base);
    c1.mc = vec!["1.19"];
    w.server
        .file("/v2/project/CCC/version", &j(json!([c1.json()])));
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert!(
        p["ok"] == true && codes(&p) == ["no_version"] && p["problems"][0]["level"] == "warning"
    );
    let e = install(&w).unwrap_err();
    assert_eq!(e.to_value()["details"]["problems"][0]["code"], "no_version");
    run_install(&w, "modrinth", "AAA", "mod", "", "", true, None).unwrap();
    assert!(game(&w).join("mods/AAA-2.0.jar").is_file());
}

#[test]
fn no_compatible_build_for_the_main_project_blocks() {
    let w = world!();
    let mut v = mver("a1", "AAA", "1.0", &w.server.base);
    v.mc = vec!["1.19"];
    w.server
        .file("/v2/project/AAA/version", &j(json!([v.json()])));
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert!(
        p["ok"] == false
            && p["problems"][0]["level"] == "blocking"
            && p["problems"][0]["message"]
                .as_str()
                .unwrap()
                .contains("Minecraft 1.21.1 on Fabric")
    );
    assert_eq!(
        run_install(&w, "modrinth", "AAA", "mod", "", "", true, None)
            .unwrap_err()
            .code,
        "validation"
    );
}

#[test]
fn optional_embedded_and_cyclic_dependencies_and_pins() {
    let w = world!();
    let h = w.server.base.clone();
    let mut a2 = mver("a2", "AAA", "2.0", &h);
    a2.deps = vec![
        ("OPT", None, "optional"),
        ("EMB", None, "embedded"),
        ("BBB", None, "required"),
    ];
    w.server
        .file("/v2/project/AAA/version", &j(json!([a2.json()])));
    let mut b1 = mver("b1", "BBB", "1.0", &h);
    b1.body = lib();
    b1.deps = vec![("AAA", None, "required")];
    w.server
        .file("/v2/project/BBB/version", &j(json!([b1.json()])));
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert_eq!(
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["project_id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["AAA", "BBB"]
    );
    // a pinned dependency version is used; a pin for another Minecraft falls back to a fitting build
    for (mc, want) in [(vec!["1.21.1"], "b-pin"), (vec!["1.19"], "b1")] {
        let w = world!();
        let h = w.server.base.clone();
        let mut a2 = mver("a2", "AAA", "2.0", &h);
        a2.deps = vec![("BBB", Some("b-pin"), "required")];
        w.server
            .file("/v2/project/AAA/version", &j(json!([a2.json()])));
        let mut pin = mver("b-pin", "BBB", "0.9", &h);
        pin.mc = mc;
        pin.body = lib();
        pin.filename = Some("BBB-0.9.jar");
        w.server.file("/v2/version/b-pin", &j(pin.json()));
        let mut b1 = mver("b1", "BBB", "1.0", &h);
        b1.body = lib();
        w.server
            .file("/v2/project/BBB/version", &j(json!([b1.json()])));
        assert_eq!(
            plan(&w, "modrinth", "AAA", "mod", "").unwrap()["items"][1]["version_id"],
            want
        );
    }
}

#[test]
fn explicit_version_outside_the_instance_untracked_files_and_hosts() {
    let w = world!();
    let mut old = mver("old", "AAA", "0.1", &w.server.base);
    old.mc = vec!["1.19"];
    w.server.file("/v2/version/old", &j(old.json()));
    let p = plan(&w, "modrinth", "AAA", "mod", "old").unwrap();
    assert!(p["ok"] == true && p["problems"][0]["code"] == "incompatible_version");
    w.server.file(
        "/v2/version/other",
        &j(mver("other", "ZZZ", "1", &w.server.base).json()),
    );
    assert!(plan(&w, "modrinth", "AAA", "mod", "other")
        .unwrap_err()
        .message
        .contains("another project"));
    publish_alpha(&w, vec![]);
    std::fs::create_dir_all(game(&w).join("mods")).unwrap();
    std::fs::write(game(&w).join("mods/AAA-2.0.jar"), b"mine").unwrap();
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap();
    assert_eq!(codes(&p), ["overwrite"]);
    assert_eq!(install(&w).unwrap_err().code, "validation");
    run_install(&w, "modrinth", "AAA", "mod", "", "", true, None).unwrap();
    assert_eq!(
        std::fs::read(game(&w).join("mods/AAA-2.0.jar")).unwrap(),
        jar()
    );
    let mut evil = mver("e1", "EVIL", "1", &w.server.base);
    evil.filename = Some("../../evil.jar");
    w.server
        .file("/v2/project/EVIL/version", &j(json!([evil.json()])));
    let p = plan(&w, "modrinth", "EVIL", "mod", "").unwrap();
    assert!(
        p["ok"] == false
            && p["problems"][0]["code"] == "bad_file"
            && !game(&w).parent().unwrap().join("evil.jar").exists()
    );
}

#[test]
fn untrusted_download_host_is_refused() {
    let w = world!(strict);
    publish_alpha(&w, vec![]);
    let p = plan(&w, "modrinth", "AAA", "mod", "").unwrap(); // the fake server is http://127.0.0.1
    assert!(
        p["ok"] == false
            && p["problems"][0]["message"]
                .as_str()
                .unwrap()
                .contains("trusted download sites")
    );
}

#[test]
fn resource_packs_shaders_and_datapacks_go_to_the_right_folders() {
    let w = world!();
    let h = w.server.base.clone();
    for (pid, kind, folder) in [
        ("RP", "resourcepack", "resourcepacks"),
        ("SH", "shader", "shaderpacks"),
    ] {
        let vid = format!("{pid}1");
        let mut v = mver(&vid, pid, "1", &h);
        v.loaders = vec!["minecraft"];
        let fname = format!("{pid}.zip");
        v.filename = Some(&fname);
        w.server
            .file(&format!("/v2/project/{pid}/version"), &j(json!([v.json()])));
        w.server.file(&format!("/cdn/{pid}.zip"), &jar());
        run_install(&w, "modrinth", pid, kind, "", "", false, None).unwrap();
        assert!(game(&w).join(folder).join(&fname).is_file());
    }
    let mut dp = mver("dp1", "DP", "1", &h);
    dp.loaders = vec!["datapack"];
    dp.filename = Some("dp.zip");
    w.server
        .file("/v2/project/DP/version", &j(json!([dp.json()])));
    w.server.file("/cdn/dp.zip", &jar());
    assert!(
        run_install(&w, "modrinth", "DP", "datapack", "", "", false, None)
            .unwrap_err()
            .message
            .contains("world")
    );
    let save = game(&w).join("saves/My World");
    std::fs::create_dir_all(&save).unwrap();
    std::fs::write(save.join("level.dat"), b"x").unwrap();
    assert_eq!(
        w.content
            .store
            .worlds(w.instance["id"].as_str().unwrap())
            .unwrap(),
        ["My World"]
    );
    assert!(run_install(
        &w,
        "modrinth",
        "DP",
        "datapack",
        "",
        "../escape",
        false,
        None
    )
    .unwrap_err()
    .message
    .contains("world"));
    run_install(
        &w, "modrinth", "DP", "datapack", "", "My World", false, None,
    )
    .unwrap();
    assert!(save.join("datapacks/dp.zip").is_file());
    // the Content tab lists them by world; only a listed pack has a path to remove
    let iid = w.instance["id"].as_str().unwrap();
    std::fs::create_dir_all(save.join("datapacks/folder pack")).unwrap();
    std::fs::write(save.join("datapacks/folder pack/pack.mcmeta"), b"{}").unwrap();
    std::fs::create_dir_all(save.join("datapacks/not a pack")).unwrap();
    let listed = w.content.store.datapacks(iid).unwrap();
    let names: Vec<_> = listed.iter().map(|p| (&p["world"], &p["file"])).collect();
    assert_eq!(
        names,
        [
            (&json!("My World"), &json!("dp.zip")),
            (&json!("My World"), &json!("folder pack"))
        ]
    );
    assert!(w.content.store.datapack(iid, "My World", "dp.zip").is_ok());
    for (world, file) in [
        ("My World", ".."),
        ("..", "dp.zip"),
        ("My World", "not a pack"),
    ] {
        assert!(w.content.store.datapack(iid, world, file).is_err());
    }
}

#[test]
fn another_loaders_build_is_refused_and_anyway_only_forgives_the_minecraft_version() {
    let w = world!();
    let mut forge = mver("fg", "AAA", "9", &w.server.base);
    forge.loaders = vec!["forge"];
    w.server.file("/v2/version/fg", &j(forge.json()));
    publish_alpha(&w, vec![]);
    let iid = w.instance["id"].as_str().unwrap();
    // picked by id: another loader is blocking, with or without "anyway"
    for anyway in [false, true] {
        let p = w
            .content
            .plan_with(iid, "modrinth", "AAA", "mod", "fg", "", anyway)
            .unwrap();
        assert_eq!(codes(&p), ["wrong_loader"]);
        assert!(p["ok"] == false && p["items"].as_array().unwrap().is_empty());
    }
    // nothing for this Minecraft version: refused, until "anyway", which keeps the loader and says so
    let mut old = mver("o1", "OLD", "1", &w.server.base);
    old.mc = vec!["1.19"];
    w.server
        .file("/v2/project/OLD/version", &j(json!([old.json()])));
    let p = plan(&w, "modrinth", "OLD", "mod", "").unwrap();
    assert_eq!(codes(&p), ["no_version"]);
    let p = w
        .content
        .plan_with(iid, "modrinth", "OLD", "mod", "", "", true)
        .unwrap();
    assert_eq!(codes(&p), ["incompatible_version"]);
    assert!(p["ok"] == true && p["items"][0]["version_id"] == "o1");
}

#[test]
fn instance_rules() {
    let w = world!();
    publish_alpha(&w, vec![]);
    let vanilla = make_instance(&w.instances, "Plain", "", "vanilla", "1.21.1");
    let horizon = make_instance(&w.instances, "Hz", "", "horizon", "26.3");
    let e = |i: &Value| {
        run_install(&w, "modrinth", "AAA", "mod", "", "", false, Some(i))
            .unwrap_err()
            .message
    };
    assert!(e(&vanilla).contains("mod loader") && e(&horizon).contains("Horizon"));
    assert!(w
        .content
        .plan(
            horizon["id"].as_str().unwrap(),
            "modrinth",
            "AAA",
            "resourcepack",
            "",
            ""
        )
        .unwrap_err()
        .message
        .contains("Horizon"));
    assert!(plan(&w, "modrinth", "AAA", "modpack", "")
        .unwrap_err()
        .message
        .to_lowercase()
        .contains("modpack"));
    w.active
        .lock()
        .unwrap()
        .push(w.instance["id"].as_str().unwrap().into());
    assert!(install(&w).unwrap_err().message.contains("Stop the game"));
    assert_eq!(
        plan(&w, "bogus", "AAA", "mod", "").unwrap_err().code,
        "validation"
    );
}

#[test]
fn curseforge_plan_install_dependency_types_manual_only_and_keys() {
    let w = world!();
    let (h, sv) = (w.server.base.clone(), &w.server);
    let mut main = cf_file(70, 7, "alpha-cf", &h);
    main.deps = vec![(8, 3), (9, 2), (10, 5)];
    let mut beta = cf_file(71, 7, "alpha-beta", &h);
    beta.rel = 2;
    beta.date = "2026-04-01T00:00:00Z";
    sv.file(
        "/v1/mods/7/files",
        &j(json!({"data": [main.json(), beta.json()]})),
    );
    let mut dep = cf_file(80, 8, "lib-cf", &h);
    dep.body = lib();
    sv.file("/v1/mods/8/files", &j(json!({"data": [dep.json()]})));
    sv.file(
        "/v1/mods/7",
        &j(json!({"data": {"id": 7, "name": "Alpha CF"}})),
    );
    sv.file(
        "/v1/mods/8",
        &j(json!({"data": {"id": 8, "name": "Lib CF"}})),
    );
    sv.file("/cdn/alpha-cf.jar", &jar());
    sv.file("/cdn/lib-cf.jar", &lib());
    let p = plan(&w, "curseforge", "7", "mod", "").unwrap();
    let got: Vec<(String, String)> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["title"].as_str().unwrap().into(),
                i["version_id"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("Alpha CF".to_string(), "70".to_string()),
            ("Lib CF".to_string(), "80".to_string())
        ]
    );
    run_install(&w, "curseforge", "7", "mod", "", "", false, None).unwrap();
    let rows = listing(&w);
    assert!(
        rows.iter().all(|r| r["source"] == "curseforge")
            && rows
                .iter()
                .map(|r| r["project_id"].as_str().unwrap())
                .collect::<std::collections::BTreeSet<_>>()
                == ["7", "8"].into_iter().collect()
    );
    assert!(sv
        .seen()
        .iter()
        .any(|(q, _)| q.starts_with("/v1/mods/7/files")
            && q.contains("modLoaderType=4")
            && q.contains("gameVersion=1.21.1")));
    assert!(sv
        .seen()
        .iter()
        .filter(|(q, _)| q.starts_with("/v1/"))
        .all(|(_, hd)| hd["x-api-key"].is_null()));
    // files without a download url are manual only, and never guessed
    let w2 = world!();
    let locked = CfFile {
        url: None,
        ..cf_file(70, 7, "locked", &w2.server.base)
    };
    w2.server
        .file("/v1/mods/7/files", &j(json!({"data": [locked.json()]})));
    w2.server.file(
        "/v1/mods/7",
        &j(json!({"data": {"id": 7, "name": "Locked"}})),
    );
    let p = plan(&w2, "curseforge", "7", "mod", "").unwrap();
    assert!(
        p["ok"] == false
            && p["problems"][0]["code"] == "manual_download"
            && p["problems"][0]["message"]
                .as_str()
                .unwrap()
                .contains("CurseForge page")
    );
    assert!(run_install(&w2, "curseforge", "7", "mod", "", "", true, None).is_err());
    assert!(!w2
        .server
        .seen()
        .iter()
        .any(|(q, _)| q.contains("forgecdn") || q.contains("edge.")));
    // no key: a clear error; bad ids never reach the network
    w2.cf_key.lock().unwrap().clear();
    assert_eq!(
        w2.content
            .versions("curseforge", "7", "mod", "1.21.1", "fabric", false)
            .unwrap_err()
            .code,
        "not_configured"
    );
    *w2.cf_key.lock().unwrap() = "k".into();
    let before = w2.server.seen().len();
    for bad in ["abc", "7/../8", "7?x=1"] {
        assert_eq!(
            w2.content
                .versions("curseforge", bad, "mod", "", "", false)
                .unwrap_err()
                .code,
            "validation"
        );
    }
    assert_eq!(w2.server.seen().len(), before);
}

#[test]
fn categories_merge_sources() {
    let w = world!();
    w.server.file("/v2/tag/category", &j(json!([{"name": "adventure", "project_type": "mod"}, {"name": "fabric", "project_type": "mod"}, {"name": "decoration", "project_type": "resourcepack"}])));
    w.server.file("/v1/categories", &j(json!({"data": [{"id": 5, "slug": "adventure", "name": "Adventure"}, {"id": 6, "slug": "tech", "name": "Tech"}, {"id": 1, "slug": "mods", "name": "Mods", "isClass": true}]})));
    let cats = w.content.categories("mod").unwrap();
    let got: Vec<(String, Value)> = cats
        .iter()
        .map(|c| (c["slug"].as_str().unwrap().into(), c["sources"].clone()))
        .collect();
    assert_eq!(
        got,
        [
            ("adventure".to_string(), json!(["modrinth", "curseforge"])),
            ("tech".to_string(), json!(["curseforge"]))
        ]
    );
    w.server.file(
        "/v2/search",
        &j(json!({"hits": [modrinth_hit("AAA", "alpha")], "total_hits": 1})),
    );
    w.server.file("/v1/mods/search", &j(json!({"data": [cf_mod(7, "alpha", &[("1.21.1", 4)])], "pagination": {"totalCount": 1}})));
    let res = search(&w, |a| a.category = "tech".into()).unwrap();
    assert!(
        res["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["source"].as_str().unwrap())
            .collect::<Vec<_>>()
            == ["curseforge"]
            && res["errors"][0]["code"] == "skipped"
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
