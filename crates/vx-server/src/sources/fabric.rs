//! Fabric meta: game versions, the newest stable loader and installer, and the combined server jar they make.

use super::{get_json, token, Resolved};
use crate::kind::ServerKind;
use serde_json::Value;
use vx_core::{VxError, VxResult};

pub const META_URL: &str = "https://meta.fabricmc.net/v2/versions";
pub const GAME_URL: &str = "https://meta.fabricmc.net/v2/versions/game";

/// Stable game versions, newest first.
pub fn game_list(v: &Value) -> VxResult<Vec<String>> {
    let list = v
        .as_array()
        .ok_or_else(|| VxError::network("Fabric sent an unexpected version list"))?;
    let mut out: Vec<String> = list
        .iter()
        .filter(|g| g["stable"].as_bool() == Some(true))
        .filter_map(|g| g["version"].as_str().map(str::to_string))
        .collect();
    super::sort_desc(&mut out);
    Ok(out)
}

/// The first entry marked stable (the meta lists the newest first), by its `version` field.
pub fn parse_first_stable(v: &Value) -> VxResult<String> {
    v.as_array()
        .ok_or_else(|| VxError::network("Fabric sent an unexpected version list"))?
        .iter()
        .find(|e| e["stable"].as_bool() == Some(true))
        .and_then(|e| e["version"].as_str())
        .map(str::to_string)
        .ok_or_else(|| VxError::not_found("Fabric has no stable version to use"))
}

pub fn server_jar_url(mc: &str, loader: &str, installer: &str) -> String {
    format!("{META_URL}/loader/{mc}/{loader}/{installer}/server/jar")
}

/// The loader is `build` when pinned, else the newest stable one; the installer is always the newest stable one.
/// Fabric's meta publishes no hash for this jar, so the download is not hash-checked.
pub fn resolve(mc: &str, build: Option<&str>) -> VxResult<Resolved> {
    let loader = match build {
        Some(b) => token("loader version", b)?,
        None => parse_first_stable(&get_json(&format!("{META_URL}/loader"))?)?,
    };
    let installer = parse_first_stable(&get_json(&format!("{META_URL}/installer"))?)?;
    let installer = token("installer version", &installer)?;
    Ok(Resolved {
        kind: ServerKind::Fabric,
        mc_version: mc.to_string(),
        url: server_jar_url(mc, &loader, &installer),
        build: loader,
        size: None,
        sha1: None,
        sha256: None,
        md5: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stable_game_versions_only() {
        let v = json!([
            {"version": "26w01a", "stable": false},
            {"version": "1.21.4", "stable": true},
            {"version": "1.21.1", "stable": true}
        ]);
        assert_eq!(game_list(&v).unwrap(), ["1.21.4", "1.21.1"]);
        assert!(game_list(&json!({})).is_err());
    }

    #[test]
    fn first_stable_loader_and_installer() {
        let loaders = json!([
            {"separator": ".", "build": 9, "version": "0.17.0-beta", "stable": false},
            {"separator": ".", "build": 8, "version": "0.16.14", "stable": true},
            {"separator": ".", "build": 7, "version": "0.16.13", "stable": true}
        ]);
        assert_eq!(parse_first_stable(&loaders).unwrap(), "0.16.14");
        let none = json!([{"version": "0.1", "stable": false}]);
        assert_eq!(parse_first_stable(&none).unwrap_err().code, "not_found");
    }

    #[test]
    fn server_jar_path_has_mc_loader_installer() {
        assert_eq!(
            server_jar_url("1.21.4", "0.16.14", "1.0.1"),
            "https://meta.fabricmc.net/v2/versions/loader/1.21.4/0.16.14/1.0.1/server/jar"
        );
    }
}
