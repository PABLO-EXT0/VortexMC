//! Credentials the maintainer/user registers themselves (core/secrets.py). Never sent to the UI.

use crate::error::{VxError, VxResult};
use crate::release_info as ri;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// secret name -> (environment variable, human label), in Python's order.
pub const SECRETS: &[(&str, &str, &str)] = &[
    (
        "microsoft_client_id",
        "VORTEX_MS_CLIENT_ID",
        "Microsoft/Azure app client ID",
    ),
    (
        "microsoft_redirect_uri",
        "VORTEX_MS_REDIRECT_URI",
        "Microsoft/Azure app redirect URI",
    ),
    (
        "microsoft_scope",
        "VORTEX_MS_SCOPE",
        "Microsoft sign-in scope",
    ),
    (
        "curseforge_proxy_url",
        "CURSEFORGE_PROXY_URL",
        "CurseForge proxy URL",
    ),
    (
        "discord_client_id",
        "VORTEX_DISCORD_CLIENT_ID",
        "Discord application ID",
    ),
];

pub const LIVE_SCOPE: &str = "service::user.auth.xboxlive.com::mbi_ssl";
pub const MS_REQUIRED_SCOPES: &[&str] = &["xboxlive.signin", "offline_access"];
// Python's `$` also matches before one trailing newline.
static SCOPE_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.:/\-]{1,120}\n?\z").unwrap());
const BAD_SCHEMES: &[&str] = &["javascript", "data", "file", "vbscript", "blob", "about"];

/// The three values that identify the Azure app; only built by `Secrets::microsoft`, which checked them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsApp {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
}

impl MsApp {
    /// The older Microsoft account scope: login.live.com endpoints and a `t=` ticket.
    pub fn live(&self) -> bool {
        self.scope
            .to_lowercase()
            .split_whitespace()
            .any(|t| t == LIVE_SCOPE)
    }
}

/// urlsplit-like (scheme, netloc, hostname) without normalisation.
fn split_url(value: &str) -> (String, String, String) {
    let (scheme, rest) = match value.find(':') {
        Some(i)
            if i > 0
                && value[..i]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
                && value[..1].chars().all(|c| c.is_ascii_alphabetic()) =>
        {
            (value[..i].to_lowercase(), &value[i + 1..])
        }
        _ => (String::new(), value),
    };
    let netloc = rest
        .strip_prefix("//")
        .map(|r| r.split(['/', '?', '#']).next().unwrap_or("").to_string())
        .unwrap_or_default();
    let hostport = netloc.rsplit('@').next().unwrap_or("");
    let host = if let Some(h) = hostport.strip_prefix('[') {
        h.split(']').next().unwrap_or("").to_lowercase()
    } else {
        hostport.split(':').next().unwrap_or("").to_lowercase()
    };
    (scheme, netloc, host)
}

/// None when fine, else a short reason. https, http only on loopback, or an app scheme; never script/data/file.
pub fn check_redirect_uri(value: &str) -> Option<String> {
    if value.chars().count() > 300 || value.chars().any(char::is_whitespace) {
        return Some("must be one URI without spaces".into());
    }
    let (scheme, netloc, host) = split_url(value);
    if scheme.is_empty() || ((scheme == "http" || scheme == "https") && netloc.is_empty()) {
        return Some("must be a full URI such as https://login.microsoftonline.com/common/oauth2/nativeclient".into());
    }
    if BAD_SCHEMES.contains(&scheme.as_str()) {
        return Some(format!("scheme {scheme}: is not allowed"));
    }
    if scheme == "http" && !["localhost", "127.0.0.1", "::1"].contains(&host.as_str()) {
        return Some("http is only allowed for localhost; use https".into());
    }
    None
}

