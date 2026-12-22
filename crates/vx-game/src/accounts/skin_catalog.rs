//! skin_catalog.py: online skin and cape catalogs: LabyMod's (laby.net) and the Critical skin catalog (a GitHub
//! repository), ported from Crit Launcher (MIT). Read-only browsing; applying a skin is the existing upload_skin. Every
//! address is built here from a fixed base plus a hash or a name, and a texture is fetched only from a base listed in
//! `bases`, so nothing the page sends can name another host. Answers are cached (apicache); a stale copy stands in
//! when offline.

use super::skins::check_png_skin;
use base64::Engine;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use vx_core::{VxError, VxResult};
use vx_net::apicache::ApiCache;
use vx_net::net::{fetch_bytes, fetch_json};

pub const REPO: &str = "snigglaberry/critical-skin-api";
pub const ORDERS: [&str; 5] = [
    "most_used",
    "latest",
    "trending_24h",
    "trending_7d",
    "trending_30d",
];
const PAGE: usize = 40; // laby.net's page size for tag and search feeds
const SCAN: usize = 20; // feed pages read while filtering by tag or arms
const LIST_TTL: f64 = 900.0;
const TEXTURE_TTL: f64 = 7.0 * 86400.0;
const MAX_PNG: usize = 200_001;
/// Minecraft's default skins have over a million uses each; browsing leaves them out (a search still finds them).
const DEFAULT_SKIN_USES: i64 = 1_000_000;
const BROWSE_PAGES: usize = 3; // feed pages one browse call may read
static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{16,64}$").unwrap());

