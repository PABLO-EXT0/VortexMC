# Cutover report (phase 13)

**Verdict: NOT READY to remove the Python tree.** No ledger row is left to do, but rows are not `verified` (that needs CI,
which needs a push), Windows has never run, and 522 Rust tests still use the Python app as their reference.

Updated 2026-11-29 on top of the redesign (`claude/night-rewrite-ef0f98`). The first report was written 2026-11-14.

## 1. Ledger

| status | rows |
|---|---|
| todo | 0 (was 91: 53 doc, 22 test, 15 file format, 1 external) |
| n/a | 12 (7 feature-list lines, 3 test files, 1 external, 1 platform), each with its reason in the row |
| verified | 5 (unchanged) |
| done | all others |

- `cargo xtask ledger check` passes: see the gate results in section 8.
- Every ported test file has a case map in `docs/rust-rewrite/cases/` (`tools/rust_ledger/check_cases.py`).
- Cases marked `na` inside the maps are almost all lints or DOM checks of the removed web interface (CSS rules, scripts,
  WebGL canvas, HTML dialog layering, the UI server's headers).
- Browser behaviour cases are mapped to native unit and layout tests. Those test the logic behind a page, not a click in a
  real window.
- Ely.by launch cases use a fake Java that records its arguments. Python started a real JVM; no JDK is installed here.
- **`verified` was not set.** A row moves there when its test passes in CI. CI runs on a push, which was not allowed.
  The 15% sample per kind is therefore still not done.

### Gaps the porting found (fixed)

- The hover prefetch was never connected: `prefetch` queued jobs that did nothing.
- The Security page still claimed a web content security policy protected "the app page".
- `tools/icons.txt` did not list an icon the sprite ships (`sliders-vertical`).
- Every failed call was logged twice, once without the method's name.

## 2. Golden diff

Run 2026-11-29: fresh Python recordings (`record_golden.py --out`) replayed against the Rust app with no network
(`crates/vx-shell/tests/golden_diff.rs`). **231 methods, 663 cases, 654 identical.** The 9 differences are expected:

- runtime version string (`app_info.python`), random ids and handles (3), a check time, a log time, the size of the data
  folder (the two apps write different files);
- `get_home_stats.recent_play`, added for the redesigned Home;
- the Security page's `csp` item, reworded (section 1).

The recordings cover argument checks and replies on an empty data folder. They do not compare replies about real
instances, downloads or remote content; those are covered by the oracle tests.

## 3. Customizability sweep (PLAN section 4)

Not run as a sweep in the real window. The settings themselves are covered by the ledger's `config` rows (validation is
compared with Python) and by the upgrade test below.

## 4. Upgrade and downgrade

Passed 2026-11-29 on a synthetic folder in a temp directory (`tools/rust_ledger/upgrade_check.py`, fake accounts, no
tokens, no network):

1. Python wrote: offline, Microsoft and Ely.by account rows; vanilla, Fabric and Horizon instances; a trashed mod; an
   interrupted download; settings, with the config version set back to 3.
2. Rust opened it: config upgraded to version 7 with no warnings, all rows and settings read; then renamed an instance,
   added an account and an instance, changed a setting and trashed a mod.
3. Python opened it again: every change read, both trashed items restored, nothing quarantined.

Not covered: real keychain entries (the vault format is compared with Python in tests), a folder from a real long-used
install, and an in-place upgrade by the installer or the updater.

## 5. Security

Findings from 2026-11-14:

- **Fixed:** stopping a game now signals only while the game is unreaped (its pid cannot be reused), and a process group
  of 0 or 1 is refused.
- **Fixed:** `getpwuid` is asked once, behind a `OnceLock`.

Re-audit done 2026-11-29:

- **Process spawns.** Programs that run other people's code or leave the app get the cleaned environment (no `VORTEX_*`
  keys): the game, Java probes, loader installers, Horizon builds and tools, file pickers, the file manager opener on
  Linux. These inherit the environment: system tools (`explorer`, `taskkill`, `sysctl`, `wmic`, `cmd /c ver`,
  `sw_vers`, `gdbus`, sound players), the relaunch of the launcher itself and the update installer (our own programs).
  No command is built as a shell string.
