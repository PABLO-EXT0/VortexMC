//! Folder detection and scanning against Python: the sources a launcher folder holds and the files an import would take
//! from each (tools/rust_ledger/py_oracle.py `import_classify`). One fixture per launcher the Python code knows.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use vx_core::testing::Oracle;
use vx_import::sources::{classify, detect, path_str, Source};
use vx_import::tree;

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

fn game_files(game: &Path) {
    put(game, "mods/a.jar", "jar-a");
    put(game, "mods/.index/a.toml", "idx");
    put(game, "mods/off.jar.disabled", "off");
    put(game, "config/x.toml", "cfg");
    put(game, "saves/World/level.dat", "lvl");
    put(game, "saves/World/session.lock", "lock");
    put(game, "options.txt", "fov:90");
    put(game, "servers.dat", "srv");
    put(game, "screenshots/a.png", "png");
    put(game, "resourcepacks/p.zip", "zip");
    put(
        game,
        "logs/latest.log",
        "Loading Minecraft 1.20.1 with Fabric Loader 0.15.0\n",
    );
    put(game, "launcher_accounts.json", "{\"secret\":1}");
    put(game, "config/token.txt", "t");
    put(game, "libraries/x.jar", "lib");
    put(game, "weird name.txt", "w");
    put(game, "Backups/old.zip", "b");
}

fn view(s: &Source) -> Value {
    json!({"id": s.id, "kind": s.kind, "name": s.name, "root": s.root.as_deref().map(path_str), "mapped": s.mapped.to_value(), "problem": s.problem})
}

fn rust_side(found: &[Source]) -> Vec<Value> {
    found
        .iter()
        .map(|s| {
            let mut row = view(s);
            if let (Some(root), true) = (&s.root, s.problem.is_empty()) {
                row["scan"] = match tree::scan(&vx_core::security::resolve(root)) {
                    Ok(t) => {
                        let mut files: Vec<Value> = t.files.iter().map(|f| json!([f.path, f.size, f.category])).collect();
                        files.sort_by_key(|v| v.to_string());
                        let mut links = t.links.clone();
                        links.sort();
                        let mut odd = t.odd.clone();
                        odd.sort();
                        json!({"files": files, "categories": t.categories, "links": links, "odd": odd, "secrets": t.secrets, "left_out": t.left_out})
                    }
                    Err(e) => json!({"err": {"code": e.code, "message": e.message}}),
                };
            }
            row
        })
        .collect()
}

/// Python sorts file rows as lists; compare after the same ordering.
fn sorted_scan(mut v: Vec<Value>) -> Vec<Value> {
    for row in v.iter_mut() {
        if let Some(files) = row.pointer_mut("/scan/files").and_then(Value::as_array_mut) {
            files.sort_by(|a, b| {
                let (a, b) = (a.as_array().unwrap(), b.as_array().unwrap());
                (a[0].as_str(), a[1].as_u64(), a[2].as_str()).cmp(&(
                    b[0].as_str(),
                    b[1].as_u64(),
                    b[2].as_str(),
                ))
            });
        }
    }
    v
}