/// Mojang's public cape textures (id, name, texture hash), from Crit Launcher (MIT)
pub const CAPES: &[(&str, &str, &str)] = &[
    (
        "minecon2011",
        "MINECON 2011",
        "953cac8b779fe41383e675ee2b86071a71658f2180f56fbce8aa315ea70e2ed6",
    ),
    (
        "minecon2012",
        "MINECON 2012",
        "a2e8d97ec79100e90a75d369d1b3ba81273c4f82bc1b737e934eed4a854be1b6",
    ),
    (
        "minecon2013",
        "MINECON 2013",
        "153b1a0dfcbae953cdeb6f2c2bf6bf79943239b1372780da44bcbb29273131da",
    ),
    (
        "minecon2015",
        "MINECON 2015",
        "b0cc08840700447322d953a02b965f1d65a13a603bf64b17c803c21446fe1635",
    ),
    (
        "minecon2016",
        "MINECON 2016",
        "e7dfea16dc83c97df01a12fabbd1216359c0cd0ea42f9999b6e97c584963e980",
    ),
    (
        "mojang",
        "Mojang",
        "5786fe99be377dfb6858859f926c4dbc995751e91cee373468c5fbf4865e7151",
    ),
    (
        "mojang-classic",
        "Mojang (Classic)",
        "8f120319222a9f4a104e2f5cb97b2cda93199a2ee9e1585cb8d09d6f687cb761",
    ),
    (
        "mojang-studios",
        "Mojang Studios",
        "9e507afc56359978a3eb3e32367042b853cddd0995d17d0da995662913fb00f7",
    ),
    (
        "migrator",
        "Migrator",
        "2340c0e03dd24a11b15a8b33c2a7e9e32abb2051b2481d0ba7defd635ca7a933",
    ),
    (
        "vanilla",
        "Vanilla",
        "f9a76537647989f9a0b6d001e320dac591c359e9e61a31f4ce11c88f207f0ad4",
    ),
    (
        "cherry-blossom",
        "Cherry Blossom",
        "afd553b39358a24edfe3b8a9a939fa5fa4faa4d9a9c3d6af8eafb377fa05c2bb",
    ),
    (
        "turtle",
        "Turtle",
        "5048ea61566353397247d2b7d946034de926b997d5e66c86483dfb1e031aee95",
    ),
    (
        "common",
        "Common",
        "5ec930cdd2629c8771655c60eebeb867b4b6559b0e6d3bc71c40c96347fa03f0",
    ),
    (
        "birthday",
        "Birthday",
        "2056f2eebd759cce93460907186ef44e9192954ae12b227d817eb4b55627a7fc",
    ),
    (
        "copper",
        "Copper",
        "5e6f3193e74cd16cdd6637d9bae5484e3a37ff2a14c2d157c659a07810b1bdca",
    ),
    (
        "hero",
        "Hero",
        "bb384a1079b9a6f2811520c7991b6e8150d02e5a96457e44509e30822f72f38e",
    ),
    (
        "home",
        "Home",
        "1de21419009db483900da6298a1e6cbf9f1bc1523a0dcdc16263fab150693edd",
    ),
    (
        "realms-mapmaker",
        "Realms MapMaker",
        "17912790ff164b93196f08ba71d0e62129304776d0f347334f8a6eae509f8a56",
    ),
    (
        "mojira-moderator",
        "Mojira Moderator",
        "ae677f7d98ac70a533713518416df4452fe5700365c09cf45d0d156ea9396551",
    ),
    (
        "translator",
        "Translator",
        "1bf91499701404e21bd46b0191d63239a4ef76ebde88d27e4d430ac211df681e",
    ),
    (
        "translator-chinese",
        "Chinese Translator",
        "2262fb1d24912209490586ecae98aca8500df3eff91f2a07da37ee524e7e3cb6",
    ),
    (
        "millionth-customer",
        "Millionth Customer",
        "70efffaf86fe5bc089608d3cb297d3e276b9eb7a8f9f2fe6659c23a2d8b18edf",
    ),
    (
        "menace",
        "Menace",
        "dbc21e222528e30dc88445314f7be6ff12d3aeebc3c192054fba7e3b3f8c77b1",
    ),
    (
        "prismarine",
        "Prismarine",
        "d8f8d13a1adf9636a16c31d47f3ecc9bb8d8533108aa5ad2a01b13b1a0c55eac",
    ),
    (
        "pan",
        "Pan",
        "28de4a81688ad18b49e735a273e086c18f1e3966956123ccb574034c06f5d336",
    ),
    (
        "cobalt",
        "Cobalt",
        "ca35c56efe71ed290385f4ab5346a1826b546a54d519e6a3ff01efa01acce81",
    ),
    (
        "yearn",
        "Yearn",
        "308b32a9e303155a0b4262f9e5483ad4a22e3412e84fe8385a0bdd73dc41fa89",
    ),
    (
        "15th-anniversary",
        "15th Anniversary",
        "cd9d82ab17fd92022dbd4a86cde4c382a7540e117fae7b9a2853658505a80625",
    ),
    (
        "mcc-15th-year",
        "MCC 15th Year",
        "56c35628fe1c4d59dd52561a3d03bfa4e1a76d397c8b9c476c2f77cb6aebb1df",
    ),
    (
        "founders",
        "Founder's",
        "99aba02ef05ec6aa4d42db8ee43796d6cd50e4b2954ab29f0caeb85f96bf52a1",
    ),
    (
        "purple-heart",
        "Purple Heart",
        "cb40a92e32b57fd732a00fc325e7afb00a7ca74936ad50d8e860152e482cfbde",
    ),
    (
        "zombie-horse",
        "Zombie Horse",
        "a3f6e4f14801f3ea55e3d95b9b4ef3b5e8802d947f669de93d6ec4b9354a436b",
    ),
    (
        "scrolls-champion",
        "Scrolls Champion",
        "3efadf6510961830f9fcc077f19b4daf286d502b5f5aafbd807c7bbffcaca245",
    ),
];

pub fn default_bases() -> HashMap<&'static str, String> {
    [
        ("laby", "https://laby.net/api/v3"),
        ("laby_texture", "https://texture.laby.net"),
        ("github", "https://api.github.com"),
        ("raw", "https://raw.githubusercontent.com"),
        ("mojang", "https://textures.minecraft.net/texture"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .collect()
}

fn net_err(m: &str) -> VxError {
    VxError::network(m)
}

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

fn quote(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC)
        .to_string()
        .replace("%2D", "-")
        .replace("%2E", ".")
        .replace("%5F", "_")
        .replace("%7E", "~")
}

