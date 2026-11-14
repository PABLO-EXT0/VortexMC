# Native UI: prompts

Run one phase per session in the order of [PLAN.md](PLAN.md). Paste the **Shared preamble**, then the phase prompt. Models: U0 Opus, U1 Opus, U2 Sonnet (+Opus review), U3 Opus, U4 Sonnet (+Opus for sign-in and 3D skin viewer), U5 Sonnet, U6 Sonnet, U7 Sonnet, U8 Opus, U9 Sonnet, U10 Opus. Review gate after any Sonnet phase: Opus.

---

## Shared preamble (paste before every phase)

```
You are porting the VortexMC (Minecraft launcher) user interface from a webview (HTML/CSS/JS in vortexmc/ui) to a native
Rust UI so the launcher uses far less RAM. The Rust backend is finished. Read docs/native-ui/PLAN.md first, and the ADR in
docs/native-ui/adr/ once it exists.

Rules:
1. NO FEATURE LOSS. The UI ledger (docs/native-ui/ledger/*.json, built in U0) is the checklist. Mark a row `done` only with
   code and a test, `verified` when the test passes. Never delete or weaken a row. A row you think is obsolete, or a visual
   you cannot match, becomes `disputed` with a reason; stop and report it.
2. THE BACKEND IS FROZEN. Call the Rust handlers in-process through the bridge client with the exact method names,
   argument order, envelope and events the JS used. Do not change backend crates; if you must, stop and ask.
3. MATCH THE CURRENT UI. The JS, CSS and golden screenshots (docs/native-ui/golden/) are the spec: spacing, tokens, copy,
   i18n keys, shortcuts, focus order, states (loading, empty, error), motion durations, sounds. Do not redesign anything.
4. vortexmc/ui stays untouched until phase U10. The webview shell keeps working as the fallback.
5. RAM IS THE POINT. No per-frame allocation in lists, virtualise anything long, decode images at display size, cache with
   bounds, free page state when leaving a page. Report RSS for the screens you built.
6. Security behaviour is a feature: consent prompts, external-link confirmation, redacted output, tokens never rendered or
   logged.
7. Port the matching JS tests and mocks as Rust tests; do not drop a test, record `N/A: <reason>` in the ledger instead.
8. Stay inside your phase's modules. No new dependencies unless needed; justify each in the summary.
9. Before finishing: cargo fmt, cargo clippy -D warnings, cargo test (workspace), cargo xtask uiledger check
   --upto <your phase>. Report: ledger rows moved, tests added, RSS numbers, disputed rows, anything skipped.
10. Commit in small steps. Never add Claude co-author trailers or "Generated with Claude Code" lines.

ONE EXTRA TREE ONLY (follow exactly):
 a. At the start run `git worktree list`. The shared tree is the most recently committed worktree other than main and
    other than your own. If there is none, your own tree is the shared tree: name its branch `native-ui` and skip the merge.
 b. Work and commit in your own tree.
 c. At the end commit everything, then merge your branch into the shared tree's branch
    (`git -C <shared-path> merge <your-branch>`), resolve conflicts, and run cargo build and your phase tests inside the
    shared tree.
 d. Verify nothing is lost: `git merge-base --is-ancestor <your-branch> <shared-branch>` succeeds and
    `git -C <your-path> status --short` is empty.
 e. Only then remove your own tree and branch: `git worktree remove <your-path>` and `git branch -d <your-branch>`
    (never -D, never --force). Never touch main, never delete a tree with uncommitted work, never push.
 f. Finish by stating the shared tree's path and branch.
```

---

## U0: Spike, ADR, UI ledger, goldens  (Opus)

