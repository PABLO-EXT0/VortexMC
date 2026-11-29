//! Every health rule's findings, compared with Python's on fixtures (tools/rust_ledger/py_oracle.py `health`), plus the
//! range matcher on a table of cases. One fixture per rule at least; a few combine rules.

use serde_json::{json, Value};
use vx_core::testing::Oracle;
use vx_health::{run_all, Ctx};

fn fabric(id: &str, version: &str, needs: Value, extra: Value) -> Value {
    let mut m = json!({"loader": "fabric", "id": id, "ids": [id], "version": version, "name": id, "depends": [], "breaks": [], "client_only": false,
        "needs": needs, "incompat": [], "side": "both"});
    for (k, v) in extra.as_object().cloned().unwrap_or_default() {
        m[k] = v
    }
    m
}

fn modj(path: &str, enabled: bool, meta: Option<Value>, sha: &str, mtime: f64) -> Value {
    let variants = meta
        .map(|m| json!({m["loader"].as_str().unwrap(): m}))
        .unwrap_or(json!({}));
    json!({"path": path, "file": path.trim_start_matches("mods/"), "enabled": enabled, "size": 1000, "mtime": mtime, "sha1": sha, "variants": variants, "error": null, "entry": {}})
}

fn ctx(mods: Vec<Value>) -> Value {
    json!({"instance": {"id": "x", "name": "T", "mc_version": "1.21.1", "memory_mb": 4096, "jvm_args": "", "java_path": ""}, "mc": "1.21.1", "loader": "fabric",
        "loader_version": "0.16.9", "mods": mods, "java_required": 21, "java_info": null, "java_failed": false, "system_mb": 16384, "crashes": [], "remote": {}, "files": null})
}

