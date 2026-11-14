# Native UI plan: replace the webview with a Rust UI

Goal: the backend is Rust; the UI (25k lines of JS, ~60 CSS files, 4 layouts, 5 themes, ~330 JS modules) still runs in a system webview, which is where most of the RAM goes. Port every interface feature to a native Rust toolkit so the launcher runs with **no browser engine**, with identical features and a look that matches the current one.

Status of this document: plan only. No UI code is written yet. Written against the tree after the backend merge (`vortexmc/ui` is still the source of truth).

## 1. Hard rules

1. **No feature loss.** A *UI ledger* (U0) lists every page, route, component, layout, theme, preset, font, locale, shortcut, sound, motion, setting control and dialog. A row is `done` only with code plus a test, `verified` when CI passes. Gate: `cargo xtask uiledger check`.
2. **The backend is frozen.** The native UI calls the existing Rust handlers in-process (same method names, argument order, `{ok,data}` / `{ok:false,error}` envelope, same events). No backend behaviour change; if one is needed, stop and ask.
3. **Look and behaviour match the webview UI.** Golden screenshots of the current UI (per page, layout, theme, locale) are the visual spec. Deviations are listed in the ledger as `disputed` for a human to accept. The known one: CSS `backdrop-filter` blur (see 3).
4. **`vortexmc/ui` stays until U10.** Delete it only at cutover, after the gate passes. Until then the webview shell keeps working as the fallback (`--webview`).
5. **User customisation survives**: layouts, themes, the theme editor, presets (import/export), fonts, glass, motion, sound, per-instance looks, accessibility (high contrast, reduced motion, keyboard navigation, zoom/scale).
6. **RAM budget** (measured, not guessed): idle Home page RSS at most 120 MB; Instance page with 300 mods at most 180 MB; no growth over a 30-minute soak. Baseline numbers of the webview build are recorded in U0.
7. **Security behaviour is a feature**: consent prompts (Horizon native builds, imports, risky installs), redaction, no token ever rendered or logged, external link confirmation.

## 2. One extra tree only (applies to every phase session)

There must be exactly two trees: `main` and one shared native-UI tree. Every session:
1. Starts by running `git worktree list` and finds the **most recently committed non-main worktree** (not its own). That is the shared tree. If none exists, its own tree becomes the shared tree and is named `native-ui`.
2. Works and commits in its own tree.
3. At the end: commits everything, merges its branch **into the shared tree's branch** (`git -C <shared> merge <own-branch>`), resolves conflicts, runs `cargo build` and the phase tests there, then verifies nothing was lost: `git merge-base --is-ancestor <own-branch> <shared-branch>` succeeds and `git -C <own> status --short` is empty.
4. Only after that verification, removes its own tree and branch (`git worktree remove <own>`, `git branch -d <own-branch>`; `-d`, never `-D`). Never touches `main`, never deletes a tree with uncommitted work, never pushes.
5. Reports the shared tree path and branch in its final message.

## 3. Toolkit choice (decided in U0 by measurement, default below)

Candidates: **Slint** (retained, declarative, software or Skia/FemtoVG renderer, tiny RSS, text and accessibility built in), **egui** (immediate mode: easy to build, repaints cost CPU, weak text and accessibility), **iced** (retained, wgpu: GPU stack adds RAM), Dioxus native / Blitz (immature). Default expectation: **Slint**, because it keeps RSS lowest, supports hot-swappable property themes, and has a software renderer fallback. U0 must prove it with a spike (three real screens, RSS measured on Linux and Windows) and write ADR 0001; if the spike fails the budget, the ADR picks another and says why.

Hard problems U0 must answer in the ADR, not defer:
- **Glass / backdrop blur.** Toolkits lack CSS `backdrop-filter`. Plan: render the wallpaper once to a blurred texture and draw it behind glass panels (no per-frame blur). Any visible difference is a `disputed` ledger row.
- **Runtime layouts and themes.** Layouts are compiled variants selected at runtime; themes, presets and the user theme editor are data (a `Theme` global with every token). Custom user layouts are not in the Python app, so none is needed.
- **3D skin viewer.** Software renderer or a small wgpu surface used only while the viewer is open.
- **Virtual lists, markdown, colour picker, rich text, drag and drop, file dialogs, tray, DPI scaling, IME.**
- **Fonts**: the 12 bundled `woff2` files must be converted or loaded; the ADR says how.