```
Goal: decide the toolkit by measurement and make "nothing lost" machine-checkable before building.

1. Spike: build the same three real screens (Home with hero and cards, Instances grid with 200 items, Instance mods list
   with 300 rows plus a dialog) in Slint (software renderer, and Skia or FemtoVG), egui and iced. Measure idle RSS, RSS
   after 5 minutes of scrolling, startup to first paint, and CPU at idle, on Linux (and Windows if available). Measure the
   current webview build for the baseline. Put numbers in docs/native-ui/adr/0001-toolkit.md.
2. The ADR must decide: toolkit; how glass/backdrop blur is emulated; runtime layouts (compiled variants) and themes (data);
   the 3D skin viewer; fonts (12 woff2 files); virtual lists; markdown; colour picker; drag and drop; file dialogs; tray;
   DPI; IME; accessibility. Anything that cannot match the webview is listed as a disputed deviation with a screenshot.
3. Ledger generator (Python under tools/rust_ledger/, output docs/native-ui/ledger/{page,route,component,layout,theme,
   token,preset,font,locale,shortcut,motion,sound,setting_control,dialog,event_use,test}.json). Rows: {id, kind,
   source:"file:line", status:"todo", rust_path:null, test:null, notes}. Sources: vortexmc/ui/js/pages/**, components/**,
   layouts/**, routes.js, i18n/**, shortcuts.js, motion/**, sound.js, presets.js, preset_engine.js, theme.js, css/** and
   css/themes/** (tokens), vendor/, assets/, docs/UI_INVENTORY_DATA.md, and every bridge method each page calls.
4. `cargo xtask uiledger {report,check,mark}` (extend the existing xtask): check fails on any `todo`, any `done` without a
   test, any component/page with no Rust counterpart.
5. Golden screenshots: script that drives the current UI with the dev HTTP bridge (VORTEXMC_DEV_HTTP_BRIDGE=1) or ?mock and
   captures every page x layout x theme x two locales at two window sizes into docs/native-ui/golden/ (keep the set small
   enough to commit: PNG, quantised). Also record the interaction list per page (click paths) for U9.
6. Write the module map: which `vx-ui` modules own which ledger rows.
Do not write production UI code yet.
```

## U1: vx-ui core  (Opus)

```
Goal: an empty native shell that boots against the real backend.
Create crate `vx-ui` (bin `vortexmc` gains `--native`; webview stays default until U10).
- App loop and window: title bar and window controls matching titlebar.js, min/max/close, drag, resize, remembered window
  state (same file as the webview shell), DPI/zoom scale (same setting), splash and first-paint timing (startup log lines
  identical to the webview build), tray (reuse the backend tray), relaunch, single-instance, `vortexmc://` link arg.
- Bridge client: direct in-process calls to the handler registry with the exact envelope; an async-safe call wrapper that
  never blocks the UI thread and never nests tokio runtimes (handlers use vx_net::net::block_on: run them on plain
  std threads). Event bus subscription mapped to UI updates, same event names and payloads as __vx_emit.
- Store and router: port store.js, session.js, router.js, routes.js (same route names, deep links, back/forward, scroll
  restore). Page lifecycle frees state on leave.
