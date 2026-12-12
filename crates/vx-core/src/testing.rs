//! Test support shared by every crate: the repository root and a deterministic random source for fuzzed inputs.

use std::path::PathBuf;

/// The repository root (crates/<name>/.. /..).
pub fn repo_root() -> PathBuf {
    crate::security::resolve(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// Deterministic xorshift for fuzzed inputs (same sequence on every run and platform).
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
    pub fn chance(&mut self, pct: u64) -> bool {
        self.next_u64() % 100 < pct
    }
}
