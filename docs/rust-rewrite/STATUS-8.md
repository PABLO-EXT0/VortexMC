# Rust rewrite: status after phase 8 (import)

Branch `claude/rust-phase-8-import-c0ebcf`, on top of `claude/rust-rewrite-phases-5-7-59b74c` (which already held
`claude/rust-rewrite-plan-680de2`, phases 0 to 4b; the plan branch was an ancestor, so nothing was merged, only fast-forwarded).
Nothing in `vortexmc/` (Python or UI) changed; `tools/rust_ledger/py_oracle.py` gained four ops (`import_formats`,
`import_classify`, `import_review`, `zip_review`, plus `import_detect`).

```
VX_REQUIRE_ORACLE=1 cargo test --workspace     # all green
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask ledger report                      # phase 8: 29 done, 1 n/a, 0 todo
```

## What is done

New crate `vx-import` (8 bridge methods, under their Python names, registered by `vx-shell`):

| Python | Rust | Checked by |
|---|---|---|
| `import_formats.py` | `formats.rs` (instance.cfg, mmc-pack.json, launcher profiles, version JSON, -Xmx) | `tests/formats_oracle.rs`: 86 inputs identical to Python |
| `import_launchers.py`, `import_sources.py` | `launchers.rs`, `sources.rs` (official `.minecraft`, Prism, MultiMC, PolyMC, SKLauncher, TLauncher, Crit, Lunar, FastClient, plain folder) | `tests/folders_oracle.rs`: fixtures for every launcher, sources and the files a scan takes identical to Python |
| `sourcetree.py`, `import_tree.py` | `tree.rs` (allow-list scan, links never followed, credential files skipped, copy with re-check, "move") | `tests/gate.rs`, `tests/extras.rs` (caps, sparse giant, FIFO, linked metadata) |
| `import_detect.py` | `detect.rs` (loader and Minecraft version from jars, `.fabric` folder) | `tests/review_oracle.rs` |
| `importers.py` | `importers.rs` (the review gate) | `tests/review_oracle.rs` (field for field), `tests/gate.rs` |
| `import_run.py`, `import_identify.py` | `run.rs`, `identify.rs` (stage, swap, opt-in Modrinth lookup, move, game-files step) | `tests/gate.rs`, `tests/extras.rs` |
| `instance_import.py`, `modpack_files.py` (handle store) | `zipimport.rs`, `files.rs` | `tests/archive_corpus.rs`, `tests/zip_install.rs` |
| `api_import.py`, 3 methods of `api_security.py` | `bridge.rs` | option checks in `tests/extras.rs`; the shell's golden validation test covers the 5 recorded methods |

### The review contract (Opus part)

- Finding and reviewing only read. A review keeps its plan in memory; **nothing under the instances folder exists until
  `install` passes every check** (review present, `confirmed`, programs accepted, version known, loader checked, disk, Java
  path). `tests/gate.rs` asserts the instances folder and the temp folder are empty after every refusal.
- After the instance is created, a failure, a cancel, a source file swapped for a link, or an unpack error removes the
  half-made instance and the stage folder; a "move" deletes nothing unless the whole copy succeeded, and then only files that
  are unchanged since they were copied.
- Instance zip: the reviewed member list is checked again against the archive at install time (Python trusts the review), so
  a file swapped in the temp folder between review and install is refused.

### Hostile archives

`tests/archive_corpus.rs` writes over 50 archives byte by byte (names, flags, link attributes, lying sizes, 64 MiB ratio bomb,
50 001 entries, 7 GiB declared total, truncated and empty files). Each is refused with Python's error code **and message**
(compared against `InstanceImport.review` through the oracle), and an install attempt on each creates nothing. A second list
of 7 odd-but-accepted archives (NUL in a name, program files, cp437 names, wrapped folder, Prism layout) must be accepted the
same way. Covered: `../`, absolute, drive letters, UNC, backslash traversal, `.`/empty components, link members, exact /
case / backslash duplicates, encrypted entries, Windows device names (`CON`, `aux`, `COM1`, `NUL`, `LPT9`), trailing dot or
space, forbidden characters, control characters, over-long paths and components, ratio, per-member and total size caps, file
count cap, `.vortex/`, broken / oversized / bad-CRC / non-UTF-8 descriptions, not-a-zip, truncated, empty.

**Bug found and fixed in phase 1's `vx-core::security::check_zip`:** the `zip` crate keeps entries in a map keyed by name, so a
second entry with the same name silently disappeared and the duplicate check never fired (Python refuses it). `check_zip` now
walks the central directory itself, like Python's `zipfile`: duplicates are seen, names are decoded as UTF-8 or cp437 by the
archive's flag, cut at a NUL, `is_dir` means a trailing `/` only, zip64 sizes are read, and the list must match what the reader
will unpack. Every caller (Java and runtime archives, phase 6 packs when they land) gets the fix.

## What is not done

- The two system dialogs (`pick_import_folder`, `pick_instance_zip`) are slots on `ImportServices` (`pick_folder`, `pick_zip`)
  that the window fills in phase 10; without them they answer "Choosing a folder/file is not available here", as Python does
  without a window.
- The "download the game and loader after the import" option (`prepare`) is a hook (`Importers.prepare`). Python wires it to
  `repair.verify`, which is phase 7 and not ported, so in the Rust app the option does nothing yet (the hook, its success,
  failure and cancel paths are tested with a stand-in).
- `install_*` bridge methods have no golden recording (the recorder skips `install_` prefixes); their option checks are tested
  directly.

## Parity doubts for review

1. `check_zip` walks records until the first one without the central-directory signature; Python reads exactly the directory
   size. They differ only for malformed archives (and the zip crate rejects most of those when opening).
2. A name that is not valid UTF-8 on disk is skipped by the folder scan without being listed as "odd" (Python keeps it with
   `surrogateescape`).
3. Copied files keep their modification time (`set_modified`); Python also sets the access time.
4. `isdigit()` in Python accepts non-ASCII digits that `int()` may then reject; the Rust port reads ASCII digits only.
5. Windows junction and reparse-point handling (`is_link`) is compiled only on Windows and not exercised on this machine.
6. The Modrinth lookup test checks the result and the paths asked, not the POST body (the fake server records paths).
7. A zip's Python `ZipFile` raises on a UTF-8-flagged name with invalid bytes; Rust reads it lossily.
