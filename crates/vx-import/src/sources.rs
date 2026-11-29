//! import_sources.py: where other launchers keep their instances, and what a folder turns out to hold. Reads small
//! metadata files only. Prism's instance folder is a setting (`InstanceDir` in prismlauncher.cfg), and that one key is
//! all that is taken from that file. A launcher's accounts file sits next to it and is never opened.

use crate::formats::{blank, chars, map_mmc, map_profile, parse_cfg, read_profiles, Mapped};
use crate::launchers::{self, Row};
use crate::tree::{is_real_dir, read_small};
use serde_json::Value;
use sha2::Digest;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use vx_core::security::safe_join;

pub const META_LIMIT: u64 = 2 * 1024 * 1024;
const MAX_INSTANCES: usize = 300;
const PROFILE_FILES: [&str; 2] = [
    "launcher_profiles.json",
    "launcher_profiles_microsoft_store.json",
];
const MORE: [&str; 5] = ["sklauncher", "tlauncher", "crit", "lunar", "fastclient"];
const SKIP_DIRS: [&str; 4] = [".LAUNCHER_TEMP", "_LAUNCHER_TEMP", ".tmp", "_MMC_TEMP"];

pub fn label(kind: &str) -> &'static str {
    match kind {
        "official" => "Minecraft Launcher",
        "prism" => "Prism Launcher",
        "multimc" => "MultiMC",
        "polymc" => "PolyMC",
        "folder" => "Folder",
        "sklauncher" => "SKLauncher",
        "tlauncher" => "TLauncher",
        "crit" => "Crit Launcher",
        "lunar" => "Lunar Client",
        "fastclient" => "FastClient",
        _ => "",
    }
}

fn cfg_name(kind: &str) -> Option<&'static str> {
    match kind {
        "prism" => Some("prismlauncher.cfg"),
        "multimc" => Some("multimc.cfg"),
        "polymc" => Some("polymc.cfg"),
        _ => None,
    }
}

/// A found instance (Python's source dict). `plan` and `review` are added by the review step.
#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    pub kind: String,
    pub launcher: String,
    pub name: String,
    pub root: Option<PathBuf>,
    pub mapped: Mapped,
    pub problem: String,
}

pub fn read_json_small(path: &Path) -> Option<Value> {
    serde_json::from_str(&read_small(path, META_LIMIT).filter(|t| !t.is_empty())?).ok()
}

