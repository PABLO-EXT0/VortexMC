//! PaperMC Fill API v3: the version list, and the newest stable build of one version with its sha256.

use super::{get_json, id_text, sort_desc, Resolved};
use crate::kind::ServerKind;
use serde_json::Value;
use vx_core::{VxError, VxResult};

pub const PROJECT_URL: &str = "https://fill.papermc.io/v3/projects/paper";

/// Every version, from the groups the project lists them in (`versions` maps a group to its versions).
pub fn parse_versions(v: &Value) -> VxResult<Vec<String>> {
    let groups = v["versions"]
        .as_object()
        .ok_or_else(|| VxError::network("PaperMC sent an unexpected version list"))?;
    let mut out: Vec<String> = groups
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_string))
        .collect();
    sort_desc(&mut out);
    Ok(out)
}

pub fn list(project: &Value) -> VxResult<Vec<String>> {
    parse_versions(project)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperBuild {
    pub id: String,
    pub url: String,
    pub sha256: Option<String>,
    pub size: Option<u64>,
}

/// The build named `wanted`, or else the newest one on the STABLE channel.
pub fn parse_build(builds: &Value, wanted: Option<&str>) -> VxResult<PaperBuild> {
    let list = builds
        .as_array()
        .ok_or_else(|| VxError::network("PaperMC sent an unexpected build list"))?;
    let chosen = list
        .iter()
        .filter(|b| match wanted {
            Some(w) => id_text(&b["id"]).as_deref() == Some(w),
            None => b["channel"]
                .as_str()
                .is_some_and(|c| c.eq_ignore_ascii_case("STABLE")),
        })
        .max_by_key(|b| {
            id_text(&b["id"])
                .and_then(|i| i.parse::<u64>().ok())
                .unwrap_or(0)
        })
        .ok_or_else(|| {
            VxError::not_found(match wanted {
                Some(_) => "That Paper build does not exist for this version",
                None => "There is no stable Paper build for this version",
            })
        })?;
    let download = &chosen["downloads"]["server:default"];
    let url = download["url"]
        .as_str()
        .ok_or_else(|| VxError::network("PaperMC sent a build without a download"))?;
    Ok(PaperBuild {
        id: id_text(&chosen["id"]).unwrap_or_default(),
        url: url.to_string(),
        sha256: download["checksums"]["sha256"].as_str().map(str::to_string),
        size: download["size"].as_u64(),
    })
}

pub fn resolve(mc: &str, build: Option<&str>) -> VxResult<Resolved> {
    let builds = get_json(&format!("{PROJECT_URL}/versions/{mc}/builds"))?;
    let b = parse_build(&builds, build)?;
    Ok(Resolved {
        kind: ServerKind::Paper,
        mc_version: mc.to_string(),
        build: b.id,
        url: b.url,
        size: b.size,
        sha1: None,
        sha256: b.sha256,
        md5: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn versions_come_from_every_group_newest_first() {
        let v = json!({"project": {"id": "paper"}, "versions": {
            "1.21": ["1.21", "1.21.1", "1.21.4"], "1.20": ["1.20.6"]}});
        assert_eq!(
            parse_versions(&v).unwrap(),
            ["1.21.4", "1.21.1", "1.21", "1.20.6"]
        );
        assert!(parse_versions(&json!({"versions": []})).is_err());
    }

    fn builds() -> Value {
        json!([
            {"id": 130, "channel": "ALPHA", "downloads": {"server:default": {"url": "https://fill-data.papermc.io/a/130.jar", "size": 10, "checksums": {"sha256": "aa"}}}},
            {"id": 129, "channel": "STABLE", "downloads": {"server:default": {"url": "https://fill-data.papermc.io/a/129.jar", "size": 9, "checksums": {"sha256": "bb"}}}},
            {"id": 127, "channel": "STABLE", "downloads": {"server:default": {"url": "https://fill-data.papermc.io/a/127.jar", "size": 8, "checksums": {"sha256": "cc"}}}}
        ])
    }

    #[test]
    fn picks_the_newest_stable_build() {
        let b = parse_build(&builds(), None).unwrap();
        assert_eq!(b.id, "129");
        assert_eq!(b.url, "https://fill-data.papermc.io/a/129.jar");
        assert_eq!(b.sha256.as_deref(), Some("bb"));
        assert_eq!(b.size, Some(9));
    }

    #[test]
    fn a_pinned_build_may_be_unstable_but_must_exist() {
        assert_eq!(parse_build(&builds(), Some("130")).unwrap().id, "130");
        assert_eq!(
            parse_build(&builds(), Some("999")).unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn no_stable_build_is_not_found() {
        let only_alpha = json!([{"id": 1, "channel": "ALPHA", "downloads": {}}]);
        assert_eq!(
            parse_build(&only_alpha, None).unwrap_err().code,
            "not_found"
        );
        assert!(parse_build(&json!({}), None).is_err());
    }
}
