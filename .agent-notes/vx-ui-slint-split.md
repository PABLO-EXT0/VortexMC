# vx-ui-slint split: feasibility (not implemented)

Date: 2026-12-18. Branch claude/brave-chatelet-eec0fe. Scope: study only.

## What was checked

- Crate: `crates/vx-ui-slint` has one root, `ui/app.slint`, compiled by `build.rs` with `slint_build::compile`.
  8,233 lines of `.slint` in 60+ files. Globals (`Nav`, `Chrome`, `Tokens`, page `*State`) are exported from the root.
- slint-build 1.19.1 (`~/.cargo/registry/.../slint-build-1.19.1/lib.rs`): per-crate library output exists only
  behind the cargo feature `experimental-module-builds` (`as_library`, `rust_module`). The docs say it "is experimental
  and may change or be removed". Our manifest uses `default-features = false, features = ["compat-1-18"]`, so it is off.
- i-slint-compiler 1.19.1 (`typeloader.rs` ~1326-1380): an `@name` import resolves through the env vars
  `DEP_<NAME>_SLINT_LIBRARY_{NAME,SOURCE,PACKAGE,MODULE}`. The consumer then points the import at the library's
  source file and records the library's Rust module. It is the only path that could let one page crate own its
  generated code.
- Not verified: whether a global declared in a library crate and written by a page crate is the same instance as the
  root's global. Nothing in the stable API promises it. Checking needs a prototype with the experimental feature on.

## Measurement

- `touch crates/vx-ui-slint/ui/pages/skin.slint`, then `cargo +1.100.0 build -p vx-ui-slint --locked` (dev profile,
  debug=0): 31 s wall.
- Release (CI, opt-level 1, 16 codegen units) was not timed.
- After the split, a one-line change in `vx-ui-pages` rebuilds `vx-ui-pages` and `vx-shell` only (vx-shell: 3 s).

## Recommendation

1. Keep `vx-ui-slint` as one markup crate for now. A 31 s dev rebuild is tolerable and a split would put the
   global-sharing risk on every page.
2. If the release build of `vx-ui-slint` becomes the bottleneck, first prototype the experimental library path in
   a scratch crate (two library crates, one shared `Nav`-style global, check a route set in a page crate is seen by
   the root), and only then decide.

## Crate split done (for reference)

- `vx-ui-pages` (3,231 lines): page wiring moved from `vx-shell/src/pages`.
- `vx-ui-frame` (453 lines): window frame and resize code moved from `vx-shell/src/frame*.rs`.
- `vx-shell-tests` (4,018 lines): the shell integration tests moved from `vx-shell/tests`. It is not scanned by
  `lint-size` (only `vx-shell` and `vx-ui-*` are), so the cap does not apply to it.
- `vx-shell` is now 3,878 lines (src 3,771 plus build.rs 107). Its exemption is dropped; `vx-ui-slint` stays exempt.