pub struct SkinCatalog {
    pub cache: Arc<ApiCache>,
    pub bases: HashMap<&'static str, String>,
}

impl SkinCatalog {
    pub fn new(cache: Arc<ApiCache>) -> Self {
        Self {
            cache,
            bases: default_bases(),
        }
    }

    fn cached(
        &self,
        key: &str,
        ttl: f64,
        load: impl FnOnce() -> VxResult<Value>,
    ) -> VxResult<Value> {
        let hit = self.cache.get(key, ttl);
        if let Some((v, true)) = &hit {
            return Ok(v.clone());
        }
        match load() {
            Ok(v) => {
                self.cache.put(key, &v, None);
                Ok(v)
            }
            Err(e) if e.is_network() => hit.map(|h| h.0).ok_or(e), // offline: the stale copy
            Err(e) => Err(e),
        }
    }

    fn json(url: &str) -> VxResult<Value> {
        Ok(fetch_json(url, None)?.0)
    }

    fn feed_cached(&self, key: String, url: String) -> VxResult<Value> {
        self.cached(&key, LIST_TTL, || Self::json(&url))
    }

    // --- LabyMod ---
    pub fn laby(
        &self,
        offset: i64,
        order: &str,
        search: &str,
        model: &str,
        size: i64,
    ) -> VxResult<Value> {
        let order = if ORDERS.contains(&order) {
            order
        } else {
            "most_used"
        };
        let model = if ["all", "slim", "classic"].contains(&model) {
            model
        } else {
            "all"
        };
        let (offset, size) = (offset.max(0) as usize, size.clamp(1, PAGE as i64) as usize);
        let terms: Vec<String> = search
            .split([',', ';'])
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        if terms.len() > 5 {
            return Err(VxError::validation("Search for up to five tags at a time."));
        }
        let key = format!(
            "skins:laby:{order}:{model}:{size}:{offset}:{}",
            terms.join(",")
        );
        let v = self.cached(&key, LIST_TTL, || {
            let (found, more, next) = self.laby_page(offset, size, order, &terms, model)?;
            Ok(json!([found, more, next]))
        })?;
        // older cache entries have no third item
        let next = v[2].as_u64().map_or(offset + size, |n| n as usize);
        Ok(json!({"skins": v[0], "has_more": v[1], "next_offset": next}))
    }

    fn laby_tag(&self, term: &str) -> VxResult<Option<Value>> {
        let api = &self.bases["laby"];
        for page in 0..SCAN {
            let q = format!("offset={}&size={PAGE}", page * PAGE);
            let tags =
                self.feed_cached(format!("skins:laby:tags:{page}"), format!("{api}/tags?{q}"))?;
            let Some(list) = tags.as_array() else {
                return Err(net_err("laby.net sent an unexpected tag list"));
            };
            let hit = list
                .iter()
                .filter(|t| {
                    t.is_object()
                        && vx_content_str(&t["name"]).to_lowercase() == term
                        && vx_content_str(&t["id"]).chars().all(|c| c.is_ascii_digit())
                        && !vx_content_str(&t["id"]).is_empty()
                })
                .max_by_key(|t| t["use_count"].as_i64().unwrap_or(0));
            if let Some(h) = hit {
                return Ok(Some(h.clone()));
            }
            if list.len() < PAGE {
                return Ok(None);
            }
        }
        Ok(None)
    }

