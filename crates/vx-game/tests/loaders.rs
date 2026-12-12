//! Ports of the pure and HTTP parts of test_loaders.py (lists, profile merging, Fabric install over the fake server).

use serde_json::json;
use vx_game::loaders::meta::*;
use vx_game::loaders::{library_key, merge_meta};

#[test]
fn neoforge_versions_map_to_minecraft() {
    let f = neoforge_minecraft;
    assert_eq!(f("21.1.265").as_deref(), Some("1.21.1"));
    assert_eq!(f("21.0.167").as_deref(), Some("1.21"));
    assert_eq!(f("20.4.237").as_deref(), Some("1.20.4"));
    assert_eq!(f("26.1.2.126").as_deref(), Some("26.1.2"));
    assert_eq!(f("26.3.0.100-beta").as_deref(), Some("26.3"));
    assert_eq!(f("0.25w14craftmine.3-beta"), None);
    assert_eq!(f("26.1.0.0-alpha.1+snapshot-1"), None);
}

#[test]
fn forge_index_marks_recommended_and_sorts_numerically() {
    let v: Vec<String> = [
        "1.20.1-47.2.0",
        "1.20.1-47.10.0",
        "1.20.1-47.3.0",
        "1.7.10-10.13.4.1614-1.7.10",
        "junk",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let idx = forge_index(
        &v,
        &json!({"1.20.1-recommended": "47.2.0", "1.20.1-latest": "47.10.0"}),
    );
    let vers = |k: &str| {
        idx[k]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["version"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(vers("1.20.1"), ["47.10.0", "47.3.0", "47.2.0"]);
    let rec: Vec<_> = idx["1.20.1"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["recommended"] == true)
        .map(|r| r["version"].clone())
        .collect();
    assert_eq!(rec, [json!("47.2.0")]);
    assert_eq!(idx["1.7.10"][0]["version"], "10.13.4.1614");
    assert_eq!(idx["1.7.10"][0]["artifact"], "1.7.10-10.13.4.1614-1.7.10");
    assert!(idx.get("junk").is_none());
}

#[test]
fn neoforge_index_prefers_stable() {
    let s = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let idx = neoforge_index(
        &s(&["21.1.10", "21.1.12-beta", "26.3.0.5-beta"]),
        &s(&["1.20.1-47.1.106"]),
    );
    let vers: Vec<_> = idx["1.21.1"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["version"].as_str().unwrap())
        .collect();
    assert_eq!(vers, ["21.1.12-beta", "21.1.10"]);
    let rec: Vec<_> = idx["1.21.1"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["recommended"] == true)
        .map(|r| r["version"].clone())
        .collect();
    assert_eq!(rec, [json!("21.1.10")]);
    assert!(idx["26.3"][0]["recommended"] == true && idx["1.20.1"][0]["module"] == "forge");
}

#[test]
fn profiles_parse_and_mark() {
    let fabric = mark(parse_profiles(
        &json!([{"loader": {"version": "0.17.0", "stable": false}}, {"loader": {"version": "0.16.5", "stable": true}}, {"loader": {}}, "x"]),
        false,
    ));
    let got: Vec<_> = fabric
        .iter()
        .map(|r| {
            (
                r["version"].as_str().unwrap().to_string(),
                r["recommended"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [("0.17.0".to_string(), false), ("0.16.5".to_string(), true)]
    );
    let quilt = parse_profiles(
        &json!([{"loader": {"version": "0.27.0-beta.1"}}, {"loader": {"version": "0.26.4"}}]),
        true,
    );
    assert_eq!(
        quilt
            .iter()
            .map(|r| r["stable"].as_bool().unwrap())
            .collect::<Vec<_>>(),
        [false, true]
    );
}

#[test]
fn merge_meta_child_wins_and_arguments_concatenate() {
    let parent = json!({"id": "1.21", "mainClass": "Vanilla", "downloads": {"client": {}},
        "libraries": [{"name": "org.ow2.asm:asm:9.0"}, {"name": "a:b:1"}, {"name": "l:n:1:natives-linux"}],
        "arguments": {"default-user-jvm": ["-Dd"], "jvm": ["-cp", "${classpath}"], "game": ["--v"]}});
    let child = json!({"id": "loader-1", "mainClass": "Loader", "inheritsFrom": "1.21",
        "libraries": [{"name": "org.ow2.asm:asm:9.6"}, {"name": "c:d:2"}], "arguments": {"jvm": ["-Dx=1"], "game": ["--l"]}});
    let out = merge_meta(&parent, &child).unwrap();
    assert!(out["id"] == "1.21" && out["mainClass"] == "Loader" && out.get("downloads").is_some());
    let names: Vec<_> = out["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "org.ow2.asm:asm:9.6",
            "c:d:2",
            "a:b:1",
            "l:n:1:natives-linux"
        ]
    );
    assert_eq!(
        out["arguments"]["jvm"],
        json!(["-cp", "${classpath}", "-Dx=1"])
    );
    assert_eq!(out["arguments"]["game"], json!(["--v", "--l"]));
    assert_eq!(out["arguments"]["default-user-jvm"], json!(["-Dd"]));
    assert_eq!(
        library_key(&json!({"name": "l:n:1:natives-linux"})),
        "l:n:natives-linux"
    );
}

#[test]
fn merge_legacy_arguments_replace() {
    let out = merge_meta(
        &json!({"id": "1.7", "mainClass": "A", "minecraftArguments": "--old", "libraries": []}),
        &json!({"mainClass": "B", "minecraftArguments": "--new ${x}", "libraries": []}),
    )
    .unwrap();
    assert!(out["minecraftArguments"] == "--new ${x}" && out["mainClass"] == "B");
}

#[test]
fn unknown_loader_and_bad_ids_are_refused() {
    assert!(check_loader(&json!("optifine"))
        .unwrap_err()
        .message
        .contains("Unknown loader"));
    assert!(check_id(&json!("../x"), "loader version")
        .unwrap_err()
        .message
        .contains("Bad"));
}

#[test]
fn plain_maven_metadata_still_reads() {
    assert_eq!(
        maven_versions(b"<metadata><versioning><versions><version>1.2.3</version></versions></versioning></metadata>")
            .unwrap(),
        ["1.2.3"]
    );
}