struct Fixture {
    _d: tempfile::TempDir,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_path_buf();
    // Prism: instances dir with InstanceDir setting honoured, two instances, one never started
    put(
        &r,
        "prism/prismlauncher.cfg",
        "[General]\nInstanceDir=custom\n",
    );
    let inst = r.join("prism/custom/Pack One");
    put(&inst, "instance.cfg", "[General]\nname=Pack One\nOverrideMemory=true\nMaxMemAlloc=5000\nOverrideJavaArgs=true\nJvmArgs=-Dx=1\nOverrideWindow=true\nMinecraftWinWidth=1000\nMinecraftWinHeight=700\n");
    put(&inst, "mmc-pack.json", &json!({"formatVersion": 1, "components": [{"uid": "net.minecraft", "version": "1.20.1"}, {"uid": "net.minecraftforge", "version": "47.3.0"}]}).to_string());
    game_files(&inst.join("minecraft"));
    put(&r, "prism/custom/Never/instance.cfg", "name=Never\n");
    put(
        &r,
        "prism/custom/Never/mmc-pack.json",
        &json!({"components": [{"uid": "net.minecraft", "version": "1.19"}]}).to_string(),
    );
    put(
        &r,
        "prism/custom/NoVersion/instance.cfg",
        "name=NoVersion\n",
    );
    put(&r, "prism/custom/NoVersion/.minecraft/mods/b.jar", "b");
    put(&r, "prism/custom/Jar/instance.cfg", "name=Jar\n");
    put(
        &r,
        "prism/custom/Jar/mmc-pack.json",
        &json!({"components": [{"uid": "net.minecraft", "version": "1.12.2"}]}).to_string(),
    );
    put(&r, "prism/custom/Jar/jarmods/x.jar", "j");
    put(&r, "prism/custom/Jar/minecraft/mods/c.jar", "c");
    put(&r, "prism/custom/.tmp/instance.cfg", "name=skip\n");
    // MultiMC portable
    put(&r, "multimc/instances/M1/instance.cfg", "name=M1\n");
    put(&r, "multimc/instances/M1/mmc-pack.json", &json!({"components": [{"uid": "net.minecraft", "version": "1.16.5"}, {"uid": "net.fabricmc.fabric-loader", "version": "0.14.0"}]}).to_string());
    game_files(&r.join("multimc/instances/M1/.minecraft"));
    // Official launcher: profiles of every flavour
    let mc = r.join("official");
    put(&mc, "launcher_profiles.json", &json!({"profiles": {
        "a": {"name": "Fabric", "lastVersionId": "fabric-loader-0.16.9-1.21.1", "javaArgs": "-Xmx2G -Dq=1", "gameDir": "game-a"},
        "b": {"lastVersionId": "latest-release"},
        "c": {"lastVersionId": "latest-snapshot", "lastUsed": "1970-01-01T00:00:00.000Z"},
        "d": {"name": "Escape", "lastVersionId": "1.20.1", "gameDir": "../../etc"},
        "e": {"name": "Gone", "lastVersionId": "1.19", "gameDir": "/definitely/not/here"},
        "f": {"name": "Forge", "lastVersionId": "1.20.1-forge-47.3.0", "gameDir": "game-a"}}, "clientToken": "x"}).to_string());
    put(&mc, "launcher_accounts.json", "{}");
    put(&mc, "versions/fabric-loader-0.16.9-1.21.1/fabric-loader-0.16.9-1.21.1.json", &json!({"inheritsFrom": "1.21.1", "libraries": [{"name": "net.fabricmc:fabric-loader:0.16.9"}]}).to_string());
    game_files(&mc.join("game-a"));
    game_files(&mc);
    // TLauncher: per-version game folders, and the TLauncher marker
    let tl = r.join("tlauncher");
    put(&tl, "TlauncherProfiles.json", "{}");
    put(&tl, "launcher_profiles.json", "{}");
    put(&tl, "versions/1.12.2-forge-14.23.5.2860/mods/t.jar", "t");
    put(&tl, "versions/1.20.1/options.txt", "o");
    put(&tl, "versions/empty/readme.txt", "r");
    // a plain folder
    put(&r, "plain/saves/W/level.dat", "l");
    put(&r, "plain/options.txt", "o");
    // Crit
    put(&r, "crit/instances/C1/instance.json", &json!({"name": "Crit One", "version": "1.20.4", "loader": "Fabric", "loader_version": "0.15.7"}).to_string());
    game_files(&r.join("crit/instances/C1/game"));
    put(
        &r,
        "crit/instances/C2/instance.json",
        &json!({"name": "Hz", "version": "26.3", "loader": "horizon"}).to_string(),
    );
    put(&r, "crit/instances/C2/game/mods/h.jar", "h");
    put(
        &r,
        "crit/instances/C3/instance.json",
        &json!({"name": "NoGame"}).to_string(),
    );
    // SKLauncher
    put(&r, ".sklauncher/instances/SK1/.minecraft/mods/s.jar", "s");
    put(
        &r,
        ".sklauncher/instances/SK1/profile.json",
        &json!({"lastVersionId": "1.18.2"}).to_string(),
    );
    put(&r, ".sklauncher/instances/SK2/mods/s2.jar", "s");
    put(
        &r,
        ".sklauncher/instances/SK2/logs/latest.log",
        "Loading Minecraft 1.19.2 with Quilt Loader 0.20.0\n",
    );
    // FastClient
    put(&r, ".fastclient/mods/f.jar", "f");
    put(&r, ".fastclient/versions/fabric-loader-0.15.0-1.20.4/fabric-loader-0.15.0-1.20.4.json", &json!({"inheritsFrom": "1.20.4", "libraries": [{"name": "net.fabricmc:fabric-loader:0.15.0"}]}).to_string());
    put(&r, ".fastclient/profiles/P1/mods/g.jar", "g");
    put(
        &r,
        ".fastclient/profiles/P1/logs/latest.log",
        "ModLauncher running: args [--launchTarget, forgeclient, --version, 1.20.1-forge-47.2.0]\n",
    );
    // Lunar
    put(&r, ".lunarclient/profiles/lunar/1.8/mods/l.jar", "l");
    put(&r, ".lunarclient/profiles/vanilla/1.21/mods/l2.jar", "l");
    put(&r, ".lunarclient/offline/x", "x");
    Fixture { _d: d, root: r }
}