pub fn check_scope(value: &str) -> Option<String> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.is_empty()
        || value.chars().count() > 400
        || !tokens.iter().all(|t| SCOPE_TOKEN.is_match(t))
    {
        return Some("must be space-separated scope names".into());
    }
    let have: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();
    if have.iter().any(|t| t == LIVE_SCOPE) {
        return None;
    }
    let missing: Vec<&str> = MS_REQUIRED_SCOPES
        .iter()
        .copied()
        .filter(|s| !have.iter().any(|h| h == s))
        .collect();
    if missing.is_empty() {
        None
    } else {
        Some(format!(
            "must be {} or include {}",
            LIVE_SCOPE.replace("mbi_ssl", "MBI_SSL"),
            missing.join(" and ")
        ))
    }
}

/// `.env` parsing exactly as Python's `parse_dotenv`.
pub fn parse_dotenv(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || !line.contains('=') {
            continue;
        }
        let (key, value) = line.split_once('=').unwrap();
        let key = key.trim();
        let key = key.strip_prefix("export ").unwrap_or(key).trim();
        let mut value = value.trim().to_string();
        let b = value.as_bytes();
        if b.len() >= 2 && b[0] == b[b.len() - 1] && (b[0] == b'"' || b[0] == b'\'') {
            value = value[1..value.len() - 1].to_string();
        } else if let Some(i) = value.find(" #") {
            value = value[..i].trim().to_string();
        }
        if !key.is_empty() {
            out.insert(key.to_string(), value);
        }
    }
    out
}

/// Lookup order: environment, then `.env`, then `config.local.json` (per search dir), then what the build carries.
pub struct Secrets {
    dirs: Vec<PathBuf>,
    env: Option<HashMap<String, String>>,
    file_values: Mutex<Option<HashMap<String, String>>>,
}

