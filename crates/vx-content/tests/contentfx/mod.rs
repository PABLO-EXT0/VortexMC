//! Shared fixtures for the content tests (contentfx.py): a fake Modrinth/CurseForge on the Python test server.
#![allow(dead_code, clippy::too_many_arguments)]

use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use vx_game::instances::{CreateSpec, Instances};

pub fn jar() -> Vec<u8> {
    b"PK\x03\x04 pretend jar ".repeat(500)
}
pub fn lib() -> Vec<u8> {
    b"PK\x03\x04 pretend lib ".repeat(300)
}
pub fn sha1(b: &[u8]) -> String {
    hex::encode(Sha1::digest(b))
}
pub fn j(v: Value) -> Vec<u8> {
    v.to_string().into_bytes()
}

pub struct MVer<'a> {
    pub vid: &'a str,
    pub pid: &'a str,
    pub number: &'a str,
    pub channel: &'a str,
    pub date: &'a str,
    pub deps: Vec<(&'a str, Option<&'a str>, &'a str)>,
    pub loaders: Vec<&'a str>,
    pub mc: Vec<&'a str>,
    pub filename: Option<&'a str>,
    pub body: Vec<u8>,
    pub host: String,
}

pub fn mver<'a>(vid: &'a str, pid: &'a str, number: &'a str, host: &str) -> MVer<'a> {
    MVer {
        vid,
        pid,
        number,
        channel: "release",
        date: "2026-01-01T00:00:00Z",
        deps: vec![],
        loaders: vec!["fabric"],
        mc: vec!["1.21.1"],
        filename: None,
        body: jar(),
        host: host.into(),
    }
}

impl MVer<'_> {
    pub fn json(&self) -> Value {
        let name = self
            .filename
            .map(String::from)
            .unwrap_or_else(|| format!("{}-{}.jar", self.pid, self.number));
        json!({"id": self.vid, "project_id": self.pid, "name": format!("Build {}", self.number), "version_number": self.number, "version_type": self.channel,
            "date_published": self.date, "game_versions": self.mc, "loaders": self.loaders,
            "dependencies": self.deps.iter().map(|d| json!({"project_id": d.0, "version_id": d.1, "dependency_type": d.2})).collect::<Vec<_>>(),
            "files": [{"hashes": {"sha1": sha1(&self.body), "sha512": "x"}, "url": format!("{}/cdn/{name}", self.host), "filename": name, "primary": true, "size": self.body.len()}]})
    }
}

pub fn make_instance(i: &Instances, name: &str, loader: &str, kind: &str, mc: &str) -> Value {
    i.create(CreateSpec {
        name: &json!(name),
        mc_version: mc,
        memory_mb: &json!(4096),
        kind,
        loader,
        loader_version: if loader.is_empty() { "" } else { "0.16.9" },
        channel: "nightly",
        fast: false,
    })
    .unwrap()
}

pub fn modrinth_hit(pid: &str, slug: &str) -> Value {
    json!({"project_id": pid, "slug": slug, "title": "Alpha", "description": "d", "author": "me", "icon_url": "", "downloads": 5,
        "display_categories": ["optimization"], "versions": ["1.21.1"], "categories": ["fabric", "quilt"], "date_modified": "2026-01-01T00:00:00Z"})
}

pub fn cf_mod(mid: i64, slug: &str, indexes: &[(&str, i64)]) -> Value {
    json!({"id": mid, "name": "Alpha CF", "slug": slug, "summary": "s", "downloadCount": 9, "authors": [{"name": "you"}],
        "logo": {"thumbnailUrl": "https://media.forgecdn.net/x.png"}, "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/alpha"},
        "latestFilesIndexes": indexes.iter().map(|(v, m)| json!({"gameVersion": v, "modLoader": m, "fileId": 1})).collect::<Vec<_>>(), "allowModDistribution": true})
}

pub struct SearchOwned {
    pub query: String,
    pub kind: String,
    pub sources: Vec<String>,
    pub mc: String,
    pub loader: String,
    pub category: String,
    pub sort: String,
    pub page: i64,
    pub show_incompatible: bool,
}

pub struct CfFile<'a> {
    pub fid: i64,
    pub mid: i64,
    pub name: &'a str,
    pub rel: i64,
    pub date: &'a str,
    pub url: Option<&'a str>,
    pub deps: Vec<(i64, i64)>,
    pub games: Vec<&'a str>,
    pub body: Vec<u8>,
    pub host: String,
}

pub fn cf_file<'a>(fid: i64, mid: i64, name: &'a str, host: &str) -> CfFile<'a> {
    CfFile {
        fid,
        mid,
        name,
        rel: 1,
        date: "2026-02-01T00:00:00Z",
        url: Some("auto"),
        deps: vec![],
        games: vec!["1.21.1", "Fabric"],
        body: jar(),
        host: host.into(),
    }
}

impl CfFile<'_> {
    pub fn json(&self) -> Value {
        json!({"id": self.fid, "modId": self.mid, "displayName": self.name, "fileName": format!("{}.jar", self.name), "releaseType": self.rel, "fileDate": self.date,
            "fileLength": self.body.len(), "downloadUrl": match self.url { Some("auto") => json!(format!("{}/cdn/{}.jar", self.host, self.name)), Some(u) => json!(u), None => Value::Null },
            "isAvailable": true, "gameVersions": self.games, "hashes": [{"value": sha1(&self.body), "algo": 1}, {"value": "md5", "algo": 2}],
            "dependencies": self.deps.iter().map(|(d, r)| json!({"modId": d, "relationType": r})).collect::<Vec<_>>()})
    }
}