- i18n: load js/i18n locales (all of them, same keys, same fallbacks, plurals), locale switch live.
- Tokens: a `Theme` structure holding every token from css/tokens.css and themes/*.css, applied at runtime.
- Fonts and icons: bundled fonts, icon set (components/icons.js, glyph.js, block_icons.js) as vector or atlas, decoded at
  display size.
- Toast/notify skeleton, tooltip host, dialog host, focus management basics.
Tests: port the JS unit tests for store/router/i18n/theme_audit. Report RSS of the empty shell.
```

## U2: Widget kit  (Sonnet, then Opus review)

```
Goal: every shared component, one gallery screen per component, tests per component.
Source: vortexmc/ui/js/components/** and css/{buttons,forms,menus,pickers,notify,feedback,surfaces}.css.
Port: ui, dom helpers' behaviours, controls, inputs, select, listbox, menu and menu_items, popover, float, dialog and name_dialog,
toast, tooltip, vlist and fastlist (virtualised, bounded memory), lazy, colourpicker, markdown, lightbox, dropzone, tasks,
task_row, waittask, downloads panel, notify, palette (+ matching), shortcuts, states (loading/empty/error), stat, risk,
safemode, removal, health, channel, avatar, instance_icon, instance_status, server_signal, skyline, glide.
Each component: same props/behaviour/keyboard handling/focus trap/aria-equivalent accessibility names as the JS. A
`gallery` dev screen lists all of them in all states. Mark ledger rows only with a test.
Opus review gate afterwards: check keyboard paths, focus traps, virtual list memory.
```

## U3: Theming and layouts  (Opus)

```
Goal: the whole look and every layout.
- Themes: light, glass-light, glass-dark, amoled, high-contrast, plus user themes and the theme editor (theme_editor*.js,
  colorpicker, auto_tint.js, color_core.js, theme.js, theme_audit.js, preset_engine.js, presets.js) reading and writing the
  same appearance JSON as the webview build. Preset import/export must round-trip files exported by the Python/webview app.
- Glass: implement the ADR's pre-blurred wallpaper approach and the sheen (glass_sheen.js), backdrop, hero.
- Motion and sound: motion/**, motion.css, sound.js; honour reduced-motion; same durations/easings.
- Layouts: Crit, Leather, Prism, XMCL (js/layouts/**, css/layouts/**, docs/layouts/**, LAYOUT_GUIDE.md), rail, sidebar,
  topbar, per-layout page chrome, layout registry and validation, layout switching live.
- Per-instance looks.
Gate: golden screenshots of the shell per layout x theme within tolerance, documented diffs as `disputed`.
Report RSS with glass on and off.
```

## U4: Home, Accounts, Skins, Onboarding  (Sonnet; sign-in and 3D viewer Opus)

```
Port pages/home/**, pages/accounts/**, components/login*.js, elyby_login.js, accountmenu, accounttype, skinlib, skinhead,
skinviewer, wizard/**, whatsnew.js, hero/**, home css. Sign-in flows (Microsoft device code, Ely.by, offline) show exactly the
same copy and errors; tokens are never rendered. The 3D skin viewer (Opus) is rendered only while visible and its GPU/CPU
memory is released when closed. Tests: against fakemsa/fakeely and the ported mock_* fixtures.
```

## U5: Instances and the Instance page  (Sonnet, then Opus review)

```
Port pages/instances/** and pages/instance/** (33 modules): Play and launch states, console (console_feed, console_store;
bounded buffer, virtualised), mods tab (mod pictures from jars, updates, rollback, bulk actions), worlds (world_row,
transfer sheet/view, trash), servers (ping, signal), screenshots (lightbox), settings, JVM presets, memory advice, health
findings and ignore, backups, icons, export, safe mode, fast mode, quickplay. Same keyboard shortcuts and context menus.
A 300-mod instance must scroll smoothly within the RAM budget; report numbers.
```

## U6: Discover, Modpacks, Packs, Trash, Import  (Sonnet, then Opus review)

```
Port pages/discover/**, modpacks/**, packs/**, trash/**, components/contentcard, packreview, loaderpicker, import UI
(pages and css/import.css, worldmove.css), prefetch.js behaviour (same prefetch calls). Project pictures load through the
backend's cached endpoint, decoded at display size, bounded cache. Install, update, rollback and import review screens
show identical risk copy and the identical gate for unsafe archives.
```

## U7: Settings, Design, Security, Perf, Updates  (Sonnet, then Opus review)

```
Port pages/settings/** (every section and control, each config key persisted exactly as before), pages/design/** (the
appearance and theme studio), pages/security/**, perf and feel pages, health, updates and release notes, data-folder panel,
notifications centre, downloads centre page, usage, diagnostics export. Every settings control is a ledger row; none may be
missing. Same validation messages.
```

## U8: Horizon  (Opus)

```
Port pages/horizon/**, horizon_project.js, horizon css, components/horizon.js, horizon_trust.js and every Horizon dialog:
install, channels, registry, mods, sets, packs (.hpack), native mods build/trust/consent, toolchain and build environment,
server, config, convert. The consent and trust prompts must be identical in wording, defaults, ordering and the data
they send to the backend; a native build can never start without the same explicit consent. Run against fakehorizon.
```

## U9: Visual regression, interaction, accessibility, RAM gates  (Sonnet, then Opus review)

```
Build the test harness: (a) render every page x layout x theme x locale headlessly and diff against docs/native-ui/golden/
with documented tolerances; (b) replay the recorded click paths for each page; (c) keyboard-only and screen-reader name
checks; (d) RAM gates: idle Home, Instance page with 300 mods, 30-minute soak with page navigation, failing CI above the
budget in PLAN.md; (e) port every remaining JS test (browser-style tests become native interaction tests). Update the
UI ledger so every row has a test. Report any row you cannot test.
```

## U10: Packaging, parity audit, cutover  (Opus)

```
1. Packaging without webview libraries (Inno Setup, AppImage, .desktop, THIRD_PARTY_LICENSES for new crates and fonts);
   size and RSS comparison against the webview build.
2. Parity audit: ledger zero `todo`; sample 15% of `done` rows per kind and verify by hand against the JS; every
   `disputed` row decided by the user (list them, do not decide).
3. Upgrade test from a real webview-era data dir (settings, themes, presets, layout, window state) both directions.
4. Only if all gates pass: remove vortexmc/ui, the wry/tao shell, the dev HTTP bridge and the build pipeline for the JS in one
   commit; update README, CHANGELOG and docs. Otherwise write docs/native-ui/CUTOVER.md with NOT READY and the blockers.
```

---

## Review gate (any Sonnet phase, run on Opus)

```
Review the diff of phase U<N> against the JS source, the golden screenshots and the UI ledger. Check, in order: (1) every
ledger row of the phase has code AND a test, (2) bridge method names and argument order equal the JS calls, (3) i18n keys,
copy, shortcuts and states equal the JS, (4) consent, redaction and external-link safety present, (5) settings and
appearance files readable by the previous build, (6) error messages shown to the user unchanged, (7) no backend crate and no
file under vortexmc/ui changed, (8) no test dropped, (9) RAM numbers reported and within budget, (10) the one-extra-tree
rule followed. List defects with file:line, fix the small ones, output pass/fail per ledger row.
```
