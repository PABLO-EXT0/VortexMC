
## Orchestrator, 2026-11-21 14:20
- Owner saw a build running for ~4 h. Cause: two slots ran 3 vx-ui rustc (~13 GB) with ~0.7 GB RAM free and ~21 GB swap in use, so every compile thrashed. Went back to ONE cargo slot in `/tmp/claude-1000/cb.sh` (still no memory cap, still unlimited otherwise): one 10 GB compile at full speed beats three in swap.

## Orchestrator, 2026-11-21 15:20
- Owner said new builds must slow down because the VM starts in 10 min. `cb.sh`: 8 jobs, one slot, a new cargo starts only when 10 GB RAM is available (waits otherwise). Builds already running are left alone. Reverts the "unlimited" setting until the owner says otherwise.

## Orchestrator, 2026-11-21 15:50
- Owner starting the VM: `cb.sh` tightened to 4 jobs, a new cargo starts only with 12 GB RAM available. Running builds untouched. Sessions told (queued) to batch edits and build once per pass.

## Orchestrator, 2026-11-21 16:05
- VM is open (about 7 GB free). `cb.sh`: new cargo starts with 6 GB available and runs under MemoryHigh=7G, 4 jobs, one slot. Expect slower vx-ui compiles (an earlier 5 GB cap took hours, 7 GB should be milder; revisit if a build exceeds ~40 min).

## Orchestrator, 2026-11-21 19:15
- Owner asked me to run the build queue. `cb.sh` is now a broker: strict FIFO tickets in `/tmp/claude-1000/queue`, one build at a time (4 jobs, 6 GB free to start, MemoryHigh 7G), duplicate (same worktree + same args) refused with exit 3, and build/check/clippy/test skipped as "NOT NEEDED" when no .rs/.slint/.toml/Cargo.lock changed since the last successful identical run (stamps in `/tmp/claude-1000/stamp`, `CB_FORCE=1` overrides). `qstat.sh` shows the queue. Old waiters started under the previous script are left to run (a repeat is a cargo no-op). Backup: `cb.sh.bak`. All four working sessions informed.

## Orchestrator, 2026-11-21 20:40
- Owner: sessions rebuilt for single tweaks (e.g. X4 moved one icon). Broker now refuses the same build/check/clippy/test command for a worktree within 45 min of its last success ("TOO SOON", exit 4; `CB_FORCE=1` after asking the orchestrator). Sessions told: batch every remaining difference into one build; if 1-2 tiny tweaks remain, log them as residual and merge. Backup `cb.sh.bak2`. Already-queued builds left in place.

## Orchestrator, 2026-11-22 00:30
- Owner: VM is off, take over. `cb.sh` back to full speed: 24 jobs, no MemoryHigh cap, up to 2 builds at once (first starts with 10 GB available, second with 11 GB; the box has 23 GB total so the second only runs when memory really allows). Broker rules stay: FIFO, duplicate refusal, NOT NEEDED, 45 min TOO SOON. Backup `cb.sh.bak3`. Builds already running keep their old limits. XMCL X4 merged as 268d909.

## Orchestrator, 2026-11-22 01:00
- X4 reported the shared tree had `claude/youthful-franklin-37930f` checked out (switched at 00:55, by an unknown session; the tree held only 4 untracked old shots, no conflicts). Re-checked out `claude/vortexmc-native-ui-port-840932` at 268d909 (X4 merge). Risk: any session that merged between 00:55 and now may have committed onto the wrong branch; checking below.

## Orchestrator, 2026-11-22 05:50
- All of P7 (bf76006), R2 (d748272), C5 (65e5fd2), R2b real-window sweep (d40e11d) merged; queue empty. P7 reported its post-merge `cargo test -p vx-ui` was OOM-killed twice (VM was on), so I am running the head verification myself: `cargo test --profile fastrel -p vx-ui` and `cargo build --release -p vx-shell` (for `uiram`), logs in /tmp/claude-1000/head-test.log and head-release.log.
- Planned next sessions (could not start them from this turn, needs a normal turn): R2c (HiDPI 150%, keyboard-only, long lists, Prism Home chips, mod-name truncation, XMCL settings scroll, Crit double modal) and C6 (Crit Import page, Capes/My-skins states, P7/C5 larger residuals).

## Orchestrator, 2026-11-22 09:55
- B1's fastrel build was killed by systemd-oomd (exit 137) with two builds running at once on a 23 GB box. `cb.sh` back to ONE build at a time (rank <= 1, one slot; still 24 jobs, no cap). Backup `cb.sh.bak4`. Sessions told to resubmit after an exit 137; a failed build leaves no stamp so TOO SOON does not apply.

## Orchestrator, 2026-11-22 10:45
- Owner left the machine to me. Queue showed 8 waiting and no compile because c6's `xtask uishot` (it only runs the app) held the single build slot. `cb.sh`: `xtask` and `run` commands now use their own slot 2 (start when 8 GB is available, no FIFO), builds keep slot 1 (FIFO, one at a time, 24 jobs, no cap). Parallel compiles stay off: two vx-ui builds on 23 GB RAM caused systemd-oomd kills (B1, ram-fix). Backup `cb.sh.bak5`.

## Orchestrator, 2026-11-22 11:30
- Owner order: kill the whole build queue and stop building for UI work, use a live preview. Done: queue and all cargo/rustc killed; `cb.sh` refuses build/test/clippy/check/xtask (exit 5) unless `CB_OWNER_OK=1` (orchestrator only; flag file /tmp/claude-1000/nobuild-hard, backup `cb.sh.bak6`). Installing `slint-viewer` 1.18.1 (software renderer) with `cargo install` (log /tmp/claude-1000/viewer-install.log). Started session `lp-live-preview` to build tools/preview.sh + docs/native-ui/LIVE_PREVIEW.md. All working sessions told to commit on their own branch, not merge, and send me READY; I merge them and run ONE integration build/test.
- Risk: preview cannot run Rust callbacks or live data; Rust-side changes (B5 server delete, B3 version install wiring, R3 cutover, ram-fix) are only verified by the integration build.
# Native UI: decisions taken without the user

Each entry: date, phase, what, options, choice, why. Written by the sessions that had to decide while the user was away.

## 2026-11-15, U3

**1. Glass textures are half resolution and made from the backdrop with the scrim already over it.**
Options: full-resolution blur; half; per-panel blur of the live frame. Chose half resolution (1100x800 window: 0.88 MB backdrop + 0.88 MB blurred, 1.76 MB total; 1400x900: 2.5 MB). Why: the blur is soft anyway, RSS is the point of the port, and a panel clips a slice of the one texture (`source-clip-*`). The panel tint, edges and sheen are drawn on top, so changing glass opacity only changes a colour, not a texture.

**2. The layout registry is data generated from the JS, not retyped.**
Options: hand-write the five entries in Rust; embed the JS; generate JSON. Chose `crates/vx-ui/data/layout_registry.json` plus `data/gen_layout_registry.mjs`; a unit test regenerates it with Node (when Node exists) and compares, so the two cannot drift while `vortexmc/ui` exists. Why: no feature loss by typing mistakes; at U10 the JSON becomes the source.

**3. Golden comparison method for the chrome.**
The goldens are webview screenshots of whole pages; U3 owns only the chrome. The test (`crates/vx-ui/tests/golden.rs`) renders the shell headless with the software renderer and compares, for each region the chrome owns (rail, top bar, status line), the most frequent colour (translucent glass: the mean colour) with the golden, tolerance 14/255 per channel (glass 40). Text, icons and page content are not compared (pages arrive in U4+). Why: pixel diffs of text would only measure font hinting; panel fills, geometry and theme colours are what a layout x theme matrix can prove. Measured numbers: `docs/native-ui/U3-NOTES.md`.

