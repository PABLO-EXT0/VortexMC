//! The review of a picked folder against Python's, field for field (tools/rust_ledger/py_oracle.py `import_review`):
//! launcher facts, loader and Minecraft version read from the mods themselves, notes, categories, the programs list.

mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use vx_core::testing::Oracle;

fn jar(root: &Path, rel: &str, meta: Value, file: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    z.start_file(file, zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(meta.to_string().as_bytes()).unwrap();
    z.finish().unwrap();
}

fn fabric_jar(root: &Path, rel: &str, id: &str, mc: &str) {
    jar(
        root,
        rel,
        json!({"schemaVersion": 1, "id": id, "version": "1.0", "depends": {"minecraft": mc}}),
        "fabric.mod.json",
    );
}

fn fixtures(r: &Path) {
    // Prism: stated everything, a program, a link-free tree, commands, bad java
    put(r, "prism/instance.cfg", b"name=Stated\nOverrideMemory=true\nMaxMemAlloc=6000\nOverrideJavaArgs=true\nJvmArgs=-Xmx1G -Dok=1\nOverrideJavaLocation=true\nJavaPath=relative/java\nPreLaunchCommand=echo\nOverrideWindow=true\nMinecraftWinWidth=1000\nMinecraftWinHeight=800\n");
    put(r, "prism/mmc-pack.json", json!({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.20.1"}, {"uid": "net.minecraftforge", "version": "47.3.0"}, {"uid": "com.cleanroommc", "version": "1"}]}).to_string().as_bytes());
    put(r, "prism/minecraft/mods/a.jar", b"not a jar");
    put(r, "prism/minecraft/config/helper.jar", b"program");
    put(r, "prism/minecraft/config/run.sh", b"#!");
    put(r, "prism/minecraft/saves/W/level.dat", b"l");
    put(r, "prism/minecraft/options.txt", b"o");
    put(r, "prism/minecraft/servers.dat", b"s");
    put(r, "prism/minecraft/screenshots/a.png", b"p");
    put(r, "prism/minecraft/launcher_accounts.json", b"{}");
    put(r, "prism/minecraft/extra stuff/readme.txt", b"x");
    // plain folder: loader and Minecraft version only from the mods
    fabric_jar(r, "mods-only/mods/a.jar", "a", "~1.20.1");
    fabric_jar(r, "mods-only/mods/b.jar", "b", ">=1.20");
    jar(
        r,
        "mods-only/mods/f.jar",
        json!({"schemaVersion": 1, "id": "f", "version": "1", "depends": {"minecraft": "1.20.1"}}),
        "fabric.mod.json",
    );
    put(r, "mods-only/options.txt", b"o");
    // ties and nothing clear
    fabric_jar(r, "loose/mods/a.jar", "a", ">=1.12");
    // no mods, a .fabric folder
    put(r, "folder-hint/.fabric/x", b"x");
    put(r, "folder-hint/saves/W/level.dat", b"l");
    // official: latest release, a version Mojang does not list, the usual one
    put(r, "official/launcher_profiles.json", json!({"profiles": {
        "a": {"name": "Latest", "lastVersionId": "latest-release", "gameDir": "ga", "javaArgs": "-Xmx3G -XX:+UseG1GC -javaagent:x.jar"},
        "b": {"name": "Future", "lastVersionId": "9.9.9", "gameDir": "gb"},
        "c": {"name": "Odd", "lastVersionId": "1.16.5", "gameDir": "gc", "javaArgs": "-Xmx512 \"broken"},
        "d": {"name": "Empty", "lastVersionId": "1.12.2", "gameDir": "gd"}}}).to_string().as_bytes());
    for g in ["ga", "gb", "gc"] {
        put(r, &format!("official/{g}/mods/m.jar"), b"m");
    }
    std::fs::create_dir_all(r.join("official/gd")).unwrap();
    put(r, "official/gd/readme.txt", b"nothing to import");
}

#[test]
fn reviews_match_python() {
    let Some(mut o) = Oracle::start() else { return };
    let env = Env::new();
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    fixtures(r);
    let versions = ["1.21.1", "1.20.1", "1.16.5", "1.12.2"];
    let mut bad = vec![];
    for rel in ["prism", "mods-only", "loose", "folder-hint", "official"] {
        let folder = r.join(rel);
        let want = o.call(json!({"op": "import_review", "folder": folder.to_string_lossy(), "versions": versions, "latest": {"release": "1.21.1", "snapshot": "24w40a"}}));
        let got: Vec<Value> = env.importers.add_folder(&folder).unwrap()["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| match env.importers.review(s["id"].as_str().unwrap()) {
                Ok(mut v) => {
                    v.as_object_mut().unwrap().remove("disk");
                    json!({"source": s, "review": v})
                }
                Err(e) => json!({"source": s, "err": {"code": e.code, "message": e.message}}),
            })
            .collect();
        let want = want.as_array().unwrap_or_else(|| panic!("{rel}: {want}"));
        assert_eq!(got.len(), want.len(), "{rel}: source count");
        for (g, w) in got.iter().zip(want) {
            if g != w {
                let keys: Vec<String> = g
                    .as_object()
                    .unwrap()
                    .iter()
                    .flat_map(|(k, gv)| match (gv.as_object(), w[k].as_object()) {
                        (Some(a), Some(b)) => a
                            .keys()
                            .chain(b.keys())
                            .filter(|kk| a.get(*kk) != b.get(*kk))
                            .map(|kk| {
                                format!(
                                    "{k}.{kk}: rust {} / python {}",
                                    a.get(kk).unwrap_or(&Value::Null),
                                    b.get(kk).unwrap_or(&Value::Null)
                                )
                            })
                            .collect::<Vec<_>>(),
                        _ => vec![format!("{k}: rust {gv} / python {}", w[k])],
                    })
                    .filter(|_| true)
                    .collect();
                bad.push(format!(
                    "{rel} / {}: {}",
                    g["source"]["name"],
                    keys.join("; ")
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // the fixtures really exercise detection (not two empty answers agreeing)
    let id = env.importers.add_folder(&r.join("mods-only")).unwrap()["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rv = env.importers.review(&id).unwrap();
    assert_eq!(
        (
            rv["loader"].as_str(),
            rv["loader_from"].as_str(),
            rv["mc_version"].as_str(),
            rv["mc_from"].as_str()
        ),
        (Some("fabric"), Some("mods"), Some("1.20.1"), Some("mods"))
    );
    let id = env.importers.add_folder(&r.join("prism")).unwrap()["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let rv = env.importers.review(&id).unwrap();
    assert_eq!(rv["program_count"], 2);
    assert_eq!(rv["java"]["reason"], "It is not a full path.");
}
