//! The trust gate (horizon_trust.py): nothing compiles until a person has seen exactly what will run and said yes.
//!
//! Three steps, each single-use and held only in this process, so a restart forgets them:
//!   review   the launcher lists the mods (names, versions, sha256, signature, source) under a fingerprint of all of it
//!   confirm  the dialog's button, with the fingerprint it was showing, turns that review into a confirmation token
//!   consume  starting the build spends the token, after the fingerprint is worked out again from the files on disk
//! A token cannot be reused, moved to another instance, or survive any change to a mod, the commit or the toolchain.
//! The bridge has no method that sets trust, and nothing about it is ever saved.

use base64::Engine;
use rand::RngCore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use vx_core::{VxError, VxResult};

pub const TTL: Duration = Duration::from_secs(600);
pub const MAX_OPEN: usize = 16;

pub fn trust_required(message: &str) -> VxError {
    VxError::new("trust_required", message)
}

/// Covers everything the dialog promises: any change here needs a new yes. `how` is the profile and the try-anyway
/// choices.
pub fn fingerprint(rows: &[Value], commit: &str, mixins: &str, rust: &str, how: &str) -> String {
    let mut lines: Vec<String> = rows
        .iter()
        .map(|r| {
            let v = json!([
                r["id"],
                r["version"],
                r["sha256"],
                r["signature"],
                r["source"]
            ]);
            vx_core::pyjson::dumps(&v, vx_core::pyjson::Style::Default)
        })
        .collect();
    lines.sort();
    let mut parts: Vec<String> = vec![commit.into(), mixins.into(), rust.into()];
    if !how.is_empty() {
        parts.push(how.into());
    }
    parts.extend(lines);
    hex::encode(Sha256::digest(parts.join("\n").as_bytes()))
}

#[derive(Clone)]
struct Pass {
    instance_id: String,
    fingerprint: String,
    expires: Instant,
}

pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// `secrets.token_urlsafe(n)`
pub fn token_urlsafe(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut b);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

#[derive(Default)]
struct Tables {
    // insertion order matters: the oldest is dropped first when too many are open
    reviews: Vec<(String, Pass)>,
    tokens: Vec<(String, Pass)>,
}

pub struct TrustGate {
    clock: Clock,
    t: Mutex<Tables>,
}

impl Default for TrustGate {
    fn default() -> Self {
        Self::new(Arc::new(Instant::now))
    }
}

fn sweep(table: &mut Vec<(String, Pass)>, now: Instant) {
    table.retain(|(_, p)| p.expires > now);
    while table.len() >= MAX_OPEN {
        table.remove(0);
    }
}

fn take(table: &mut Vec<(String, Pass)>, key: &str) -> Option<Pass> {
    let i = table.iter().position(|(k, _)| k == key)?;
    Some(table.remove(i).1)
}

impl TrustGate {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            t: Mutex::default(),
        }
    }

    fn sweep(&self, t: &mut Tables) {
        let now = (self.clock)();
        sweep(&mut t.reviews, now);
        sweep(&mut t.tokens, now);
    }

    pub fn review(&self, instance_id: &str, print: &str) -> String {
        let mut t = self.t.lock().unwrap();
        self.sweep(&mut t);
        let id = token_urlsafe(24);
        let expires = (self.clock)() + TTL;
        t.reviews.push((
            id.clone(),
            Pass {
                instance_id: instance_id.into(),
                fingerprint: print.into(),
                expires,
            },
        ));
        id
    }

    /// `accepted` must be exactly true and `shown` the fingerprint that was on screen. Spends the review.
    pub fn confirm(&self, review_id: &str, shown: &str, accepted: &Value) -> VxResult<String> {
        let mut t = self.t.lock().unwrap();
        self.sweep(&mut t);
        let entry = take(&mut t.reviews, review_id);
        match entry {
            Some(e) if *accepted == Value::Bool(true) && same(&e.fingerprint, shown) => {
                let token = token_urlsafe(32);
                let expires = (self.clock)() + TTL;
                t.tokens.push((token.clone(), Pass { expires, ..e }));
                Ok(token)
            }
            _ => Err(trust_required("Review the mods again before building.")),
        }
    }

    /// Spends the token whatever happens next, so a refused start cannot be retried with it.
    pub fn consume(&self, token: &Value, instance_id: &str, print: &str) -> VxResult<()> {
        let mut t = self.t.lock().unwrap();
        self.sweep(&mut t);
        let entry = token.as_str().and_then(|k| take(&mut t.tokens, k));
        match entry {
            Some(e) if e.instance_id == instance_id && same(&e.fingerprint, print) => Ok(()),
            _ => Err(trust_required(
                "The mods changed or this confirmation expired. Review them again before building.",
            )),
        }
    }
}
