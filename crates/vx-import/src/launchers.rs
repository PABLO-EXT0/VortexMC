//! import_launchers.py: SKLauncher, TLauncher, Crit Launcher, Lunar Client and FastClient. Reads small metadata files
//! and the first lines of a game log only; never an accounts file, never anything through a link.
//!
//! Where a launcher writes no version down, the game's own latest.log says which version and loader last ran. Anything
//! still unknown is asked for in the review step (`needs_version`), never guessed.

use crate::formats::{blank, chars, read_loader, LoaderFacts, Mapped};
use crate::tree::{is_real_dir, read_small};
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use vx_core::security::safe_join;

pub const GAME_MARKERS: [&str; 7] = [
    "mods",
    "saves",
    "config",
    "options.txt",
    "resourcepacks",
    "shaderpacks",
    "servers.dat",
];
const MAX_FOUND: usize = 300;
const LOG_LINES: usize = 120;

static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+(?:\.\d+)?$|^\d\dw\d\d[a-z]$").unwrap());
static LOG_FABRIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Loading Minecraft (\S+) with Fabric Loader (\S+)").unwrap());
static LOG_QUILT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Loading Minecraft (\S+) with Quilt Loader (\S+)").unwrap());
static LOG_ARGS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"ModLauncher running: args \[(.*?)\]").unwrap());
static LOG_PLAIN: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        Regex::new(r"Minecraft Version:\s*(\d[\w.\-]*)").unwrap(),
        Regex::new(r"Loading Minecraft (\d[\w.\-]*)").unwrap(),
    ]
});
static MODDED_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)-(forge|neoforge)-(.+)$").unwrap());
static ARG_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"--version,\s*([^,\]]+)").unwrap());
static ARG_TARGET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"--launchTarget,\s*([^,\]]+)").unwrap());

/// One reader row: (name, game folder or None, mapped, key, problem). `import_sources` makes sources of them.
pub type Row = (String, Option<PathBuf>, Mapped, String, String);

pub fn roots(
    kind: &str,
    platform: &str,
    home: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<PathBuf> {
    let e = |k: &str| env(k).filter(|v| !v.is_empty());
    let app = e("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData").join("Roaming"));
    let sup = home.join("Library").join("Application Support");
    let data = e("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local").join("share"));
    let (win, mac) = (platform == "win32", platform == "darwin");
    match kind {
        "sklauncher" => vec![if win {
            app.join(".sklauncher")
        } else if mac {
            sup.join("sklauncher")
        } else {
            home.join(".sklauncher")
        }],
        "tlauncher" => vec![if win {
            app.join(".minecraft")
        } else if mac {
            sup.join("minecraft")
        } else {
            home.join(".minecraft")
        }],
        "crit" => {
            let mut v: Vec<PathBuf> = e("CRIT_LAUNCHER_DATA")
                .map(PathBuf::from)
                .into_iter()
                .collect();
            let local = e("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData").join("Local"));
            if win {
                v.push(
                    local
                        .join("Programs")
                        .join("crit launcher")
                        .join("launcher_data"),
                );
            } else if !mac {
                v.push(data.join("crit-launcher"));
            }
            v
        }
        "lunar" => vec![if win {
            e("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.to_path_buf())
                .join(".lunarclient")
        } else {
            home.join(".lunarclient")
        }],
        "fastclient" => vec![if win {
            app.join(".fastclient")
        } else if mac {
            sup.join(".fastclient")
        } else {
            home.join(".fastclient")
        }],
        _ => vec![],
    }
}

pub fn has_game_files(folder: &Path) -> bool {
    GAME_MARKERS.iter().any(|m| folder.join(m).exists())
}