#[test]
fn picked_folders_classify_like_python() {
    let Some(mut o) = Oracle::start() else { return };
    let f = fixture();
    let r = &f.root;
    let folders = [
        "prism",
        "prism/custom/Pack One",
        "prism/custom/Pack One/minecraft",
        "multimc",
        "official",
        "tlauncher",
        "plain",
        "crit",
        "crit/instances/C1",
        ".sklauncher",
        ".fastclient",
        ".lunarclient",
        "official/game-a",
        "nowhere",
    ];
    let mut bad = vec![];
    for rel in folders {
        let folder = r.join(rel);
        let want = o.call(
            json!({"op": "import_classify", "folder": folder.to_string_lossy(), "kind_hint": ""}),
        );
        let got = sorted_scan(rust_side(&classify(&folder, "")));
        let want: Vec<Value> = sorted_scan(want.as_array().unwrap().clone());
        let expected = [
            ("prism", 4),
            ("multimc", 1),
            ("official", 5),
            ("tlauncher", 2),
            ("crit", 3),
            (".sklauncher", 2),
            (".fastclient", 2),
            (".lunarclient", 2),
            ("plain", 1),
            ("nowhere", 0),
        ];
        if let Some((_, n)) = expected.iter().find(|(name, _)| *name == rel) {
            assert_eq!(
                want.len(),
                *n,
                "{rel}: the fixture should hold {n} sources (Python says {})",
                want.len()
            );
        }
        if got != want {
            bad.push(format!(
                "{rel}\n  rust   {}\n  python {}",
                Value::Array(got),
                Value::Array(want)
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn standard_places_detect_like_python() {
    let Some(mut o) = Oracle::start() else { return };
    let f = fixture();
    let r = &f.root;
    let places: Vec<(String, PathBuf)> = vec![
        ("official".into(), r.join("official")),
        ("prism".into(), r.join("prism")),
        ("multimc".into(), r.join("multimc")),
        ("multimc".into(), r.join("missing")),
        ("tlauncher".into(), r.join("tlauncher")),
        ("crit".into(), r.join("crit")),
        ("sklauncher".into(), r.join(".sklauncher")),
        ("fastclient".into(), r.join(".fastclient")),
        ("lunar".into(), r.join(".lunarclient")),
    ];
    let want = o.call(json!({"op": "import_classify", "folder": "", "places": places.iter().map(|(k, p)| json!([k, p.to_string_lossy()])).collect::<Vec<_>>()}));
    let got = sorted_scan(rust_side(&detect(&places)));
    assert_eq!(
        Value::Array(got),
        Value::Array(sorted_scan(want.as_array().unwrap().clone()))
    );
}

#[test]
fn candidates_are_the_documented_places() {
    use vx_import::sources::candidates;
    let home = Path::new("/home/u");
    let none = |_: &str| None;
    let linux = candidates("linux", home, &none);
    assert!(linux.contains(&("official".into(), home.join(".minecraft"))));
    assert!(linux.contains(&("prism".into(), home.join(".local/share/PrismLauncher"))));
    assert!(linux.contains(&("multimc".into(), home.join(".local/share/multimc"))));
    assert!(linux.contains(&("lunar".into(), home.join(".lunarclient"))));
    let env = |k: &str| (k == "XDG_DATA_HOME").then(|| "/data".to_string());
    assert!(candidates("linux", home, &env)
        .contains(&("prism".into(), PathBuf::from("/data/PrismLauncher"))));
    let win = candidates("win32", home, &|k| {
        (k == "APPDATA").then(|| "C:/AppData".to_string())
    });
    assert!(win.contains(&("official".into(), PathBuf::from("C:/AppData/.minecraft"))));
    assert!(win
        .iter()
        .any(|(k, p)| k == "crit" && p.ends_with("launcher_data")));
    let mac = candidates("darwin", home, &none);
    assert!(mac.contains(&(
        "official".into(),
        home.join("Library/Application Support/minecraft")
    )));
}

#[test]
fn inside_flatpak_other_launchers_are_looked_for_on_the_host_side() {
    use vx_import::sources::{candidates, host_env};
    let home = Path::new("/home/p");
    let sandbox = |k: &str| (k == "XDG_DATA_HOME").then(|| "/home/p/.var/app/x/data".to_string());
    let places = candidates("linux", home, &|k| host_env(true, &sandbox, k));
    assert!(places.contains(&("prism".into(), home.join(".local/share/PrismLauncher"))));
    assert!(!places
        .iter()
        .any(|(_, p)| p.starts_with("/home/p/.var/app/x")));
    // a host that moved its data folder says so in HOST_XDG_DATA_HOME
    let moved = |k: &str| (k == "HOST_XDG_DATA_HOME").then(|| "/big/share".to_string());
    assert!(candidates("linux", home, &|k| host_env(true, &moved, k))
        .contains(&("prism".into(), PathBuf::from("/big/share/PrismLauncher"))));
    assert_eq!(
        host_env(false, &sandbox, "XDG_DATA_HOME").as_deref(),
        Some("/home/p/.var/app/x/data")
    );
}
