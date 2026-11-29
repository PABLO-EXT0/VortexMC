//! health_remote.py: conflicts that Modrinth itself declares ("incompatible" dependencies of a mod version). Looking them
//! up needs the network, so it only ever happens in the background scan, one request per mod version, and the answer is
//! kept in the health cache for good (a published version never changes). The launch-time check reads the cache only.

use crate::cache::HealthCache;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;
use vx_content::content::source::Source;

pub const MAX_PER_SCAN: usize = 120;
const WORKERS: usize = 4;

fn key(version_id: &str) -> String {
    format!("modrinth|{version_id}")
}

/// `[(project_id, version_id)]` of the Modrinth mods VortexMC installed.
fn wanted(entries: &Map<String, Value>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for e in entries.values() {
        let kind_ok = e.get("kind").is_none_or(|k| k == "mod");
        let (p, v) = (
            e["project_id"].as_str().unwrap_or(""),
            e["version_id"].as_str().unwrap_or(""),
        );
        if e["source"] == "modrinth"
            && kind_ok
            && !p.is_empty()
            && !v.is_empty()
            && !out.iter().any(|x| x.0 == p && x.1 == v)
        {
            out.push((p.into(), v.into()));
        }
    }
    out
}

pub struct Remote {
    pub cache: Arc<HealthCache>,
    pub modrinth: Arc<dyn Source>,
}

impl Remote {
    /// `{version id: [incompatible project ids]}` for everything already looked up.
    pub fn cached(&self, entries: &Map<String, Value>) -> HashMap<String, Vec<String>> {
        let ids: Vec<String> = wanted(entries).into_iter().map(|x| x.1).collect();
        let found = self
            .cache
            .get_many("remote", &ids.iter().map(|v| key(v)).collect::<Vec<_>>());
        ids.into_iter()
            .filter_map(|v| {
                let list: Vec<String> = found
                    .get(&key(&v))?
                    .as_array()?
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect();
                (!list.is_empty()).then_some((v, list))
            })
            .collect()
    }

    pub fn missing(&self, entries: &Map<String, Value>) -> Vec<(String, String)> {
        let w = wanted(entries);
        let have = self
            .cache
            .get_many("remote", &w.iter().map(|x| key(&x.1)).collect::<Vec<_>>());
        w.into_iter()
            .filter(|x| !have.contains_key(&key(&x.1)))
            .take(MAX_PER_SCAN)
            .collect()
    }

    /// Look up what is missing. Returns how many answers were added; network trouble just leaves them for later.
    pub fn fill(
        &self,
        entries: &Map<String, Value>,
        should_stop: &(dyn Fn() -> bool + Sync),
    ) -> usize {
        let todo = self.missing(entries);
        let per = todo.len().div_ceil(WORKERS).max(1);
        let results: Vec<(String, Vec<String>)> = std::thread::scope(|s| {
            let hs: Vec<_> = todo
                .chunks(per)
                .map(|c| {
                    s.spawn(move || {
                        c.iter()
                            .filter_map(|(p, v)| {
                                if should_stop() {
                                    return None;
                                }
                                match self.modrinth.version(p, v) {
                                    Err(e) => {
                                        tracing::info!(
                                            "Modrinth lookup for {v} failed: {}",
                                            e.message
                                        );
                                        None
                                    }
                                    Ok(ver) => Some((
                                        v.clone(),
                                        ver["deps"]
                                            .as_array()
                                            .into_iter()
                                            .flatten()
                                            .filter(|d| {
                                                d["type"] == "incompatible"
                                                    && d["project_id"]
                                                        .as_str()
                                                        .is_some_and(|p| !p.is_empty())
                                            })
                                            .filter_map(|d| {
                                                d["project_id"].as_str().map(String::from)
                                            })
                                            .collect::<Vec<_>>(),
                                    )),
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            hs.into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
        let n = results.len();
        self.cache.put_many(
            "remote",
            &results
                .into_iter()
                .map(|(v, ids)| (key(&v), json!(ids)))
                .collect::<Vec<_>>(),
        );
        n
    }
}
