//! Ports of the pure and HTTP parts of test_loaders.py (lists, profile merging, Fabric install over the fake server).
#[path = "../../vx-net/tests/fake/mod.rs"]
mod fake;

use serde_json::{json, Value};
use std::sync::Arc;
use vx_game::loaders::meta::*;
use vx_game::loaders::{library_key, merge_meta, Loaders};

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

fn meta_dir() -> (tempfile::TempDir, LoaderMeta) {
    let d = tempfile::tempdir().unwrap();
    let m = LoaderMeta::new(d.path().to_path_buf());
    (d, m)
}

#[test]
fn lists_come_from_the_services_and_fall_back_when_offline() {
    let s = server!();
    let (_d, mut meta) = meta_dir();
    meta.ep.fabric = format!("{}/fabric", s.base);
    s.file("/fabric/versions/loader/9.9", json!([{"loader": {"version": "0.17.0-beta", "stable": false}}, {"loader": {"version": "0.16.0", "stable": true}}]).to_string().as_bytes());
    s.file(
        "/fabric/versions/game",
        json!([{"version": "9.9"}, {"version": "9.8"}])
            .to_string()
            .as_bytes(),
    );
    let got = meta.versions("fabric", "9.9", false).unwrap();
    assert_eq!(
        got,
        json!({"versions": [{"version": "0.17.0-beta", "stable": false, "recommended": false}, {"version": "0.16.0", "stable": true, "recommended": true}], "stale": false})
    );
    assert_eq!(
        meta.games("fabric", false).unwrap()["versions"],
        json!(["9.9", "9.8"])
    );
    assert_eq!(
        meta.resolve("fabric", "9.9", "").unwrap()["version"],
        "0.16.0"
    );
    // the saved list stands in when the service is gone; with nothing saved the error is a readable network one
    meta.ep.fabric = "http://127.0.0.1:9/fabric".into();
    assert_eq!(meta.versions("fabric", "9.9", true).unwrap()["stale"], true);
    assert!(meta.resolve("fabric", "9.9", "1.0.0").is_err());
    assert!(meta
        .versions("fabric", "1.0.0", true)
        .unwrap_err()
        .is_network());
}

#[test]
fn forge_and_neoforge_lists_from_maven_xml() {
    let s = server!();
    let (_d, mut meta) = meta_dir();
    meta.ep.forge_maven = format!("{}/forgemaven", s.base);
    meta.ep.forge_promos = format!("{}/promos.json", s.base);
    s.file("/forgemaven/net/minecraftforge/forge/maven-metadata.xml",
        b"<metadata><versioning><versions><version>1.20.1-47.2.0</version><version>1.20.1-47.3.0</version></versions></versioning></metadata>");
    s.file(
        "/promos.json",
        json!({"promos": {"1.20.1-recommended": "47.2.0"}})
            .to_string()
            .as_bytes(),
    );
    let v = meta.versions("forge", "1.20.1", false).unwrap();
    assert_eq!(
        v["versions"],
        json!([{"version": "47.3.0", "stable": true, "recommended": false}, {"version": "47.2.0", "stable": true, "recommended": true}])
    );
    assert_eq!(
        meta.games("forge", false).unwrap()["versions"],
        json!(["1.20.1"])
    );
    assert_eq!(
        meta.resolve("forge", "1.20.1", "").unwrap()["artifact"],
        "1.20.1-47.2.0"
    );
    // entity bombs are refused (a network error, so the saved list stands in)
    s.file(
        "/forgemaven/net/minecraftforge/forge/maven-metadata.xml",
        b"<!DOCTYPE x [<!ENTITY a \"b\">]><metadata/>",
    );
    assert_eq!(
        meta.versions("forge", "1.20.1", true).unwrap()["stale"],
        true
    );
    assert!(
        maven_versions(b"<!DOCTYPE x [<!ENTITY a \"b\">]><metadata/>")
            .unwrap_err()
            .message
            .contains("invalid data")
    );
}

