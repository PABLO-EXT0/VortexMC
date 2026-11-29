//! The game command line (services/launch.py `build_command`, `fill`, `legacy_jvm`, `redact`) and
//! instances.py `split_args` (Python's posix shlex).

use super::rules::{expand_args, OsInfo};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;
use vx_core::longpath::native;
use vx_core::release_info::{APP_NAME, VERSION};
use vx_core::{VxError, VxResult};

static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{([A-Za-z0-9_]+)\}").unwrap());
pub const SECRET_FLAGS: &[&str] = &["--accessToken", "--session", "--xuid"];
pub const PATHSEP: &str = if cfg!(windows) { ";" } else { ":" };

#[derive(Debug, Clone, Default)]
pub struct LaunchPlan {
    pub meta: Value,
    pub java: String,
    /// the identity from `game_auth`: name, uuid, token, xuid, user_type, online
    pub account: Value,
    pub game_dir: PathBuf,
    pub natives_dir: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub client_jar: PathBuf,
    pub assets_root: PathBuf,
    pub log_arg: String,
    pub log_config: Option<PathBuf>,
    pub memory_mb: i64,
    pub width: i64,
    pub height: i64,
    pub jvm_args: String,
    pub libraries_dir: Option<PathBuf>,
    /// {"singleplayer": folder} or {"multiplayer": "host:port"}, already resolved
    pub quick: Option<Map<String, Value>>,
    /// JVM agent options (authlib-injector), added as they are: never filled in
    pub agents: Vec<String>,
}

pub fn fill(arg: &str, values: &HashMap<String, String>) -> String {
    TOKEN
        .replace_all(arg, |c: &regex::Captures| {
            values
                .get(&c[1])
                .cloned()
                .unwrap_or_else(|| c[0].to_string())
        })
        .into_owned()
}