**4. Dev dependency `png` (already in Cargo.lock through Slint's image stack).** Needed to read the 64-colour golden PNGs and write the native renders. Test-only.

**5. Chrome geometry that differs from my first guess was taken from the goldens, not from the JS alone.** VortexMC and Crit: rail runs the full height, the bar sits beside it. Leather: one 48 px bar across the window above the rail. Prism: a 38 px toolbar across the top, news bar and status line (52 px) at the bottom. XMCL: 80 px rail full height, 30 px system bar beside it, bar and rail filled with `--bg`.

**6. Theme crossfade (theme.js `crossfade`, 220 ms) is a colour animation on the chrome instead of a View Transition.** Slint globals cannot animate, so the consuming components animate their `background` and text colours with `--dur-3` (0 under reduced motion). Page bodies built in later phases must animate their own colours the same way; this is in `U3-NOTES.md` for the next sessions.

**7. A layout switch is instant, only the compact rail slides.** The webview says "layout never animates"; `dur-rail` is 0 on a layout switch and `--dur-4` otherwise.

**8. Layout page bodies stay with the pages.** The ledger gives 62 `layout/*` rows, 107 `bridge_call` rows and 19 `dialog` rows to U3, but most are page modules of a layout (Prism browse/instance/saves/..., Crit accounts/addons/instances/skins/..., XMCL create/instance/tasks, Leather home/horizon). They draw page content, need the kit and the pages' backends, and would be wrong to write twice. They stay `todo` in U3 (not re-phased, not weakened); the owner of the page (U4 Home/Accounts/Skins, U5 Instances, U6 Discover/packs, U7 Settings) should build each layout's variant of its page and mark the rows. `cargo xtask uiledger check --upto U3` therefore still fails on these rows; the list is in `U3-NOTES.md`.

**9. The theme editor panel and the Theme Lab page body are U7's.** U3 ships the model (`theme_editor.rs`: modes, surfaces, guard, save, reset, names, token table) with tests; the panel is made from the kit's sliders, segmented controls and select, which U2 builds in parallel. Ledger rows `component/components/theme_editor*.js` and `page/themelab` stay `todo` with that note.

**10. Preset ids.** `save_preset` in Rust makes `u-<base36 seed>` (any id the Python rules accept: `^[a-z0-9][a-z0-9-]{0,39}$`). Imported files get their content-hash id from the backend's `import_preset` (frozen); the native UI calls it, it does not re-implement `add_record`.

**11. `Theme::apply` now runs the whole colour pipeline.** U1's `apply` set attributes and a few inline variables; U3 adds `apply_look` (colorcore `css_vars`: palette after tint, warmth, border strength, overrides, accent fill, backdrop tones, glass numbers, `data-surface`, `data-glass`). It also fixes two evaluator gaps found by the golden test: `color-mix(... calc(var(--glass-a1) * 100%) ...)` (glass fills resolved to nothing) and `html:is([data-layout=a], [data-layout=b])` selectors (the `--cr-*` and `--lc-*` tokens were never declared for a layout).

## 2026-11-15 U2 (widget kit)

- **Dates and relative time without ICU.** Options: add an ICU/`icu` crate (large), hand tables for en only, hand tables for all 40 locales.
  Chosen: English month names for `en*`, numeric d.m.y elsewhere, English "N min. ago". Why: no new dependency and no RAM for locale data; wrong only for
  non-English date wording. Revisit in U9/U10 if a locale review objects.
- **Sound output without an audio crate.** Options: `cpal`/`rodio` (new dependency, ALSA/CoreAudio link), system player command, no sound.
  Chosen: synthesize PCM, write a temp WAV and run the first available system player on a thread. Why: no dependency, zero cost until a cue plays.
- **`dom.js` row.** Options: `disputed` (needs a human) or `n/a`. Chosen: `n/a` with reason, since the hyperscript helper has no counterpart in a declarative UI.
- **Theme global split.** `Theme` moved to `ui/theme.slint` (re-exported from `shell.slint`) so kit and gallery can import it without a cycle; ~20 tokens added.
- **Radio is its own component** (Slint needs a constant accessible role), and `Check` is checkbox only.

## 2026-11-15, U6 (Discover, Modpacks, Packs, Trash, Import)

**1. Flows are the JS flows, line for line, over three seams.** Options: port each page as Slint callbacks calling the bridge directly; port with async/await-like futures; blocking flows on worker threads behind traits. Chose `pages::port` (`Api`, `Tasks`, `Ui`): a flow blocks its worker thread exactly where the JS awaited (a dialog, a task), the UI thread only draws. Why: the bridge already forbids calls on the UI thread, every flow (install plan, review gate, removal, restore, transfer) is then testable with a scripted backend (95 tests), and the same code runs in the window.

**2. One generic Slint host for the three pages, one `act(area, id, arg)` callback.** Options: a Slint component per page with its own callbacks (more Slint, every rule split across two languages); one data-driven host. Chose `ui/u6.slint` (`U6Host`, `U6Data`): cards, rows, tabs, notices, dialog blocks, option picker and a toast are plain models, windowed in Rust. Why: all decisions stay in tested Rust, `shell.slint` gains five lines (import, export, `u6-visible`, one `if`), the parallel U4/U5/U7 sessions have almost nothing to merge against.

**3. Look deviations are `disputed` rows, not hidden.** The goldens show page bodies per layout (Crit "Addons", Prism browse, ...: ledger `layout/*`, still `todo` by Decisions 8 of U3). U6 draws the Vortex-layout structure from the JS (search, kind tabs, target, filters, cards, chips, notices) but the Discover filters are option buttons that open a picker instead of the side column and `select` popovers, a result card has icon buttons (Versions, View online) instead of the "..." menu, and cards are a plain grid. `page/discover`, `page/packs`, `page/trash` are `disputed` for a human to accept; logic rows are `done` with tests.

**4. Project pictures: decoded off the UI thread at 96 px, 8 MB LRU.** Options: keep Slint `Image` per card (Slint keeps the full decoded bitmap), decode full size and let the renderer scale, decode at display size into our own cache. Chose `imgcache::ImageCache` (byte budget 8 MB, evicts oldest, failures cost nothing and are not retried, cleared on leaving the page); `Image::from_rgba8` is made per drawn card only. Pictures come from `vx_net::icon_cache` through one new `NativeHost.icons` closure (the same cache the webview's `/icon?u=` used); pack thumbnails (`pack_thumbnail` data URLs) are written to a temp file only to decode them (no image crate added; Slint's loader reads files), then deleted.

**5. `NativeHost.icons` and one `vx-shell/native.rs` line.** The only edit outside `vx-ui`: the host passes the icon cache's `get` as a closure. No backend behaviour change.

**6. The unsafe-archive gate is checked three times.** `ReviewForm::confirm` (answers nothing until every box is ticked), the dialog forms (`ReviewDialog`, the wizard's Import button stay asleep), and `modpacks::gate_open` (the options are checked again before `install_modpack` is called). Typed deletion of a world and the transfer's "Transfer anyway" use the same layering (`confirm_typed` compares the typed text itself; `Transfer::begin_run` re-checks `ready()`).

**7. `discover/horizon.js` and its three bridge calls are not U6.** Horizon Discover has its own source, the native-mod trust view and consent (Opus, U8). `Discover::mount` returns `Mount::Horizon` and the host navigates to the instance page; the four rows are `disputed` ("re-phase to U8").

**8. Eight "shortcut" rows are not shortcuts.** The generator matched error/problem code literals (`manual_download`, `skipped`, `offline`, `network`, `world_conflict`, ...) as key names; they are `n/a` with that reason. The three real ones (Alt+Up/Down reorder, Enter in the preset name, Enter in the typed confirmation) are done.

**9. Dates use UTC offset 0.** `time_ago`/`format_when` take an offset; the window passes 0 until the shell exposes the local one (U2 decision on dates still applies). Wrong only by hours in "Today, 14:05" style strings.
## 2026-11-15 U5 (Instances and Instance page)

- **Pictures that the webview got over HTTP.** Options: start the UI server in native mode; add a native client for the backend's
  picture endpoints; read the files. Chosen: read them. Mod icons through `vx_content::mods::icons::jar_icon` (the backend's own
  reader), screenshots from `instances/<id>/minecraft/screenshots/<name>`, decoded to 64 px / 480 px on two worker threads into
  bounded LRUs. Why: the native window has no server (that is the point of the port), the backend stays unchanged, and the reader that
  looks inside untrusted jars stays the one already hardened. New dependencies in `vx-ui`: `vx-content` (a workspace crate),
  `image` (png, jpeg, gif, webp: already in the lock through Slint, adds jpeg encode for the thumbnail copy), `base64` (in the lock),
  `libc` on Unix (zone offset; `time` could not read it in a multi-threaded process).
- **One generic row list, form list and form dialog in Slint instead of a screen per tab.** Options: hand-draw each of the 33 modules;
  three generic components fed by the headless models. Chosen: generic. Why: the models already decide every string and rule, and
  eight tabs of near-identical sheets would have been 5x the Slint with 5x the drift. Cost: menus open as a button list in the dialog
  layer, not as a popover next to the button (placement is the kit's `float`, to be wired in U9).
- **Pieces of other phases the instance page needs were written inside U5, not waited for**: severity words, fix and undo, safe-mode
  confirmation (health.js, safemode.js: U7), instance/world removal wording (removal.js: U6), the risk dialog (risk.js: U8), the
  launch-steps/clock/failure model of the overview's "now" panel (home/status_panel.js: U4). Same wording and call order as the JS;
  their ledger rows stay with their phases for them to mark or reuse.
- **`lazy.js` is `n/a`**: it only splits JavaScript chunks.
- **Import menu is a hook** (`pages_u5::IMPORT`) because the wizard, zip and modpack-file flows are U6's; until it is set the menu
  names the entries and nothing opens. Chosen over routing to a page that does not exist.
- **Rows left `todo`** (nine, listed in U5-NOTES.md) rather than marked `done` with a stub: transfer sheet and version dialog are U6's
  screens, wallpaper/import-look need the native file dialog, viewer zoom/pan/copy/wallpaper are not built.
- **The tab is not written into the URL** on a tab change: the router has no `replace`, and a navigation would rebuild the page.

## 2026-11-15 U5 follow-up: the nine `todo` rows are `disputed`

The nine rows named in U5-NOTES.md depend on things no phase has built (U6's Transfer sheet and versions dialog, the native file
dialog, a clipboard) and U6 has not merged. Options: stub them and mark `done`; leave `todo`; mark `disputed` with the reason.
Chosen: `disputed`, each note names the missing piece. A human decides whether U6/U9 close them or the features change.
## 2026-11-15, U4 (Home, Accounts, Skins, Onboarding)

- **PNG and base64 in `vx-ui`.** Options: let the toolkit decode skins (needs its image feature and no pixel access), a new `image` crate, `png` (already in the lockfile for the golden test). Chose `png` as a normal dependency plus `base64` (also already in the lockfile). Why: the rasteriser and the face/flat figure need the pixels, and the backend sends skins as base64 PNG; nothing new is compiled.
- **The 3D skin viewer is the JS CPU rasteriser ported, not a new engine.** `soft_raster.js` is already a software rasteriser into a canvas, so the native port is the same maths into an RGBA buffer shown as a Slint image (ADR 0001: no GPU context). The CSS-3D box model (`skinviewer.js`) is the webview's fallback and the model pool (`model_pool.js`) exists to share GL contexts; both are `n/a`. Reduced motion draws one still frame instead of the CSS fallback. Alternative considered: wgpu (100+ MB per the ADR spike).
- **Page outlet and dialogs live in `pages_u4.slint`, not in a shell-wide host.** Options: build the shell's dialog/toast/menu hosts now (touches U1/U2 files and would collide with U5-U7 working in parallel), or keep U4 self-contained. Chose self-contained: one `U4` global, one `PagesU4` outlet, dialogs over the content area. Cost: dialogs do not cover the title bar and rail; toasts are queued in `Core::toasts` but not drawn. A shell-wide host should replace the layer later; the controller calls (`toast`, `open_confirm`) are the only places to change.
- **Skin file picking uses `VORTEXMC_SKIN_FILE` until the file dialog (`rfd`) is added.** Options: add `rfd` now (new dependency, portal backend, not decided in a phase prompt), leave Choose PNG dead. Chose an environment variable so the whole apply path is testable and the button works for testing; the dependency choice stays with the phase that adds dialogs. The file checks and their copy are the final ones.
- **Copy code shows the hint, not the clipboard.** `login.js` falls back to the toast "select the code and copy it" when the clipboard is unavailable; the native build has no clipboard crate yet, so it always takes the fallback path. The code is selectable text in the dialog.
- **`rust_path` of a U4 row is the logic module; the window files are named in the row's notes.** The checker wants one existing path per row.
- **Layout arrangements of Home other than Vortex are not drawn.** `compose()` is data-driven and tested for all five layouts, but one Slint arrangement exists. Why: each arrangement is a page-sized component and the golden shows only Vortex for Home in most themes; the rows stay `todo` (list in U4-NOTES.md) rather than being weakened.
- **Sound cues of the hero go through the existing `Sfx` global** (the engine of U2 decides by `ui.sound`, volume and Lite), so no second sound path exists.
## U7 (Settings, Design, Security, Perf, Updates, data folder) - 2026-11-15

- **One sheet model for every U7 page** (`u7::Fld`, drawn with U5's `FormList` in `ui/settings.slint`) instead of a hand-drawn
  screen per subpage. Options: draw each of 11 settings subpages, Security, 14 gallery tabs and Theme Lab by hand; one generic
  sheet fed by headless builders. Chosen: the sheet. Why: the builders hold every string, enable rule, config key and call (all
  tested without a window); the same widgets as the instance settings keep behaviour and look consistent. `FormList` became
  exported, `IField` gained `swatch`/`flags`/`icons`, and one new row kind (`actions`: a title, a sub line and small buttons) draws
  preset rows, tab rows, Java rows, usage rows and audit rows.
- **No native file dialog and no drop zones yet**: background, skin, cape, flat picture, preset and theme import are a path box
  (type or paste a path, Enter). Options: add a file-dialog crate (`rfd`, pulls GTK/portal on Linux) for one box each; the path box.
  Chosen: path box, same checks after reading (size, PNG only, skin 64x64/64x32, cape 64x32, flat up to 2048, background up to
  10 MB; contrast guard before importing a theme or preset). Why: no new dependency, the checks and messages are the JS ones; the
  dialog and drag-and-drop belong with U9's input pass.
- **Theme editor is a dialog, not a side panel.** The JS panel sat beside the live page so every change showed on it. The native
  dialog covers part of the window but every change still repaints the whole window (`repaint`), closing without saving puts the look
  back (the dialog's `on_close` hook, shared with Escape), Save / Save as new / Reset behave as in `theme_editor.rs`. Marked `done`
  with this note, not `disputed`: behaviour is identical, only the placement differs.
- **Sliders save on release, not while dragging.** The JS previewed a drag (`preview()`) and saved on release. The Slint slider
  reports the committed value only, so the window changes on release. Behaviour (stored value, persistence) is identical.
- **Design gallery = sheets, not a pixel gallery.** The widget pixel gallery already exists as U2's `gallery.slint`. The `#/design`
  page keeps its 14 tabs, the theme and surface preview (not saved, undone on leave) and the same block titles and notes; tokens
  are read live with real contrast numbers, the dialog and toast samples open real dialogs and toasts. The 19 `pages/design/*` rows
  are `done` with this note.
- **`store.select` rows**: the ledger regex counted `java.js:30` and `sections.js:45` as `select` controls; they are
  `store.select(...)` subscriptions (reload the Java list when an install finishes, redraw live sections on a look change). Both are
  implemented (`java_installs_done`, `look_key`) and tested; the rows say so.
- **Run setup again** calls `restart_onboarding` and opens U4's wizard with its answer (`ui_u4::onboarding`), as the JS did.
- **Rows left `disputed`** (four): drag-to-reorder of presets and tab rows (the Move up / Move down buttons do it), Alt+Up/Down on a
  preset row, and hover-preview of a preset or theme (the sheet has no per-row hover or key events yet; U9).
- **The OS "reduce motion" setting is not read** (treated as off): the JS read `prefers-reduced-motion`; there is no portable read
  here, and the app's own switch still works.
- **Crit's regrouped settings pages** (`groups` / `alias` arguments of `settings.js mount`) are not ported: every layout uses the
  default grouping.

## 2026-11-16, U8

**12. The Horizon instance's Mods tab and channel card are the page `#/horizon?instance=ID`.** Options: build them inside the U5
instance page (its `IData` is built around mods/worlds rows and has no cards for a build panel or a trust gate); a new route; the
existing `horizon` route with a query. Chose the existing route with `?instance=`, opened from the instance page's Mods tab, on the
U6 page machinery (rows with badges, toggles and buttons, notices, dialogs). Why: no new route (the route table is a ledger
count), no change to U5's Slint, and the flows are the same either way. The player reaches it from the same tab as before.

**13. The trust dialog's failure message is a toast.** The JS wrote the backend's refusal on the dialog's button and left the dialog
open. The native dialog answers once and closes; the refusal appears as an error toast and no token exists, so nothing builds.

**14. Sign-in for Horizon's gate goes to the Accounts page.** `gateNotice` opened the sign-in dialog directly; that dialog belongs
to U4's login flow and is not reachable from the U6 page host. The gate row is `disputed` for the player to decide (a one-line
change once the host can open the dialog).

**15. Copy command (build prerequisites) shows the command in a message.** The native window has no clipboard call without a new
dependency; the text can be selected from the message and typed. `horizon_prepare.js` is `disputed` for this.

## 2026-11-16, U10

**16. Two small fixes in the process owner (`crates/vx-shell`) so the native window does not crash.** Bridge calls in the native window
arrive on plain threads, so handlers that fetch (release notes, registries) panicked with "there is no reactor running"; each call now
enters the tokio runtime (`native.rs`). `App::housekeeping` spawned its thread outside the runtime and panicked the same way in both
shells; it now joins the caller's runtime when there is one (`app.rs`, three lines) and the native window calls it inside the runtime.
Options: leave both (the Home changelog and the interrupted-download resume would not work), or fix. Chose to fix: the bug is a
missing runtime context, not a behaviour change, and no backend test depends on it. Checked: a native run has no panic left (debug build).

**17. The cutover is not done (the cutover checklist, since removed, said NOT READY).** The ledger gate has 231 `todo` rows (the layouts' page bodies), 29 rows
need the owner's decision, and the Slint licence is open. Nothing was removed and the default was not flipped.

**18. `vx-shell` builds without the webview.** `main.rs` keeps the context, the native path and the dev bridge; the tao/wry window moved to
`webview.rs` behind the `gui` feature, and the binary no longer requires `gui`: `--no-default-features --features native` links no webview
library. The default features are unchanged, so the webview build is byte-for-byte the same program.

## 2026-11-15, bridge_call rows (layout pages, auto tint, title bar)

**19. Layout page calls are one tested module, `layout_calls.rs`.** Options: wait for each layout page body, or write the calls now.
Chose the module: every call the Prism/XMCL/Crit/Leather pages make (name, argument order, the mods-or-packs, one-or-many and
local-or-online-cape choices) with a test that compares each with its JS file. Calls the default pages already own are reused.
Page bodies that fire them stay with the `layout/*` rows. New file, so parallel sessions do not conflict.

**20. Auto tint is live.** `Core` now keeps a session layer set (`auto-tint`), asks `get_account_skin` or `get_instance`, and the shell
repaints. The backdrop source is not wired yet (needs the decoded wallpaper's pixels from shell_layout).

**21. `window_resize` is `disputed` (obsolete):** the native window is resized by the OS, so the grips never send it.

## 2026-11-15, layout / shortcut / motion rows (clearing session)

**22. One page body per page, whatever the layout.** The JS layouts rearrange VortexMC's pages (Crit, Leather, XMCL) or replace them
with a different UI (Prism). The native UI draws the chrome of every layout from data (rail, bar, tab strip, status line, goldens) and
one body per page for all of them (Home already follows the registry through `pages/home.rs::compose`). Options: (a) write four more
sets of page bodies (about 5,000 lines of JS: Prism alone is a second launcher UI), each a Slint file kept in memory and unverifiable
without the user's eyes; (b) keep one body and port every *behaviour* that is data or logic. Chose (b): RAM and risk. Page-arrangement
rows are `disputed` with that reason, not `done`; the logic is in `layout_pages` (keys, Crit current/rail/history/modal/settings
tables, Leather dock and Horizon rows, XMCL tabs and Create Game, Prism groups and window placement) with tests, ready for a body.

**23. What the layouts now draw.** Crit's rail lists the instances (at most 8, the current ringed, a click makes it Home's current
instance), Skins opens for the active profile, the bar of Crit and Leather shows the account chip (click opens Accounts; the menu of the
JS chip is not drawn), Crit's bar has back/forward arrows, and Crit/Leather name Discover "Addons" and Skin "Skins" in the bar. Crit's
Servers item opens Horizon (its Servers page is Horizon's dedicated-server card; VortexMC has no other server backend).

**24. Motion.** The page ghost (a window-sized copy of the old page kept during the exit) and pointer tilt/magnet (perspective has no
Slint equivalent; a 60 Hz timer per hover) are `disputed` for RAM and cost; the glass sheen is kept.

## 2026-11-16, owner rule and clearing the todo/disputed rows

**Owner approval.** The owner approved every `disputed` row and every entry in this file with one rule: *choose whatever is best for low RAM
while keeping the customisation features (themes, layouts, presets, glass, fonts, per-instance looks).* Entries 1-18 above stand. Where a
disputed row lost no customisation feature the deviation is accepted; where one would, it was implemented cheaply (see DISPUTED.md).

**19. Slint licence: the Royalty-free Desktop, Mobile and Web Applications License 2.0 (option a of the licence section of the cutover checklist, since removed).**
Options: (a) Royalty-free 2.0; (b) commercial licence; (c) relicense VortexMC as GPL-3.0. Chose (a). Why: the licence text shipped with
the crate (`i-slint-core-1.18.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`) grants a royalty-free right to distribute Slint inside a
desktop, mobile or web application with no registration and no fee; its only conditions are attribution (2: either the `AboutSlint` widget
in an About screen, or the badge on a public web page where binaries are offered), no standalone redistribution of Slint, no embedded
systems, no exposing Slint's own API from the application, and keeping Slint's notices. VortexMC is a desktop launcher, and kept its MIT
licence (changed to all rights reserved on 2026-11-28, see `LICENSE`; the Slint choice stands): (c) would force every contributor and every Python-era file to GPL for no gain, (b) costs money for no extra right. The MIT
sources are unchanged; whoever builds the native binary uses Slint under its own terms. Done: the `AboutSlint` widget under the Settings >
About sheet (`ui/settings.slint`), the "Made with Slint" badge and a licence paragraph in the README (the page binaries are downloaded
from), and `THIRD_PARTY_LICENSES/rust` regenerated by `cargo xtask licenses` so Slint's crates and the licence texts are listed.
Both attribution routes are used (the licence needs only one). Condition to remember: VortexMC must never re-export Slint's API to
plug-ins.

**20. Disputed rows: accepted or built by the owner's rule.** `DISPUTED.md` lists each row with its settlement. Built (a customisation feature
would have been lost, cheap to keep): the Home figure follows the skin source settings (custom skin, cape, slim, flat cutout) and the
"track cursor outside the window" setting (a 30 Hz timer that exists only while the setting is on and the cursor is outside the window; a
250 ms watch inside it); the figure stops painting while the window is hidden or minimised; an instance look's wallpaper and look-file import
use a path box (no file-dialog crate: `rfd` links GTK or a portal for one button); a screenshot can be set as the wallpaper. Accepted: glass as
one pre-blurred texture, no Web Animations driver, one Home arrangement for all layouts, drag-to-reorder replaced by buttons, no hover repaint of
the whole window, Discover/Packs/Trash drawn from generic widgets, no clipboard (Copy image, Copy command), no viewer zoom/pan, the Horizon
gate opening the Accounts page, no OS file drop, and the mod Change-version and world Copy/Move-to dialogs (not customisation features) are not
drawn yet: their calls and models are built and tested, the dialogs remain future work. Chose this over `rfd`/`arboard`/GPU zoom because each
costs shared libraries or tens of MB for one control.
**21. Layout dialogs and chrome pieces are headless models.** `layout_dialogs.rs` (19 Prism/Crit/XMCL dialogs) and `chrome_parts.rs`
(skyline, title bar grips, crumb, rail slide, nav tips, look chip, alive switch, rail redraw rule) hold the rules and the exact backend calls; the
layout sessions draw them with the kit. Python Playwright `test/*` rows for layouts are N/A (they test the webview DOM) and point to the native tests.

## 2026-11-16, layouts restored cheaply (supersedes the page-body part of 22 and the layout part of 20)

**25. Layout customisation is back, as data plus three small shared widgets.** The owner does not accept losing the layouts' page
styling, so 22's "one body, no styling" is reversed where it is cheap. (a) `Skin` global (ui/theme.slint, filled by src/skin.rs from the
stylesheets' own `--cr-*`, `--pl-*`, `--xm-*` measures): page padding, 980 px column (Leather centres it), card and button radii,
hairline colour. Shared panels, cards, buttons and page paddings read it, so every layout's bodies take its measures with one batch of
property writes. (b) Prism: `PrismTiles` (grouped tile view with the ported grid_step / tile_key / chord / TypeAhead tables, saved
groups, Change Group dialog) replaces the card grid, and `SideTabs` replaces the instance tab strip (keys::tab_list); both are `if
Skin.prism`, so no other layout allocates them. (c) Crit and Leather: Settings and Accounts open in a framed modal (Skin.modal,
Behind), and Settings is grouped by CRIT_SETTINGS. Not done, left `disputed` with reasons: Prism's New Instance table, resource
browser, list widget, toolbar and dialog windows; Crit's instance-feature modals and Add-ons modal; Leather's dock; XMCL Create
Game; the console's find-next; Ctrl+Shift+P (the palette is not hosted in the window yet). The page behind a modal is dimmed, not
drawn (a second page body would stay alive). Rows whose body is the shared page in the layout's skin are `done` with that said.

Idle Home RSS after 23 (native-only release, thin LTO, `cargo xtask uiram`): 65 MB against 64 to 65.7 MB before; budget 120 MB. The
new widgets are `if` blocks keyed on `Skin.prism`, so only the `Skin` and `Bodies` globals (a few dozen scalars) exist in other layouts.

## 2026-11-16, the remaining layout rows

**26. The 21 rows left `disputed` by 25 are implemented, cheaply.** Command palette and the global key table (`kit::shortcuts::resolve`)
are hosted in the window (`pages_u5/palette.rs`: a root `capture-key-pressed`, the palette exists only while open; Ctrl+Shift+P in Prism, where
Ctrl+K stays Kill). Prism: toolbar / menu bar / news bar from `prism_bars.rs` (menus open as lists), host windows (`modal_spec` "host":
title strip and Close, no dimming), a virtualized `SelList` for the New Instance versions (only the rows in view exist), the Mods list's
cursor, ranges and menu key, the console's find-next, Up/Down/Enter on Discover results, square dialog frames. Crit and Leather: the instance
route is a wide framed modal. Leather: `LeatherDock` replaces the hero card (not built), and Horizon ends with a row per Horizon instance.
XMCL: Create Game (title, two import buttons). Known limits, kept in the ledger notes: the page behind a modal is dimmed, not drawn (RAM);
no remembered window size or dragging for Prism windows; the "?" shortcut does not fire from the keyboard (Slint has no "focused item is a text input" query, so plain keys are
left to the focused control); Keyboard shortcuts opens from the palette. Ctrl+Z undoes the last delete even in a text field, but only
while an Undo toast exists.
Idle Home RSS after 26: 67 MB (budget 120).

## 2026-11-17, R1-A (shell chrome and Home)

**1. "Every button needs two clicks": not reproduced, no code change.** Real `vortexmc --native` on Hyprland (Wayland and XWayland), real uinput pointer on a headless Hyprland output (the owner's screens untouched): single clicks act on the first press with a warm-up move, no pre-move, 8 ms to 350 ms hold, a 300-event motion flood, entering from outside, unfocused window, Home and Discover pages. Only failures: a click with no pointer motion into a window just mapped under a static cursor (the compositor has not sent `enter`), and (earlier note) the first click after a bar layer-shell popup grab. Both are compositor-side. Slint's winit adapter flushes the coalesced move before every press. Open: the owner's gaming mouse and touchpad were not replayed; if it persists, capture `RUST_LOG=winit=debug` from the owner's session.

**2. Default look's top bar tools are native now**: search (opens the palette), account chip (one line), bell and downloads (text dialogs from the store's notifications and tasks, not popovers), plus rail foot (version, collapse toggle) and the active slit. No line under the bar at rest. Preset chip (theme swatch menu) and the wide search pill are not done.

**3. The rail goes compact at a window width of 1000 px or less** (shell.css media query), done in `paint_chrome_sized`, not in the stored config.

**4. Home**: hero text left aligned (webview `.scene-head`), first-run shows New instance and Import modpack only (the Discover button was a native addition; Discover is in the rail), hero height scales with the window (`Skin.win-h`), page column capped at 1100 and centred, changelog and stats stack when the main column is under 560 px, stats are 2 x 2 tiles, the side column drops under the hero below 860 px page width, "Right now" is hidden while nothing runs (home.css).

**5. Not done in R1-A**: toasts, dialog host, splash, palette visuals were not compared; backdrop glow (webview mock uses an Ember preset, the headless native uses its own config, so colours differ in the side-by-side); ledger rows left unverified (no real-window shot of each).
## R1-B Discover
- Modpacks "skeletons forever": the 260 ms skeleton timer (`show_skeleton`) fired after a fast answer had already been applied and reset the body to Loading (token unchanged). Fix: `Discover.pending`; the timer acts only while the search is unanswered. Snapshots of the controller are now posted while it is locked so two threads cannot reorder them. Test: `late_skeleton_timer_does_not_undo_the_answer`. A bad icon already ends as `Entry::Failed` and never blocks a list.
- Layout follows discover.js: search (44 px) -> tabs -> context row (target tile | Filters toggle | Sort) -> chips -> notices -> count -> grid. Page width >= 880 px puts the filters in a 240 px column beside the results (the web container query); narrower, the Filters button opens a bordered wrapped panel.
- Filters stay buttons that open the anchored option popup (web uses labelled selects): deviation, same choices.
- Cards: 142 px high, 336 px min width, name/meta left and Install + "..." at the top right, 2-line summary, source badge and age on the last line. "..." opens the popup with Versions / View online (web `menuButton`) instead of two icon buttons.
- Loading is a grid of 8 skeleton cards (131 px) like `.sk-content`; old results dim while a fast search runs.
- Kit `Field`: placeholder and floating label had no x, so Slint centred them; now x: 0.
- Ledger rows not changed (no row marked verified).

## Click-twice root cause (XWayland), fixed

On XWayland (the app ran there when `WAYLAND_DISPLAY` is not in its environment) the X server delivers the button press **before** the motion that moved the pointer, and drops the first press after the pointer enters (only the release arrives). Captured with real uinput clicks on Hyprland: `MouseInput Pressed` then `CursorMoved`, so Slint hit-tested the press at the previous position (first click on a new target acts on the old one, second click at the same spot works). Native Wayland orders its events and is unaffected. Fix in `crates/vx-ui/src/shell.rs` (`PressFix`, installed in the winit event hook, X11 only): hold the press until the next motion or 15 ms, replay it at the new position; a release with no press gets its press made up. Verified: one real click each on rail items acts on the first press. Unit tests: `press_fix_tests`.
## R1-C Instances list and Instance page
- Shots: `cargo xtask uishot instance-all|instances` (seeded home: the webview mock's `seed=many` shelf, 3 worlds, 7 screenshots, a 300-mod `big-*` instance). Checked at 1100x760, 1600x900, 900x600 against the webview; theme colours differ (harness config vs mock Ember preset), geometry matches.
- Page column capped at 1100 px and centred (both pages); panel container rules ported: split at 820 px (side column 312), worlds split at 960, mod rows wrap marks under the name at <= 600 px (rows 64 or 104 px, variable-height virtual list), five stat tiles 5 / 3+2 / 2+2+1.
- Plate: skyline (kit-free `Skyline` from `chrome_parts::skyline_shape`), name, state chip, "..." + Play; crumb "Instances > name" in the top bar for routes with a parent. Cards: skyline strip, grid 288 px min / 16 gap, list view 72 px rows.
- "..." menus, card context menu and selects are one anchored popup (`IData.anchor` + `pmenu-*`, `Ctl::popup_menu`), used wherever a press has set an anchor; without an anchor the old dialog list remains. Sort (Instances, Screenshots) and Console level are selects like the webview.
- Settings/Appearance are cards of sheet rows (label 2fr, control 3fr, hairlines); preset and font are selects. Window size is one row (two fields, "px by px"), not steppers; Import theme is still a path field (no file dialog yet).
- Not done / deviations: row actions are always visible (webview shows them on hover); screenshot ticks are always visible; the Health/Appearance tabs' dev data is the seeded fake jars, so the findings differ from the mock. Instance cards are not virtualised (200 cards cost RAM, see u5_pages test). Injected `VORTEXMC_UI_CLICKS` presses do not trigger page buttons in this headless setup (rail works): new dev hook `VORTEXMC_UI_ACT="scope,key,action,x,y,w,h"` presses a control as the page would.
- Build note: opt-level 1 `vx-ui` blows the 11 GB cap (OOM, exit 143); use `--config profile.dev.package.vx-ui.opt-level=0` and `-j 1` for tests.
- Ledger rows not marked verified.

## R1-E Accounts, Skins, Settings, Appearance, Security
- Shots: `cargo xtask uishot accounts|skin|security|settings-<section>|settings-all [--size WxH]`; the harness home now seeds the mock player (Steve_Mock), `version: 7` and the default accent, so both builds show the same account, Ember look and active preset. Checked at 1100x760, 1600x900, 900x600; tall sections at 1100x2000.
- Settings rows are `CardList` (instances.slint): one card per `head`, rows as settings.css `.setting` (label 1fr, control column 22rem / 16rem under a 1000 px window, hairline between rows, 12 px gaps); nav 168 px, main column 48rem, whole page capped at 1100 px. New row kinds: `themes` (theme cards with mini windows), `cards` (App layout choice cards), `buttons` (neighbouring buttons share a row), `kv` (About facts), `prot` (Security protections with badge), compact `actions` (tab list with icon buttons); preset rows show the look thumb; `select` is a closed dropdown like the JS `select` (the old radio list stays only in the Design gallery).
- Accounts: 72 px plate, 2-column MS/Ely.by cards when the page is >= 760 px (others list + 336 px column when there are other players), narrow plate wraps its buttons.
- Deviations kept: no file dialog yet, so Import preset/theme and Background are path fields (the webview has a Choose image drop zone); Storage keeps its simpler Setup/Disk usage rows (no usage bars, data-folder tile); Security is one column (web: protections beside privacy and data); the Tint hue and strength sliders are two rows (web: one row); body text line height is Slint's (about 17 px against 21 px in the web), so multi-line cards are a little shorter.
- R1-E part 2: `cargo xtask uishot onboarding-<step>|onboarding-all` (web `?firstrun=1&step=`, native config `onboarding.state=running`). Wizard is 720 px, sized to its content, theme cards with mini windows, accent circles with hex. Storage: data-folder tile, disk usage rows with icon, size and share bar, plural-correct details. Security: verdict on top, Protections beside Privacy + Your data (336 px), audit log below. Design gallery colour tokens are tiles (four to a row), Theme Lab tokens are rows with a colour chip; the tab strip scrolls instead of widening the page. Closing Settings, Security, Design or Theme Lab clears every row, card, swatch and nav model (SData) so nothing is held.
- Deviations kept: the wizard dialog is centred over the page area, not the whole window, and its scrim dims without blurring; Design gallery's type specimens and the other tabs were not compared one by one; Theme Lab shows the look select above the Save button (web puts them on one line); Measure again sits under the Disk usage intro, not in the card header.
- Not done in R1-E: ledger rows not marked verified; RAM not measured.

## R1-D Horizon
- The Horizon pages draw as **cards**: `RowSpec.card` (1 head, 2 rest) groups rows, `U6CardRowView` paints border/fill per row so the window can cut a card anywhere. Card rows get content-based heights (`RowSpec::height_at`, text lines estimated at 0.56 em per glyph, buttons wrapped by `u6view::wrap`); plain list rows (Packs, Trash) keep the fixed 76 px.
- Root cause of the broken page: every build-log line was a 76 px list row, and all rows had one fixed height whatever they held. The build log is now ONE row: a monospace, selectable (Ctrl+C), scrolling 280 px box pinned to the newest line (`.native-log`), last 2000 lines. Text selection in a log box survives page scrolls: `apply_with` leaves the row models alone when a scroll lands on the same window.
- `.inst-split`: `RowSpec.col` 1/2 puts the side card (What Horizon supports) beside the builds from 820 px page width, 312 px wide; narrower it stacks. Horizon pages are a centred 1100 px column.
- The web's tab strip sits under the plate, so Runtime / Dedicated server tabs are a `tabs` row inside the page (`row.tab`); the page heading is gone on the runtime page (the web has none).
- Deviations: no clipboard (still no crate), so the log is copied by selecting and Ctrl+C, not a button; the log box is always open (web: collapsed `details` until a build runs); acts of card rows with two or more labelled buttons sit under the text; mods page has no web side-by-side yet (the mock instance page did not load in headless Chromium; states checked in `tests/u8.rs` dumps: failed, ready, building).
- Mods page shot: `cargo xtask uishot 'horizon?instance=seed-10'` (the seed shelf has the Native Horizon instance).
- Ledger rows left unverified.

## 2026-11-17, R1-A2: overflow sweep

1. **Home hero rows** (owner shot at 926 px): the Launch button and the instance picker are now flexible (preferred 220/240, shrink to 120/96, clipped, name elides, the "Horizon" badge never shrinks); quick chips shrink to 56 px and elide; the "Add an instance" chip elides. The hero subtitle wraps (`WrapText`) instead of eliding mid-word.
2. **Overflow rule**: no fixed-width child in a row inside a card; give it `preferred-width` + `min-width` + `max-width` + `horizontal-stretch`, `clip: true` on chips, and `overflow: elide` on its text. Enforced by the check below, not by convention.
3. **Check**: `cargo xtask uishot check [--quick]` runs a binary built with `SLINT_EMIT_DEBUG_INFO=1 cargo build -p vx-shell --bin vortexmc --features uicheck` on the headless weston at widths 900/1000/1100/1400/1920 (logical) x scales 1.0/1.25/1.5/2.0 (`SLINT_SCALE_FACTOR`), over every page, settings section and instance tab. After each page it walks every element (`i-slint-backend-testing` ElementHandle, dev feature only, not in release) and fails if one leaves the window or its enclosing `Card` sideways, or if the compositor clamped the window. Not covered: text clipped with no ellipsis inside a box that is itself in bounds, and vertical overflow (pages scroll).
4. **Style**: `border-width: 1phx` in shared files (Chrome draws a 1px CSS border as one device pixel at 1.5x; Slint rounded 1px up to 2); Btn pressed layer 0.14 as in tokens.css; focus ring 2px at offset 2px like the webview; stacked-translucent `Elev` shadow under dialogs and popovers (no blur in the software renderer).
5. **Not done**: card shadow-1 (cards are translucent, a layer under them would show through; the shadow is 1px at 0.3 alpha, nearly invisible on dark), Btn press scale 0.96, card hover lift. Layout files (`layouts.slint`, `bodies.slint`, `u6.slint`) keep `1px`.
## 2026-11-17, R1-F1 Prism bodies

**27. Prism page bodies (first slice).** Built as own files (`ui/layout_prism.slint`, `src/pages_u5/prism_main.rs`): the Instances window is the tile view with the
instance bar at its right (Launch, Kill, Edit, Change Group, Folder, Delete work; Export, Copy, Create Shortcut are drawn disabled, the arrows on Launch
and Export only repeat the row), the status line (selected instance / total playtime, search, bell, downloads), Home as a host window with title strip and
Close, Settings and Accounts hosted with their own Close at the bottom right, Edit Instance with Prism's page order (Minecraft Log, Mods, Worlds,
Screenshots, Settings, then VortexMC: Overview, Health, Appearance), its title strip and Launch / Kill / Close foot. Tiles and the bar draw the
instance skyline (`PSky`). Found while shooting: a Slint child with no x/y is centred in its parent, which put the strip and tile rows in the wrong place;
every new child sets x and y. **Not done** (`disputed`, no row marked verified): Prism's own Settings pages (General, Language, ...), the Edit Instance
pages Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance, list icons, the Launch/Export menus, the resource browser and New
Instance table at 1600x900 and 900x600 (shots taken only at 1100x760), Discover, Horizon and Accounts bodies. Native-only Home keeps the default page inside the window.

**28. `fastrel` profile.** `[profile.fastrel]` (release, no LTO, 16 codegen units, opt-level 2, incremental, no debug info) for iteration: `cb.sh build --profile fastrel -p vx-shell`,
binary `target/fastrel/vortexmc`, which `cargo xtask uishot` now uses by default (`--bin` still overrides). Measured on the shared build lock: clean fastrel build 15m20s of compile
(30 min wall with the queue) against 18m22s to 24m22s for fat-LTO `--release`; after touching one `.slint` file fastrel rebuilds in 7m36s (vx-ui's Slint compile dominates, so the
gain is smaller than for Rust-only edits). Run speed was not isolated (a whole `uishot instances`, including the web shot and xtask, took 271 s). `--release` stays for shipping and `uiram`.
`uiram` still defaults to target/release. Debug was not measured; the orchestrator says it is unusably slow for the software renderer.

**29. Prism Settings, second slice.** The page list of Settings takes Prism's look under `Skin.prism` (32 px square rows, 24 px icons, the current row filled with the highlight, 15 px bold page title); tile labels sit 9 px under the picture. Still not 1:1 and not
done: the reference's centred dialog with OK / Cancel / Help, and Prism's own General, Language, Minecraft, Java and Accounts pages (they need new U7 field models, not a restyle); Edit Instance's missing pages and list icons; Discover, Horizon,
Accounts and the New Instance dialog were not compared with their references. No platform limit applies to any of these.

## 2026-11-17, R1-F2 (XMCL page bodies)

**1. XMCL has its own Home, instance page, rail and system bar, in their own files.** `ui/layout_xmcl.slint` (global `XM`, `XmclRail`,
`XmclBar`, `XmclHome`), `ui/layout_xmcl_instance.slint` (`XmclInstance`), `src/layout_xmcl.rs` (rail instances, selection, labels, strip,
Task Manager cleared set). `shell.slint` picks them with `Skin.xmcl` (`if` blocks, so no other layout allocates them) and `layouts.slint`
swaps `Rail`/`Bar` for them. Home reuses the default cards (`HomeLog`, `HomeInstCard`, ...), which `pages_u4.slint` now exports after a
mechanical split of `HomeSide`/`HomeMain`; the instance page reuses the tab bodies (`instances.slint` exports them). Other XMCL pages
(Discover, Instances, Horizon, Accounts, Settings) are the shared bodies in XMCL's skin, as in the webview (the CSS only restyles them).
**2. Icons are the Lucide sprite, not Material Icons ligatures** (Slint's text path has no ligature substitution we rely on): same
positions, different glyph shapes (store = package, tasks = list-checks, share = upload). Accepted.
**3. Not drawn, for RAM or cost:** the instance banner carousel of screenshots, the Versions loader tiles and Server list card on the
General tab, the rail hover card (name + versions; accessible labels exist), the preset chip, the running-task count beside the Task
Manager button, Resource packs/Shader rows' counts (they link to Packs). Task Manager and Create Game are the generic dialog with
XMCL's title, status line, Clear Finished Tasks and both import buttons (in the footer), not the 32 px frosted shape with tabs.

## 2026-11-17, R1-F2 fidelity pass (XMCL vs docs/layouts/xmcl/reference)
Shots at 1573x902 with `UISHOT_LOOK=1` (the harness applies the layout's look: green #4caf50, neutral greys) against Home.png, InstancecTopMenu.png, InstanceSettings.png. Fixed: green look, system bar (Quick Action + key chip, tasks, Help, bell; 14 px), 260x64 white-on-green Launch pill with the gear circle inside, 22 px card titles, full-width settings cards, 40 px title lower on Overview / 22 px on the other tabs, name pill removed from the player card.
**Left different (reported):** News is the changelog card, not the picture carousel; no Feedback, window buttons, AI-agent or Multiplayer rail items; Lucide outline icons, not Material filled; no Halo background (Slint has no conic/blurred ring, a radial fill showed hard edges); no friends panel; content card is not pinned to the bottom-left and has no screenshot banner or Updates tab; Overview still shows VortexMC's tiles, health and details; rail instances are initials on dark circles, not pictures; no Global badges, loader tiles or launch-args preview on the settings cards; Task Manager and Create Game are the generic dialog (no kind chips, rings, Network tab, Author / Description / loader tiles / Java fields); Discover, Instances, Horizon, Accounts and Settings were not compared with ModpackMarket / Settingsmenu / Appearance / about references.

**30. Prism Edit Instance list icons.** The page list shows an icon per page (20 px, highlight colour; `Bodies.page-icon`), 150 px wide, and the "VortexMC" heading is dim and small. Compared at 1100x760 with the webview Prism: structure matches (title strip, list, foot with
Launch / Kill / Close). Left: pages Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance; the Accounts page (Prism's table with the Add Microsoft / Add Offline / Refresh / Remove column inside the Settings window) and
Prism's General, Language, Minecraft, Java pages; Discover, Horizon, the New Instance dialog and the dialog frame of Settings. The wrapper /tmp/claude-1000/cb.sh was missing on 2026-11-18 and was recreated from the text it had on 2026-11-17.

## 2026-11-18, R1-F2 pages pass
Rail, bar, instance header and content card now draw Material Icons glyphs (the bundled TTF, by code point, `MI` in `ui/layout_xmcl.slint`), so they are the reference's filled shapes. Settings is left-aligned and full width under XMCL (nav 196 px, 24 px title); dialogs are 800 px wide with a 32 px radius. Shots at 1573x902 against Home / InstancecTopMenu / InstanceSettings / Settingsmenu / ModpackMarket.
**Remaining differences (not 1:1):** Discover has VortexMC's tabs, filter buttons and result grid, not ModpackMarket's Trending carousel, Latest Minecraft Version row, source tiles or category cards (no backend data for the carousel); Settings has VortexMC's eleven sections with a search field and no card around the menu or "GLOBAL SETTING" overline, and its rows are not XMCL's (green icons, switches); Home News is the changelog card; Create Game and Task Manager are the generic dialog (no loader tiles, Author / Description, kind chips, rings, Network tab, header mark); no Feedback, window buttons, AI-agent / Multiplayer items, Halo, friends panel, pictures on rail instances; Overview keeps VortexMC's tiles and the content card is not pinned bottom-left, no banner. Instances, Horizon and Accounts have no XMCL reference (VortexMC pages in XMCL's frame).

## 2026-11-19, R1-F3 (Crit page bodies)

**1. Crit has its own bodies, in their own files.** `ui/layout_crit.slint` (global `CritData`, `CritBack`, `CBtn`, `CritInstances`, `CritHome`, `CritAccounts`, `CritSettings`),
`ui/layout_crit_skins.slint` (`CritSkins`), `ui/layout_crit_instance.slint` (`CritInstance`), `src/layout_crit.rs` (labels, the pattern and artwork images, the cards'
lines). `shell.slint` picks them with `CritData.on` (set only for `critlayout`, so Leather keeps the shared bodies, which another session is replacing), as
lazy `if` blocks: nothing is allocated for another layout. The Home artwork (`home-bg.webp`, 5.7 MB decoded) is decoded only while Home is open and dropped when
the route changes; the pattern is the SVG tile of the webview, drawn once and tiled by Slint (`horizontal-tiling` / `vertical-tiling`), tinted with `text-2` at 11 %.
**2. The column is centred** (the reference shots are: `Instances` 980 px wide at x = 237 in a 1373 px window), so `skin.rs` now sets `centred` for Crit as for Leather.
**3. Instances.** Grid cards 174 px (tile 58, 19 px name, status dot, check badge on the current instance, Play / Mods / Screenshots / "..."), list rows 72 px
(tile 42, Launch and six 32 px icon buttons), dashed "Create instance" card (an SVG outline, since Slint has no dashed border). A card click makes the instance the
current one through the rail's own pick. "Add to desktop" is drawn disabled (no bridge call). Mods and Screenshots open the instance's modal on that tab.
**4. Home** follows the reference geometry, not the webview CSS: a 1100 px container centred, the card 68.5 % of it (754 px at 1373), the player in the rest, the 390 x 72 Launch bar 28 px
from the bottom. The Changelog card shows VortexMC's own changelog notes. Not drawn: the Instance tab, the quick row, the other Home cards (the owner's decision in FIDELITY.md).
**5. Accounts and Settings draw their own modal frame** (no 64 px strip): Accounts is a 580 px card sized to its rows with Add and a close button, the Add account chooser (Ely.by,
Microsoft, Offline) and the offline name form are views of the same frame (the reference shows the chooser as a second modal); the Skin button of the rows is not drawn (Skins
is on the rail). Settings is 880 x 640 with the page list on the left and the page on the right, reading the same `SData` as the shared Settings.
**6. Instance modals** (`CritInstance`): tile, "Name · Page", status line, Clear and Copy (drawn disabled: the native console has no clear or copy call), close, then the
shared tab body (console, screenshots, mods, worlds, health, settings, appearance). Tabs and plate are not drawn.
**7. New instance** is the generic dialog's fields drawn as Crit's in-page view (`CritNew`): Name, the disabled "Use Crit Client" row, the five loader buttons (Vanilla,
Fabric, Forge, NeoForge, Horizon; Quilt and the Fast type have no button), a typed version box (no version list in the dialog's data) and "Show snapshots". Memory,
Fast-mod switches and builds are not drawn. **8. Modals** (Accounts, Settings, instance pages) are centred on the whole window and dim the rail and bar: `LayoutChrome` now draws the page last.
**9. Build note:** the fat `fastrel` vx-ui compile pins ~10 GB under `cb.sh`'s MemoryHigh and takes hours; `CARGO_PROFILE_FASTREL_OPT_LEVEL=0 CARGO_PROFILE_FASTREL_CODEGEN_UNITS=256` builds it in 5 to 20 minutes (screenshots only; opt-level 0 needs `UISHOT_MS=12000`).
**Not done:** Import as an in-page view (still the wizard dialog), Settings Themes thumbnails and round swatches, Skin import modal and "New skin" card, Capes carousel check, Servers page, Addons modal's version view,
the page behind a modal (the modal draws over the empty pattern), the current card's glow (no software-renderer shadows), Clear and Copy in the console, "Add to desktop", 900 x 600 sweeps, clippy and the full vx-ui tests (only the lib tests of layout_crit, skin and layout_pages ran), the ledger check.
**31. Prism Settings dialog, its own pages, Accounts table, Launch / Export / account menus.** Under Prism, `#/settings` and `#/accounts` are one centred 636x690 dialog (`Skin.modal-prism`, `ModalSpec.size "pdialog"`, shrunk to fit the window; 2 px light frame, no radius) with Prism's page list down the left (118 px; Prism's 110 px does not fit Onest 13 px), the bold page title, and OK / Cancel / Help
under the page (icons; OK and Cancel only close because every control saves as it changes, Help opens Settings > About). Pages in Prism's order: General, Language, Appearance, Minecraft, Java, Accounts, then VortexMC's sections under a "VortexMC" heading (a section named like a Prism page reads "Appearance (VortexMC)", "Java (VortexMC)"),
so all 156 controls stay. New rows are U7 field models in `src/u7/prismset.rs` bound to existing settings: `ui.instances_sort` (By name / last launched / total time played), `ui.prismlayout.menubar`, `.edit_on_double_click`, `launcher.check_updates`, `launcher.minimize_on_launch`, `downloads.max_parallel` (number field, 1..32), the theme list
(`theme-card`, plus the measured Prism look as its first entry), Open Folder (themes), the installations of `list_java`; every Prism setting VortexMC lacks is drawn disabled (renaming, How Often, the other folders and Browse buttons, window size, console and game-time options, Java executable and memory, cat). Prism rows draw as Prism does: check boxes and radio groups
instead of switches, group titles above the box. Accounts (`PrismAccounts` in `ui/settings.slint`) reads the U4 accounts the `#/accounts` route fills: Default / Username / Type / Status table, double-click sets the default, Add Microsoft (enabled when sign-in is configured), Add Offline ("Choose Offline Name" dialog), Refresh (off), Remove, Set Default,
No Default (off), Manage Skins, Move Up / Down (off), then VortexMC's Add Ely.by, Sign In Again, Sign Out. The toolbar has Prism's account button (`LayoutTheme.chip-on` under Prism) with its menu: accounts with Ctrl+1..9, No Default Account (off), Manage Accounts, Manage Skins. The instance bar's Launch arrow opens Launch, Launch Offline (off), Launch Demo (off), Launch As (accounts), safe mode;
Export opens Modrinth (mrpack) and Prism / CurseForge zip (off). Menus use the existing anchored popup (`popup_menu`; it now shows the shortcut hint). Dev hook `VORTEXMC_UI_PRISM_MENU="launch|export|account,x,y,w,h"`.
Found while shooting: `uishot` navigates to the page only after `UISHOT_MS` (default 4000) and shoots after twice that, so `VORTEXMC_UI_CLICKS_MS` must lie between (e.g. `UISHOT_MS=6000`, clicks at 8000); `--layout` takes the id `prismlayout` (the shell shows `prism` as the default look) and `UISHOT_LOOK=1` applies the layout's look.
Build note: a second `InstancesPage` in `shell.slint` (to draw the main window behind the dialog) pushed the `vx-ui` Slint compile past the 11 GB cap; use `cb.sh build ... -j 1` (13.5 min) for this crate.
**Left different from the reference (reported):** the main window is not drawn dimmed behind the dialog (plain dark background; see the build note); Prism's coloured icons are Lucide; the content area has no scrollbar (Slint Flickable); Services, Tools and Proxy pages are out (D4); Folders shows the Instances path and disabled empty rows, not Prism's six folders with working Browse;
How Often, Instance Renaming and the Java General tab fields are disabled (no backend); the Java and Language pages are row lists, not Prism's tabbed table; Export > Modrinth opens the instance's Overview where VortexMC's export dialog lives; no Quick play submenu in Launch; no separate Update/Help/Folders popup re-check (not in this packet); the Accounts page has no reference PNG, it follows gpages.js.

## 2026-11-19, X1 (XMCL: ModpackMarket, Settings cards, News carousel)
**1. Discover is ModpackMarket under XMCL** (`ui/layout_xmcl_discover.slint`, shown instead of the shared body when `Skin.xmcl` and the snapshot carries `xd`). Left column: Source tiles (Modrinth, CurseForge; no FTB: VortexMC has no FTB source), Sort by and Game versions selects (the shared pickers), a Mod loaders card (four loaders, only when the kind uses one and no instance locks it) and a collapsible Category card (the controller's categories, eight shown, "+N more"). Right: search, VortexMC's kind tabs (kept: they are how Mods / Modpacks / Shaders / Resource packs / Data packs are chosen), the Trending carousel and the Latest Minecraft Version row.
Data comes from the existing bridge, no new backend: Trending = `search_content` sorted by downloads, 9 hits; Latest = `search_content` with `mc_version` = the first release of the version list, newest first, 8 hits (`Discover::extras_request`, loaded by `u6host::load_extras` only while XMCL is the layout, reloaded when kind, source or releases change). With a query or any filter set the shared result grid replaces the two rows. Clicking a project runs its main action (Install, or its "..." menu).
**Still different (data / licence):** the hero shows the project's icon, not a screenshot gallery (search hits carry no gallery), so the thumbnails are the neighbouring trending projects; source and loader logos are Material glyphs (the logos are other projects' marks, `ASSETS.md`); one Category card, not one per source; the tag chips and version badge under the thumbnails are not drawn (hits carry no per-project tags); the Latest tiles show the icon on a grey panel, not a full-bleed picture.
**2. Settings** under XMCL: the menu is a card under a "GLOBAL SETTING" overline (search field hidden: the Quick Action palette searches), the page title carries the current section's green glyph, each row gets a green glyph chosen from its key and label (`pages_u7::xmcl_icon`, Lucide outlines, not Material filled), medium-weight titles, and the Material 3 switch (52x32 pill, lilac thumb; `kit.slint` Switch under `Skin.xmcl`). VortexMC's eleven sections stay (XMCL has six).
**3. Home News** is a carousel of the release notes: a dark picture panel (the VortexMC glyph and version, there are no news pictures), date, the note as the title, "Read More" opening the news dialog, arrows and dots. Feedback joins the system bar and opens About (logs and diagnostics). **Platform limits:** window minimise / maximise / close are the OS frame's (the native window is decorated); the blurred Halo has no Slint equivalent; rail instances stay initials (instances have no pictures).
**4. Not done in X1:** the instance banner and the General tab's Versions / Server cards.
**5. Builds:** the vx-ui fastrel build peaked at 11.4 GB for one rustc and was OOM-killed at the old 11 GB cap; it passes at 14 GB (`-j 2`, ~10 min). `uishot` takes the layout id (`xmcllayout`), not `xmcl`.

## 2026-11-19, P2 Prism Edit Instance pages (Prism layout, `uishot instance-<tab> --layout prismlayout`, 1100x760)

**32. Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance.** The Edit Instance window lists Prism's pages in `prismlayout/instance.js` order (Minecraft Log, Version, Mods, Resource packs, Shader packs, Notes, Worlds, Servers, Screenshots, Settings), then VortexMC's (Overview, Health, Modpack, Performance, Appearance); Servers, Modpack and Performance are left out for Horizon instances. `u5::views::PRISM_TABS` / `known_tab` hold the ids (`#/instance?id=..&tab=version` opens them); Up/Down in the list follow Prism's order. Version, Resource packs and Shader packs are one table page (`PrismTablePage` in `ui/layout_prism.slint`: bold title, `PTable` with a check column, the info frame or search box and "N installed, N enabled" under it, Prism's toolbar at the right), filled by `src/pages_u5/prism_tabs.rs` with the same calls as resources.js / misc.js (`packs_view`, `set_pack_enabled`, `set_active_shader`, `remove_pack`, `set_instance_loader`, loader picker, folder, reload). Notes is a text box saved into `ui.prismlayout.notes` when it loses focus. Servers is the servers card of Worlds, Modpack the modpack card of Content, Performance the memory / Java tuning card of Settings, each on its own page (Settings keeps General and Java).
**Left different from Prism / the webview (reported; the reference PNGs have no Edit Instance page):** the toolbar items VortexMC has no backend for are drawn disabled (Move Up / Down, Customize, Edit, Revert, Add to Minecraft.jar, Replace Minecraft.jar, Add Agents, Add Empty, Import Components, Open libraries, Download All, Check for Updates, Change Version and Add File on packs, View Homepage); Download opens the Packs page, not Prism's Discover dialog; no right-click menu, no drag and drop, no pack thumbnails, no update-to column text, no multi-select; Servers is VortexMC's card, not Prism's table with toolbar, Modpack and Performance are VortexMC's cards; the table draws every row (no virtual window; fine for pack counts); the toolbar column is 172 px (shot at 150 px, "Download Resource packs" was cut). Not done in this packet: the Edit Instance Mods page as Prism's table, the resource browser, New Instance table/dialog at other sizes, Discover / Horizon / Accounts bodies in Prism.

## 2026-11-20, X2 (XMCL instance page)
**1. Banner:** the Overview content card starts with the instance's newest screenshots (up to four, the Screenshots tab's thumbnail cache and decoder, arrows when more than one); the list comes from the Overview's screenshot count call. The card is pinned bottom-left (below the tiles when they are taller). Shot: `docs/native-ui/shots/native/instance-overview-xmcllayout-1573x902.png`.
**2. Instance settings menu** is XMCL's: General, Modpack, Launch server (the Servers view), Appearance, then VortexMC's other tabs (Overview, Content, Worlds, Screenshots, Console, Health) so nothing is unreachable. **3. Versions card** on General: Minecraft and loader versions plus a Change button (the existing loader dialog).
**Remaining differences (not 1:1):** the Versions card has no loader tile row or per-row version selects with refresh; no Authentication / Java-detection cards as XMCL draws them; Settings still has VortexMC's eleven sections; no AI-agent / Multiplayer rail items, friends panel or Halo (no backend); window buttons are the compositor's; Create Game / Task Manager unchanged from R1-F2; Overview keeps VortexMC's tiles and Details card. Not shot against every reference PNG (Home, Settings, Discover shots exist in `shots/native/` but were not re-compared this pass).
## R1-F4b Leather verification (Instances rows, Add account chooser)
Shots at 1514x900 with `UISHOT_LOOK=1 cargo xtask uishot <page> --layout leatherlayout --size 1514x900 --native-only` (chooser and Launch menu
via `VORTEXMC_UI_CLICKS`, see the note in `shots/README.md`) against `docs/layouts/Leather/Reference/*.png`. Fixed: chooser and Accounts modal
metrics (row 68 px, gap 12, title/sub spacing, close X, 15 px sub text, 26 px top pad), modals centred on the window not the content area, bar and
rail dimmed under the Accounts modal, filled play glyph on row Launch buttons, bar/rail/chip/title colours and spacing, Addons title gap.
Left different (reasons):
- Addons card description line height: Slint `Text` has no line-height, so 2-line descriptions sit 4 px tighter than the web 19 px leading.
- "Add to desktop" row icon is drawn disabled (dimmed): no backend for it in any layout.
- Instances toolbar has an extra Import icon (VortexMC feature the reference's Crit has inside New); Home menu has the launch-profile and
  start-into sections (VortexMC features); mock data names/counts differ; brand reads VORTEXMC (owner decision in PLAN.md Q5).
- Backdrop is a plain dim, not the reference's posterised blur (PLAN.md Q6).
- `cargo test -p vx-ui` still fails `u9::clickable_elements_have_a_role_and_a_name` on two XMCL areas (`layout_xmcl_discover.slint:135,378`),
  not Leather's; the rest of the suite passes. `cargo xtask uiledger check` passes; fmt and clippy -D warnings clean (before the last two slint-only edits).

## 2026-11-20, P3 Prism fidelity pass (Settings.png, Add_Account.png, Home.png; `uishot ... --layout prismlayout`, 1100x760)
**33. Closed from entries 30-32:** (a) *Dimmed main window behind the dialog.* Settings and Accounts under Prism now draw the real Instances window behind the dialog: the single `InstancesPage` in `shell.slint` moved out of the page column (so there is still one copy, no compile-size growth) and is shown for `Skin.modal-prism` as well; `pages_u5::prism_backdrop` loads the instance list on those routes without changing the page id. The shell's dim layer (0.6) covers it, and `LayoutChrome` dims the toolbar and the news and status bars too, and blocks clicks on them. (b) *Coloured icons.* Under Prism `Icon` draws an own-art colour variant (`icons::prism_svg`: Lucide outlines in a per-name colour with a soft fill for solid shapes: green Launch / Add, red Kill / Delete, blue Settings / Help, gold Folders, brown Instances ...), not Prism's icon theme (`ASSETS.md`: no Prism art is used). Disabled entries stay one grey (`Icon.plain`). (c) *Scroll bar* in the Settings content (`PScrollbar`, 14 px, step buttons and draggable thumb, Fusion look). (d) *Tabs*: Java is General | Installations, Minecraft shows General with Tweaks / Custom Commands / Environment Variables as disabled tabs (`u7::prismset::tabs`, `Page.ptab`); Language shows English with its 100 % progress. (e) Every Prism dialog (`DialogFrame`) takes the 2 px light frame, square corners and the flat bold title of the Settings dialog.
**Left different (true limits, reported):** the Java installations and Language lists are field rows, not Prism's multi-column table (the settings sheet has no table row kind; the Edit Instance pages use `PTable`); the New Instance dialog is VortexMC's form dialog in Prism's frame, not Prism's source list + version table + loader radios; Discover under Prism is VortexMC's Discover body (search, kind tabs, filter column, cards) in the Prism chrome, not the resource browser of Modrinth_modpacks.png (list with description pane); Horizon has no Prism counterpart or reference and shows VortexMC's page in the Prism chrome. Those three bodies need new Slint components (about 300 lines each plus data plumbing) and were not built in this packet. Colours are our own palette, so they differ in hue from Prism's art.

## 2026-11-20/21, orchestrator log (actions taken on my own, owner asleep, VM off)
- 23:00 Owner: VM off, take control, never stop, log every action here, keep working until the Rust rewrite is complete.
- Rewrote `/tmp/claude-1000/cb.sh`: no soft memory cap, hard cap 18 GB (+8 GB swap), 10 jobs, two build slots (second only with 14 GB available), cargo first in line for the OOM killer, release builds wait for 23:00-07:00. Reason: the 5 GB cap made one vx-ui compile run 2 h 11 min (thrashing) instead of ~10 min.
- Lifted the live scopes of the running builds (MemoryHigh=infinity, MemoryMax=18G) instead of killing a 2 h compile.
- Earlier today (owner-approved): 10 GB-free rule, then 8 GB gate / 5 GB cap, now superseded.

## 2026-11-21, Crit verification pass (shots at 1373x853, `UISHOT_LOOK=1 xtask uishot <page> --layout critlayout --native-only`)
Shots in `docs/native-ui/shots/native/*-critlayout-1373x853.png` (git-ignored), compared against `docs/layouts/Crit/Reference/*.png`.
**Fixed:** (1) Addons was VortexMC's Discover body; it now uses the Leather Addons body (instance picker, kind select, source switch, Search, 3-column cards with Install and With dependencies; same page in both references) without its title; Crit shares `leather_on` and `LeatherData` for it (`layout_leather::paint(win, leather, crit)`). (2) The rail's instance list scrolls (Flickable): with 8 instances the account and Settings icons were pushed off the bottom. (3) the Home repair button has a role and a name (u9 test).
**Checks:** fmt, clippy -D warnings (vx-ui, vx-shell), `cargo xtask uiledger check` pass; `cargo test -p vx-ui`: 783 lib tests and all integration tests pass except `u9::clickable_elements_have_a_role_and_a_name` on `layout_xmcl_discover.slint:135,378` (XMCL's, not touched here). A plain `fastrel` test build of vx-ui is OOM-killed at the 7 GB hard cap; tests were built with `CARGO_PROFILE_FASTREL_OPT_LEVEL=0 CARGO_PROFILE_FASTREL_CODEGEN_UNITS=256 -j 1`.
**Still different from the reference (true limits or not built):**
- The Horizon rail item (lightning) and the VortexMC brand mark stay (VortexMC feature, owner decision PLAN.md Q5); the rail shows the instances' cube glyph, not each instance's own picture/glyph.
- Accounts, Settings and instance modals draw over the empty pattern, not over the page behind (no backdrop of the previous page).
- Settings has VortexMC's eight pages and its own General body (Launcher/Java sections), not Crit's four pages with Main installation, memory sliders and Java path.
- Console modal keeps VortexMC's search, level filter, Follow and Export row and the empty-state card; the log is not monospace. The "View addons" modal is the Content tab (toggles, Check again, Add mods, loader and modpack cards), not Crit's Mods / Resource packs / Shaders list with open-link and change-version buttons; the change-version view is not built.
- Servers: the rail's Servers icon opens Horizon's page; Crit's Servers page (title, New, dashed empty card) is not drawn.
- Not shot (need a click path or a dialog the shot tool cannot open): New instance, Import, Add account chooser, Skin import, Capes, Themes, grid menu, Launch menu. The Instances list view and the grid-with-create-card refs were compared only in the default grid; the "Create instance" dashed card sits under the grid.
- Home: the Changelog card shows VortexMC's notes; Crit's accent-ringed current-instance icon on the rail is a cube here.

**34. Prism "left different" items made real (E1).** (a) *New Instance* under Prism is Prism's own Add Instance window (`ui/layout_prism_new.slint`, 730 x 455, 2 px frame, no title): icon, Name (placeholder is the chosen version), Group, the source list (Custom, Import, ATLauncher, CurseForge, FTB, FTB Legacy, FTB App Import, Modrinth, Technic, then VortexMC > More), the Custom page with the version table (Version | Released | Type, star on the newest), Filter check boxes, Search, Refresh, the loader build list and the Mod Loader radios in a scrolled pane, OK / Cancel / Help. It draws the same dialog fields the other layouts use. (b) *Java installations and Language* are multi-column tables (`SelList` got header and cell columns; the sheet got the `grid` row kind, `Fld::grid`); Java is Version | Architecture | Path with Remove for the selected VortexMC-installed Java. (c) *Discover* under Prism is the resource browser (`ui/layout_prism_browse.slint`): kind buttons, Filter options and the search box over a one-column result list (58 px rows with icon, name, one line) and the chosen result's description with its own actions, Sort at the foot.
**True limits / still different:** ATLauncher, FTB, FTB Legacy, FTB App Import and Technic are drawn but disabled (VortexMC has no such sources); Betas and Alphas share VortexMC's single "old" kind and Experiments is disabled; Group is a disabled box (the instance has no group in the new-instance call); Help in the window is disabled (no manual to open); the CurseForge and Modrinth pages hold a button to Discover instead of an embedded browser; Horizon has no Prism counterpart and no reference PNG and is still VortexMC's page in the Prism chrome (not restyled in this packet).
## X3: XMCL fidelity pass (Home, Settings, Discover, Instance) against docs/layouts/xmcl/reference
True limits left, everything else was matched in `layout_xmcl*.slint`, `settings.slint`:
- Window minimise/maximise/close are not in the XMCL system bar: VortexMC's own title bar draws them.
- No "hub" rail icon, AI-agent or Multiplayer rail entries, Feedback is kept; no friends panel under the player card.
- Discover keeps VortexMC's Mods/Modpacks/Shaders/Resource/Data tabs; no FTB source, no Mod loaders card, no per-category glyphs (the data has none); the "Latest Minecraft Version" mark is a green tag glyph, not the grass-block picture.
- Search field border and placeholder text come from the shared Field and the backend string.
- Settings pages keep VortexMC's cards and group labels in the menu (11 sections need them); the page hint line is hidden in this layout.
- Instance settings menu rows carry no glyphs (the tab model has no icon field); the Content card has no Updates tab.
- Home content is data-dependent (release-note text, instances); the reference's empty state cannot be shot with seeded data.
- 2026-11-21 ~00:30 Orchestrator: sessions C2 (Crit), P4 (Prism) and X3 (XMCL) ended turns with differences left ("not worth a rebuild", Horizon restyle skipped). Started C3 (Crit incl. the u9 a11y test failure at layout_crit.slint:623), P5 (Prism Horizon + all remaining), L3 (Leather full comparison) with briefs that forbid skipping differences. X3's XMCL work (Home, Settings, Discover, Instance Overview match; limits logged) is accepted for now and gets a final gate comparison later.

## 2026-11-21, C3 Crit fidelity pass (shots `docs/native-ui/shots/native/*-critlayout-1373x853.png`, git-ignored)
u9 a11y test: green at the shared HEAD (the earlier fix held). **Fixed:** console Clear (feed clear) and Copy (hidden TextInput clipboard) are live in the instance console modal; changelog date reads "Nov 15, 2026"; Skins catalog has the Sort button (cycles Most used / Latest / Trending 24h, 7d, 30d, reloads the catalog); Addons source switch uses the accent pill; New instance: no stray gaps (empty `for` items were adding spacing), opaque over Home (Home no longer drawn under it), centred version text, gap above Create; Crit Settings rows are stacked (label above a full-width control, hint under) for select/text/number/slider/pair/choice rows; changelog headings 18 px.
**Left different (reason):** modal routes (Settings, Accounts, instance modals) draw over the pattern, not the previous page: the router keeps one active page. "View addons" is the Content tab, not a Mods / Resource packs / Shaders list with open-link and change-version buttons (needs a packs list and a change-version flow inside the modal, not built). Servers page (hosting servers) has no backend; the rail icon opens Horizon. Settings keeps VortexMC's eight pages (four are Crit's) and Launcher/Java sections, not Crit's Main installation + memory sliders card. Launch button glow: the software renderer has no drop shadow. Rail shows cube glyphs (instances have no glyph field), brand mark and Horizon item stay (PLAN.md Q5). Nametag monospace font falls back to sans (no bundled mono face for the tag). Skin sort is a cycling button, not a popup list.
Checks: fmt, clippy -D warnings (vx-ui, vx-shell), `cargo test -p vx-ui` (784 lib + all integration), `cargo xtask uiledger check` pass (tests built with opt-level 0, codegen-units 256, -j 1: a plain test build is OOM-killed at 18 GB).
## 2026-11-21 L3 Leather full comparison (every page and modal at 1514x900, `UISHOT_LOOK=1 uishot <page> --layout leatherlayout --size 1514x900 --native-only`)
Shots: `docs/native-ui/shots/native/<page>-leatherlayout-1514x900.png` (home, instances, discover, accounts, settings(+sections), skin, servers, horizon, instance-<tab>, act-search/news/notify/tasks/new-instance; chooser and Launch menu via `VORTEXMC_UI_CLICKS`).
Difference list, all fixed unless listed under "Left": (1) bar and rail were lighter than the shot (mix inverted: `bg.mix(panel, .1)` is 90% panel); now 80% bg = #0c0d10-ish. (2) Instances row button said "Play"; the shot says "Launch". (3) Row icon buttons had the row's own fill so only the border showed; now `surface-2`. (4) Addons search field drew a magnifier the shot lacks; removed. (5) CurseForge segment was half-faded; now 80%. (6) Account row said "Offline - Active"; shot says "Offline account" (the active row is already outlined); tile colour lightened to the shot's. (7) Accounts list: top pad, 64 px row, 41 px Add button; chooser side padding 24 (was 28), tile colour. (8) **View addons** dialog (Reference/InstanesViewAddons.png) did not exist: the row button opened the wide instance modal's Content tab. New `LeatherViewAddons` (700x656 over the dimmed Instances list: icon, "<name> - View addons", version line, Mods / Resource packs / Shaders strip, Filter, count, list) on the same mods data; Resource packs and Shaders open the packs view. (9) Leather's Settings and instance modals were centred on the area under the bar and left bar and rail undimmed with a blank page behind; they are now centred on the window, dim bar and rail, and float over Home (Settings) or the Instances list (view addons). (10) New instance dialog clipped "NeoForge" (Segmented cells wider than the 320 px control): a 5-option choice gets 440 px.
Left (true limits): "Add to desktop" row icon stays dimmed (no desktop-shortcut backend); the view-addons list rows show the shared mod row (switch, name, file info), not the shot's description and author lines (the native mod list does not read jar descriptions); picker tile in Addons is neutral, the shot tints it with the instance's colour; Launch menu keeps VortexMC's launch-profile and start-into sections; Import button and VORTEXMC brand (owner decisions); backdrop blur is a plain dim; Text has no line-height, so two-line paragraphs sit 2 px tighter.

## P5 Prism Horizon restyle and full Prism sweep (R1-F, Prism)
Shots (real window, 1100x760, `UISHOT_LOOK=1 uishot <page> --layout prismlayout --native-only`): `/home/pablo/.config/Claude/side-session-notes/local_ec35c8b9-9e3b-4b26-b54f-55e4f928e8c3/p5-shots/`.
`uishot` now takes a comma tour (`instances,menu-folders`), `menu-<folders|help|account|launch|export|ctx>` (a toolbar or instance-bar menu opened as the click does) and `hz-<tab>` (the seeded Horizon Nightly instance).
Done: (1) Horizon under Prism: `U6Host`/`U6CardRowView`/`U6RowView` are square with 8 px padding, 13 px type, 25 px table rows, Prism heading (Skin.prism only; the other layouts' look is unchanged); the heading row no longer takes a spare-height share (gap under every host-page heading, all layouts). (2) Square Theme radius, Badge, Chip, Banner, Check, Switch (tick box) under Prism. (3) Edit Instance Mods is a 25 px one-line table row with tick boxes. (4) Settings page list fits (no clipped Updates/About), backdrop darker (0.82). (5) Instance right-click menu is Prism's (Rename, Change Icon, Launch, Kill Ctrl+K, Edit… Ctrl+I, Change Group… Ctrl+G, Folder, Export…, Copy…, Delete, Create Shortcut).
True limits: Folders menu lists only the folders the backend can open (`open_folder`: data, instances, themes, logs, backups, exports, trash): Prism's Central Mods, Skins, Java, Icon Theme, Cat Packs, Instance Icons have no backend path. ATLauncher/FTB/Technic sources (no backend). Coloured Prism icon set and 12 px DejaVu font (accepted in FIDELITY.md).
Left (not 1:1, needs a larger rewrite, not done): Edit Instance pages other than Mods still use VortexMC's card layouts (Settings, Health, Overview, Appearance, Worlds, Screenshots) instead of Prism's page bodies; Home/Skin/Discover host pages keep VortexMC's own layout (now square); Mods table has no column headers, provider badges are wide.
- 2026-11-21 Orchestrator: C3 (Crit), L3 (Leather, merge 58b1f93) and P5 (Prism Horizon) merged. Leather accepted with its logged true limits. Started C4 (Crit leftovers: Settings General, View addons modal, Servers, modal backdrop), P6 (Prism Edit Instance pages other than Mods, full sweep), X4 (XMCL pages X3 did not cover). All three told not to stop with fixable differences.
- 2026-11-21 11:00 Owner: build unlimited until told otherwise. cb.sh: no memory cap (cargo keeps oom_score_adj 900), 24 jobs, two slots (second needs 10 GB available), release builds no longer wait for night.

## P6 Prism Edit Instance pages (Prism layout, `UISHOT_LOOK=1 uishot instance-<tab> --layout prismlayout`, 1100x760)
Shots: `docs/native-ui/shots/native/instance-<tab>-prismlayout-1100x760.png` (git-ignored; copies in the shared notes folder `p6-shots/`).
**Done:** every Edit Instance page now has Prism's look (square, 25 px table rows, `PTable` + the 172 px toolbar, Prism fonts and borders):
Worlds and Servers are `PrismTablePage` tables (`prism_tabs.rs` arms `worlds` / `servers`, same calls as the cards: trash with Undo, back up, folders, server add / edit / remove / ping); Minecraft Log is Prism's LogPage (Keep updating, Copy, Upload, Clear, Export over the square log, search + Find + Bottom; the level filter stays, VortexMC's); Screenshots is the grid in a square frame with Prism's toolbar (Delete, View Folder, View, Export, Use as Background live); Settings is Prism's tab bar (General, Java, Tweaks, Custom Commands, Environment Variables, VortexMC) over group boxes with the title cut into the frame, Performance and Appearance use the same boxes; Overview is group boxes of label / value lines; `Panel` is a flat frame (no fill) under Prism so Health, Modpack and the other cards read as Prism panes. The screenshot grid rows now have a 12 px gap in every layout and use the real grid width under Prism.
**Left different (true limits):** Worlds Join / Copy / Rename / Copy Seed / Reset Icon / Tools / Data Packs, Servers Join, Screenshots Upload / Rename / Copy Image / Copy File(s) and the Log's Wrap / Color lines and Upload are drawn disabled (no quick-play, transfer sheet, clipboard-image or log-colouring backend in the native build); Tweaks / Custom Commands / Environment Variables tabs are disabled (no per-instance backend); the Prism Settings tab "General" also holds VortexMC's Name and Look rows; Health / Modpack / Appearance have no Prism page (Prism has none), they use Prism panes and fonts; the reference PNGs have no Edit Instance window, so these pages follow `prismlayout/*.js` and the Prism Qt look, not a pixel reference.

## 2026-11-21 C4 Crit leftovers (shots `docs/native-ui/shots/native/<page>-critlayout-1373x853.png`, `UISHOT_LOOK=1 uishot <page> --layout critlayout --native-only --size 1373x853`; the harness now has `instance-addons`, which opens the View addons dialog as the row button does, and tours like `servers,settings-launcher` give a modal its previous page)
Done: (1) **Modal over the previous page.** `CritData.behind` (home | instances | skin | servers | discover | other, from `layout_pages::behind_key` of the router's last non-modal hash) makes `shell.slint` draw that page (`CritHome` with its artwork, `CritInstances`, `CritSkins`, `CritServers`) under the dim layer for Settings, Accounts and the instance modals; Instances is loaded behind them (`prism_backdrop` also runs for Crit when the page behind is Instances). Dim is 0.88 of the background (the references are nearly black). (2) **Settings General** is the reference body: Main installation select (the current instance: picking one is Home's pick, as the rail), Maximum memory slider with the value in accent and "512 MB" under it, Initial memory ("Auto", fixed: the launcher has no -Xms setting), Custom Java path, Extra Java arguments, Game window (width, height). VortexMC keeps no launcher-wide copies of these, so they are the main installation's own settings, saved with `update_instance` (`u7/settings.rs::crit_general`, `Done::Instance`, `shell_layout::patch_instance`); the Launcher and Java sections follow below the three cards. Cards, 43 px controls, 29/43 px sheet padding and the nav rows match Settings.png to 1-3 px. (3) **View addons** is the Leather dialog (`LeatherViewAddons`) with Crit's light active tab, "26.2 · Fabric 0.20.1" under the name, the window-height-minus-196 height, and one card per mod (picture, name, version, file, "open page" for tracked mods, "change version"); every card's Mods button and the row's View addons open it. **Change version** (ViewAddonChangeVersion.png) is built (`pages_u5/versions.rs`, `CritVersions`): the builds of the project (`list_content_versions`, newest 150), Installed / Compatible / "Not for Minecraft x" chips, "Show compatible only", Switch (`switch_mod_version`, then the mod list reloads). It needs the network, so the harness cannot shoot it; the pure parts (why a build does not fit, the file/MC/date line) are unit tests. (4) **Servers** page (`CritServers`, route `/servers`, Crit's rail item; New opens Horizon's server setup as the webview does). (5) Console log box (teal-black, teal hairline), modal width = window - 48, arrows in the bar 47 px apart, Skins header and Sort width, a 7 px column shift and a scrollbar thumb while Instances or Skins scroll (the references have a scrollbar), the launch bar's glow (seven faint rings), the Home figure is as tall as the reference and sits 52 px lower, nametag lower.
True limits: (a) View addons rows have no description and "by author" lines: the mod records carry no description or authors (the webview's Crit shows only the file line too). (b) Servers subtitle is the webview's honest "Host a Horizon server..." (Crit hosts Vanilla/Paper/Fabric servers; VortexMC has only Horizon's), not the screenshot's. (c) Console keeps VortexMC's Search / Level / Follow / Export row above the log (the webview's Crit console has it; the screenshot has none). (d) Nametag is monospace only where the system has a monospace face (no bundled one). (e) Instance glyph on the rail and Launch (cube): instances have no glyph field. (f) The accent in some references is white (GridView, Createinstance); ours follows the theme accent.

## X4: XMCL pages X3 did not cover (shots `docs/native-ui/shots/native/<page>-xmcllayout-1573x902.png`, `UISHOT_LOOK=1 uishot <page|act-*> --layout xmcllayout --size 1573x902 --native-only`)
Difference list (against `Createinstance.png`, `TaskManager.png`, `InstanceSettings*.png`, `InstancecTopMenu.png`, `ContentMenuBottomLeft*.png`; all fixed unless under Left):
(1) Every XMCL dialog: plain header, no tile, no dividers. Now a 40 px tonal accent tile with a glyph, 16 px/500 title with an optional subtitle, a 1 px divider under the header and above the footer (`DialogFrame` `mark`/`subtitle`). (2) Footer: Cancel/Close are left-aligned text buttons, secondary buttons tonal, primary a pill. (3) Create Game: "Import from other launcher" was a body row; it is now the accent pill in the header. (4) Task Manager: rows were text lines; now the status line is the subtitle, a "Tasks (n)" tab, and each task is a radius-16 card (icon tile, kind badge, name, step and rate, bar, percent or "completed" pill). (5) Instance Settings cards: accent glyph before the 22 px card title (`SheetTab`).
Left (true limits): Create Game has no loader picture tiles (Vanilla/Forge/Fabric...), outlined float-label Author/Description, Local Version, Java Location rows: the new-instance call takes name, type, loader, version and memory only, and the generic form draws the loader as a segmented control. Task Manager has no Network Connections tab or per-task ring/total (VortexMC's second list is stopped downloads). No XMCL reference PNG exists for Instances list, Accounts, Skins, Horizon, Console, Worlds, Screenshots, Health, palette, news, notifications, Help: they stay VortexMC's pages in XMCL's frame, card and dialog style (already so in `FIDELITY.md`). Not 1:1 for Modpack install version dialogs (drawer, not a centred dialog).
Residual (X4, unverified by shot): the Instance Settings card-title glyph was missing in the last shot; the final edit (absolute icon and text in `SheetTab`) is compiled by the test build but was not re-shot (a rebuild for one tweak was refused).

## 2026-11-21 C5 Crit full comparison (every page and modal, own shots vs `docs/layouts/Crit/Reference/*.png`)
Method: `UISHOT_LOOK=1 UISHOT_ACCENT='#efebef' uishot <tour> --layout critlayout --size 1373x853` (1289x798 for the references of that size). New harness switches: `UISHOT_ACCENT` (20 of 22 references use a light accent, Home and Change-instance use green: shot both), `UISHOT_VIEW=list`, the `act-versions` step and `VORTEXMC_UI_FIXTURE_VERSIONS` (offline builds list for the change-version view; the harness seeds two Modrinth-tracked mods in `content.json`). Modals must be shot as a tour (`instances,accounts`) so they have a page behind them.
**Fixed:** header fill is the page background (was the rail colour); account chip ends 40 px from the edge; current instance in the rail is a 2 px accent ring, not the page marker; Launch split is 91 px with a bold sub line; changelog body spacing and body colour; instance cards show "Ready" only and the current card glows; Home nametag is DejaVu Sans Mono 16 px in a 2 px dark box (the font is bundled in `assets/crit/`, `system monospace` did not resolve in Slint); page scrollbars sit at the window edge on Instances, Servers, Skins, Addons (the page host is full width in Crit) and in Settings; Skins view toggle 48 px segments, source switch 91 px, tab pill padding 3; Accounts modal close/Add positions, row padding and 30 px delete; Console header (21 px padding, 91 px header, "Not running" / "Running" / "Preparing" sub line instead of the health word, gap between title and sub removed, log box inset 21 px), Clear/Copy and close positions; Screenshots is the 700 px dialog with the title alone; change-version Switch button 34 px; New-instance label "Loader"; list rows say "Launch". Change-version view now has a shot (`act-versions-critlayout-1289x798.png`).
**Left different (true limits):** (1) View addons rows carry no description or author line: the frozen mod records have none (the webview's Crit shows only the file). (2) Slint `Text` has no line-height: two-line paragraphs (Accounts description) sit 2-3 px tighter. (3) Brand swirl, Horizon lightning item and per-instance cube glyphs stay (PLAN.md Q5; instances have no glyph field). (4) Servers subtitle names Horizon only (no Vanilla/Paper/Fabric server backend). (5) Accounts row shows the real skin face and "Offline", the reference an icon tile and "Offline account" (no such string in the locale files). (6) Console keeps Search/Level/Follow/Export above the log, Settings keeps VortexMC's Downloads/Storage/Security/Updates pages: features with no Crit counterpart. (7) New instance keeps the Mojang licence note and the placeholder "Uses the version if left empty" (true behaviour), so its card is 14 px taller. (8) Settings sidebar and fields are the theme's neutral surfaces; the green-theme reference tints them blue-teal. (9) Software renderer: no drop shadows (glows are rings), no rounded clip on mod icons.
**Left, fixable but not done:** the Crit **Import page** (reference Importinstance.png: "Use custom folder / Rescan", launcher groups with a row per instance). The Import button opens the generic import wizard dialog; building the page means restyling the wizard's source list (`u6host.rs::open_import`). Capes and My-skins states (CapesCarousel.png, SkinImport.png) and the open instance-picker popup on Addons were not shot or compared.
## P7 Prism Mods page and sweep (Prism layout, `UISHOT_LOOK=1 uishot <page> --layout prismlayout`, 1100x760)
Shots: `docs/native-ui/shots/native/` (git-ignored; copies in the shared notes folder `p7-shots/`, before = `p6-shots/`).
**Done:** (1) Edit Instance > Mods is a `PrismTablePage` (`prism_tabs.rs` arm `mods`, same calls as the card: enable box, Remove with Undo, Check for Updates, Download Mods, View Folder, Undo Last Change; version cell shows "(update: x)"; search + "N installed, N enabled"); Change Version, Lock/Unlock Updates, Add File, View Homepage, Export List, View Configs are drawn disabled (no bridge). (2) Check boxes and radios are Prism's (13 px dark box, pale tick; dark disc, grey dot) and fields use the base colour (`Theme.bg`), as Settings.png; check icon is no longer coloured; table check boxes are centred on the 25 px row. (3) Text is 12 px under Prism (Onest 13 px made "Create Shortcut" 95 px against 88 px in Home.png). (4) Menus (Folders, Help, Account, Launch, Export, instance menu) use 25 px rows, no gaps, square corners and a width fitted to the longest entry (Folders_Tab.png, Right_click_instance.png). (5) Radio groups in Settings use the reference's 28 px pitch. (6) Provider column shows "Added by hand" for an empty source name.
**Left different (true limits):** Qt's coloured icon set (Lucide icons are used); Noto/DejaVu face (Onest is the bundled face); popup menus have no submenus (Launch and Export arrows); Folders lists only folders the backend opens; Central Mods, Skins, Java, Icon Theme, Cat Packs, Instance Icons absent; the cat button; the page list of Settings also holds VortexMC's pages; Instance Renaming is drawn disabled; ATLauncher, FTB, Technic sources disabled.

## 2026-11-22 R2 default layout (vortex) sweep: shell chrome, Home, Instances, scroll edge, light/dark shots
Shots: `cargo xtask uishot all --size WxH` (side-by-side web | native) at 1100x760, 1600x900, 900x600, dark and light (`UISHOT_THEME=light`, new in the harness; files end `-light`). Copies: `side-session-notes/.../r2-default-shots/`.
Fixed (default layout only, gated on `LayoutTheme.tools-on` / `Skin` so Prism, XMCL, Crit, Leather are unchanged): page title 16 px semibold, bar padding 24, brand mark 28 / wordmark 16, nav items 39 px with 2 px gap and the brand row 56 px, version row and collapse chevron at the rail's bottom (the Flickable spacer did not stretch), the three backdrop glows behind solid dark looks (backdrop.css draws them for every look but AMOLED / high contrast; costs one half-size texture), transparent top bar over them, account chip = orange letter avatar + name, **preset switcher** (32x22 swatch of the look, name above 1100 px, menu of presets with Alt+1..9 and Manage presets), search pill "Search or run a command  Ctrl K" above 1100 px, Home hero (uppercase eyebrow in text-2, 60 px split Launch control with 16 px outer radius, name tag with pencil to the skin page, heading 34ch wide, top aligned), Instances (Grid/List as icons, 288 px search, no dot on Ready), Settings / Instances / Horizon / Discover scroll to the window's bottom edge instead of stopping 24 px short.
Left different: account chip opens Accounts (webview: a menu); Home quick-launch chips stay one truncated row (no wrapping layout in Slint); no drop shadow under the Launch control or the skin (no software-renderer shadows); Text has no line-height, so body copy sits tighter than the webview's 1.5 (Horizon, Settings paragraphs); the webview mock's update banner and "Sign-in states" panel are mock-only; counts differ (mock 10 instances, seed 11).
Not done: real-input QA (click-once, keyboard-only, resize drag, HiDPI 150%, long lists) was not run: builds queued for hours behind other sessions. The 900x600 and light shots were reviewed for Home, Instances, Settings, Horizon, Accounts only.

## 2026-11-22 Real-window sweep (Hyprland, real display, grim of the live window; all five layouts x 1100x760 and 900x620 x dark and light)
Method: `docs/native-ui/shots/sweep/sweep.sh <layout> <WxH> <theme> <pages>` drives `xtask uishot` on the owner's compositor (`UISHOT_DISPLAY=wayland-1`), floats and sizes the window with `hyprctl`, and grims the real window once each page has settled; `mouse.py` is a uinput mouse used for real clicks (Instances nav, theme popup, notifications: single click worked, popups landed under their anchors, no ghost repaint seen). Full list: `docs/native-ui/shots/sweep/findings.md`; before/after: `shots/sweep/before.png`, `after.png`.
**Fixed (one build):** Prism Edit Instance at 900x620: the left page list was a full-height column, so its height pushed the footer (Launch / Kill / Close) and the last list items over the status bar and the Mods search box over its status line; it now scrolls (`SideTabs`). Security page: the "Active" badge no longer stretches into a wide bar on rows with a one-line description (Prism). Settings switch rows (Updates "Check automatically"): the control column was 220-280 px wide, squeezing the description to ~200 px; it is now as wide as the switch. Home stats tile: the icon is dropped when the tile is narrow so the label ("Hours played") is not cut. XMCL: News carousel title is a fixed 3-line box (it overflowed the card and hit the arrow), smaller below 640 px; instance header shows two meta items below 960 px so the buttons and the Launch pill stay inside the window. Crit: instance Overview modal was empty (fell through to the empty settings sheet), it now shows the Overview tab. Leather: the View addons Filter box no longer runs past a narrow dialog.
**Left different / not fixed:** Prism Home (not a Prism page) at 900 wide: the quick-launch chip row is clipped by the hero card; XMCL and Crit mod rows truncate the mod name when the "Not from Modrinth or CurseForge" badge is present (names read "quiet-c..." at 900 wide); XMCL Settings left panel at 620 high shows no Updates/About without scrolling (not checked with a real scroll); Crit "New instance" while an instance modal is open draws both modals (the tour opens them back to back; not reproduced by hand); light theme has no effect on Prism, XMCL, Crit and Leather (their palettes are fixed); Slint's About badge in Settings > About is Slint's own. HiDPI 150%, keyboard-only and long-list QA were not run.

## 2026-11-22 XMCL layout bugs from the owner's real run (Create Game, Discover, News, Horizon instance)
**Cause and fix (edited, NOT built or run after the edit: the owner stopped all builds):**
1. Memory slider and Import Modpack did nothing. Reproduced on the real window (before shots in `shots/xmcl-bugs/`): the slider, Cancel and every dialog button only took focus. Cause: FocusScope swallowed the first press (fixed by B1's `focus-on-click: false`, merged here). Separately `pages_u5::IMPORT` was never registered anywhere, so Import Modpack / Import from other launcher / the Instances Import menu only closed the dialog or toasted. Now `u6host::open_import_kind` is registered in `install_into_shell`: Launcher opens the wizard, Modpack and instance .zip pick a file and go through review and install (all layouts).
2. Discover flash: `shell.slint` always built VortexMC's own `U6Host` for Discover and laid `XmclDiscover` over it only once `xd-on` (the extras search had landed) was true. `U6Host` is now excluded under XMCL and `XmclDiscover` no longer waits for `xd-on`. Pictures: the Trending and Latest cards use the same cache path as the grid (same call, same `icon` key, webp is decoded), so no XMCL-specific bug was found; a failed fetch was cached as "no picture" until eviction, and 17 parallel fetches at once make that likely, so `load_picture` now retries once after 900 ms. Unverified: needs the owner's network.
3. News dots: they were centred across the whole card (over the right text) and the version label sat 11 px above them. Dots now sit under the picture panel only, light on the dark panel, version label moved up.
4. Horizon instance had no Mods row in XMCL's Content card (it was shown only when the instance has a loader). A Horizon instance now gets a "Mods" row that opens the existing Mods tab, which goes to the Horizon mods page.
**Other layouts:** Leather, Crit and Prism already excluded `U6Host` on Discover (no flash); Import fix applies to all; Horizon Mods tab exists in the default, Prism and Crit tab lists.
## 2026-11-22 RAM: idle Home back under budget (memory pass)
Measured the shared release binary (d40e11d, default features): idle Home 130 MB RSS (90 MB file-backed, 33 MB anonymous, 67 threads). The default build links WebKit/GTK; libwebkit pulls libgstgl -> libEGL -> libGLX and loads the NVIDIA driver at startup (libnvidia-gpucomp 29 MB + glcore 7 MB resident), plus WebKit/JSC about 7 MB. The 67/104 MB figures were native-only builds; the shipping build is native-only (`--no-default-features --features native`), so that is what the budget applies to. `uiram` now prints the Rss/Pss/Anon split and warns when the binary maps libwebkit2gtk.
Fixes: glibc arenas capped at 2 and `malloc_trim` at 4/20/60 s (`main.rs tame_malloc`); tokio workers 4 instead of one per core; `[profile.release.package.vx-ui] opt-level = "s"` (60 MB of text, 25 MB resident).
After (native-only fat-LTO release, 3 runs, 65 s idle on Home): RSS 62-75 MB, Anon 6-15 MB, File 41-44 MB, 44 threads, no webkit/nvidia mapped. Largest: binary code 37.6 MB resident, softbuffer buffer 15 MB, heap 9 MB.
Remaining: the binary's code pages (38 MB), the window buffer (scales with window size). Not isolated: which of the three fixes saved how much. Not run (builds were disabled by the owner): `cargo test -p vx-ui`, `uiledger check`; fmt and clippy -D warnings (vx-shell, xtask, native-only) pass. Render speed with opt-level "s" not measured.
## 2026-11-22 Horizon Dedicated server tab: Delete, Restart, info; note alignment (b5-horizon, NOT BUILT)
Owner report: no way to delete a dedicated server; Horizon text misaligned. Neither the webview (`pages/horizon/server.js`) nor the backend (`vx-horizon` `HorizonServer`, `api_horizon.py`) has a delete or restart call, so the backend is untouched. **Delete dedicated server** (danger-quiet button, confirm dialog naming the folder and "cannot be undone"): stops a running server via `horizon_server_stop` (waits for the task), then removes `<get_paths.data>/horizon/server` (the backend's `HorizonServer.folder`) with `remove_dir_all`, refusing any path not ending `horizon/server`. **Restart** = `horizon_server_stop` then `horizon_server_start`, each awaited. The head row now has the title "Dedicated server", an info line (`World x · Port n` read tolerantly from `server.toml`, then the folder), the status badge, Start/Stop, Restart, refresh, Delete. Alignment: the note under a Horizon card (U6RowView) is indented to the card's own text (16 px; Prism 8 px) instead of 8 px left of it, in all layouts. New strings are in `en.json` only (`horizon_server.delete_*`, `info_*`, `restart*`); `tests/test_i18n.py::test_every_key_in_the_file_is_used` already fails on other native-only keys. A unit test covers delete/restart info in `hz/server.rs`.
**Not done (builds disabled by the owner):** no compile, clippy, test, uiledger or real-window shots were run; all changes are unverified. Still misaligned and unfixed: tab label inset (12 px vs card text 16), the zero gap between a card title and its description, the Check-for-updates button not vertically centred with the Auto-update row on the Horizon mods page, build log; version is not shown in the info line (no source in the status call). Verify with the live preview, then one integration build.

## 2026-11-22 Cutover and 1.2.0 release prep (separate commits, each revertable)
**1. Default flipped.** `vortexmc` always opens the Slint window; `--native` is still accepted and ignored. Removed: `webview.rs`, `uiserver.rs` (dev HTTP bridge), `shim.rs`, the `gui` feature, `tao`/`wry`/`axum` (and their now-unused sibling deps) from `vx-shell`, `tools/build_ui.{mjs,py}`, the `build-ui` xtask, `vx-shell/tests/{ui_bundle,webview_smoke}.rs`, the shim and UI-server tests in `shell.rs`, `tests/{test_ui_bundle,test_webview_smoke,test_rust_backend_smoke,rustbackend}.py` and the `VX_BACKEND=rust` hook in `tests/conftest.py`. `native` is the only default feature (still optional so xtask and headless tests do not link Slint).
**Deviation: `vortexmc/ui` was NOT `git rm`'d.** `vx-ui` compiles in its stylesheets, icons sprite, fonts, `mark.svg`, the Crit pattern art and `js/i18n` with `include_str!`/`build.rs` from that folder (and its tests read `js/components`), and this task may not touch `crates/vx-ui`; the Python oracle tests (`tests/test_*.py`) also read `index.html`, `js/` and `css/`. Moving the assets to `crates/vx-ui/assets` and deleting the JS tree is a follow-up for after the vx-ui sessions end. `ui_wiring`/`ui_contract`/`js_api_names` stay (static scans of that tree against the Rust registry).
Case maps: `test_webview_smoke.json` removed; three cases that mapped to the deleted UI-server test are `na`.
**2. Version 1.2.0** (`Cargo.toml`, `Cargo.lock`, `vortexmc/__init__.py`, `vortexmc/ui/changelog.json` regenerated by `packaging/sync_whatsnew.py`, CHANGELOG `## [1.2.0] - 2026-11-22`). `cargo run -p vx-home --bin vx-release-notes -- --version` prints `1.2.0` and the notes section parses (exit 0). The updater only offers versions newer than the installed 1.1.0.
**3. Installer.** Icons copied to `packaging/icons/` (`SetupIconFile`, `build_appimage.sh`, `xtask package`, `tools/make_icon.py`, README all point there). `vortexmc.iss`: AppId and `{autopf}\VortexMC` unchanged (upgrades the Python install in place), WebView2 bootstrapper and `[Code]` removed, new `[InstallDelete]`: `{app}\_internal` (PyInstaller 6.22 layout of 1.1.0: interpreter, DLLs, the old `ui/`), `{app}\ui`, `base_library.zip`, `python*.dll`, `*.pyd`. Player data is in `%APPDATA%\VortexMC`, never in `{app}`. The old install's `LICENSE.txt` is overwritten by the new one.
**4. CI** (`.github/workflows/build.yml`): no Node, WebKitGTK, GTK, soup, JSCore, xdotool or WebView2; Linux build deps are `pkg-config libdbus-1-dev libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev liblzma-dev` (found from `cargo tree`: `libdbus-sys` via the keyring crate, `yeslogic-fontconfig-sys` via Slint's font stack, `lzma-sys`; winit/xkbcommon/wayland/x11 load their libraries with dlopen at run time) plus `libfuse2` and `appimagetool`; packaging is `cargo xtask package --native`; Python only where the oracle tests and `sync_whatsnew.py` need it. The Windows check leg builds `vx-shell --profile fastrel --no-default-features --features native` (release profile minus fat LTO, same code and cfgs) as the compile proof before the package job.
**5. Windows compile check: NOT RUN.** No Windows target is installed here (`rustc` sysroot has only `x86_64-unknown-linux-gnu`, no rustup, no cargo-xwin) and none was installed. Windows-only code (`tray_win`, `taskbar`, `discord_ipc`, `spawn_installer`, the Windows `cfg` in `app.rs`/`native.rs`) was not edited except the `app.rs` tray-icon lookup, which still reads `assets/vortexmc.ico` beside the exe. The first Windows compile is the CI check leg.
**Never run:** the Windows build, the installer, the upgrade over a Python 1.1.0 install, `appimagetool`, the AppImage, `xtask package` end to end, the CI workflow itself.
**Gates run:** `cargo fmt --check` clean; `cargo clippy --workspace --all-targets --locked -D warnings` clean (compiles vx-shell and every test target, 8 min); `python tools/rust_ledger/check_cases.py` ok; python `test_packaging`, `test_release_notes`, `test_whatsnew_in_step` pass (`test_alive` fails the same on the port branch before this work). **NOT run:** `cargo test` (workspace and vx-shell) and `cargo xtask uiledger check`: the owner disabled builds (`cb.sh` refuses) while this was queued, so the orchestrator's integration build must run them. The deleted vx-shell tests are the only ones removed.

## 2026-11-22 Owner bug report B1 (Prism landing, click twice, Crit popups and rows)
Reproduced on the real window (release d40e11d binary, mouse.py uinput) before fixing; fixes verified on the real window with the build of 10:32 except where noted.
**Click twice (everywhere):** a `FocusScope` drawn above a `TouchArea` takes the first pointer press to grab focus (`FocusScope::input_event`, i-slint-core 1.18.1: accepts the press when `focus-on-click` and not yet focused), so the button's `clicked` fired only on the second click. Fix: `focus-on-click: false` on every leaf FocusScope (kit, bodies, instances, u6, pages_u4, leather home); keyboard focus is unchanged. Verified: Downloads popup Close closes on the first click (default layout), Prism VortexMC menu, Settings Cancel.
**Prism landing:** Prism starts on `#/instances` (its main window: toolbar plus instance list and bar); Home is only a page of the "VortexMC" menu (`#/home`, a host window with Close). Closing a host page goes to `#/instances` (`behind()` maps `#/` for Prism). Close no longer leaves the window on Home. Not reproduced: the owner's "Close opens Settings".
**Popups:** `AnchoredPopup` converts the trigger's window rectangle to its own layer's coordinates (`absolute-position`), so a popup placed under a top bar or rail opens under its button. The Crit/Leather Addons kind select was a hand-placed menu with a hardcoded y (about 80 px low): now an `AnchoredPopup` (committed c6b15aa, NOT built or looked at). The Discover/Packs picker (`U6PickView`) is drawn on the window layer, so Crit/Leather's instance picker opens (verified, list under the button).
**Horizon rows:** rows without a picture draw a one-letter tile (`RowSpec.letter`); the tick box is `bare` (its "Turn on x" label is the accessible name only). Not seen on screen (no Horizon instance seeded).
**Not done (builds disabled by the owner):** fastrel rebuild for the Crit kind select, clippy -D warnings, `cargo test -p vx-ui` (prism_bars/Behind tests may assert the old `#/` Home entry), `cargo xtask uiledger check`, merge into the port branch. The orchestrator runs the integration build.

## 2026-11-22 C6 Crit Import page, Capes and My-skins (branch `c6-residual`, UNBUILT: builds were disabled by the owner mid-task)
Written against `Importinstance.png`, `CapesCarousel.png`, `SkinImport.png`; clippy `-D warnings` on `vx-ui` passed once before the last two small edits (harness step in `shell.rs`/`uishot.rs`); no test run, no shot, no `uiledger check`. Treat as unverified until the integration build.
**Done in code:** (1) Crit Import is a page: `CritImport` (`layout_crit.slint`) draws the wizard's Loading / NoSources / Sources screens in place of its dialog (`Form::import_page`, `u6view::import_page`, `CritData.import-open`); title "Import" in the bar (`LayoutTheme.title-over`); "Use custom folder" and "Rescan" are the wizard's `folder` / `again` presses; a row per source opens the wizard's preview (still a dialog from there on); a "From a file" block holds the instance zip and modpack file imports (`WizardCmd::FromPack`); leaving the route closes the wizard; the Crit Import button opens it directly (no menu). (2) Capes cards are 220 px with a 234 px pitch, 130 px picture, no second line, 34 px Equip button with a check, "No cape" shows an X tile. (3) My skins ends in the dashed "New skin" card (198 px when it is alone; saves a picked PNG; the picker is still the `VORTEXMC_SKIN_FILE` stand-in, there is no file dialog yet). (4) `critlayout.skins_sub` now reads like the reference. (5) Harness: `uishot skin,ui-capes,ui-mine` selects the Capes tab / My skins view.
**Not done / left:** Prism (every P7 item is a logged true limit; Edit Instance pages other than Mods are a rewrite). Addons instance-picker popup not compared. After a source is picked the next wizard step is a dialog over the Instances page (the page is not drawn behind it). Cape pictures use the catalog texture as the existing code draws it: not compared to the reference art.

## 2026-11-22 Crit New instance and View addons (branch `crit-addons`, UNBUILT: builds were disabled by the owner mid-task)
No cargo run, no shot, no clippy/test/`uiledger check`; treat as unverified until the integration build.
**Done in code:** (1) Crit New instance no longer has the "Use Crit Client" row (we do not ship that client). (2) The View addons dialog is the one place for Mods, Resource packs and Shaders: the tab bar sets `LeatherData.addons-tab` and calls `field-act("addons", n)` (`crit_addons_tab` in `pages_u5/tabs.rs`); pack tabs load `packs_view`, filter with the dialog's Filter field and draw `CritAddonRows` (icon, name + version, file, eye toggle, remove) so no second page or column exists. The old packs page is still reachable from Leather (its tabs keep the old navigation). (3) The header count follows the filter (listed rows). (4) `uishot big-addons` opens the dialog on the 300-mod seed instance.
**Cap (item 3):** no explicit limit in the code: the row window is scroll ± 600 px (about 30-40 rows built at once), `mod-total` is the full list. The Crit `CritAddonRows` Flickable had no explicit size and did not report its height on init (`mods_view` stayed at its 600 default until a resize); both are now set. If the real window still stops at 30-40 rows when scrolling, look at the `changed content-y` re-render threshold (80 px) in `on_tab_scrolled`.
**Other layouts:** Leather uses the same dialog (`LeatherViewAddons`) with the generic `RowList`, same windowing, so the same fix is not needed there beyond this note; Prism/XMCL use their own tables (`PrismData`, U6 lists), not read for truncation.
## 2026-11-22 Q1: HiDPI 150%, keyboard-only, long lists, sweep leftovers (real window, SLINT_SCALE_FACTOR=1.5, uinput keyboard/wheel)
Full list: side-session-notes `q1-qa-defects.md`. **HiDPI 150%** (1350x900 and 1500x960 physical, five layouts, seven routes): crisp text and icons, no new clipping. **Fixed (code only, NOT built or re-shot: the owner stopped builds; the Slint compiled in a build-script check):** the shell `FocusScope` now owns the keyboard from the start and wraps the palette, dialogs and menus (Ctrl+K / Ctrl+, / Esc worked only after a Tab; palette Esc/arrows/Enter were dead); Esc closes the dialog, the sign-in dialogs and the route modals; `?` opens the shortcut list (`TextFocus` global set by the kit's text field replaces the always-true `typing`); `DialogFrame` takes focus on open (Tab starts inside); Instance Content/Screenshots/Console lists went blank after ~12 wheel ticks (`on_tab_scrolled` compared with the previous event, so 50 px steps never reached the 80 px threshold: it now keeps the last drawn offset); live window resize now repaints the chrome (Prism Settings dialog kept its 690 px height, compact-rail rule ran only on navigation); Instances toolbar fits at 900 wide; instance tab strip scrolls sideways; mod badge capped at 170 px and the name column keeps 140 px (XMCL/Crit "quiet-c..."); Crit hides the instance modal while New instance is open; Leather source switch fits "CurseForge".
**Checked fine:** 600-card grid, 500 worlds, Discover scroll; XMCL Settings nav scrolls with the wheel (no scrollbar cue); Prism Home chips at 900x620 fit.
**Left / unverified:** rail items are not Tab stops (keyboard navigation is the palette); first-click-ignored popups (b1 owns it); XMCL Ctrl+, after Tab failed before the fix, retest; news with 500 entries and soak not run; Prism table keys (Ctrl+A) not exercised.
## 2026-11-22 Live preview in slint-viewer (`tools/preview.sh`, no cargo)
**Why:** one UI change cost a 10-minute, 10 GB rebuild. Owner order: iterate in a live preview, build only at integration.
**How:** `slint-viewer` (1.18.1, software renderer, `~/.local/bin`) loads the REAL `crates/vx-ui-slint/ui/shell.slint` (`--component AppWindow`). `--load-data` sets any global property from JSON, so the Rust-filled data (pages, labels, chrome) is replaced by mock JSON from `tools/preview/scenes.py`; no production `.slint` default or behaviour changed. Two things Rust does that the viewer cannot: (1) `IconSet` callbacks (icons are drawn by `icons.rs`): `tools/preview/gen.py` writes a derived tree `tools/preview/.cache/ui/` = copies of `ui/*.slint` with only `kit.slint`'s `IconSet` replaced by a stub that returns the Lucide sprite SVGs (`@image-url` chain). The copies are resynced every 0.3 s (symlinks were tried: the viewer's file watcher misses edits made through them). (2) Windowed lists (Discover cards/rows) get their x/y/w/h from Rust: `scenes.py` lays them out the same way.
**Limits:** callbacks do nothing, images from the network/jars are a flat tile, hero artwork and wallpapers are blank, text comes from the scene (not i18n), so new Rust-driven properties show blank until a scene sets them (`PREVIEW_FILL=1` fills every unset text/list with placeholders). Rust-side changes still need the orchestrator's integration build. See `docs/native-ui/LIVE_PREVIEW.md`.

## 2026-11-22 One View addons dialog for Crit and Leather (branch `crit-addons`, UNBUILT; slint checked in the live preview at 900x620 and 1600x900)
`LeatherViewAddons` now draws the same content on both layouts: tabs Mods / Resource packs / Shaders with counts (`LeatherData.addons-counts`; both pack lists come from one `packs_view` call, asked once when the dialog opens), Filter, the listed-row count, bulk buttons (Update all, Check for updates) on the Mods tab, and `CritAddonRows` rows (icon, name + version, file, status chips such as "Update available" / "Not from Modrinth or CurseForge", per-row update, open page, change version). Leather no longer uses `RowList` or the old packs page for this dialog; pack tabs switch inside it. Rust: `pages_u5/tabs.rs` (`crit_view`/`crit` now include Leather; badges and the update action kept on rows; counts; one-time pack preload), `prism_tabs.rs` (`packs_tried`). Preview: scene `leather addons`, richer mod rows. Not built: the Rust parts, pack-tab rows and the 300-row scroll are unverified. The full-page (non-dialog) Content tab is unchanged.
## 2026-11-22 Horizon card alignment follow-up (b5-horizon-align, NOT BUILT, not merged)
Card rows: 3 px between a title and its description/sub/mono lines (u6.slint spacing, matched by `height_at` in snap.rs); a tick box beside text and buttons (Auto-update on launch) is centred with them instead of top-aligned. Not changed: tab label inset (moving TabsRow would also move its underline; needs the live preview), the build log (box already uses the card padding; nothing off seen in the before shots). Unverified: no compile, no preview.

## M1 Default (VortexMC) layout modernisation (branch ui-modern)
Owner items 1-7, done in `crates/vx-ui-slint/ui/{u6,instances,pages_u4}.slint` plus small Rust feeders. Checked in the live preview (`tools/preview.sh`, scenes `discover`, `discover-target`, `discover-more`, `discover-versions`; shots in `shots/ui-modern/`), no cargo.
- **Discover filters:** one `FilterPanel` (titled select boxes, a switch row for "Show incompatible results") in a card with a count badge; the same component serves the narrow-page drawer. Rust (`u6view.rs`) splits each "Heading: value" filter into the new `U6Filt` rows.
- **Popups:** `U6PickView` is the one menu style (header, hover row, tick on the selected row, icons, shadow). Install-target rows split "name · loader · Minecraft x" into title and second line. The per-mod "..." menu opens right-aligned under its button (`pick-end`). Its entries stay Versions and View online, as in the webview (`results.js`); only icons were added.
- **Target card:** accent tile, "INSTALLING TO" eyebrow, name and detail on one line.
- **Versions modal:** `version` dialog block (wide modal): name, Release/Beta/Alpha badge, facts, "Fits this instance" or the not-listed reason, and an Install button that calls the same `run_install` as the card's Install, disabled with the reason when incompatible. `Blk`/`U6Block` gained `note` and `btn`.
- **Accounts:** the "Other players" count is a 24 px round badge (it used to stretch across the row).
- **Java tuning:** radio groups with descriptions render as option cards. The perf-preset radio now puts titles in `options` and descriptions in `variants`; Prism still shows "title — description".
- **Home hero:** taller (420-760 px), Launch 260-280 px, and the skin render is resized to the hero (`figure-size`, capped 720x640).
Not verified: Home hero art and Accounts/Java cards in the preview (Rust-drawn or no scene yet), real click-to-download in the versions modal, clippy and tests (orchestrator's integration build). The "Release" badge text is a literal with no locale key. Webview parity note: the webview versions drawer also has a Show-versions filter (all/releases/beta/fits); not added here.
- **M1b (owner follow-ups):** Home hero scales with the window (Launch row height from window height, widths from the hero width, padding/spacing clamped, render capped 1000x900). Change icon dialog is an icon grid (7 per row, ring on the current one, name caption on hover/selection; `IField.icons` = Lucide sprite, `IField.keys` = pixel block key; Rust `icon_dialog` fills them, selection callback unchanged). Horizon progress check marks are centred in their circles (one shared component, so all layouts). Preview scenes: `icon`, `horizon`. Unverified: block pictures in the grid (preview draws flat tiles), real Home render size.

## 2026-11-22 XMCL rounding, pictures on first open, CurseForge caption (no build run)
- **Radii.** The references use roughly: dialog 28, tiles and cards 12-16, selects and search 10-12, outlined fields 6-8, chips and buttons full pills. XMCL now sets the shared `Theme` radius tokens (14 / 10 / 24) in `shell_layout::paint_skin`, the same place Prism sets 0; every other layout gets its theme values back there (before, leaving Prism kept its 0). Rail item, dialog shadow, Discover select/search/source tiles are fixed values where a token would be wrong (the rail square must not become a circle).
- **Software renderer facts** (found in the preview, same renderer as the app): `clip: true` does not follow a parent's rounded corners, and a gradient fill ignores the radii. So a picture or panel inside a rounded card rounds its own corners (`border-top-left-radius` etc.), and a gradient that reaches a corner stops short with a solid rounded strip of its last colour. Done for the Discover Latest tile and Trending panel, the News panel, and the instance card's skyline (all layouts).
- **Pictures on first Discover open.** Grid, Trending and Latest ask for ~40 pictures at once; each is a thread with an 8 s timeout, and a failed fetch stayed cached as "no picture" until the page was left. Now at most 6 fetch at a time, a failure is retried once, and every new search (source, tab, query) forgets failed pictures. Cause is inferred from the code, not reproduced (needs the owner's network).
- **CurseForge disabled** = `configured.curseforge_api_key` is false, i.e. the build has no `VORTEX_CF_API_KEY`. XMCL's Discover now says so under the source tiles with the existing text "CurseForge is not configured" (`U6Data.xd-cf-note`).
- **Horizon mods pictures.** Already in the port head (3a4bcc6: `row.thumb` / letter tile); the owner's screenshot 37 predates it. Shaders go through the same `hz::mods::row`.
- `tools/preview/scenes.py` from the port head had three `PAGES` dicts (a bad textual merge), the last one dropping every Horizon scene; they are now one dict.

## 2026-11-22 Owner items 40-46 (branch `crit-addons`, UNBUILT; slint loaded in the live preview, Rust not compiled)
**Done:** (1) Crit/Leather View addons tab labels are fixed: `render_crit_packs` no longer overwrites `IData.mods-title` (that made the Mods tab read "Resource packs"); pack rows now draw their own icon (`image`/`sun`) instead of the puzzle. (3) Crit New instance: with Horizon chosen the form shows the build channel choice (Nightly | Native, the dialog's `channel` field, `IData.field-chose("dialog", "channel", i)`) above the existing "channel cannot be changed" note; the other layouts' create flows use the generic dialog, which already has the `channel` choice. (5) The "Leather Client" tag is gone from Leather's top bar (`tag: ""`, the pill draws only when the tag is non-empty). (6) Leather's rail has its own Horizon item (zap, `#/horizon`); Servers is `#/servers` (the generic Servers page) and no longer covers `horizon` (`layouts.rs`: `leather_items`, `href_for_in`).
**Not done:** (2) Crit top bar and pill: the account pill matches `Createinstance.png` in a zoomed crop (same shape and position within 4 px), so I found nothing to change without a clearer description. (4) Horizon mods inside the Leather instance modal: the Horizon mod list/browse is a U6 page (`pages/hz`), not a data model the modal's rows can show; it needs Rust (list the instance's Horizon mods into `IData.mod-rows` in `render_mods` when `p.horizon`) and was not attempted blind.

## 2026-11-22 Horizon mods: why there were no pictures, and the Add mods button
- **Root cause of "no pictures", found in the data, not guessed.** `~/.local/share/vortexmc/horizon/registry/index.json` carries an `icon` for all 165 projects (`https://horizon-rust.github.io/horizon-mods/icons/<id>.png`; chop, customhud, jei, waypoints, zoom, daybreak, lumen all have one; the URL answers 200 image/png). The rows did get `thumb` = that URL and the loader did run, but `vx_net::icon_cache::IconCache` (the only picture source of the native UI) allows only `cdn.modrinth.com` and `forgecdn.net`, so every Horizon fetch returned None and was cached as "no picture". The webview showed these straight from the host under its CSP, which is why it worked there. Fix: the host is on the allowlist (`icon_cache.rs`, and the Python twin `services/icon_cache.py`; https only, no redirects, png/jpeg/webp/gif, 1 MiB, unchanged). Not run on the real binary (needs a build); the next integration build should show the registry pictures.
- **Pictureless rows never look bare any more.** A mod added by the user (not in the registry) has no icon. The shared U6 row (`RowIcon` in `u6.slint`, used by the plain, card and Prism rows) draws the picture, else a tile of one of eight colours picked from the name (`u6view::tile_tint`) with its first letter, or the sun glyph for shader packs. The letter is now always set, so a failed fetch falls back to the tile too. The View addons dialog (Crit and Leather) draws the same tile; it still has no network pictures for Horizon rows (its picture pipeline reads jar files).
- **Add button.** The Horizon mods page header is now `+ Add mods` (primary) and `Export as .hpack`; Add mods opens a menu under itself with Browse Horizon mods, Add file and Add folder (the handlers are the old toolbar ones). That page is also the default layout's Horizon instance Mods tab. The Crit/Leather View addons dialog gets a primary `Add mods` (Discover for the instance) and, for Horizon instances, `Add file` (opens the Horizon mods page, where file and folder are offered).

- **M1c Home hero (second pass):** the figure render was sized only by a callback that can fire before the figure exists, so on a fresh Home it stayed 300x260 (`ui_u4.rs`: `home_px` remembers the size; a new figure takes it). Render = min(rect w, 1100) x min(0.88 x rect h, 1000), figure fit 0.95; hero height clamp(440, 0.76 x window h, 880); title group centred and its type scaled by clamp(window h / 760, 1, 1.6); Launch row scaled from the window. Expected figure height about 195 px at 900x620, 335 at 1484x927, 380 at 1920x1080, 415 at 2560x1440 (derived, not measured on the real binary: the shared display was crowded by other sessions' windows). Needs the integration build to confirm.

## 2026-11-22 View addons dialog: roomier tab pill (branch `crit-addons`, UNBUILT; slint checked in the preview at 900x620 and 1600x900, Crit and Leather)
The dialog is 840 px wide (was 700; still capped by the window), the three tabs are 176 px each with 4 px padding and a 10 px icon gap so label and count breathe, Filter sits beside the pill at 800 px and wider and on its own line under it below that (everything under it moves down 52 px via `LeatherViewAddons.dy`). Pack and Horizon rows are unchanged.
- **M1d Home hero (third pass, measured):** real binary at 1488x959 (grim, 4bd6e67): figure 285 px tall in a 396 px render at fit 0.95, so the model keeps about 28% margin inside its bitmap (pose, tilt, perspective); the earlier "fit x render height" derivation was wrong by that factor. Now: fit up to 1.3 (`Figure::new` clamp, home zoom 1.1 gives fit 1.17), the render is the whole free rect minus a 36 px strip for the name tag (Image fills it), hero height clamp(440, 0.84 x window h, 1300), title group type scaled by clamp(window h / 700, 1, 1.9) with a 1.3 title multiplier, Launch row height clamp(54, 0.085 x window h, 104) and width clamp(220, 0.36 x hero w, 480). Stats tiles: 100 px high, 16 px padding, label wraps (no "Mods install..."), value 27 px, 12 px gaps. Expected figure about 0.89 of the render height (estimate, not measured on the new code): roughly 410 px at 1488x959, 300 at 900x620, 520 at 1920x1080, 690 at 2560x1440. Other-size grim shots were spoiled by other sessions' windows on the shared display.


## 2026-11-22 Leather Servers page was empty (branch `crit-addons`, UNBUILT; slint seen in the live preview only)
Cause: after Servers became its own route (`#/servers`) nothing drew it outside Crit: `PagesU4` handles Home, Accounts and Skin only, and `HomeServersCard` (the Servers list, Refresh, Add server, Join, remove, ping bars; data from `list_home_servers`/`ping_home_servers` in `ui_u4.rs`, loaded at start) lives on Home. Fix: `ServersPage` in `pages_u4.slint` (the card in the 980 px column) drawn for route `servers` when the layout has no page of its own (`!home-custom`). Crit keeps `CritServers` (matches `Servers.png`: Crit's page is the hosted-server empty state, VortexMC has no hosting backend, so nothing to list there). Not run on the real binary (builds disabled); preview scene `leather servers` added. Servers data is loaded once at start, not on entering the page.


## 2026-11-22 Home "Latest changelog" and News carousel show the newest release (b6-changelog-live, NOT BUILT)
Cause of the old v1.0.7 card: `bundled_changelog` read the compiled table in `whatsnew.rs`, which stops at 1.0.7 ("later entries are in changelog.json", which nothing in vx-ui read), and the one live lookup asked the releases feed only for the running version. Now: `bundled_changelog` reads `vortexmc/ui/changelog.json` (embedded, plain English; exact version, else newest not newer, else the compiled table), so 1.2.0 shows offline. Home also calls `get_release_notes("latest")`: `vx_home::ReleaseNotes::get` answers the highest-version entry of the GitHub releases Atom feed it already fetches (6 h cache, 1 h retry, offline/no release/rate limit = null, bundled entry stays; runs on the bridge thread, never the UI). The XMCL carousel and Crit/Leather cards read the same `home.notes`. No new dependency, no token. Unverified: not compiled, not run on the real window.
- **M1e Home figure head cut (fix):** owner "split head" at ~1120x750 was the figure rendering taller than its bitmap: the figure is fit x render height, and zoom 1.1 gave fit 1.17, so the top of the head (hat/hair layer included) and the feet were sliced flat at the bitmap edge. My M1d claim that the model keeps ~28% margin was wrong (the free rect was ~300 px, not the ~400 I assumed; the 285 px figure was fit 0.95 x ~300). Fix: home zoom 0.85 (fit 0.90), `Figure::new` clamp back to 0.95; more room instead comes from the hero height (window height - 110, up to 1300) and a 30 px name-tag strip. Measured at 1120x750 on the real binary (build with zoom 1.1): head top cut flat at the bitmap top edge, feet at the bottom edge, bitmap 264 px high. Not measured after the fix (no build).

## 2026-11-22 20:30 Wrap-up: final tree and cleanup (owner's request)
- This branch (`claude/vortexmc-native-ui-port-af066c`) is the final Rust rewrite tree: the shared integration branch was merged in (c78be59). Every other session branch was already contained in it.
- Removed the finished worktrees (`git worktree remove`, no force, branches kept). Two had only untracked `docs/native-ui/` copies: saved to `/home/pablo/VortexMC-old-worktree-leftovers/` first. Kept two with real uncommitted changes (`sidebar-scaling-issue-df3438`, `sonnet-phase-review-gate-1dc177`) and `/mnt/storage/vortexmc-ui-test`.
- The build cache (`target/`) moved from the shared tree to this one. Python 1.1.0 backup: `/home/pablo/VortexMC-python-1.1.0-backup.tar.gz`, branch `python-legacy`, tag `python-1.1.0`.
- Archived the finished sessions (the sidebar-scaling one is pinned, so the app refused).

## 2026-11-27 UI scaling before 1.2.0
- **Owner's symptom** (photo, 2026-11-27: Windows, old web UI): the sidebar highlight sits above the selected "Settings" row. That pill was positioned from measured DOM rects (`glide.js`). The native rail has no measured pill: `NavItem`'s own background is the highlight, so it cannot drift. Preview at OS scale 100/125/150% (`SLINT_SCALE_FACTOR=1.25 tools/preview.sh --shot vortex settings ...`) lines up.
- **Separate native bug, from the code:** the zoom (`ui_scale` x monitor scale) was read once at boot, so the slider did nothing until restart; at boot it changed Slint's scale factor without a new size (Slint does not re-lay out on `ScaleFactorChanged` alone); a monitor scale change dropped it; the resize path laid the chrome out in unzoomed pixels; a minimize (0x0) set it to 50%.
- **Fix:** one `apply_zoom` in `shell.rs`, called from `paint` (every look change) and on resize: scale factor and `Resized` together. A monitor scale change repaints afterwards.
- **Rule:** an enlargement also stops where 600 tall would not fit (the 900x600 minimum grows with the zoom, e.g. 1366x768 at 125%), never below 100%.
- **Checked:** `theme::` tests; Linux real window (debug build, empty temp home) at monitor scale 1/1.25/1.5 (`SLINT_SCALE_FACTOR`) with UI scale 100 and 130: the page fills the window, the highlight is on its row. Not checked: the slider changed live, a real monitor-scale change, anything on Windows.
- **Left:** the skin figure bitmap is rendered at logical size, so it is softer above 100% (not a placement bug).

## 2026-11-27 UI rework started (Stage B), before 1.2.0 ships (NOT BUILT; checked in the live preview)
Owner asked to start now. Branch `claude/ui-polish-1-3-ca3612`: no version bump, not merged into the final branch or `main`.
- **Working defaults until the owner decides:** software renderer kept; Prism, XMCL, Crit, Leather stay 1:1 (motion and
  performance only); visual overhaul applies to the VortexMC layout. Style directions Ember, Graphite (recommended) and
  Aurora are preview themes only (`STYLE_SHEET.md`).
- **Phase 1:** `SCORE_SHEET.md`, from code reading and preview; every timing is unmeasured.
- **Phase 2:** `ui/motion.slint` (`Appear`, `StateLayer`, `Spinner`). Entrances are gated by `Motion.enter`, set true only
  by `shell.rs` `run`, because a one-frame render (preview shot, headless golden test) would otherwise catch a fade at 0.
  Easings are written in `motion.slint` (Slint cannot expose an `easing` property). Durations stay `Theme.dur-*`.
  Shared components animate in every layout (motion only).
- **Not done on purpose:** exit transitions (needs delayed removal in Rust or kept-alive elements); entrances on list
  items (models are rebuilt, they would replay); `Elev` darkening fix and the layout defects (phase 4).
- **Checked:** `slint-viewer --check`; 21 layout/page shots pixel-identical to `ad71b57` with `Motion.enter` off; page,
  dialog, popup, toast and palette entrances seen mid-way and settled on a headless weston.
- **Unverified:** the one Rust change (`shell.rs`) not compiled; no clippy/tests; hover, press, tab and spinner motion not
  seen moving; frame cost of the fades; real window.
- **Tools:** nothing installed or downloaded (used the installed `slint-viewer`, `weston`, ImageMagick).

## 2026-11-27 Graphite chosen for the VortexMC layout (NOT BUILT)
Owner picked B Graphite. It is a native-only palette in `colorcore.rs` (`graphite(ui)`: theme `dark` and layout
`vortex`), set under the user's custom colours, tint and border strength. The webview CSS is untouched, so the token
ledger and JS colour fixtures (which carry no layout) keep their values. Accent stays the user's setting. Corner radius
is the setting times 2/3. Ember and Aurora preview themes removed. Unverified: not compiled; the golden screenshot tests
(`golden.rs`, `u9.rs`) compare vortex/dark against webview shots, and the largest channel difference computed from the
tokens is 8 against a tolerance of 14.

## 2026-11-27 UI fixes: shadow, clipping, lag (branch `claude/ui-fixes-1-3-305e37`)
- **Shadow (V1):** a Slint child paints over its parent, so `Elev` now repaints the surface above its shadow rects.
- **Clipping:** a Horizon row with badges is 22 px tall in `height_at` (not 20). Instance cards give the name the whole
  width; Play sits over the bottom right corner. This card is shared with Leather and XMCL's Instances grid.
- **Lists (L1, L3):** `models.rs` `sync`/`put` write into the model on screen. A tick box or switch breaks its own binding
  when pressed, so the pressed row is rebuilt (`renew`). Instance mod and screenshot pictures are made anew each draw and
  count as unchanged for the same row.
- **Skin figure (L2):** a `Job` takes the pixel buffer to a thread (a thread per frame, no second buffer).
- **Instances grid (L5):** windowed in Slint. Smooth wheel scroll needs no code (Slint's `Flickable` already does it).
- **Also:** Lite motion halves durations; the skeleton holds still under reduced motion; the command palette is as tall as
  its lines; unticked boxes of the VortexMC layout have a visible rim (the other layouts unchanged).
- **Not done:** wallpaper and flat-figure decoding off the UI thread (L6, once per change); V2/V5/V6 visual overhaul; M5.
- **Tools:** nothing installed or downloaded.

Check state at wrap-up (unverified): the first clippy run failed on `Image` held in the host's shared state (50 `Send`/`Sync` errors); the fix (a UI-thread cache in `u6view.rs`) was not rechecked, the second clippy run was stopped before it finished, and the `vx-ui` tests were not run. The merging session runs the full checks.

## 2026-11-27 Redesign stage 0: branches combined (`claude/redesign-base-752b3b`)
- **Combined:** the final branch (`72cc8ed`), `claude/ui-revamp-7e3949` (mockups and earlier UI fixes), then
  `claude/ui-fixes-1-3-305e37` (`4cf7573`). One conflict, in this file; both sections kept. Spec: `REDESIGN.md`.
- **Test fixes:** the Horizon server tests answer the `get_paths` call the info line makes; the changelog test expects
  1.1.1 (bundled since the merge of main) for 1.1.5; the Crit input's chevron got a role, name and default action (no
  visual change); the plural test no longer picks a random key (some singulars carry no number, so it failed by chance).
- **Changelog:** unchanged. `changelog.json` holds six hand-kept 1.2.0 items; `packaging/sync_whatsnew.py` (run by
  `cargo xtask package`, and by any direct call, even `--help`) cuts it to four.
- **Checks:** fmt, clippy -D warnings, workspace tests (1726 passed), `check_cases.py`, `uiledger check` pass.
- **Still failing:** `ledger check --upto 8`, 13 problems, as on the final branch: `todo` rows for Python test files
  whose cases were never all ported or matched (`test_accounts_instances`, `test_console_feed`, `test_elyby`,
  `test_elyby_launch`, `test_local_skins`, `test_microsoft_flows`, `test_open_folder`, `test_owner_gate`, `test_perf`,
  `test_perf_feel`, `test_prefetch`, `test_security_center`, `test_trust_features`; each row's notes say what is
  missing). Closing them means porting those tests (rewrite backlog, outside the redesign); rows were not re-marked.
- **Tools:** nothing installed or downloaded.

## 2026-11-27 Redesign stage 1: look, top bar, Home (`claude/redesign-stage1-d95181`)
- **Colours:** the VortexMC layout's dark and light are mockup A's (`colorcore.rs` `CINEMA_*`, replacing Graphite and its
  tighter corners). Amoled, glass, high-contrast and the other four layouts keep theirs; custom colours, tint and accent
  still apply on top.
- **Top bar:** VortexMC always draws one top bar (`layouts.slint` `VortexBar`). The saved "sidebar / top" and compact-rail
  settings, and the palette's "collapse the rail" entry, now do nothing in this layout: remove them in stage 5. The look
  switcher and the bell stay (the mockup has neither; both were reachable from the old bar). Skins became a bar item. A
  saved tab order or hidden tab is respected. The bar shows no page title or parent crumb: the parent stays selected.
- **Horizon in the bar:** the current code has no availability check (it shows unless hidden in Settings); unchanged.
- **Home:** mockup C's tiles. Kept under the mosaic because nothing replaces them yet: the servers card (until stage 3),
  the downloads/running card while something runs, the community link. Gone from this layout: the instances list (now
  "Recent"), the stats tiles, the tip of the day, the Horizon card (it is in the bar). Mod count and updates are the shown
  instance's. "Update all" updates Java mods; a Horizon instance's button only opens its mods (an update can need a
  rebuild). "Recent" opens the instance; the hero's round button still switches which one Play starts.
- **Tile pictures:** six voxel scenes (`tools/preview/home_art.py`, 424 KB of JPEG), cropped, scrimmed and rounded at the
  tile's size by `home_art.rs`.
- **Play time:** `instances/playtime.json` holds `[ended, seconds]` of finished games for 15 days; the chart buckets them
  by local day. Old totals are not back-filled; a running game counts when it ends. On Windows the local offset is not
  read (`u5::pics::local_offset`, as for screenshot dates), so days break at UTC midnight there.
- **News:** the VortexMC Home asks for the installed version's notes (other layouts keep "latest"). The saved copy now
  keeps releases that dropped out of the feed and is refetched at once after an app update. "Check for updates" off still
  means no request: bundled notes.
- **Checked:** fmt, `clippy --workspace --all-targets -D warnings`, `check_cases.py`, `uiledger check` pass. Preview shots
  (`shots/redesign-stage1/`, slint-viewer with mock data, block pictures and figure drawn by Pillow); 30 Prism, XMCL,
  Crit and Leather shots (dark and light) pixel-identical to stage 0.
- **NOT checked:** `cargo test --workspace` did not finish. The run was stopped twice for RAM: compiling the `vx-ui` test
  build did not progress within the 4 GB cap set while the owner's VM runs. The new tests and the golden screenshot tests
  have never run. No real window, no app build.
- **Tools:** nothing installed or downloaded.

## 2026-11-27 Redesign stage 1b: layout check and UX audit (`claude/redesign-stage1b-b1e3d8`)
- **Layout check:** `crates/vx-ui/tests/layout.rs`, part of `cargo test`. Walks every element
  (`i-slint-backend-testing`) of a page at 900-1920 wide (including both sides of the top bar's breakpoints) at scale
  1.0, 1.25 and 1.5. Reports content (named text and controls, labelled pictures) that leaves the window, leaves its
  tile or control, is squashed, or overlaps other content, and required items that are missing. Allowed layering is
  written out (`LAYERS`, `Page::allow`); unlabelled artwork is not content. Stages add a page with one `PAGES` entry
  and its backend answers. Home (with the top bar) is the only page so far.
- **Not seen by it:** text cut without an ellipsis inside a box that is in place; unnamed controls; whether a button is
  well placed (that is the audit's job). Slint issue 13250 (wrong rectangles under `transform-scale` / rotation): the
  test refuses `transform-scale` in `ui/`; rotation is used only by spinners. Window scale factors are not affected.
- **Build:** `vx-ui` dev-depends on itself with feature `uicheck`, and `build.rs` keeps element names under that
  feature, so test and clippy builds carry them and release builds do not.
- **Audit** (VectorLab `ux-audit`, `spacing`, `page-patterns`; Home is pattern 4, Dashboard). Fixed: the look switcher
  drew a dark swatch on the dark bar and read as an empty box (now a palette icon and caret like the other tools); the
  instance switcher beside Play is 44 px, centred on Play, 8 px from it (was 60 px, 12 px); the news tile's and Recent's
  left edges are on the tiles' 24 px line; the week bars and the Mods button end on the same 16 px line; the preview's
  Instances grid used the wrong width and showed a cut fourth card (preview only, the app was right).
- **Left for the owner** (taste or a later stage): hero text sits at 28 px, the tiles below at 24 px (as in mockup C);
  icon buttons have no tooltips (the app has no tooltip part); the news date is faint; Instances: a running Horizon
  card's Stop button touches its badge at about 250 px card width, and the search field and filter chips are not centred
  on one line (`instances.slint` is shared with Leather and XMCL).
- **Player figure** (owner asked): the Home and Skins figures are drawn at the window's scale (monitor times UI scale),
  and again when it changes; they were always drawn at 1.0 and stretched. The tier caps are unchanged (normal 1.5, high
  1.25-2.0, low 1.0), so at 150% a frame has up to 2.25 times the pixels while it moves; a sleeping figure still has no
  timer, and slow machines still step down.
- **Glow:** `assets/home/glow.svg`, one soft ellipse tinted with the accent behind the Home figure, dark and light.
  The VortexMC Home only (Prism shows the same page without it).
- **Preview:** the figure in preview shots is the app's renderer built with plain `rustc` (`tools/preview/figure.py`);
  `PREVIEW_SKIN=<png>` wears another skin.
- **Found by the first runs, fixed:** with a 16-character account name the top bar ran off a 1240 px window (the search
  pill now shrinks to 160 px); the "Mods installed" tile was clickable without a role or name (stage 1); `u9.rs` wanted
  more than 300 golden regions, but the top-bar layout has no rail regions: 264 now, none differing.
- **Labels:** the app says "Launch" and "Skin" where the approved preview showed "Play" and "Skins" (mock data). The app
  is unchanged and the preview now says what the app says; whether to rename them is the owner's choice.
- **Checked:** workspace tests under a memory cap (`CARGO_INCREMENTAL=0`, `vx-ui` without debug symbols, `-j 1`): full
  run 1731 passed and the 3 above failed; after the fixes every integration test passed (929, `--test '*'`; unit tests
  not rerun, their code did not change). fmt, `check_cases.py`, `uiledger check` pass. `clippy --workspace
  --all-targets -D warnings` passed before the three fixes (a `.slint` change and test lines since). No app build, no
  real window; shots are preview renders.

## 2026-11-27 Redesign stage 2: Discover (`claude/redesign-stage2-b2ba21`)
Page pattern: List / Index (cards). VortexMC layout only: `Route::unified` is off under Prism, XMCL, Crit and Leather,
which keep their Discover (including the separate Horizon page of a Horizon instance).
- **One page:** tabs Mods, Modpacks, Shaders, Resource packs, Data packs, Horizon mods; loader pills Any, Fabric, Quilt,
  Forge, NeoForge, Horizon. The Horizon pill and the Horizon tab are the same view (its own type filter and sorts).
  Horizon is offered when at least one Horizon instance exists ("where available, as now"): with none there is nothing
  to install into. Without a Horizon target the registry is browsed through the first Horizon instance, and what it says
  about "installed" or "cannot" is dropped.
- **Filters are no longer locked to the target.** Picking an instance still presets version and loader; they can then be
  changed. Card tags speak about the target ("Not for this version", "Cannot go here"), not about the filters.
- **Install rules** (`pages::discover::verdict`): another loader, a loader-less instance for a mod, Java content into
  Horizon, Horizon content elsewhere, a Nightly Horizon target: refused, no "Add anyway". Same loader but another
  Minecraft version (also shaders, resource packs, data packs): refused with "Add anyway". Quilt takes Fabric builds,
  as before. A refused Install button stays awake and says why when pressed.
- **Backend:** the planner now blocks a build picked by id that names only other loaders (`wrong_loader`; it was a
  warning). New optional last argument `anyway` on `plan_content_install` / `install_content`: when no build fits the
  Minecraft version, take the newest one for the same loader, with the `incompatible_version` warning. Dependencies are
  chosen the same way. Python has neither; without the argument the answers are unchanged except `wrong_loader`.
- **No instance chosen:** a dialog lists every instance; ones that can never take the item are listed asleep with the
  reason. The page's target is not changed by that choice.
- **Horizon alert** after a mod, content mod or pack of mods: "Instances -> name -> Content, then Rebuild", with "Open
  instance" (today the instance's Mods tab; Content is stage 3). Nothing builds from it; the trust gate is unchanged. It
  is also shown for content mods, which may need no rebuild: the stage's rule says every Horizon mod.
- **Modpacks:** a Modrinth or CurseForge pack still makes a new instance. A Horizon `.hpack` still goes into a Horizon
  instance after its review, as before.
- **Short windows** (page under 620 px, e.g. 900x600): the filter card waits behind a "Filters" button.
- **Layout check:** Discover, its tabs, the target menu and the four dialogs are in `tests/layout.rs`, built from the
  real controller and flows over the scripted backend.
- **Audit** (VectorLab `ux-audit`, `spacing`, `page-patterns`, on preview renders). Fixed: the page sat on a 20 px line
  under the 24 px top bar; the result count did not share the title's baseline; the filters pushed the results off a
  900x600 window; refusal rows and dialogs had loose double padding; dialog list rows could not be reached by keyboard;
  a refusal with no "Add anyway" gave no way forward. Found by the layout check: a long dialog title pushed the dialog's
  close button out of the window (it now ends in an ellipsis, in every layout), so the install dialog's title no longer
  carries the project's name. Not checked: the VectorLab skills are web-oriented (no 375 px, no `ch` widths here).
- **Checked:** fmt, `clippy --workspace --all-targets -D warnings`, `check_cases.py`, `uiledger check` pass; workspace
  tests with `VX_REQUIRE_ORACLE=1`: 1743 passed, 0 failed, 1 ignored. No app build, no real window, no live sites;
  shots (`shots/redesign-stage2/`) are preview renders with mock data.


## 2026-11-27 Redesign stage 3: instance pages (`claude/redesign-stage3-5d7396`)
Page pattern: Detail (header, tabs, body). VortexMC layout only (`IData.grouped`); Prism, XMCL, Crit and Leather keep
their instance pages, and 28 preview shots of them (dark and light) are pixel-identical to stage 2.
- **Page:** `ui/vortex_instance.slint`. A header picture (the loader's Home scene, scrimmed), icon tile, name, state,
  "..." and Play; five groups as pills (Overview, Content, Saves, Diagnostics, Settings) and the group's tabs under them.
  The tab bodies are the existing ones; old links (`?tab=worlds`, `focus=console`) still open the same tab.
- **Content:** Mods, Resource packs, Shaders, Data packs, each with a count. Resource packs, shaders and a Horizon
  instance's Mods tab are the existing Packs and Horizon pages drawn inside the tab (same controllers, same trust gate,
  nothing builds by itself). The Packs and `#/horizon?instance=` addresses now open this page, so "Open instance" in the
  Horizon alert lands on Content. The Mods tab's "Open packs" card is gone.
- **Data packs:** new Rust bridge methods `list_datapacks` and `remove_datapack` (Python has neither). Listed by world;
  zips and folders with a `pack.mcmeta`; removal goes to the trash with Undo and waits while the game runs. Adding goes to
  Discover, which asks which world. No on/off switch and no "add a file" for data packs.
- **Horizon:** no Data packs tab (the backend refuses Java content for Horizon) and no Servers tab (as before). The mods
  tab shows what the Horizon instance page showed: version and channel, update, build and rebuild, mods, sets, configs.
- **Change icon:** the twelve block tiles of the mockup (`assets/blocks`, `tools/preview/icon_art.py`) beside a preview;
  nothing changes before "Use this icon". The tiles replace the flat pixel blocks everywhere in this layout. The sixteen
  line glyphs are no longer offered here (an instance already using one keeps it).
- **Dialogs:** in this layout the shared dialog frame has more padding, a larger title and a round close button.
- **Discover (stage 2 findings):** Horizon cards are "Install" (with icon) and "..." (Details, View online), so the
  download count fits; every card's Install is the primary button with the icon; the dialog that offers "Add anyway" is
  titled "Add X anyway?", a refusal stays "Cannot add X".
- **Audit** (VectorLab `ux-audit`, `spacing`, `page-patterns`, on preview renders). Fixed: header icon sat at the top
  while the text sat at the bottom; the name and meta were faint on a bright sky; the state chip was unreadable on the
  picture in the light theme; pack rows printed "Turn on <name>" beside the box and touched each other; tick boxes sat at
  the top of their rows; the console's Export button was off the toolbar line; settings fields had a different width on
  every row; mod rows used the old 1100 px cap to decide when to wrap.
- **Finishing pass (`claude/redesign-stage3b-d1efdf`, 2026-11-28):** clicking the tab on screen no longer reloads an
  embedded page; one clippy lint; the data pack strings moved into the `instance.` keys; `list_datapacks` and
  `remove_datapack` are named in `NATIVE_ONLY`, so the web UI's wiring tests do not expect them. New tests: the grouped page's tabs, counts and data pack removal (in the layout check), and removal through the bridge
  (refused while the game runs, to the trash, Undo).
- **Gates (2026-11-28):** `cargo fmt --check`, workspace clippy with `-D warnings`, `check_cases.py` and `uiledger
  check` pass. Workspace tests with `VX_REQUIRE_ORACLE=1`: 1740 passed, 5 failed, 1 ignored; after the fixes the failed
  targets (`vx-shell` shell and ui_wiring, `vx-ui` lib and layout) were rerun and pass, the others were not rerun. The
  layout check passes with the instance pages. Preview shots of Prism, XMCL, Crit and Leather (88, dark and light) are
  pixel-identical to stage 2. No app build, no real window.

### Unslop polish pass (polish mode: the approved look wins)
Screens: Home, top bar, Discover and its dialogs, the instance pages and their dialogs (preview renders). Unslop by
Damir Sokolovsky (@heydamir), CC BY 4.0.
- **Changed:** "Not from Modrinth or CurseForge" is no longer cut off in a mod row; "Add data packs" has the same
  compass icon as the other buttons that open Discover; the news tile writes its date out ("Nov 27, 2026") instead of
  `2026-11-27`.
- **Found by the layout check:** a field's long placeholder (Appearance's import path at 900x600) ran out of the
  window; placeholders now end in an ellipsis in every layout.
- **Preview data only:** Home's recent tiles show the new icon tiles the app draws; the "..." menu and versions scenes
  use the current Discover; the light themes set the ink on red buttons as the app does.
- **Suggested, not applied (would change the approved look or shared code):** "Continue playing" in sentence case; an
  arrow icon for the typed "→" in "All 7 →"; short dialogs leave a gap above their buttons (the shared height estimate
  `content_height`, stage 5); a shorter header on 600 px high windows; one toolbar style for Resource packs / Shaders
  and Mods / Data packs; the same row style and "Add mods" icon on Horizon's mods as on Java mods; Appearance's two
  buttons in one row.

## 2026-11-28 Redesign stage 4: the Horizon page (`claude/redesign-stage4-14c399`)
Page pattern: Dashboard with two tabs. VortexMC layout only (`u6host::unified()`); Prism, XMCL, Crit and Leather keep
their Horizon pages, and 88 preview shots of them (dark and light) are pixel-identical to stage 3.
- **Overview** (`pages/hz/overview.rs`, arranged over `runtime::snap`): setup card (buttons, track, whether the tools for
  Native builds are there or what is missing), one row per Horizon instance (build state, the worse of the problem and
  warning counts, channel, Minecraft, commit or Nightly, mods on, updates, the two worst findings, Open or Open
  Content), installed builds, disk use (Horizon folder, Horizon instances, free; measured after the first draw) and
  the limits. It calls `list_instances`, `horizon_native_view`, `check_health` and `get_storage_usage`: no download and
  no build.
- **Dedicated server:** the same server card and calls. The setup card shows on this tab only while no build is
  prepared.
- **Unreachable download:** a failed "Install" / "Check for a new build" with a network error stays on the page as a
  warning ("Horizon's download is not available" with the reason) until the next attempt. (After 1.2.1 the Nightly
  falls back to `dl.playhorizon.dev`, same release key, owner's yes 2026-12-03; native builds and mods do not.) On 2026-11-28 `api.github.com/repos/horizon-rust/horizon` and its nightly release, `horizon-mods` and
  `horizon-rust.github.io/horizon-mods/index.json` answered 404; the organisation itself answered 200.
- **Top bar:** Horizon shows only on computers Horizon publishes builds for (`layouts::horizon_available`). Signing in
  is not asked: the page is where a player without a licence learns how to unlock it.
- **Switches:** an on/off row of the Content tabs is the same switch as a Java mod's (resource packs, Horizon mods). The
  shader tab has no tick box in the app (Use / Turn off). Selection ticks stay check boxes, 20 px with the tick
  centred. The build option with a hint ("isolate") and dialog confirmations stay check boxes.
- **Content tabs:** resource packs and shaders are one card with heading, count and buttons, like Mods and Data packs. A
  Horizon instance keeps "Add mods" and "Export" in the toolbar above its cards (always in reach), now the size of the
  other tabs' buttons; "Add mods" is secondary with the compass icon: Rebuild is the only primary button. Its mod rows look like Java mod rows.
- **Other approved fixes:** instance Settings and Appearance rows are tighter; "Continue playing" in sentence case; an
  arrow icon after "All 7"; the instance header is 88 px under 560 px of page height.
- **Preview data only:** "Update Fabric API" on "Two copies of Cloth Config" and Appearance's "Change icon" / "Rename"
  buttons were mock data in `tools/preview/scenes.py`; the app labels each finding's button from its own fix and has no
  such buttons there. Both scenes now mirror the app.
- **Unslop (polish mode):** fixed pack rows' switch and picture off the text's centre line, and a section header's button
  touching the row below. Suggested, not applied: the server card says "Running, 20 TPS" twice and has two refresh-like
  icons; disk use values could stand at the right of their labels.
- **Gates (2026-11-28):** `cargo fmt --check`, workspace clippy with `-D warnings`, `check_cases.py` and `uiledger
  check` pass. Workspace tests with `VX_REQUIRE_ORACLE=1`: 1748 passed, 2 failed (a size string in a new test; the
  layout check), 1 ignored; after the fixes the two failed targets (`vx-ui` lib and layout) were rerun and pass, the
  others were not rerun. The layout check covers the Horizon page, the unreachable message and the server's two
  dialogs; the trust dialog is not in it. No app build, no real window, no live download. Builds ran in a
  memory-capped `systemd-run` scope: uncapped test builds got the desktop app killed by `systemd-oomd`.

## 2026-11-28 Redesign stage 5: Instances, Accounts, Skin, Settings, dialogs (`claude/redesign-stage5-9f7437`)
Page patterns: Instances = List (cards), Accounts = List, Skin = Detail, Settings = Settings. VortexMC layout only; the 88
preview shots of Prism, XMCL, Crit and Leather (dark and light) are pixel-identical to stage 4.
- **Instances** (`ui/vortex_instances.slint`, a page of its own; the shared `instances.slint` page stays for Prism and
  XMCL): title and count, one line of loader pills, search, sort and view (two lines under 900 px), cards with the loader's
  scene, the instance's icon and a round Play or Stop. A "Ready" card has no chip; other states put one on the picture. The
  "..." button is always visible. This fixes the Stop button touching the badge and the search and chips being off line.
- **Accounts, Skin:** a page title, 24 px sides, the other accounts in a titled card; the Skin figure has Home's glow, the
  library fills its card.
- **Settings:** the four groups stay. Long pages are split into titled cards (Interface / Tabs / Text and shape, Launcher /
  Tray / Discord, Skin on Home / Community, Java / Install Java, Motion / Sounds). The Navigation and Compact sidebar rows
  and the palette's "collapse the rail" entry are gone from this layout only; the saved keys are untouched.
- **Dialogs:** U6 dialogs are as tall as their text (the height estimate and the empty tick-box slot are no longer used
  here). An error page's "Try again" is as wide as its words.
- **Build profiles (owner's fix):** the stage 4 layout did not drop the selector; only the preview mock omitted it (it also
  invented a "Rebuild the game" card). The app already drew a `prep-profile` row. It is now a joined Performance / Dev /
  Release control with its note, in the card that has Rebuild and "Built as X, and you picked Y"; that card now comes
  before the long channel and versions card. Picking only saves the choice; a build still goes through the trust dialog.
  No other branch or worktree has a different version (checked every branch ahead of stage 4 and each worktree's
  uncommitted changes).
- **Server card:** "Running, 20 TPS" twice was preview data (the app titles the card "Dedicated server"). The two circling
  arrows were real: Restart has no icon here now.
- **Instance header:** a Horizon Native instance says what its build panel says (Needs rebuild, Not built, Build failed,
  Cannot build) instead of Ready. Instance cards on the Instances page still say Ready.
- **Overview rows:** each Horizon instance is its own inset tile.
- **Discover:** Horizon mods with no saved list say so, with the reason. Sources unchanged.
- **Unslop (polish mode):** nothing more to change. Suggested, not applied: Settings pages repeat their title as the first
  card's title (Launcher, Interface, Java).
- **UX audit:** fixed: an instance card could not be opened from the keyboard.

## 2026-11-28 Licence and Discord button (`claude/redesign-stage6-323aed`)
- **Licence:** VortexMC is all rights reserved (`LICENSE`). Cargo says `license-file = "LICENSE"`; the README and the
  notes that stated MIT follow. Third-party notices and other projects' licences are unchanged.
- **Discord presence:** every activity the native launcher sends has one button, "VortexMC" to
  `https://vortexmc.space`. The legacy Python app is unchanged.

## 2026-11-28 Stage 6 paused (WIP, owner will resume; `claude/redesign-stage6-323aed`)
- **Passed** on stage 5 (`2efdef9`) plus the licence and Discord edits: `cargo fmt --all -- --check` and workspace clippy
  `--all-targets --locked -D warnings`.
- **Never run** on this tree: workspace tests (including the new Discord button test and stage 5's edited
  `controls_write_the_same_keys` / `every_ledger_control_has_a_row_or_a_reason`), `check_cases.py`, `uiledger check`
  (stage 5's own uiledger pass predates the licence and Discord edits). No app build, no real window.
- **Licence and Discord:** applied (all rights reserved, `license-file = "LICENSE"`; one "VortexMC" button on every
  activity). `cargo xtask licenses` not rerun.
- **Screenshots:** the owner approved `shots/redesign-stage5/` and the app build once the gates pass.
- **Two small fixes, not applied** (other four layouts unchanged):
  1. Instances cards "truncate" the third line only in the preview: `tools/preview/scenes.py` `vortex_instances` hard-codes
     "3 mods · 2 worlds · played 2 days ago"; the app writes `u5::card::meta_line` (e.g. "2.4 h played"). Fix the mock.
  2. Horizon build card, unified layout only: a `grouped_rows()` over `pages/hz/channel.rs` `Card::rows()`, used by
     `u6host/u8host.rs` `mods_snap`: drop the "Build" header and the group and pinned notes, put `channel.pinned` under
     the "Horizon" head, drop the per-row channel badge, mark the build in use `appearance.in_use` with no button, label
     the others `packs.use` (ids and actions unchanged). Add a test; make the preview scene use the app's strings
     ("Newest installed", "Now {title}"); send both new screenshots.
- **Remaining, in order:** apply the two fixes; clippy; `VX_REQUIRE_ORACLE=1 cargo test --workspace --locked
  --no-fail-fast`; `check_cases.py`; `cargo xtask uiledger check`; commit and report; app build (`--profile fastrel -p
  vx-shell --no-default-features --features native`); `tools/real_window.sh` checks and the owner checklist in
  `docs/native-ui/` (`NEXT.md` list, tab switching and counts, trust confirmation, add data packs and Undo, build
  profile selector, Discord button). Also mention, don't fix: the Windows play-time chart uses UTC midnight.
- **RAM:** with the owner's VM running, `MemoryHigh=6500M` tripped the 1.1 GB low-memory guard during clippy;
  `MemoryHigh=5500M -p MemoryMax=7500M -p MemorySwapMax=11G`, `-j 1`, `CARGO_INCREMENTAL=0`, `vx-ui` without debug
  symbols passed. The `vx-ui` step is slow (about 20 minutes when swapping). Never run cargo uncapped.

## 2026-11-29 Stage 6 checks done (`claude/night-stage6-f617c8`)
- Both small fixes applied (see `decisions_redesign.md`). Screenshots: `shots/redesign-stage6/`.
- **Passed:** fmt; workspace clippy `--all-targets --locked -D warnings`; `VX_REQUIRE_ORACLE=1` workspace tests
  (1754 passed, 0 failed, 1 ignored, includes `tests/layout.rs`); `check_cases.py`; `uiledger check`; `licenses`.
- **Still to do:** app build, `tools/real_window.sh` checks and the owner checklist. `ledger check --upto 8` was not run.
  The Windows play-time chart uses UTC midnight (mention only).