impl Secrets {
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self {
            dirs,
            env: None,
            file_values: Mutex::new(None),
        }
    }

    /// With a fixed environment instead of the process one (tests).
    pub fn with_env(dirs: Vec<PathBuf>, env: HashMap<String, String>) -> Self {
        Self {
            dirs,
            env: Some(env),
            file_values: Mutex::new(None),
        }
    }

    pub fn reload(&self) {
        *self.file_values.lock().unwrap() = None;
    }

    fn env_get(&self, var: &str) -> Option<String> {
        match &self.env {
            Some(m) => m.get(var).cloned(),
            None => std::env::var(var).ok(),
        }
    }

    fn file_values(&self) -> HashMap<String, String> {
        let mut guard = self.file_values.lock().unwrap();
        if guard.is_none() {
            let mut values = HashMap::new();
            for d in &self.dirs {
                if let Ok(text) = std::fs::read_to_string(d.join(".env")) {
                    let raw = parse_dotenv(&text);
                    for (name, var, _) in SECRETS {
                        if let Some(v) = raw.get(*var).filter(|v| !v.is_empty()) {
                            values.entry(name.to_string()).or_insert(v.clone());
                        }
                    }
                }
                if let Some(Value::Object(raw)) =
                    crate::fsutil::read_json(&d.join("config.local.json"))
                {
                    for (name, _, _) in SECRETS {
                        if let Some(v) = raw
                            .get(*name)
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|v| !v.is_empty())
                        {
                            values.entry(name.to_string()).or_insert(v.to_string());
                        }
                    }
                }
            }
            *guard = Some(values);
        }
        guard.clone().unwrap()
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let (_, var, _) = SECRETS
            .iter()
            .find(|(n, _, _)| *n == name)
            .unwrap_or_else(|| panic!("unknown secret {name}"));
        let env_val = self.env_get(var).unwrap_or_default().trim().to_string();
        let built_in = match name {
            "microsoft_client_id" => ri::MS_CLIENT_ID,
            "microsoft_redirect_uri" => ri::MS_REDIRECT_URI,
            "microsoft_scope" => ri::MS_SCOPE,
            "curseforge_proxy_url" => ri::CURSEFORGE_PROXY_URL,
            "discord_client_id" => ri::DISCORD_CLIENT_ID,
            _ => "",
        };
        [
            env_val,
            self.file_values().get(name).cloned().unwrap_or_default(),
            built_in.to_string(),
        ]
        .into_iter()
        .find(|v| !v.is_empty())
    }

    pub fn require(&self, name: &str) -> VxResult<String> {
        self.get(name).ok_or_else(|| {
            let (_, var, label) = SECRETS.iter().find(|(n, _, _)| *n == name).unwrap();
            VxError::not_configured(format!(
                "{label} is not configured. Set {var} in the environment, a .env file, or config.local.json (name: {name})."
            ))
            .with_details(json!({"secret": name, "env": var}))
        })
    }

    /// All three Microsoft values, checked, or not_configured naming what is missing or wrong.
    pub fn microsoft(&self) -> VxResult<MsApp> {
        let names = [
            "microsoft_client_id",
            "microsoft_redirect_uri",
            "microsoft_scope",
        ];
        let vals: Vec<Option<String>> = names.iter().map(|n| self.get(n)).collect();
        let missing: Vec<String> = names
            .iter()
            .zip(&vals)
            .filter(|(_, v)| v.is_none())
            .map(|(n, _)| {
                let (_, var, label) = SECRETS.iter().find(|(x, _, _)| x == n).unwrap();
                format!("{var} ({label})")
            })
            .collect();
        if !missing.is_empty() {
            return Err(VxError::not_configured(format!(
                "Microsoft sign-in needs the client ID, redirect URI and scope. Missing: {}.",
                missing.join(", ")
            ))
            .with_details(json!({"secret": "microsoft", "missing": missing})));
        }
        let (id, uri, scope) = (
            vals[0].clone().unwrap(),
            vals[1].clone().unwrap(),
            vals[2].clone().unwrap(),
        );
        let problem = check_redirect_uri(&uri)
            .map(|p| ("redirect URI", p))
            .or_else(|| check_scope(&scope).map(|p| ("scope", p)));
        if let Some((what, why)) = problem {
            return Err(VxError::not_configured(format!(
                "The Microsoft {what} {why}. Check VORTEX_MS_REDIRECT_URI / VORTEX_MS_SCOPE."
            ))
            .with_details(json!({"secret": "microsoft", "invalid": what})));
        }
        Ok(MsApp {
            client_id: id,
            redirect_uri: uri,
            scope: scope.split_whitespace().collect::<Vec<_>>().join(" "),
        })
    }

    /// Why sign-in is not configured, in words that never include a value. None when it is configured.
    pub fn microsoft_problem(&self) -> Option<String> {
        for d in &self.dirs {
            let p = d.join("config.local.json");
            let Ok(text) = std::fs::read_to_string(&p) else {
                continue;
            };
            match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(_)) => {}
                Ok(_) => {
                    return Some(format!(
                        "{} must be a JSON object, so it was ignored.",
                        p.display()
                    ))
                }
                Err(e) => {
                    return Some(format!(
                        "{} is not valid JSON ({e}), so it was ignored.",
                        p.display()
                    ))
                }
            }
        }
        self.microsoft().err().map(|e| e.message)
    }

    /// Booleans only: values never leave the backend.
    /// The CurseForge proxy base URL (no trailing slash), or None while it is unset or still the placeholder.
    pub fn curseforge_proxy(&self) -> Option<String> {
        let u = self.get("curseforge_proxy_url")?;
        let u = u.trim().trim_end_matches('/');
        (!u.is_empty() && u != ri::CURSEFORGE_PROXY_PLACEHOLDER).then(|| u.to_string())
    }

    pub fn status(&self) -> Value {
        let mut out = Map::new();
        for (name, _, _) in SECRETS {
            out.insert(name.to_string(), Value::Bool(self.get(name).is_some()));
        }
        out.insert(
            "curseforge_proxy_url".into(),
            Value::Bool(self.curseforge_proxy().is_some()),
        );
        out.insert(
            "microsoft_client_id".into(),
            Value::Bool(self.microsoft().is_ok()),
        );
        Value::Object(out)
    }
}