fn dirs(folder: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(folder) else {
        return vec![];
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names
        .into_iter()
        .filter(|n| (!n.starts_with('.') || n == ".minecraft") && is_real_dir(&folder.join(n)))
        .map(|n| folder.join(n))
        .take(MAX_FOUND * 2)
        .collect()
}

fn read_text(path: &Path, limit: u64) -> Option<String> {
    read_small(path, limit)
}

/// {mc_version, loader, loader_version} from the first lines of logs/latest.log, as far as they say.
pub fn log_facts(game: &Path) -> LoaderFacts {
    let mut out = LoaderFacts::default();
    let text = read_text(&game.join("logs").join("latest.log"), 512 * 1024).unwrap_or_default();
    for line in vx_content::textconfig::splitlines(&text, false)
        .into_iter()
        .take(LOG_LINES)
    {
        for (pattern, loader) in [(&*LOG_FABRIC, "fabric"), (&*LOG_QUILT, "quilt")] {
            if let Some(m) = pattern.captures(&line) {
                return LoaderFacts {
                    mc_version: chars(&m[1], 40),
                    loader: loader.into(),
                    loader_version: chars(&m[2], 40),
                    unsupported: vec![],
                };
            }
        }
        if let Some(m) = LOG_ARGS.captures(&line) {
            let args = &m[1];
            let vid = ARG_VERSION
                .captures(args)
                .map(|v| v[1].trim().to_string())
                .unwrap_or_default();
            let target = ARG_TARGET
                .captures(args)
                .map(|t| t[1].to_lowercase())
                .unwrap_or_default();
            if let Some(modded) = MODDED_ID.captures(&vid) {
                return LoaderFacts {
                    mc_version: chars(&modded[1], 40),
                    loader: modded[2].into(),
                    loader_version: chars(&modded[3], 40),
                    unsupported: vec![],
                };
            }
            out = LoaderFacts {
                mc_version: if VERSION.is_match(&vid) {
                    chars(&vid, 40)
                } else {
                    String::new()
                },
                loader: if target.contains("neoforge") {
                    "neoforge".into()
                } else {
                    "forge".into()
                },
                loader_version: String::new(),
                unsupported: vec![],
            };
        }
        if out.mc_version.is_empty() {
            for pattern in LOG_PLAIN.iter() {
                if let Some(m) = pattern.captures(&line) {
                    if VERSION.is_match(&m[1]) {
                        out.mc_version = m[1].to_string();
                    }
                }
            }
        }
    }
    out
}

fn mapped(name: &str, facts: &LoaderFacts) -> Mapped {
    let mut m = blank();
    m.name = chars(name, 64);
    m.mc_version = chars(&facts.mc_version, 40);
    m.loader = chars(&facts.loader, 40);
    m.loader_version = chars(&facts.loader_version, 40);
    m.unsupported = facts.unsupported.clone();
    m
}

/// `{**base, **{k: v for k, v in over if v}}`
fn overlay(base: LoaderFacts, over: &LoaderFacts) -> LoaderFacts {
    let pick = |a: String, b: &String| if b.is_empty() { a } else { b.clone() };
    LoaderFacts {
        mc_version: pick(base.mc_version, &over.mc_version),
        loader: pick(base.loader, &over.loader),
        loader_version: pick(base.loader_version, &over.loader_version),
        unsupported: base.unsupported,
    }
}

fn version_reader(root: &Path) -> impl Fn(&str) -> Option<Value> + '_ {
    move |id: &str| {
        // a version id is untrusted text: "../x" must not leave versions/
        let p = safe_join(root, &format!("versions/{id}/{id}.json")).ok()?;
        crate::sources::read_json_small(&p)
    }
}

pub fn read_crit(root: &Path) -> Vec<Row> {
    let mut rows = vec![];
    for folder in dirs(&root.join("instances")) {
        let Some(meta) =
            crate::sources::read_json_small(&folder.join("instance.json")).filter(Value::is_object)
        else {
            continue;
        };
        let loader = if vx_core::bridge::truthy(&meta["loader"]) {
            vx_game::loaders::py_str(&meta["loader"]).to_lowercase()
        } else {
            String::new()
        };
        let folder_name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let name = if vx_core::bridge::truthy(&meta["name"]) {
            vx_game::loaders::py_str(&meta["name"])
        } else {
            folder_name.clone()
        };
        let game = is_real_dir(&folder.join("game")).then(|| folder.join("game"));
        let facts = LoaderFacts {
            mc_version: meta["version"].as_str().unwrap_or("").into(),
            loader: if ["fabric", "quilt", "forge", "neoforge"].contains(&loader.as_str()) {
                loader.clone()
            } else {
                String::new()
            },
            loader_version: meta["loader_version"].as_str().unwrap_or("").into(),
            unsupported: vec![],
        };
        let mut problem = if game.is_some() {
            ""
        } else {
            "It was never started, so it has no game files."
        }
        .to_string();
        if loader == "horizon" {
            problem =
                "A Horizon instance: set Horizon up from the Horizon page in VortexMC instead."
                    .into();
        }
        rows.push((
            name.clone(),
            game,
            mapped(&name, &facts),
            folder_name,
            problem,
        ));
    }
    rows.truncate(MAX_FOUND);
    rows
}

