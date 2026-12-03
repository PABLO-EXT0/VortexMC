//! Downloads for the updater (update_fetch.py): HTTPS only, a short host allowlist, every redirect hop checked, size
//! capped. GitHub serves release files by redirecting from github.com to its asset host, so redirects are followed by
//! hand and each hop must still be on the list. Nothing is sent but the User-Agent (no tokens, no cookies).

use crate::manifest::update_error;
use std::io::{Read, Write};
use std::path::Path;
use url::Url;
use vx_core::security::host_in;
use vx_core::{VxError, VxResult};

pub const HOSTS: &[&str] = &[
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
pub const MAX_HOPS: usize = 5;

/// One HTTP answer, redirects not followed.
pub struct Reply {
    pub status: u16,
    pub location: String,
    pub length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// The wire. Real use goes through reqwest; tests put a fake site here, so no test ever reaches a real server.
pub trait Transport: Send + Sync {
    /// `Err` is a ready-to-show reason ("timed out", ...).
    fn get(&self, url: &str) -> Result<Reply, String>;
}

pub struct Http;

struct Body {
    resp: reqwest::Response,
    buf: Vec<u8>,
    pos: usize,
}

impl Read for Body {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.buf.len() {
            match vx_net::net::block_on(self.resp.chunk()) {
                Ok(Some(c)) => {
                    self.buf = c.to_vec();
                    self.pos = 0;
                }
                Ok(None) => return Ok(0),
                Err(e) => return Err(std::io::Error::other(vx_net::net::describe(&e))),
            }
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Transport for Http {
    fn get(&self, url: &str) -> Result<Reply, String> {
        let client = vx_net::net::client_rt(1);
        // `send()` starts its timers when called, so it must be called inside the runtime: task threads have none
        let resp = vx_net::net::block_on(async { client.get(url).send().await })
            .map_err(|e| vx_net::net::describe(&e))?;
        Ok(Reply {
            status: resp.status().as_u16(),
            location: resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string(),
            length: resp.content_length(),
            body: Box::new(Body {
                resp,
                buf: vec![],
                pos: 0,
            }),
        })
    }
}

pub struct Fetcher {
    transport: Box<dyn Transport>,
}

pub type Progress<'a, 'b> = &'a mut (dyn FnMut(u64, u64) -> VxResult<()> + 'b);

impl Default for Fetcher {
    fn default() -> Self {
        Self::new(Box::new(Http))
    }
}

fn too_big() -> VxError {
    update_error("The download is larger than expected, so it was refused")
}

impl Fetcher {
    pub fn new(transport: Box<dyn Transport>) -> Self {
        Self { transport }
    }

    /// The body (or, with `dest`, a file written there and an empty vec). Never more than `limit` bytes.
    pub fn get(
        &self,
        url: &str,
        limit: u64,
        dest: Option<&Path>,
        mut progress: Option<Progress<'_, '_>>,
    ) -> VxResult<Vec<u8>> {
        let mut url = url.to_string();
        for _ in 0..MAX_HOPS {
            if !host_in(&url, HOSTS) {
                return Err(update_error(
                    "The update points somewhere that is not allowed, so it was refused",
                ));
            }
            let reply = self
                .transport
                .get(&url)
                .map_err(|e| update_error(format!("Could not reach the update server: {e}")))?;
            if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
                // urljoin: a relative Location stays on the current host, and the next hop is checked again
                url = Url::parse(&url)
                    .and_then(|b| b.join(&reply.location))
                    .map(String::from)
                    .unwrap_or_default();
                continue;
            }
            if reply.status == 404 {
                return Err(update_error("No update has been published yet"));
            }
            if reply.status != 200 {
                return Err(update_error(format!(
                    "The update server replied {}",
                    reply.status
                )));
            }
            return read(reply, limit, dest, progress.take());
        }
        Err(update_error("The update server redirected too many times"))
    }
}

fn read(
    mut reply: Reply,
    limit: u64,
    dest: Option<&Path>,
    mut progress: Option<Progress<'_, '_>>,
) -> VxResult<Vec<u8>> {
    let declared = reply.length.unwrap_or(0);
    if declared > limit {
        return Err(too_big());
    }
    let mut out = match dest {
        Some(d) => Some(std::fs::File::create(d).map_err(|e| update_error(e.to_string()))?),
        None => None,
    };
    let mut chunks = Vec::new();
    let result = (|| -> VxResult<()> {
        let (mut total, mut buf) = (0u64, vec![0u8; 256 * 1024]);
        loop {
            let n = reply
                .body
                .read(&mut buf)
                .map_err(|e| update_error(format!("Could not reach the update server: {e}")))?;
            if n == 0 {
                return Ok(());
            }
            total += n as u64;
            if total > limit {
                return Err(too_big());
            }
            match out.as_mut() {
                Some(f) => f
                    .write_all(&buf[..n])
                    .map_err(|e| update_error(e.to_string()))?,
                None => chunks.extend_from_slice(&buf[..n]),
            }
            if let Some(p) = progress.as_mut() {
                p(total, if declared > 0 { declared } else { limit })?;
            }
        }
    })();
    drop(out);
    if let Err(e) = result {
        if let Some(d) = dest {
            let _ = std::fs::remove_file(d);
        }
        return Err(e);
    }
    Ok(chunks)
}