## 4. Phases

Model key: **O** Opus (design, hard parity, security), **S** Sonnet (spec-driven porting), **R** short Opus review gate.

| # | Phase | Model | Depends | Exit gate |
|---|---|---|---|---|
| U0 | Spike, ADR, UI ledger, golden screenshots, RAM baseline | O | none | ADR 0001 accepted, ledger generated, spike under budget, golden set captured |
| U1 | `vx-ui` core: app loop, in-process bridge client, store, events, router, i18n, tokens, fonts, icons, window chrome, splash, tray, DPI | O | U0 | Empty shell boots with the real backend, all locales load, title bar and splash match |
| U2 | Widget kit: buttons, inputs, forms, select, listbox, menu, popover, dialog, toast, tooltip, virtual list, colour picker, markdown, lightbox, dropzone, tasks and downloads panel, command palette, shortcuts | S (+R) | U1 | Every component row has a gallery screen and a test; keyboard and screen-reader basics work |
| U3 | Theming and layouts: 5 themes, theme editor, presets engine, appearance, motion, glass emulation, auto-tint, the 4 layouts (Crit, Leather, Prism, XMCL) | O | U2 | Golden screenshots of the shell per layout and theme within tolerance; preset export/import round-trips with Python files |
| U4 | Home, Accounts and sign-in flows, skins (library, 3D viewer), onboarding wizard | S (+R); skin viewer and sign-in O | U3 | Pages match goldens; sign-in works against `fakemsa` and `fakeely` |
| U5 | Instances list and the Instance page (play, console, mods, worlds, servers, screenshots, settings, health findings, backups, JVM) | S (+R) | U3 | Every instance tab row done; 300-mod list scrolls smoothly within RAM budget |
| U6 | Discover, modpacks, packs and shaders, trash, content cards, install and update flows, import wizard | S (+R) | U3 | Content, import and trash rows done; hostile-input screens show the same errors |
| U7 | Settings (all sections), Design page, Security centre, Perf, Health, Updates and release notes, data folder, notifications | S (+R) | U3 | Every settings key reachable and persisted identically |
| U8 | Horizon page: install, channels, registry, mods, sets, native-mod trust and consent flow | O | U5 | Consent and trust prompts identical; `fakehorizon` suite green |
| U9 | Visual regression, interaction tests, accessibility, RAM and soak gates in CI | S (+R) | U4-U8 | Ledger all `done`+tested; RAM budget enforced in CI |
| U10 | Packaging without webview dependencies, parity audit, cutover, delete `vortexmc/ui` and the webview shell | O | all | UI ledger 100% `verified`; installers smaller; Python and webview paths removed |

U4-U8 can overlap after U3 only if they touch disjoint modules; never two writers on one module. All sessions follow the one-extra-tree rule in section 2, so overlapping sessions merge into the same shared tree one at a time.

## 5. Risks

| Risk | Handling |
|---|---|
| Quiet feature loss across 330 modules | UI ledger gate generated from the JS, CSS and `docs/UI_INVENTORY_DATA.md` |
| Look drifts | Golden screenshots, per-pixel tolerance, `disputed` rows for human approval |
| RAM target missed | Measured spike in U0; budget enforced in CI in U9 |
| Glass blur missing | Pre-blurred wallpaper texture; deviations disclosed |
| Accessibility regressions | Toolkit accessibility tree tests; keyboard-only run in U9 |
| Text, IME, RTL, CJK fonts | Spike covers them; locale set in goldens |
| Work spread over many trees | Section 2 |

## 6. Cutover checklist (U10)

1. UI ledger: zero `todo`, every `done` row `verified`.
2. RAM and soak budget met on Linux and Windows.
3. Backend suite and ledger unchanged and green.
4. `vortexmc/ui`, the wry/tao webview shell and the dev HTTP bridge removed in one reviewed commit, README and packaging updated.
5. Upgrade test: a real Python or Rust-webview data dir opens in the native UI with identical settings, themes, presets and layout.
