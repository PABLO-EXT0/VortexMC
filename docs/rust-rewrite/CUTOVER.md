# Cutover report (phase 13)

**Verdict: NOT READY to remove the Python tree.** No ledger row is left to do, but rows are not `verified` (that needs CI,
which needs a push), Windows has never run, and 522 Rust tests still use the Python app as their reference.

Updated 2026-11-29 on top of the redesign, after the rebuild (`claude/night-rebuild-7dc64b`). The first report was written 2026-11-14.

## 1. Ledger

| status | rows |
|---|---|
| todo | 0 (was 91: 53 doc, 22 test, 15 file format, 1 external) |
| n/a | 11 (6 feature-list lines, 3 test files, 1 external, 1 platform), each with its reason in the row |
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
  The 15% sample per kind that goes with `verified` is therefore still not done.
- A sample of the rows closed on 2026-11-29 was reread before the rebuild: 29 of 91 (all `n/a` rows, the rest at random).
  One `n/a` was wrong (loader icons in the New instance dialog were missing, now added), two skin-mod rows linked tests
  that never launched anything (two launch tests added), one accessibility row has a thin test (no test asserts a focus
  ring; one was seen in the window).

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

Linux, debug, 2026-11-29, with `VX_REQUIRE_ORACLE=1`.

| gate | result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked --no-fail-fast` | 1826 passed, 1 failed, 3 ignored (118 suites) |
| the failed test (new that night, a mistake in the test), its suite rerun | 28 passed, 0 failed |
| after the window fixes, `cargo test -p vx-ui --locked --no-fail-fast` | 841 passed, 0 failed (12 suites) |
| `python tools/rust_ledger/check_cases.py` | pass |
| `cargo xtask uiledger check` | pass |
| `cargo xtask ledger check --upto 8` and `ledger check` | pass, both |
| `cargo xtask licenses` | pass, no change |
| `cargo build --profile fastrel -p vx-shell --no-default-features --features native --locked` | pass |

The window fixes touch only `vx-ui`; after them fmt, workspace clippy, all `vx-ui` tests, the ledger checks, licences and
the build ran again, not the full workspace suite. The two cutover checks (golden diff, upgrade) are ignored in the
suite and were last run by hand before the rebuild.

## 9. Real window

Driven on the desktop with real mouse and keyboard input, on its own workspace, with a synthetic data folder (fake
accounts, memory token store, Discord presence off). Screenshots: `docs/native-ui/shots/final/rebuild/`. The app log
held no warnings or errors.

**The four earlier fixes hold:** vanilla and Fabric instances are created with the chosen memory; memory and window size
changes are saved; Prism shows its tiles with a saved list view; the Accounts heading and Prism's News popup are right.

**Found in the rebuilt window and fixed (final binary, each seen working):**

1. A dialog text box lost the focus after one letter, so a new instance could not be named. Typing checked in all five
   layouts. The audit log search had the same fault by code; fixed and tested, not seen (the synthetic folder had no
   audit entries).
2. Esc with a menu open over a dialog closed the dialog and left the menu on screen.
3. Light theme: "Continue playing" was unreadable on the hero picture.
4. At 900x600 the Instances view toggle was cut off.

**Also checked:** Home in dark, light, AMOLED, glass dark, glass light and high contrast (VortexMC layout); Home of all
five layouts in dark, the other four also in light; Home, Instances and Settings at 900x600, 1100x700 and 1860x1000; UI
scale 100, 125 and 130 % (130 is the app's maximum); display scale 150 % (`SLINT_SCALE_FACTOR`); New instance dialogs of
all five layouts; version menus over a dialog; search in Instances, Discover (live results), Settings and the command
palette; Tab focus ring on Instances.

**Seen, not changed:**

- Security & privacy: the "Your data" card is too short for the Diagnostics hint, which spills past its edge (renders
  the same without that night's changes).
- An Ely.by account with no skin copy shows an empty Skin preview (the web page did the same).
- The last line of the "What's new" tile on the VortexMC Home is cut mid-height, and long release notes end in "(Wind...".

**Not checked:** starting a game; a real Horizon build, install or server; Microsoft or Ely.by sign-in; installing from
Discover; file pickers and drag and drop; downloads in progress; tray and taskbar; Discord presence; updater; pages other
than those named in other themes, sizes and scales; whole keyboard-only use; screen reader; scrolling smoothness; a long
soak; Windows.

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

1. Push the branch and let CI run on Linux and Windows; mark passing rows `verified`; take the 15% sample.
2. Windows 11: fresh install, upgrade over 1.1.1 (installer and updater), scaling, tray, taskbar.
3. Upgrade test on a copy of a real data folder.
4. Customizability sweep in the real window.
5. Move assets out of `vortexmc/ui`, replace the Python oracle and fakes, then remove the tree in its own commit.
