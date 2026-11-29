//! import_formats.py against the Rust port on a table of launcher files (tools/rust_ledger/py_oracle.py `import_formats`).
//! Prism's instance.cfg in both writers, mmc-pack.json with loaders and odd components, launcher_profiles.json entries,
//! version files with inheritsFrom, and the -Xmx arithmetic.

use serde_json::{json, Value};
use vx_core::testing::Oracle;
use vx_import::formats::*;

fn versions() -> Value {
    json!({
        "fabric-loader-0.16.9-1.21.1": {"id": "fabric-loader-0.16.9-1.21.1", "inheritsFrom": "1.21.1", "libraries": [{"name": "net.fabricmc:fabric-loader:0.16.9"}, {"name": "net.fabricmc:intermediary:1.21.1"}]},
        "1.20.1-forge-47.3.0": {"id": "1.20.1-forge-47.3.0", "inheritsFrom": "1.20.1", "libraries": [{"name": "net.minecraftforge:forge:1.20.1-47.3.0"}]},
        "neoforge-21.1.77": {"id": "neoforge-21.1.77", "inheritsFrom": "1.21.1", "libraries": [{"name": "net.neoforged:neoforge:21.1.77"}]},
        "1.8.9-OptiFine": {"id": "1.8.9-OptiFine", "inheritsFrom": "1.8.9", "libraries": [{"name": "optifine:OptiFine:1.8.9_HD_U_M5"}]},
        "loop-a": {"inheritsFrom": "loop-b", "libraries": []},
        "loop-b": {"inheritsFrom": "loop-a", "libraries": []},
        "1.7.10-Forge10.13.4.1614-1.7.10": {"id": "x", "inheritsFrom": "1.7.10", "libraries": [{"name": "net.minecraftforge:forge:1.7.10-10.13.4.1614-1.7.10"}]},
        "jarred": {"jar": "1.19.2", "libraries": []},
        "weird": {"inheritsFrom": 5, "libraries": "no"},
        "1.21.1": {"id": "1.21.1", "libraries": []},
    })
}

fn cfg_cases() -> Vec<String> {
    vec![
        "[General]\nConfigVersion=1.3\nname=\"My \\\"Pack\\\"\"\nOverrideMemory=true\nMaxMemAlloc=6144\nOverrideJavaArgs=true\nJvmArgs=-Dfoo=bar -XX:+UseG1GC\nOverrideWindow=true\nMinecraftWinWidth=1280\nMinecraftWinHeight=720\n".into(),
        "name=Old MultiMC\nOverrideMemory=false\nMaxMemAlloc=9999\nJvmArgs=-Xmx1g\nOverrideJavaLocation=true\nJavaPath=/usr/bin/java\nPreLaunchCommand=echo hi\nWrapperCommand=gamemoderun\n".into(),
        "# comment\n; other\n[Section]\nkey = value with spaces \nbad line\nname=A\\tB\\nC\\\\D\r\nOverrideWindow=true\nMinecraftWinWidth=99\nMinecraftWinHeight=99999\n".into(),
        format!("name={}\nOverrideMemory=true\nMaxMemAlloc=70000000\n", "x".repeat(200)),
        "name=ünï\u{2028}OverrideMemory=true\nMaxMemAlloc=512\n".into(),
        "".into(),
    ]
}

fn packs() -> Vec<Value> {
    vec![
        json!({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.21.1"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.16.9"}, {"uid": "net.fabricmc.intermediary", "version": "1.21.1", "dependencyOnly": true}, {"uid": "org.lwjgl3", "version": "3.3.3"}]}),
        json!({"formatVersion": 1, "components": [{"uid": "net.minecraft", "cachedVersion": "1.12.2"}, {"uid": "net.minecraftforge", "version": "14.23.5.2860"}, {"uid": "com.mumfrey.liteloader", "version": "1"}, {"uid": "me.thing.other", "cachedName": "Other Thing"}, {"uid": "com.x.dep", "dependencyOnly": true}, {"uid": "off.one", "disabled": true}]}),
        json!({"formatVersion": 2, "components": [{"uid": "net.minecraft", "version": "1.21"}]}),
        json!({"formatVersion": true, "components": [{"uid": "net.minecraft", "version": "1.8"}, {"uid": "x.y", "cachedName": 5}]}),
        json!({"components": [{"uid": "net.minecraft", "version": "", "cachedVersion": "1.16.5"}, {"uid": "net.neoforged", "version": "21.1.1"}, {"uid": "net.legacyfabric.fabric-loader", "version": "1"}]}),
        json!([1, 2]),
        json!(null),
        json!({"formatVersion": 1, "components": "nope"}),
    ]
}