/// `str(Path)`: pathlib collapses `.` and repeated separators.
pub fn path_str(p: &Path) -> String {
    p.components()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

fn make(
    kind: &str,
    name: &str,
    game: Option<&Path>,
    mapped: Mapped,
    key: &str,
    problem: &str,
) -> Source {
    let shown = game.map(path_str).unwrap_or_else(|| "None".into());
    let digest = hex::encode(sha2::Sha256::digest(
        format!("{kind}\0{key}\0{shown}").as_bytes(),
    ));
    Source {
        id: digest[..16].into(),
        kind: kind.into(),
        launcher: label(kind).into(),
        name: chars(name, 64),
        root: game.map(Path::to_path_buf),
        mapped,
        problem: problem.into(),
    }
}

pub type Places = Vec<(String, PathBuf)>;

/// (launcher kind, folder) for every standard place on this OS. Whether they exist is checked later.
pub fn candidates(platform: &str, home: &Path, env: &dyn Fn(&str) -> Option<String>) -> Places {
    let mut out = base_places(platform, home, env);
    for k in MORE {
        for p in launchers::roots(k, platform, home, env) {
            out.push((k.to_string(), p));
        }
    }
    out
}

pub fn current_platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

pub fn system_candidates() -> Places {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let flatpak = vx_core::osutil::in_flatpak();
    candidates(current_platform(), &home, &|k| {
        host_env(flatpak, &|k| std::env::var(k).ok(), k)
    })
}

/// Flatpak points `XDG_DATA_HOME` into the sandbox; other launchers keep their data where the host's points (default
/// `~/.local/share`). They are only visible if the player allowed those folders (packaging/flatpak/README.md).
pub fn host_env(flatpak: bool, env: &dyn Fn(&str) -> Option<String>, key: &str) -> Option<String> {
    match key {
        "XDG_DATA_HOME" if flatpak => env("HOST_XDG_DATA_HOME"),
        _ => env(key),
    }
}

fn base_places(platform: &str, home: &Path, env: &dyn Fn(&str) -> Option<String>) -> Places {
    let e = |k: &str| env(k).filter(|v| !v.is_empty());
    let p = |k: &str, path: PathBuf| (k.to_string(), path);
    if platform == "win32" {
        let app = e("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        return vec![
            p("official", app.join(".minecraft")),
            p("prism", app.join("PrismLauncher")),
            p(
                "prism",
                home.join("scoop").join("persist").join("prismlauncher"),
            ),
            p("polymc", app.join("PolyMC")),
            p("multimc", app.join("MultiMC")),
            p("multimc", home.join("MultiMC")),
        ];
    }
    if platform == "darwin" {
        let sup = home.join("Library").join("Application Support");
        return vec![
            p("official", sup.join("minecraft")),
            p("prism", sup.join("PrismLauncher")),
            p("polymc", sup.join("PolyMC")),
            p("multimc", sup.join("MultiMC")),
            p("multimc", PathBuf::from("/Applications/MultiMC.app/Data")),
        ];
    }
    let data = e("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local").join("share"));
    vec![
        p("official", home.join(".minecraft")),
        p(
            "official",
            home.join(".var/app/com.mojang.Minecraft/.minecraft"),
        ),
        p("prism", data.join("PrismLauncher")),
        p(
            "prism",
            home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"),
        ),
        p("polymc", data.join("PolyMC")),
        p("multimc", data.join("multimc")),
        p("multimc", home.join("MultiMC")),
    ]
}

/// Prism's own rule: minecraft/ unless only .minecraft/ exists.
fn game_folder(instance: &Path) -> Option<PathBuf> {
    let (plain, dotted) = (instance.join("minecraft"), instance.join(".minecraft"));
    if is_real_dir(&dotted) && !plain.exists() {
        return Some(dotted);
    }
    is_real_dir(&plain).then_some(plain)
}

pub fn read_instance(kind: &str, folder: &Path) -> Source {
    let cfg = parse_cfg(&read_small(&folder.join("instance.cfg"), META_LIMIT).unwrap_or_default());
    let mut mapped = map_mmc(
        &read_json_small(&folder.join("mmc-pack.json")).unwrap_or(Value::Null),
        &cfg,
    );
    if is_real_dir(&folder.join("jarmods"))
        && std::fs::read_dir(folder.join("jarmods")).is_ok_and(|mut d| d.next().is_some())
    {
        mapped.unsupported.push("Jar mods".into());
    }
    let game = game_folder(folder);
    let mut problem = if game.is_some() {
        ""
    } else {
        "It was never started, so it has no game files."
    };
    if mapped.mc_version.is_empty() && problem.is_empty() {
        problem = "Its mmc-pack.json is missing or does not name a Minecraft version.";
    }
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = if mapped.name.is_empty() {
        folder_name.clone()
    } else {
        mapped.name.clone()
    };
    make(kind, &name, game.as_deref(), mapped, &folder_name, problem)
}

/// The instance folder of a launcher data folder: the `InstanceDir` setting if it has one, else instances/.
fn instance_root(kind: &str, data: &Path) -> PathBuf {
    let cfg = cfg_name(kind)
        .map(|c| parse_cfg(&read_small(&data.join(c), META_LIMIT).unwrap_or_default()))
        .unwrap_or_default();
    let chosen = cfg
        .get("InstanceDir")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if chosen.is_empty() || chosen.chars().count() > 1024 {
        return data.join("instances");
    }
    let path = PathBuf::from(&chosen);
    if path.is_absolute() {
        path
    } else {
        data.join(chosen)
    }
}

