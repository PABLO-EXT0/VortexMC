//! Project pictures fetched by the launcher and served from its own address (services/icon_cache.py): only the two
//! content CDNs, https only, no redirects, pictures only (no SVG), at most 1 MiB, kept for a week.

use crate::net::{block_on, USER_AGENT};
use sha2::Digest;
use std::path::{Path, PathBuf};
use std::time::Duration;
use vx_core::security::host_in;

// horizon-rust.github.io: the Horizon registry's mod and shader icons (the webview showed them straight from there under its CSP)
pub const HOSTS: &[&str] = &["cdn.modrinth.com", "forgecdn.net", "horizon-rust.github.io"];
pub const TYPES: &[(&str, &str)] = &[
    ("image/png", ".png"),
    ("image/jpeg", ".jpg"),
    ("image/webp", ".webp"),
    ("image/gif", ".gif"),
];
pub const MAX_BYTES: usize = 1024 * 1024;
pub const KEEP_SECONDS: u64 = 7 * 24 * 3600;

/// (status, content type, body) for a URL; tests replace the network with one of these (Python's MockTransport).
pub type Fetcher = std::sync::Arc<dyn Fn(&str) -> Result<(u16, String, Vec<u8>), ()> + Send + Sync>;

pub struct IconCache {
    pub folder: PathBuf,
    http: reqwest::Client,
    fetcher: Option<Fetcher>,
}

fn kind_of(ext: &str) -> &'static str {
    TYPES
        .iter()
        .find(|(_, e)| *e == ext)
        .map(|(t, _)| *t)
        .unwrap_or("application/octet-stream")
}

impl IconCache {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let _rt = crate::net::RUNTIME.enter();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(8))
            .user_agent(USER_AGENT.as_str())
            .build()
            .expect("http client");
        Self {
            folder: folder.into(),
            http,
            fetcher: None,
        }
    }

    pub fn with_fetcher(folder: impl Into<PathBuf>, f: Fetcher) -> Self {
        Self {
            fetcher: Some(f),
            ..Self::new(folder)
        }
    }

    pub fn allowed(&self, url: &str) -> bool {
        host_in(url, HOSTS) && url::Url::parse(url).is_ok_and(|u| u.username().is_empty())
    }

    fn stem(url: &str) -> String {
        hex::encode(sha2::Sha256::digest(url.as_bytes()))[..32].to_string()
    }

    fn cached(&self, url: &str) -> Option<PathBuf> {
        let stem = Self::stem(url);
        TYPES
            .iter()
            .map(|(_, e)| self.folder.join(format!("{stem}{e}")))
            .find(|p| p.is_file())
    }

    /// (file, content type) for an allowed picture URL, fetched once and kept; None for anything else or on failure.
    pub fn get(&self, url: &str) -> Option<(PathBuf, String)> {
        if !self.allowed(url) {
            return None;
        }
        let cached = self.cached(url);
        let ext = |p: &Path| format!(".{}", p.extension().unwrap_or_default().to_string_lossy());
        if let Some(c) = &cached {
            let fresh = std::fs::metadata(c)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|age| age.as_secs() < KEEP_SECONDS);
            if fresh {
                return Some((c.clone(), kind_of(&ext(c)).into()));
            }
        }
        match self.fetch(url) {
            Ok(found) => found,
            Err(()) => cached.map(|c| {
                let k = kind_of(&ext(&c)).to_string();
                (c, k) // an old copy beats none
            }),
        }
    }

    fn fetch(&self, url: &str) -> Result<Option<(PathBuf, String)>, ()> {
        let body = if let Some(f) = &self.fetcher {
            let (status, ctype, body) = f(url)?;
            if status != 200 {
                return Err(()); // a non-200 answer is treated like a network error: an old copy is kept and served
            }
            let kind = ctype.split(';').next().unwrap_or("").trim().to_lowercase();
            (TYPES.iter().any(|(t, _)| *t == kind) && body.len() <= MAX_BYTES)
                .then_some((body, kind))
        } else {
            self.fetch_net(url)?
        };
        self.store(url, body)
    }

    fn fetch_net(&self, url: &str) -> Result<Option<(Vec<u8>, String)>, ()> {
        block_on(async {
            let mut r = self.http.get(url).send().await.map_err(|_| ())?;
            let kind = r
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            if r.status().as_u16() != 200 {
                return Err(()); // like a network error: an old copy is kept and served
            }
            if !TYPES.iter().any(|(t, _)| *t == kind) {
                return Ok(None);
            }
            let mut body = Vec::new();
            while let Some(c) = r.chunk().await.map_err(|_| ())? {
                body.extend_from_slice(&c);
                if body.len() > MAX_BYTES {
                    return Ok(None);
                }
            }
            Ok(Some((body, kind)))
        })
    }

    fn store(
        &self,
        url: &str,
        body: Option<(Vec<u8>, String)>,
    ) -> Result<Option<(PathBuf, String)>, ()> {
        let Some((body, kind)) = body else {
            return Ok(None);
        };
        std::fs::create_dir_all(&self.folder).map_err(|_| ())?;
        let stem = Self::stem(url);
        let ext = TYPES.iter().find(|(t, _)| *t == kind).unwrap().1;
        let path = self.folder.join(format!("{stem}{ext}"));
        // write_bytes uses a random temp name per call, so concurrent fetches of one icon cannot interleave.
        vx_core::fsutil::write_bytes(&path, &body).map_err(|_| ())?;
        // drop older copies under other extensions, or `cached()` would serve them first
        for (_, other) in TYPES.iter().filter(|(_, e)| *e != ext) {
            let _ = std::fs::remove_file(self.folder.join(format!("{stem}{other}")));
        }
        Ok(Some((path, kind)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_extension_replaces_the_older_copy_and_a_non_200_answer_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://cdn.modrinth.com/a.png";
        let cache = IconCache::new(dir.path());
        let stem = IconCache::stem(url);
        cache
            .store(url, Some((vec![1, 2, 3], "image/png".into())))
            .unwrap();
        cache
            .store(url, Some((vec![4, 5], "image/webp".into())))
            .unwrap();
        assert!(!dir.path().join(format!("{stem}.png")).exists());
        assert_eq!(
            cache.cached(url),
            Some(dir.path().join(format!("{stem}.webp")))
        );

        let refused = IconCache::with_fetcher(
            dir.path(),
            std::sync::Arc::new(|_| Ok((404, "image/png".into(), vec![]))),
        );
        assert!(
            refused.fetch(url).is_err(),
            "a 404 must keep the old copy, not discard it"
        );
    }
}