/// Versions before 1.13 list no JVM arguments, so these are the launcher's to supply.
pub fn legacy_jvm(os: &OsInfo) -> Vec<String> {
    let mut out = vec![];
    if os.name == "osx" {
        out.push("-XstartOnFirstThread".to_string());
    } else if os.name == "windows" {
        out.push("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into());
    }
    out.extend(
        [
            "-Djava.library.path=${natives_directory}",
            "-Dminecraft.launcher.brand=${launcher_name}",
            "-Dminecraft.launcher.version=${launcher_version}",
            "-cp",
            "${classpath}",
        ]
        .map(String::from),
    );
    out
}

fn st(v: &Value) -> String {
    vx_core::config::rules::py_str(v)
}

pub fn build_command(plan: &LaunchPlan, os: &OsInfo) -> VxResult<Vec<String>> {
    let meta = &plan.meta;
    let a = &plan.account;
    let sized = plan.width != 0 && plan.height != 0;
    let index_id = match meta.get("assetIndex").and_then(|x| x.get("id")) {
        Some(i) => st(i),
        None => st(meta.get("assets").unwrap_or(&json!("legacy"))),
    };
    let assets_virtual = plan.assets_root.join("virtual").join(&index_id);
    let online = vx_core::bridge::truthy(&a["online"]);
    let mut cp: Vec<String> = plan.classpath.iter().map(|p| native(p)).collect();
    cp.push(native(&plan.client_jar));
    let mut values: HashMap<String, String> = [
        ("auth_player_name", st(&a["name"])),
        ("auth_uuid", st(&a["uuid"])),
        ("auth_access_token", st(&a["token"])),
        (
            "auth_session",
            if online {
                format!("token:{}:{}", st(&a["token"]), st(&a["uuid"]))
            } else {
                "0".into()
            },
        ),
        ("auth_xuid", st(&a["xuid"])),
        ("clientid", "0".into()),
        ("user_type", st(&a["user_type"])),
        ("user_properties", "{}".into()),
        ("version_name", meta.get("id").map(st).unwrap_or_default()),
        (
            "version_type",
            meta.get("type").map(st).unwrap_or("release".into()),
        ),
        ("game_directory", native(&plan.game_dir)),
        ("assets_root", native(&plan.assets_root)),
        ("game_assets", native(&assets_virtual)),
        ("assets_index_name", index_id.clone()),
        ("natives_directory", native(&plan.natives_dir)),
        ("launcher_name", APP_NAME.into()),
        ("launcher_version", VERSION.into()),
        ("classpath", cp.join(PATHSEP)),
        (
            "library_directory",
            plan.libraries_dir
                .as_deref()
                .map(native)
                .unwrap_or_default(),
        ),
        ("classpath_separator", PATHSEP.into()),
        ("resolution_width", plan.width.to_string()),
        ("resolution_height", plan.height.to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let mut features = Map::new();
    features.insert("has_custom_resolution".into(), json!(sized));
    if let Some(q) = &plan.quick {
        features.insert("has_quick_plays_support".into(), json!(true));
        features.insert(
            "is_quick_play_singleplayer".into(),
            json!(q.contains_key("singleplayer")),
        );
        features.insert(
            "is_quick_play_multiplayer".into(),
            json!(q.contains_key("multiplayer")),
        );
        features.insert("is_quick_play_realms".into(), json!(false));
        values.insert("quickPlayPath".into(), "quickPlay/vortexmc.json".into());
        values.insert(
            "quickPlaySingleplayer".into(),
            q.get("singleplayer").map(st).unwrap_or_default(),
        );
        values.insert(
            "quickPlayMultiplayer".into(),
            q.get("multiplayer").map(st).unwrap_or_default(),
        );
        values.insert("quickPlayRealms".into(), String::new());
    }
    let custom = if plan.jvm_args.is_empty() {
        None
    } else {
        Some(split_args(&plan.jvm_args)?)
    };
    let (defaults, mut jvm, game) = match meta.get("arguments").and_then(Value::as_object) {
        Some(args) => {
            let g = |k: &str| expand_args(args.get(k).unwrap_or(&Value::Null), os, &features);
            (g("default-user-jvm"), g("jvm"), g("game"))
        }
        None => {
            let mut game: Vec<String> = meta
                .get("minecraftArguments")
                .map(st)
                .unwrap_or_default()
                .split_whitespace()
                .map(String::from)
                .collect();
            if sized {
                game.extend(
                    [
                        "--width",
                        "${resolution_width}",
                        "--height",
                        "${resolution_height}",
                    ]
                    .map(String::from),
                );
            }
            (vec![], legacy_jvm(os), game)
        }
    };
    if let (false, Some(cfg)) = (plan.log_arg.is_empty(), &plan.log_config) {
        let path: HashMap<String, String> = [("path".to_string(), native(cfg))].into();
        jvm.insert(0, fill(&plan.log_arg, &path));
    }
    let user = custom.unwrap_or(defaults);
    let Some(main) = meta.get("mainClass") else {
        return Err(VxError::error(format!(
            "The metadata for {} is damaged or unsupported (no main class)",
            meta.get("id").map(st).unwrap_or("?".into())
        )));
    };
    let mut out = vec![plan.java.clone()];
    out.extend(user);
    out.push(format!("-Xmx{}M", plan.memory_mb));
    out.extend(plan.agents.iter().cloned());
    out.extend(jvm.iter().map(|x| fill(x, &values)));
    out.push(st(main));
    out.extend(game.iter().map(|x| fill(x, &values)));
    Ok(out)
}

/// The command for the log: secrets after their flags become ***.
pub fn redact(command: &[String]) -> String {
    let mut out = command.to_vec();
    for i in 0..out.len().saturating_sub(1) {
        if SECRET_FLAGS.contains(&out[i].as_str()) {
            out[i + 1] = "***".into();
        }
    }
    out.join(" ")
}

/// Shell-style words (Python's `shlex.split`, posix). Backslashes stay literal on Windows.
pub fn split_args(text: &str) -> VxResult<Vec<String>> {
    let text = if cfg!(windows) {
        text.replace('\\', "\\\\")
    } else {
        text.to_string()
    };
    shlex(&text).map_err(|e| VxError::validation(format!("JVM arguments: {e}")))
}

pub fn shlex(text: &str) -> Result<Vec<String>, &'static str> {
    let ws = |c: char| c == ' ' || c == '\t' || c == '\r' || c == '\n';
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut have = false; // a token was started (quotes make empty tokens)
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if ws(c) => {
                if have {
                    out.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            '\'' => {
                have = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(x) => cur.push(x),
                        None => return Err("No closing quotation"),
                    }
                }
            }
            '"' => {
                have = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(x) if x == '"' || x == '\\' => cur.push(x),
                            Some(x) => {
                                cur.push('\\');
                                cur.push(x);
                            }
                            None => return Err("No closing quotation"),
                        },
                        Some(x) => cur.push(x),
                        None => return Err("No closing quotation"),
                    }
                }
            }
            '\\' => {
                have = true;
                match chars.next() {
                    Some(x) => cur.push(x),
                    None => return Err("No escaped character"),
                }
            }
            c => {
                have = true;
                cur.push(c);
            }
        }
    }
    if have {
        out.push(cur);
    }
    Ok(out)
}