#[test]
fn fabric_profile_installs_once_and_merges() {
    let s = server!();
    let home = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(home.path().to_path_buf())).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let mojang = Arc::new(vx_game::launch::mojang::Mojang::new(
        ctx.paths.clone(),
        net.downloader.clone(),
        None,
    ));
    let mut loaders = Loaders::new(&ctx.paths, net.downloader.clone(), mojang);
    loaders.meta.ep.fabric = format!("{}/fabric", s.base);
    let profile = json!({"id": "fabric-loader-0.16.0-9.9", "inheritsFrom": "9.9", "mainClass": "Main",
        "arguments": {"game": ["--fabric-flag"], "jvm": []}, "libraries": [{"name": "x:loaderlib:1.0", "url": "http://x/"}]});
    s.file(
        "/fabric/versions/loader/9.9/0.16.0/profile/json",
        profile.to_string().as_bytes(),
    );
    let task = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new());
    assert!(!loaders.installed("fabric", "9.9", "0.16.0"));
    let vanilla = json!({"id": "9.9", "mainClass": "Vanilla", "libraries": [{"name": "a:b:1"}], "arguments": {"game": ["--v"], "jvm": []}});
    let got = loaders
        .install("fabric", "9.9", "0.16.0", &vanilla, "", &task, (0.0, 1.0))
        .unwrap();
    assert_eq!(got["mainClass"], "Main");
    assert!(loaders.installed("fabric", "9.9", "0.16.0"));
    let hits = s.hits("/fabric/versions/loader/9.9/0.16.0/profile/json");
    loaders
        .install("fabric", "9.9", "0.16.0", &vanilla, "", &task, (0.0, 1.0))
        .unwrap();
    assert_eq!(
        s.hits("/fabric/versions/loader/9.9/0.16.0/profile/json"),
        hits,
        "an installed profile is not fetched again"
    );
    let inst =
        json!({"id": "x", "mc_version": "9.9", "loader": "fabric", "loader_version": "0.16.0"});
    let merged = loaders
        .prepare(&inst, &vanilla, "", &task, (0.0, 1.0))
        .unwrap();
    assert_eq!(merged["mainClass"], "Main");
    assert_eq!(merged["arguments"]["game"], json!(["--v", "--fabric-flag"]));
    // a profile for another Minecraft is refused and never stored
    s.file(
        "/fabric/versions/loader/9.9/0.17.0/profile/json",
        json!({"inheritsFrom": "1.0", "mainClass": "M", "libraries": []})
            .to_string()
            .as_bytes(),
    );
    assert!(loaders
        .install("fabric", "9.9", "0.17.0", &vanilla, "", &task, (0.0, 1.0))
        .unwrap_err()
        .message
        .contains("not 9.9"));
    assert!(!loaders.installed("fabric", "9.9", "0.17.0"));
    assert_eq!(
        loaders
            .prepare(
                &json!({"loader": "", "loader_version": ""}),
                &vanilla,
                "",
                &task,
                (0.0, 1.0)
            )
            .unwrap(),
        vanilla
    );
    let no_version =
        json!({"id": "x", "mc_version": "9.9", "loader": "fabric", "loader_version": ""});
    assert_eq!(
        loaders
            .prepare(&no_version, &vanilla, "", &task, (0.0, 1.0))
            .unwrap_err()
            .code,
        "validation"
    );
    let _: Value = json!(null);
}

