//! Rule evaluation for version JSON (services/mojang_rules.py).

use regex::Regex;
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsInfo {
    /// windows | osx | linux
    pub name: String,
    /// x86 | x86_64 | arm64 (or the machine name as reported)
    pub arch: String,
    pub version: String,
}

pub fn normal_arch(machine: &str) -> String {
    let m = machine.to_lowercase();
    match m.as_str() {
        "amd64" | "x86_64" | "x64" => "x86_64".into(),
        "arm64" | "aarch64" => "arm64".into(),
        "x86" | "i386" | "i686" => "x86".into(),
        _ => m,
    }
}

pub fn current_os() -> OsInfo {
    let name = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let version = if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    } else {
        // Windows: platform.version() (e.g. 10.0.22631); macOS: mac_ver() (e.g. 14.5)
        let out = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/c", "ver"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        } else {
            std::process::Command::new("sw_vers")
                .arg("-productVersion")
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        };
        let text = out.unwrap_or_default();
        Regex::new(r"\d+(\.\d+)+")
            .unwrap()
            .find(&text)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default()
    };
    OsInfo {
        name: name.into(),
        arch: normal_arch(std::env::consts::ARCH),
        version,
    }
}

fn numbers(v: &str) -> Vec<u64> {
    Regex::new(r"\d+")
        .unwrap()
        .find_iter(v)
        .take(4)
        .filter_map(|m| m.as_str().parse().ok())
        .collect()
}

fn in_range(version: &str, span: &Map<String, Value>) -> bool {
    let v = numbers(version);
    let s = |k: &str| span.get(k).map(vx_core::config::rules::py_str);
    if let Some(min) = s("min") {
        if v < numbers(&min) {
            return false;
        }
    }
    !matches!(s("max"), Some(max) if v >= numbers(&max))
}

fn os_matches(spec: &Value, os: &OsInfo) -> bool {
    let Some(spec) = spec.as_object() else {
        return true;
    };
    if spec
        .get("name")
        .is_some_and(|n| n.as_str() != Some(&os.name))
    {
        return false;
    }
    if spec
        .get("arch")
        .is_some_and(|a| a.as_str() != Some(&os.arch))
    {
        return false;
    }
    if let Some(v) = spec.get("version") {
        match Regex::new(&vx_core::config::rules::py_str(v)) {
            Ok(re) if re.is_match(&os.version) => {}
            _ => return false,
        }
    }
    !spec
        .get("versionRange")
        .and_then(Value::as_object)
        .is_some_and(|r| !in_range(&os.version, r))
}

pub fn allowed(rules: &Value, os: &OsInfo, features: &Map<String, Value>) -> bool {
    let Some(list) = rules.as_array().filter(|l| !l.is_empty()) else {
        return !vx_core::bridge::truthy(rules);
    };
    let mut verdict = false;
    for rule in list {
        let Some(r) = rule.as_object() else { continue };
        if let Some(o) = r.get("os") {
            if !os_matches(o, os) {
                continue;
            }
        }
        let empty = Map::new();
        let wanted = r
            .get("features")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        if wanted.iter().any(|(k, v)| {
            vx_core::bridge::truthy(features.get(k).unwrap_or(&Value::Null))
                != vx_core::bridge::truthy(v)
        }) {
            continue;
        }
        verdict = r.get("action").and_then(Value::as_str) == Some("allow");
    }
    verdict
}

/// Flatten an arguments list: plain strings plus {rules, value} entries.
pub fn expand_args(args: &Value, os: &OsInfo, features: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args.as_array().into_iter().flatten() {
        match arg {
            Value::String(s) => out.push(s.clone()),
            Value::Object(m) if allowed(m.get("rules").unwrap_or(&Value::Null), os, features) => {
                match m.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(a)) => out.extend(a.iter().map(|x| {
                        x.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| vx_core::config::rules::py_str(x))
                    })),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}