fn profiles() -> Vec<Value> {
    vec![
        json!({"name": " Fab ", "lastVersionId": "fabric-loader-0.16.9-1.21.1", "javaArgs": "-Xmx3G -Xms1G -XX:+UseZGC -Dname=\"a b\"", "javaDir": " /opt/java/bin/java ", "resolution": {"width": 1280, "height": "720"}, "gameDir": "/x"}),
        json!({"lastVersionId": "latest-release", "type": "latest-release"}),
        json!({"lastVersionId": "latest-snapshot"}),
        json!({"name": "T", "lastVersionId": "1.20.1-forge-47.3.0", "type": "custom"}),
        json!({"lastVersionId": "neoforge-21.1.77"}),
        json!({"lastVersionId": "1.8.9-OptiFine"}),
        json!({"lastVersionId": "loop-a"}),
        json!({"lastVersionId": "1.7.10-Forge10.13.4.1614-1.7.10"}),
        json!({"lastVersionId": "jarred"}),
        json!({"lastVersionId": "weird"}),
        json!({"lastVersionId": "1.21.1", "javaArgs": "-Xmx512 \"unterminated", "resolution": {"width": 10, "height": true}}),
        json!({"lastVersionId": "fabric-loader-0.15.0-1.20.4"}),
        json!({"lastVersionId": "1.19-forge-41.0.0"}),
        json!({"lastVersionId": ""}),
        json!({"lastVersionId": 4}),
        json!("str"),
    ]
}

#[test]
fn formats_match_python() {
    let Some(mut o) = Oracle::start() else { return };
    let vers = versions();
    let mut cases: Vec<Value> = vec![];
    for c in cfg_cases() {
        cases.push(json!(["cfg", c]));
    }
    for (i, p) in packs().into_iter().enumerate() {
        for c in cfg_cases().into_iter().take(3) {
            cases.push(json!(["mmc", p, c]));
        }
        cases.push(json!(["mmc", p, cfg_cases()[i % 6]]));
    }
    let mut ids: Vec<String> = vers.as_object().unwrap().keys().cloned().collect();
    ids.extend(
        [
            "missing-id",
            "fabric-loader-0.16.1-1.20.1",
            "quilt-loader-0.26.0-1.21",
            "neoforge-20.4.1",
            "1.12.2-forge-14.23.5.2860",
            "1.20.4",
            "snapshot24w10a",
        ]
        .map(String::from),
    );
    for id in &ids {
        cases.push(json!(["loader", id, vers]));
    }
    for p in profiles() {
        cases.push(json!(["profile", p, vers]));
    }
    for m in [
        "-Xmx4G",
        "-Xmx2048m -Xms512m",
        "-Xmx512k",
        "-XMX1g",
        "-Xmx -Xms",
        "-Dx=\"a b\" -Xmx1g -Xss1m",
        "-Xmx512 ",
        "\"bad",
        "",
        "  -Xms1G  ",
    ] {
        cases.push(json!(["memory", m]));
    }
    for t in [
        r#"{"profiles": {"a": {"x": 1}, "b": 2, "c": {"y": 2}}, "clientToken": "secret"}"#,
        "not json",
        r#"[1]"#,
        r#"{"profiles": []}"#,
        r#"{"profiles": {"k": {"a": 1}, "k": {"a": 2}}}"#,
    ] {
        cases.push(json!(["profiles", t]));
    }
    let want = o.call(json!({"op": "import_formats", "cases": cases}));
    let read = |_: &Value| {
        let vers = vers.clone();
        move |id: &str| vers.get(id).cloned()
    };
    let mut bad = vec![];
    for (c, w) in cases.iter().zip(want.as_array().unwrap()) {
        let kind = c[0].as_str().unwrap();
        let got: Value = match kind {
            "cfg" => json!(parse_cfg(c[1].as_str().unwrap())),
            "mmc" => map_mmc(&c[1], &parse_cfg(c[2].as_str().unwrap())).to_value(),
            "loader" => {
                let f = read_loader(c[1].as_str().unwrap(), &read(&c[2]));
                json!({"mc_version": f.mc_version, "loader": f.loader, "loader_version": f.loader_version, "unsupported": f.unsupported})
            }
            "profile" => map_profile(&c[1], &read(&c[2]))
                .map(|m| m.to_value())
                .unwrap_or(Value::Null),
            "memory" => {
                let (mb, rest) = memory_from_args(c[1].as_str().unwrap());
                json!([mb, rest])
            }
            "profiles" => {
                let v = read_profiles(c[1].as_str().unwrap());
                Value::Object(v.into_iter().collect())
            }
            _ => unreachable!(),
        };
        if &got != w {
            bad.push(format!("{c}\n  rust   {got}\n  python {w}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ:\n{}",
        bad.len(),
        cases.len(),
        bad.join("\n")
    );
}