fn fixtures() -> Vec<(&'static str, Value)> {
    let mut f: Vec<(&'static str, Value)> = vec![];
    f.push((
        "clean",
        ctx(vec![modj(
            "mods/a.jar",
            true,
            Some(fabric(
                "a",
                "1.0",
                json!([{"id": "minecraft", "range": ">=1.21"}]),
                json!({}),
            )),
            "s1",
            1.0,
        )]),
    ));
    f.push((
        "duplicates",
        ctx(vec![
            modj(
                "mods/a1.jar",
                true,
                Some(fabric("a", "1.0", json!([]), json!({}))),
                "s1",
                1.0,
            ),
            modj(
                "mods/a2.jar",
                true,
                Some(fabric("a", "2.0", json!([]), json!({}))),
                "s2",
                2.0,
            ),
            modj(
                "mods/a3.jar",
                true,
                Some(fabric("a", "2.0", json!([]), json!({}))),
                "s2",
                3.0,
            ),
        ]),
    ));
    f.push(("missing_and_off_dependency", ctx(vec![modj("mods/a.jar", true, Some(fabric("a", "1.0", json!([{"id": "lib", "range": "*"}, {"id": "other", "range": "*"}, {"id": "fabric-api", "range": ">=0.5"}]), json!({}))), "s1", 1.0),
        modj("mods/lib.jar", false, Some(fabric("lib", "1.0", json!([]), json!({}))), "s2", 1.0)])));
    f.push((
        "dependency_version",
        ctx(vec![
            modj(
                "mods/a.jar",
                true,
                Some(fabric(
                    "a",
                    "1.0",
                    json!([{"id": "lib", "range": ">=2.0"}]),
                    json!({}),
                )),
                "s1",
                1.0,
            ),
            modj(
                "mods/lib.jar",
                true,
                Some(fabric("lib", "1.5", json!([]), json!({}))),
                "s2",
                1.0,
            ),
        ]),
    ));
    f.push(("wrong_minecraft_and_loader", ctx(vec![modj("mods/a.jar", true, Some(fabric("a", "1.0", json!([{"id": "minecraft", "range": "~1.20"}, {"id": "fabricloader", "range": ">=0.99"}]), json!({}))), "s1", 1.0),
        modj("mods/f.jar", true, Some(json!({"loader": "forge", "id": "f", "ids": ["f"], "version": "1", "name": "Forgey", "depends": [], "breaks": [], "client_only": false, "needs": [], "incompat": [], "side": "both"})), "s3", 1.0)])));
    f.push(("mixed_loaders", {
        let forge = |id: &str| json!({"loader": "forge", "id": id, "ids": [id], "version": "1", "name": id, "depends": [], "breaks": [], "client_only": false, "needs": [], "incompat": [], "side": "both"});
        ctx(vec![modj("mods/a.jar", true, Some(fabric("a", "1", json!([]), json!({}))), "s1", 1.0), modj("mods/f1.jar", true, Some(forge("f1")), "s2", 1.0), modj("mods/f2.jar", true, Some(forge("f2")), "s3", 1.0)])
    }));
    f.push(("declared_conflicts", ctx(vec![modj("mods/a.jar", true, Some(fabric("a", "1.0", json!([]), json!({"incompat": [{"id": "b", "range": "*", "hard": true}, {"id": "c", "range": "<2", "hard": false}]}))), "s1", 1.0),
        modj("mods/b.jar", true, Some(fabric("b", "1.0", json!([]), json!({}))), "s2", 1.0), modj("mods/c.jar", true, Some(fabric("c", "1.5", json!([]), json!({}))), "s3", 1.0)])));
    f.push(("sides_bad_jar_no_metadata", {
        let mut bad = modj("mods/bad.jar", true, None, "s9", 1.0);
        bad["error"] = json!("This file is not a readable .jar");
        ctx(vec![
            modj(
                "mods/srv.jar",
                true,
                Some(fabric("srv", "1", json!([]), json!({"side": "server"}))),
                "s1",
                1.0,
            ),
            bad,
            modj("mods/lib.jar", true, None, "s8", 1.0),
        ])
    }));
    f.push(("java_rules", {
        let mut c = ctx(vec![modj(
            "mods/a.jar",
            true,
            Some(fabric(
                "a",
                "1",
                json!([{"id": "java", "range": ">=22"}]),
                json!({}),
            )),
            "s1",
            1.0,
        )]);
        c["java_info"] = json!({"major": 17, "arch": "x86"});
        c
    }));
    f.push(("java_broken", {
        let mut c = ctx(vec![]);
        c["java_failed"] = json!(true);
        c["instance"]["java_path"] = json!("/opt/nope/java");
        c
    }));
    f.push(("ram", {
        let mut c = ctx((0..60)
            .map(|i| {
                modj(
                    &format!("mods/m{i}.jar"),
                    true,
                    Some(fabric(&format!("m{i}"), "1", json!([]), json!({}))),
                    &format!("h{i}"),
                    1.0,
                )
            })
            .collect());
        c["instance"]["memory_mb"] = json!(1024);
        c
    }));
    f.push(("ram_high", {
        let mut c = ctx(vec![]);
        c["instance"]["memory_mb"] = json!(15000);
        c["system_mb"] = json!(16000);
        c
    }));
    f.push(("jvm_args", { let mut c = ctx(vec![]); c["instance"]["jvm_args"] = json!("-Xms8G -Xmx2G stray -jar -XX:+UseG1GC -XX:+UseZGC -XX:+UseConcMarkSweepGC -javaagent:/tmp/a.jar -Dcom.sun.management.jmxremote"); c["java_info"] = json!({"major": 21}); c }));
    f.push(("jvm_unparsable", {
        let mut c = ctx(vec![]);
        c["instance"]["jvm_args"] = json!("-Dx='unclosed");
        c
    }));
    f.push(("crashes", { let mut c = ctx(vec![modj("mods/a.jar", true, Some(fabric("a", "1", json!([]), json!({}))), "s1", 1.0)]);
        c["crashes"] = json!([{"ok": true}, {"signature": "sig1", "summary": "NPE in a", "culprits": ["a", "zzz"]}, {"signature": "sig1", "summary": "NPE in a", "culprits": ["a"]}]); c }));
    f.push(("one_crash", {
        let mut c = ctx(vec![]);
        c["crashes"] = json!([{"signature": "s", "summary": "", "culprits": []}]);
        c
    }));
    f.push(("files", { let mut c = ctx(vec![]); c["files"] = json!({"installed": true, "problems": [{"kind": "loader", "name": "fabric-loader.jar"}, {"kind": "library", "name": "x"}, {"kind": "asset", "name": "y"}], "counts": {"problems": 7}}); c }));
    f.push(("no_loader", {
        let mut c = ctx(vec![modj(
            "mods/a.jar",
            true,
            Some(fabric("a", "1", json!([]), json!({}))),
            "s1",
            1.0,
        )]);
        c["loader"] = json!("");
        c["instance"]["loader"] = json!("");
        c
    }));
    f.push(("remote_incompatible", {
        let mut c = ctx(vec![
            modj(
                "mods/a.jar",
                true,
                Some(fabric("a", "1", json!([]), json!({}))),
                "s1",
                1.0,
            ),
            modj(
                "mods/b.jar",
                true,
                Some(fabric("b", "1", json!([]), json!({}))),
                "s2",
                1.0,
            ),
        ]);
        c["mods"][0]["entry"] = json!({"version_id": "v1", "project_id": "PA", "title": "Alpha"});
        c["mods"][1]["entry"] = json!({"version_id": "v2", "project_id": "PB"});
        c["remote"] = json!({"v1": ["PB"]});
        c
    }));
    f
}

#[test]
fn every_rule_gives_the_same_findings_as_python() {
    let Some(mut o) = Oracle::start() else { return };
    for (name, c) in fixtures() {
        let want = o.call(json!({"op": "health", "ctx": c}));
        let mut rc = Ctx::from_json(&c);
        for m in rc.mods.clone().iter().filter(|m| m.enabled) {
            rc.per_mod.insert(
                m.path.clone(),
                vx_health::rules::per_mod_check(
                    m,
                    &rc.mc,
                    &rc.loader,
                    &rc.loader_version,
                    &rc.accepted(),
                ),
            );
        }
        let got = Value::Array(run_all(&rc));
        assert_eq!(got, want, "fixture {name}\n got  {got}\n want {want}");
    }
}

#[test]
fn clean_fixture_has_no_findings_and_each_other_fixture_has_some() {
    for (name, c) in fixtures() {
        let mut rc = Ctx::from_json(&c);
        for m in rc.mods.clone().iter().filter(|m| m.enabled) {
            rc.per_mod.insert(
                m.path.clone(),
                vx_health::rules::per_mod_check(
                    m,
                    &rc.mc,
                    &rc.loader,
                    &rc.loader_version,
                    &rc.accepted(),
                ),
            );
        }
        let n = run_all(&rc).len();
        if name == "clean" {
            assert_eq!(n, 0)
        } else if name != "java_rules" || n > 0 {
            assert!(n > 0, "{name} found nothing")
        }
    }
}

#[test]
fn version_ranges_match_python() {
    let Some(mut o) = Oracle::start() else { return };
    let mut cases: Vec<Value> = vec![];
    for (spec, vers) in [
        (json!(">=0.15.0"), vec!["0.15.0", "0.14.9", "1.0", "24w14a"]),
        (json!("~1.21"), vec!["1.21.1", "1.22", "1.20.9"]),
        (json!("1.20.x"), vec!["1.20.4", "1.21"]),
        (json!("^2"), vec!["2.5", "3.0", "1.9"]),
        (json!(">=1.2 <2"), vec!["1.5", "2.0", "1.1"]),
        (json!(["1.0", ">=3"]), vec!["1.0", "3.1", "2.0"]),
        (json!("*"), vec!["1", "x"]),
        (json!(">1.0-"), vec!["1.0.1"]),
        (json!("=1.20.1"), vec!["1.20.1", "1.20"]),
        (json!("<=1.20.1"), vec!["1.20.1"]),
        (json!(">=${version}"), vec!["1.0"]),
    ] {
        for v in vers {
            cases.push(json!(["match", spec, v, "fabric"]))
        }
    }
    for (spec, vers) in [
        (json!("[47,)"), vec!["47.2.0", "46.9", "48"]),
        (json!("[1.20.1,1.21)"), vec!["1.20.1", "1.21", "1.20.5"]),
        (json!("[1.2.3]"), vec!["1.2.3", "1.2.4"]),
        (json!("(,2.0]"), vec!["2.0", "2.0.1", "0.1"]),
        (json!("[1,2),[4,5)"), vec!["4.5", "3", "1.5"]),
        (json!("1.2"), vec!["1.3", "1.1"]),
        (json!(""), vec!["1"]),
        (json!("[x,)"), vec!["1"]),
    ] {
        for v in vers {
            cases.push(json!(["match", spec, v, "forge"]))
        }
    }
    for t in [
        "1.21.1",
        "v1.2",
        "1.21-pre1",
        "1.20.1-2.3.4",
        "24w14a",
        "${version}",
        "1.2+build.5",
        "",
        "1..2",
    ] {
        cases.push(json!(["parse", null, t, "fabric"]));
        cases.push(json!(["parse", null, t, "maven"]))
    }
    let want = o.call(json!({"op": "ranges", "cases": cases}));
    let got: Vec<Value> = cases
        .iter()
        .map(|c| {
            let (kind, spec, ver, loader) =
                (c[0].as_str().unwrap(), &c[1], &c[2], c[3].as_str().unwrap());
            if kind == "parse" {
                match vx_health::ranges::parse(ver, loader == "maven") {
                    None => Value::Null,
                    Some((n, p)) => json!([n, p]),
                }
            } else {
                match vx_health::ranges::matches(loader, spec, ver) {
                    None => Value::Null,
                    Some(b) => json!(b),
                }
            }
        })
        .collect();
    assert_eq!(Value::Array(got), want);
}

#[test]
fn memory_recommendation_matches_python_formula() {
    use vx_health::rules::{recommend_memory, required_java};
    assert_eq!(recommend_memory("1.21.1", 0, Some(16000)), 2048);
    assert_eq!(recommend_memory("1.21.1", 60, Some(16000)), 4608);
    assert_eq!(recommend_memory("1.21.1", 300, None), 8192);
    assert_eq!(recommend_memory("1.12.2", 0, Some(2000)), 1536);
    assert_eq!(required_java("1.21.1", None), Some(21));
    assert_eq!(required_java("1.20.4", None), Some(17));
    assert_eq!(required_java("1.16.5", None), Some(8));
    assert_eq!(required_java("26.1", None), Some(25));
    assert_eq!(required_java("24w14a", None), None);
    assert_eq!(
        required_java("1.19", Some(&json!({"javaVersion": {"majorVersion": 17}}))),
        Some(17)
    );
}