pub fn list_instances(kind: &str, root: &Path) -> Vec<Source> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(root) else {
        return out;
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    for name in names {
        let folder = root.join(&name);
        if SKIP_DIRS.contains(&name.as_str())
            || !is_real_dir(&folder)
            || (!folder.join("instance.cfg").is_file() && !folder.join("mmc-pack.json").is_file())
        {
            continue;
        }
        out.push(read_instance(kind, &folder));
        if out.len() >= MAX_INSTANCES {
            break;
        }
    }
    out
}

/// (the game folder of a profile, problem). An installation can live anywhere, so it is a source root of its own.
fn game_dir(mc_root: &Path, value: &Value) -> (Option<PathBuf>, &'static str) {
    let Some(v) = value.as_str().map(str::trim).filter(|v| !v.is_empty()) else {
        return (Some(mc_root.to_path_buf()), "");
    };
    let path = PathBuf::from(v);
    let path = if path.is_absolute() {
        path
    } else {
        match safe_join(mc_root, v) {
            Ok(p) => p,
            Err(_) => return (None, "Its game directory setting is not a safe path."),
        }
    };
    if path.is_dir() {
        (Some(path), "")
    } else {
        (None, "Its game directory no longer exists.")
    }
}

/// One source per installation. Only name, version and launch settings are read from the profile file.
pub fn read_official(mc_root: &Path) -> Vec<Source> {
    let (mut out, mut seen) = (vec![], HashSet::new());
    let read_version = |id: &str| -> Option<Value> {
        read_json_small(&safe_join(mc_root, &format!("versions/{id}/{id}.json")).ok()?)
    };
    for file in PROFILE_FILES {
        for (key, profile) in
            read_profiles(&read_small(&mc_root.join(file), 8 * META_LIMIT).unwrap_or_default())
        {
            if !seen.insert(key.clone()) {
                continue;
            }
            let Some(mapped) = map_profile(&profile, &read_version) else {
                continue;
            };
            if mapped.latest == "snapshot"
                && vx_game::loaders::py_str(
                    profile
                        .get("lastUsed")
                        .unwrap_or(&Value::String(String::new())),
                )
                .starts_with("1970")
            {
                continue; // the launcher lists this one even if nobody ever used it
            }
            let (game, problem) = game_dir(mc_root, &profile["gameDir"]);
            let name = if !mapped.name.is_empty() {
                mapped.name.clone()
            } else {
                match mapped.latest.as_str() {
                    "release" => "Latest release".into(),
                    "snapshot" => "Latest snapshot".into(),
                    _ => key.clone(),
                }
            };
            out.push(make(
                "official",
                &name,
                game.as_deref(),
                mapped,
                &key,
                problem,
            ));
        }
    }
    out
}

/// One of the launchers in launchers.rs, as sources. TLauncher's label is only used when the folder has TLauncher's own
/// files; plain per-version game folders of the official launcher are listed as that launcher.
pub fn read_more(kind: &str, place: &Path) -> Vec<Source> {
    let rows: Vec<Row> = match kind {
        "crit" => launchers::read_crit(place),
        "sklauncher" => launchers::read_sklauncher(place),
        "tlauncher" => launchers::read_tlauncher(place),
        "fastclient" => launchers::read_fastclient(place),
        "lunar" => launchers::read_lunar(place),
        _ => return vec![],
    };
    let kind = if kind == "tlauncher" && !is_tlauncher(place) {
        "official"
    } else {
        kind
    };
    rows.into_iter()
        .map(|(name, game, mapped, key, problem)| {
            make(
                kind,
                &name,
                game.as_deref(),
                mapped,
                &format!("{kind}:{key}"),
                &problem,
            )
        })
        .collect()
}

fn is_tlauncher(mc_root: &Path) -> bool {
    std::fs::read_dir(mc_root).is_ok_and(|rd| {
        rd.flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .to_lowercase()
                .starts_with("tlauncher")
        })
    })
}

fn has_game_files(folder: &Path) -> bool {
    launchers::has_game_files(folder)
}