    fn laby_page(
        &self,
        offset: usize,
        size: usize,
        order: &str,
        terms: &[String],
        model: &str,
    ) -> VxResult<(Vec<Value>, bool, usize)> {
        let api = self.bases["laby"].clone();
        let tag = if terms.len() == 1 {
            self.laby_tag(&terms[0])?
        } else {
            None
        };
        let keep = |item: &Value, check_tags: bool| -> bool {
            if !item.is_object() {
                return false;
            }
            if check_tags
                && !terms.is_empty()
                && !terms.iter().all(|t| {
                    vx_content_str_opt(&item["tags"])
                        .to_lowercase()
                        .contains(t.as_str())
                })
            {
                return false;
            }
            model == "all" || (item["slim"] == true) == (model == "slim")
        };
        let feed = |path: &str,
                    params: &str,
                    rows: &dyn Fn(&Value) -> Option<Vec<Value>>,
                    tags: bool|
         -> VxResult<(Vec<Value>, bool)> {
            let (mut got, mut at, mut done) = (vec![], 0usize, false);
            for _ in 0..SCAN {
                let q = format!("size={PAGE}&offset={at}{params}");
                let data = rows(&self.feed_cached(
                    format!("skins:laby:feed:{path}:{order}:{at}"),
                    format!("{api}/{path}?{q}"),
                )?);
                let Some(data) = data else {
                    return Err(net_err("laby.net sent an unexpected answer"));
                };
                got.extend(data.iter().filter(|i| keep(i, tags)).cloned());
                if got.len() > offset + size {
                    break;
                }
                if data.len() < PAGE {
                    done = true;
                    break;
                }
                at += data.len();
            }
            let more = got.len() > offset + size || (!done && got.len() >= offset + size);
            Ok((got, more))
        };
        // `next` is the feed offset after the last page read; the other feeds page by `size` from `offset`
        let (matches, more, next) = if let Some(t) = &tag {
            let (m, more) = feed(
                &format!(
                    "tag/{}",
                    t["id"]
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| t["id"].to_string())
                ),
                "",
                &|d| d.as_array().cloned(),
                false,
            )?;
            (
                m.into_iter().skip(offset).take(size).collect(),
                more,
                offset + size,
            )
        } else if terms.is_empty() && model == "all" {
            // the popular feed opens with the default skins: leave them out and read on while a page is thin
            let (mut got, mut at, mut more) = (vec![], offset, false);
            for _ in 0..BROWSE_PAGES {
                let q = format!("size={size}&offset={at}&order={order}");
                let res = Self::json(&format!("{api}/search/textures/skin?{q}"))?;
                let Some(rows) = res["results"].as_array().cloned() else {
                    return Err(net_err("laby.net sent an unexpected answer"));
                };
                more = rows.len() >= size;
                at += rows.len();
                got.extend(
                    rows.into_iter()
                        .filter(|r| r["use_count"].as_i64().unwrap_or(0) < DEFAULT_SKIN_USES),
                );
                if !more || got.len() * 2 >= size {
                    break;
                }
            }
            (got, more, at)
        } else {
            let (m, more) = feed(
                "search/textures/skin",
                &format!("&order={order}"),
                &|d| d["results"].as_array().cloned(),
                true,
            )?;
            (
                m.into_iter().skip(offset).take(size).collect(),
                more,
                offset + size,
            )
        };
        let (mut out, mut seen) = (vec![], std::collections::HashSet::new());
        for r in &matches {
            let h = if r.is_object() {
                vx_content_str_opt(&r["image_hash"]).to_lowercase()
            } else {
                String::new()
            };
            if !HASH.is_match(&h) || !seen.insert(h.clone()) {
                continue;
            }
            let tags = if let Some(t) = &tag {
                vx_content_str_opt(&t["name"])
            } else {
                vx_content_str_opt(&r["tags"])
            };
            let mut words: Vec<&str> = vec![];
            for w in tags.split_whitespace() {
                if !words.contains(&w) {
                    words.push(w)
                }
            }
            words.truncate(3);
            let uses = r["use_count"].as_i64().filter(|u| *u > 0).unwrap_or(0);
            out.push(json!({"id": h, "name": if words.is_empty() { "Skin".to_string() } else { words.join(" ") }, "tags": tags, "slim": r["slim"] == true, "uses": uses,
                "url": format!("{}/{h}.png", self.bases["laby_texture"])}));
        }
        Ok((out, more, next))
    }

    // --- Critical catalog ---
    pub fn critical(&self, offset: i64, search: &str, size: i64) -> VxResult<Value> {
        let (offset, size) = (offset.max(0) as usize, size.clamp(1, 100) as usize);
        let q: String = search.trim().to_lowercase().chars().take(80).collect();
        let every = self.cached("skins:critical", LIST_TTL, || self.critical_all())?;
        let every = every.as_array().cloned().unwrap_or_default();
        let rows: Vec<Value> = if q.is_empty() {
            every
        } else {
            every
                .into_iter()
                .filter(|s| s["name"].as_str().unwrap_or("").to_lowercase().contains(&q))
                .collect()
        };
        Ok(
            json!({"skins": rows.iter().skip(offset).take(size).collect::<Vec<_>>(), "has_more": rows.len() > offset + size, "next_offset": offset + size, "total": rows.len()}),
        )
    }

    fn critical_all(&self) -> VxResult<Value> {
        let (api, raw) = (&self.bases["github"], &self.bases["raw"]);
        let data = Self::json(&format!("{api}/repos/{REPO}/git/trees/main?recursive=1"))?;
        let mut out: Vec<Value> = vec![];
        for node in data["tree"].as_array().into_iter().flatten() {
            let path = vx_content_str_opt(&node["path"]);
            let parts: Vec<&str> = path.split('/').collect();
            if node["type"] == "blob"
                && parts.len() == 3
                && parts[0] == "skin"
                && parts[2].to_lowercase().ends_with(".png")
            {
                out.push(json!({"id": format!("{}/{}", parts[1], parts[2]), "name": &parts[2][..parts[2].len() - 4], "tags": "", "slim": false, "uses": 0,
                    "url": format!("{raw}/{REPO}/main/skin/{}/{}", quote(parts[1]), quote(parts[2]))}));
            }
        }
        if out.is_empty() {
            return Err(net_err("The skin catalog came back empty"));
        }
        out.sort_by_key(|s| s["name"].as_str().unwrap_or("").to_lowercase());
        Ok(Value::Array(out))
    }

    // --- pictures ---
    pub fn capes(&self) -> Value {
        Value::Array(CAPES.iter().map(|(i, n, h)| json!({"id": i, "name": n, "url": format!("{}/{h}", self.bases["mojang"])})).collect())
    }

    /// The picture of one catalog cape.
    pub fn cape_png(&self, cape_id: &str) -> VxResult<Vec<u8>> {
        let row = self
            .capes()
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == cape_id)
            .cloned()
            .ok_or_else(|| VxError::validation("That cape is not in the catalog"))?;
        let t = self.texture(row["url"].as_str().unwrap_or(""), "cape")?;
        base64::engine::general_purpose::STANDARD
            .decode(t)
            .map_err(|_| net_err("That is not a PNG picture"))
    }

    /// A catalog skin (64x64 or 64x32) or cape as base64 PNG. Only addresses under the catalog bases.
    pub fn texture(&self, url: &str, kind: &str) -> VxResult<String> {
        let bases = [
            format!("{}/", self.bases["laby_texture"]),
            format!("{}/{REPO}/main/skin/", self.bases["raw"]),
            format!("{}/", self.bases["mojang"]),
        ];
        let decoded = percent_encoding::percent_decode_str(url)
            .decode_utf8_lossy()
            .into_owned();
        if !(kind == "skin" || kind == "cape")
            || !bases.iter().any(|b| url.starts_with(b))
            || decoded.contains("..")
        {
            return Err(VxError::validation("That is not a catalog picture"));
        }
        let v = self.cached(&format!("skins:png:{url}"), TEXTURE_TTL, || {
            let png = fetch_bytes(url, 2, MAX_PNG)?;
            if kind == "skin" {
                return Ok(json!(b64(&check_png_skin(&b64(&png))?)));
            }
            if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Err(net_err("That is not a PNG picture"));
            }
            Ok(json!(b64(&png)))
        })?;
        Ok(v.as_str().unwrap_or("").to_string())
    }
}

fn vx_content_str(v: &Value) -> String {
    vx_core::config::rules::py_str(v)
}

/// `str(x or "")`
fn vx_content_str_opt(v: &Value) -> String {
    if vx_core::bridge::truthy(v) {
        vx_core::config::rules::py_str(v)
    } else {
        String::new()
    }
}