/// Forge installer flow with a fake installer jar and a fake `java` (no JDK, no real game, no network): the installer is
/// downloaded with its published checksum, run as `java -jar <jar> --installClient <dir>`, and the profile and libraries
/// it leaves behind are kept. The JDK step is the fake script (the real installer needs a JDK; see STATUS-GAPS.md).
#[cfg(unix)]
#[test]
fn forge_installer_flow_failure_and_bad_checksum_with_a_fake_installer() {
    use sha1::Digest;
    use std::os::unix::fs::PermissionsExt;
    let s = server!();
    let home = tempfile::tempdir().unwrap();
    let ctx = vx_core::context::AppContext::create(Some(home.path().join("home"))).unwrap();
    let net = vx_net::Net::new(
        &ctx,
        Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
    );
    let mojang = Arc::new(vx_game::launch::mojang::Mojang::new(
        ctx.paths.clone(),
        net.downloader.clone(),
        None,
    ));
    let mut loaders = Loaders::new(&ctx.paths, net.downloader.clone(), mojang.clone());
    loaders.meta.ep.forge_maven = format!("{}/forgemaven", s.base);
    loaders.meta.ep.forge_promos = format!("{}/promos.json", s.base);
    // vanilla files the installer is given
    let client = b"client-jar".to_vec();
    let vanilla = json!({"id": "9.9", "mainClass": "Vanilla", "libraries": [], "arguments": {"game": [], "jvm": []},
        "downloads": {"client": {"url": format!("{}/client.jar", s.base), "sha1": hex::encode(sha1::Sha1::digest(&client)), "size": client.len()}}});
    std::fs::create_dir_all(mojang.version_dir("9.9").unwrap()).unwrap();
    std::fs::write(
        mojang.version_dir("9.9").unwrap().join("9.9.json"),
        vanilla.to_string(),
    )
    .unwrap();
    s.file("/client.jar", &client);
    // the "installer": any bytes with a published checksum; the fake java does what the installer would
    let jar = b"PK pretend installer".to_vec();
    let path = "/forgemaven/net/minecraftforge/forge/9.9-1.0/forge-9.9-1.0-installer.jar";
    s.file(path, &jar);
    s.file(
        &format!("{path}.sha1"),
        hex::encode(sha1::Sha1::digest(&jar)).as_bytes(),
    );
    s.file("/forgemaven/net/minecraftforge/forge/maven-metadata.xml", b"<metadata><versioning><versions><version>9.9-1.0</version></versions></versioning></metadata>");
    s.file(
        "/promos.json",
        json!({"promos": {"9.9-recommended": "1.0"}})
            .to_string()
            .as_bytes(),
    );
    let profile = json!({"id": "9.9-forge-1.0", "inheritsFrom": "9.9", "mainClass": "Main", "arguments": {"game": ["--forge-flag", "${library_directory}"], "jvm": []},
        "libraries": [{"name": "net.fake:forge:1.0", "downloads": {"artifact": {"path": "net/fake/forge/1.0/forge-1.0.jar", "url": "", "size": 20}}}]});
    let fake_java = |exit: i32| {
        let p = home.path().join(format!("java-{exit}"));
        // args: -jar <installer> --installClient <dir>
        std::fs::write(&p, format!("#!/bin/sh\nd=\"$4\"\nmkdir -p \"$d/versions/9.9-forge-1.0\" \"$d/libraries/net/fake/forge/1.0\"\ncat > \"$d/versions/9.9-forge-1.0/9.9-forge-1.0.json\" <<'EOF'\n{profile}\nEOF\nprintf 'forge patched client' > \"$d/libraries/net/fake/forge/1.0/forge-1.0.jar\"\necho installing\nexit {exit}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let task = vx_core::tasks::Task::detached("t", vx_core::events::EventBus::new());
    assert_eq!(
        loaders.meta.versions("forge", "9.9", false).unwrap()["versions"],
        json!([{"version": "1.0", "stable": true, "recommended": true}])
    );
    // failure: exit code 9, nothing kept
    let e = loaders
        .install(
            "forge",
            "9.9",
            "1.0",
            &vanilla,
            fake_java(9).to_str().unwrap(),
            &task,
            (0.0, 1.0),
        )
        .unwrap_err();
    assert!(e.message.contains("exit code 9"), "{}", e.message);
    assert!(!loaders.installed("forge", "9.9", "1.0"));
    assert!(!loaders.root.join("work/forge-9.9-1.0").exists());
    // a bad published checksum: the installer never runs
    s.file(&format!("{path}.sha1"), "0".repeat(40).as_bytes());
    let e = loaders
        .install(
            "forge",
            "9.9",
            "1.0",
            &vanilla,
            fake_java(0).to_str().unwrap(),
            &task,
            (0.0, 1.0),
        )
        .unwrap_err();
    assert!(
        e.message.to_lowercase().contains("checksum")
            || e.message.to_lowercase().contains("hash")
            || e.is_network(),
        "{}",
        e.message
    );
    assert!(!loaders.installed("forge", "9.9", "1.0"));
    // the real thing
    s.file(
        &format!("{path}.sha1"),
        hex::encode(sha1::Sha1::digest(&jar)).as_bytes(),
    );
    let got = loaders
        .install(
            "forge",
            "9.9",
            "1.0",
            &vanilla,
            fake_java(0).to_str().unwrap(),
            &task,
            (0.0, 1.0),
        )
        .unwrap();
    assert_eq!(got["mainClass"], "Main");
    assert!(loaders.installed("forge", "9.9", "1.0"));
    assert_eq!(
        std::fs::read(
            mojang
                .libraries_dir
                .join("net/fake/forge/1.0/forge-1.0.jar")
        )
        .unwrap(),
        b"forge patched client"
    );
    assert!(!loaders.root.join("work/forge-9.9-1.0").exists());
    assert!(
        std::fs::read_dir(loaders.root.join("installers"))
            .map(|rd| rd.flatten().count())
            .unwrap_or(0)
            == 0,
        "the installer jar is removed"
    );
    let merged = loaders
        .prepare(
            &json!({"id": "x", "mc_version": "9.9", "loader": "forge", "loader_version": "1.0"}),
            &vanilla,
            "",
            &task,
            (0.0, 1.0),
        )
        .unwrap();
    assert_eq!(
        merged["arguments"]["game"],
        json!(["--forge-flag", "${library_directory}"])
    );
    assert!(s.hits(path) >= 2, "downloaded for the failed run, retried on the bad checksum, downloaded again for the real one");
}

#[test]
fn plain_maven_metadata_still_reads() {
    assert_eq!(
        maven_versions(b"<metadata><versioning><versions><version>1.2.3</version></versions></versioning></metadata>")
            .unwrap(),
        ["1.2.3"]
    );
}

#[test]
fn an_installer_with_no_published_checksum_is_never_run() {
    use vx_game::loaders::install::sidecar_sha1;
    let s = server!();
    s.file("/i.jar.sha1", b"no hash here");
    let e = sidecar_sha1(&format!("{}/i.jar", s.base), "Forge").unwrap_err();
    assert!(e.message.contains("checksum"), "{}", e.message);
    s.file(
        "/i.jar.sha1",
        format!("{}  i.jar", "ab".repeat(20)).as_bytes(),
    );
    assert_eq!(
        sidecar_sha1(&format!("{}/i.jar", s.base), "Forge").unwrap(),
        "ab".repeat(20)
    );
}