/// Every instance a folder holds, whatever kind of folder it is. Empty when it holds no Minecraft data.
pub fn classify(folder: &Path, kind_hint: &str) -> Vec<Source> {
    let fname = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if folder.join("instance.cfg").is_file() || folder.join("mmc-pack.json").is_file() {
        return vec![read_instance("prism", folder)];
    }
    if let Some(parent) = folder.parent() {
        if (fname == "minecraft" || fname == ".minecraft") && parent.join("mmc-pack.json").is_file()
        {
            return vec![read_instance("prism", parent)];
        }
    }
    if folder.join("instance.json").is_file() && is_real_dir(&folder.join("game")) {
        // one Crit instance
        let base = folder.parent().and_then(Path::parent).unwrap_or(folder);
        let found: Vec<Source> = read_more("crit", base)
            .into_iter()
            .filter(|s| s.root.as_ref().and_then(|r| r.parent()) == Some(folder))
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    let shape = more_shape(folder);
    if !shape.is_empty() {
        let found = read_more(shape, folder);
        if !found.is_empty() {
            return found;
        }
    }
    if PROFILE_FILES.iter().any(|f| folder.join(f).is_file()) {
        let official = read_official(folder);
        let found = [
            official.clone(),
            without(read_more("tlauncher", folder), &official),
        ]
        .concat();
        if !found.is_empty() {
            return found;
        }
    }
    if is_real_dir(&folder.join("instances"))
        || ["prism", "multimc", "polymc"]
            .iter()
            .any(|k| folder.join(cfg_name(k).unwrap()).is_file())
    {
        let kind = if !kind_hint.is_empty() {
            kind_hint
        } else {
            ["prism", "multimc", "polymc"]
                .into_iter()
                .find(|k| folder.join(cfg_name(k).unwrap()).is_file())
                .unwrap_or("prism")
        };
        let found = list_instances(kind, &instance_root(kind, folder));
        if !found.is_empty() {
            return found;
        }
    }
    let found = list_instances(
        if kind_hint.is_empty() {
            "prism"
        } else {
            kind_hint
        },
        folder,
    );
    if !found.is_empty() {
        return found;
    }
    if has_game_files(folder) {
        let name = if fname.is_empty() { "Imported" } else { &fname };
        return vec![make("folder", name, Some(folder), blank(), "folder", "")];
    }
    vec![]
}

/// Which of the extra launchers a picked folder belongs to, by name and contents. Empty when none.
fn more_shape(folder: &Path) -> &'static str {
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name == ".lunarclient"
        || name == "lunarclient"
        || (is_real_dir(&folder.join("profiles")) && is_real_dir(&folder.join("offline")))
    {
        return "lunar";
    }
    if name == ".fastclient" || name == "fastclient" {
        return "fastclient";
    }
    if name == ".sklauncher" || name == "sklauncher" {
        return "sklauncher";
    }
    if name == "launcher_data"
        || name == "crit-launcher"
        || first_dirs(&folder.join("instances"), 20)
            .iter()
            .any(|p| p.join("instance.json").is_file())
    {
        return "crit";
    }
    ""
}

fn first_dirs(folder: &Path, limit: usize) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .map(|rd| {
            rd.flatten()
                .take(limit)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default()
}

/// extra minus any source whose game folder is already listed (an official profile may point at the same folder).
fn without(extra: Vec<Source>, have: &[Source]) -> Vec<Source> {
    let roots: HashSet<String> = have
        .iter()
        .filter_map(|s| s.root.as_deref().map(path_str))
        .collect();
    extra
        .into_iter()
        .filter(|s| {
            !s.root
                .as_deref()
                .is_some_and(|r| roots.contains(&path_str(r)))
        })
        .collect()
}

/// Everything found in the standard places. One unreadable place never hides the others.
pub fn detect(places: &[(String, PathBuf)]) -> Vec<Source> {
    let (mut out, mut seen): (Vec<Source>, HashSet<String>) = (vec![], HashSet::new());
    for (kind, place) in places {
        if !is_real_dir(place) && !place.is_dir() {
            continue;
        }
        let found = if kind == "official" {
            read_official(place)
        } else if MORE.contains(&kind.as_str()) {
            read_more(kind, place)
        } else {
            list_instances(kind, &instance_root(kind, place))
        };
        for s in without(found, &out.clone()) {
            if seen.insert(s.id.clone()) {
                out.push(s);
            }
        }
    }
    out
}