pub fn read_sklauncher(root: &Path) -> Vec<Row> {
    let mut rows = vec![];
    for folder in dirs(&root.join("instances")) {
        let candidates = [
            folder.clone(),
            folder.join(".minecraft"),
            folder.join("minecraft"),
        ];
        let Some(game) = candidates
            .into_iter()
            .find(|g| is_real_dir(g) && has_game_files(g))
        else {
            continue;
        };
        let mut facts = log_facts(&game);
        if facts.mc_version.is_empty() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
                .map(|rd| {
                    rd.flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|x| x == "json"))
                        .collect()
                })
                .unwrap_or_default();
            files.sort();
            for meta_file in files.into_iter().take(8) {
                let meta = crate::sources::read_json_small(&meta_file);
                let vid = [
                    "lastVersionId",
                    "versionId",
                    "gameVersion",
                    "mcVersion",
                    "version",
                ]
                .iter()
                .find_map(|k| {
                    meta.as_ref()
                        .and_then(|m| m[*k].as_str())
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or("");
                if !vid.is_empty() {
                    facts = overlay(read_loader(&chars(vid, 120), &|_| None), &facts);
                    break;
                }
            }
        }
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        rows.push((
            name.clone(),
            Some(game),
            mapped(&name, &facts),
            name,
            String::new(),
        ));
    }
    rows.truncate(MAX_FOUND);
    rows
}

/// Versions that keep their own game files (mods, saves...) in versions/<id>/.
pub fn read_tlauncher(mc_root: &Path) -> Vec<Row> {
    let mut rows = vec![];
    let read = version_reader(mc_root);
    for folder in dirs(&mc_root.join("versions")) {
        if !has_game_files(&folder) {
            continue;
        }
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let mut facts = read_loader(&chars(&name, 120), &read);
        if facts.loader.is_empty() || facts.mc_version.is_empty() {
            let logged = log_facts(&folder);
            facts = overlay(facts, &logged);
        }
        rows.push((
            name.clone(),
            Some(folder),
            mapped(&name, &facts),
            format!("versions/{name}"),
            String::new(),
        ));
    }
    rows.truncate(MAX_FOUND);
    rows
}

pub fn read_fastclient(root: &Path) -> Vec<Row> {
    let mut rows = vec![];
    let read = version_reader(root);
    let versions: Vec<String> = dirs(&root.join("versions"))
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    let facts_for = |game: &Path, hint: &str| -> LoaderFacts {
        let facts = log_facts(game);
        if !facts.mc_version.is_empty() {
            return facts;
        }
        let vid = if versions.iter().any(|v| v == hint) {
            hint.to_string()
        } else if versions.len() == 1 {
            versions[0].clone()
        } else {
            String::new()
        };
        if vid.is_empty() {
            facts
        } else {
            read_loader(&vid, &read)
        }
    };
    if has_game_files(root) {
        rows.push((
            "FastClient".into(),
            Some(root.to_path_buf()),
            mapped("FastClient", &facts_for(root, "")),
            "__root__".into(),
            String::new(),
        ));
    }
    for folder in dirs(&root.join("profiles")) {
        if has_game_files(&folder) {
            let name = folder.file_name().unwrap().to_string_lossy().into_owned();
            rows.push((
                name.clone(),
                Some(folder.clone()),
                mapped(&name, &facts_for(&folder, &name)),
                format!("profiles/{name}"),
                String::new(),
            ));
        }
    }
    rows.truncate(MAX_FOUND);
    rows
}

/// Third-party Fabric mods: every mods folder (with jars) under profiles/, a few levels deep. The Minecraft version is
/// the version-looking folder name on the way, if there is one.
pub fn read_lunar(root: &Path) -> Vec<Row> {
    let mut rows: Vec<Row> = vec![];
    let profiles = root.join("profiles");
    let mut stack = vec![(profiles.clone(), 0usize, String::new())];
    while rows.len() < MAX_FOUND {
        let Some((folder, depth, version)) = stack.pop() else {
            break;
        };
        for child in dirs(&folder) {
            let cname = child.file_name().unwrap().to_string_lossy().into_owned();
            let here = if VERSION.is_match(&cname) {
                cname.clone()
            } else {
                version.clone()
            };
            if cname == "mods" {
                let jars = std::fs::read_dir(&child)
                    .map(|rd| {
                        rd.flatten()
                            .any(|e| e.file_name().to_string_lossy().ends_with(".jar"))
                    })
                    .unwrap_or(false);
                if jars {
                    let parent = child.parent().unwrap();
                    let label: String = parent
                        .strip_prefix(&profiles)
                        .map(|r| {
                            r.components()
                                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                                .filter(|p| !p.is_empty())
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    let label = if label.is_empty() {
                        "Lunar Client".to_string()
                    } else {
                        chars(&label, 60)
                    };
                    let facts = LoaderFacts {
                        mc_version: here.clone(),
                        loader: "fabric".into(),
                        loader_version: String::new(),
                        unsupported: vec![],
                    };
                    let name = format!("Lunar Client {label}").trim().to_string();
                    let key = parent
                        .strip_prefix(root)
                        .map(|r| r.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    rows.push((
                        name.clone(),
                        Some(parent.to_path_buf()),
                        mapped(&name, &facts),
                        key,
                        String::new(),
                    ));
                }
            } else if depth < 4 {
                stack.push((child, depth + 1, here));
            }
        }
    }
    rows.sort_by_key(|r| r.0.to_lowercase());
    rows
}