- **Writes outside the data folder.** Found: files the player chose in a save dialog; the AppImage the updater replaces;
  "move" import, which deletes only unchanged copied files when asked; and temp files. Changed: pack thumbnails no longer
  go through a predictable `/tmp` folder, and mod unpack folders are created new with mode 0700. Left: the sound cue is
  written to `/tmp` under a predictable name (Linux refuses to follow another user's link there).
  This was a read of the call sites that use environment or temp paths, not a proof over every write.
- **Run separately, all passing:** hostile archive corpus (3), archive and redaction ports (8 + 1), host allowlist (6),
  native bundle checks (33), Horizon mod safety (24), native trust (15), updater signatures and allowlist (31).

## 6. Perf

Measured 2026-11-29 on the `fastrel` build (optimised, not stripped, no full LTO), Linux, Hyprland, 1280x800, synthetic
data with 4 instances. The shipped `release` build was not measured.

| what | measured | budget (`docs/native-ui/PLAN.md`) |
|---|---|---|
| idle CPU on Home, 60 s | 0.15 % of one core | none set |
| idle memory on Home | RSS 90.2 MB, PSS 78.4 MB | at most 120 MB |
| start, first paint | 101 ms first start, 70 to 87 ms later starts | none set |
| start, interactive | 128 ms first start, 81 to 149 ms later starts | none set |

The 300-mod page budget is checked by `crates/vx-ui/tests/u5_pages.rs`. No 30-minute soak was run.

## 7. N/A rows

Listed with reasons in the ledger. The three whole test files: `test_hero_logic` (splash and hero math run in node over
the web UI), `test_imports` (earlier row, reason in the ledger) and `test_menu_in_dialog_browser` (HTML top layer).

## 8. Gates

Linux, debug, 2026-11-29, with `VX_REQUIRE_ORACLE=1`:

| gate | result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked --no-fail-fast` | 1823 passed, 1 failed, 3 ignored (118 suites) |
| the failed test, fixed, `cargo test -p vx-ui --lib` rerun | 823 passed, 0 failed |
| `python tools/rust_ledger/check_cases.py` | pass |
| `cargo xtask uiledger check` | pass |
| `cargo xtask ledger check --upto 8` and `ledger check` | pass, both (rerun after the check learned the two native-only methods) |
| `cargo xtask licenses` | pass |

The one failure was a new test that read XMCL's own glyph names as sprite names; only that test file changed for it. The
full suite was not run a second time after that and the two-line ledger-check change; clippy and the UI library tests were.

Final run after the four real-window fixes (they touch only `vx-ui`): clippy on the whole workspace passed,
`cargo test -p vx-ui` 841 passed, 0 failed (12 suites), and fmt, the case maps, both ledger checks, the UI ledger check
and licences passed.
The two cutover checks (golden diff, upgrade) are ignored in the suite and were run by hand.

## 9. Real window

Build: `cargo build --profile fastrel -p vx-shell --no-default-features --features native --locked` at `753596f`.
Driven on the desktop with real mouse input, on its own workspace, with a synthetic data folder (fake accounts, memory
token store, Discord presence off). Screenshots: `docs/native-ui/shots/final/`. The log held no errors and one warning,
the instance creation below.

**Worked:** Home mosaic; Instances (grid, list, filters and counts); instance Overview, Content, Saves; data packs (list,
remove, Undo, "Add data packs" opens Discover filtered to data packs); Discover with live Modrinth and CurseForge
results; Horizon Overview and Dedicated server; build profile selector; "Build these mods?" (warnings, profile named,
scrolls, tick wakes the build button, Cancel leaves the page intact); Horizon mod rows not clipped; the build card's
button row without the empty band; Accounts; offline Skin page with the catalog; Settings Appearance and About; New
instance dialog with its version menu above the dialog; Import menu; command palette; notifications; XMCL, Crit and Leather
Home; Leather Servers; Crit Addons; Prism grid and News popup opening.

**Found broken, fixed in code afterwards, not in the built binary:**

1. **Creating a Minecraft instance failed** ("Memory must be a whole number"): the sliders sent `4096.0`. Changing memory
   or window size in settings used the same path. Fixed in `vx-ui/src/bridge.rs`.
2. **Prism showed an empty instances page** when the saved view was "list". Fixed in `pages_u5/instances.rs`.
3. **The Accounts heading read `accounts.accounts`.** Fixed in `ui_u4.rs`.
4. **The Prism News popup showed 1.0.x notes** under the 1.2.0 heading. Fixed in `pages/home.rs`.

Each has a test. Rebuild before testing these four.

**Seen, not changed:** an Ely.by account with no skin copy shows an empty preview on the Skin page (the web page did the
same); the last line of the "What's new" tile on the VortexMC Home is cut mid-height at 1280x800.

**Not checked in a real window:** starting a game; a real Horizon build, install or server; Microsoft or Ely.by sign-in;
installing anything from Discover; file pickers and drag and drop; downloads in progress; tray and taskbar; Discord
presence (it is covered by tests; nothing was posted); updater; other window sizes and UI scales; light, AMOLED, glass
and high-contrast themes; keyboard-only use; scrolling smoothness.

## Known differences

See the "Parity doubts" sections of STATUS*.md, which still stand.

## Python tree removal

Not attempted on a branch: it cannot pass the gates. 45 test files with 522 tests start the Python app as their reference
(oracle) or use fake servers that import it, and the UI crate builds its icons, fonts, themes and changelog from
`vortexmc/ui`. Removing it first means moving those assets into the crates and replacing the oracle tests with recorded
answers and Rust fakes. That is its own piece of work; deleting the tests to get green would remove the parity checks.

## Rollback

Nothing has been removed. The Python tree remains the shipped app. Rollback means not merging the Rust branch. The
`backup/*` tags and `vortexmc-rust-backup.bundle` are kept.

## To reach cutover

0. Rebuild with the four real-window fixes and check them.
1. Push the branch and let CI run on Linux and Windows; mark passing rows `verified`; take the 15% sample.
2. Windows 11: fresh install, upgrade over 1.1.1 (installer and updater), scaling, tray, taskbar.
3. Upgrade test on a copy of a real data folder.
4. Customizability sweep in the real window.
5. Move assets out of `vortexmc/ui`, replace the Python oracle and fakes, then remove the tree in its own commit.
