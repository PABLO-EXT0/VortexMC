# VortexMC optimization review

Branch `claude/brave-chatelet-eec0fe` (HEAD e81dfed), compared with main where relevant. Read-only review by an Opus 5.5 medium-effort sub-session, 2026-12-17. Nothing in the repo was changed. "Measured" numbers come from `cargo check` runs into /tmp. "Guess" means the number was not measured. Effort: S = under 1 hour, M = half a day, L = 1 day or more.

## First: HEAD does not compile
- `crates/vx-ui-discover/src/bridge.rs:2` and `:98`: E0255. `advance_page` is imported from `crate::` and also defined in the same file.
- `crates/vx-ui-discover/src/lib.rs:97` and `:107`: E0063. The `SearchResults` initializers are missing the `categories` field.
- `crates/vx-ui-horizon/src/view_model.rs:343`: the literal `2147483648` overflows `i32`. The `overflowing_literals` lint is deny, so the lib test target fails.
- `crates/vx-ui-skin/src/page.rs:605`: an unneeded `mut`. This fails clippy `-D warnings`.
- vx-shell was not checked, because libdbus-dev is missing in the container.

## Top 10, best payoff per effort first
| # | What | Area | Effort | Payoff |
|---|---|---|---|---|
| 1 | Stop compiling the 10.6 MB generated UI crate 2 to 3 times in test jobs. Set `[lib] test=false, doctest=false` on vx-ui-slint, and run vx-shell tests with `--no-default-features`. | CI | S | Removes the ~19 GB peak, so `CARGO_BUILD_JOBS` can go from 1 to 4 |
| 2 | The Linux release builds vx-ui-slint twice, because the slint/image feature sets differ between the cap8 step and `xtask package`. Unify the features. | CI | S | Saves one full release compile of the UI crate |
| 3 | Fix the workflow graph. quick-check waits for check (through plan), and the release builds wait for the whole check matrix. linux-ui is a subset of linux-core. | CI | S | The critical path becomes max(check, build) instead of their sum, with one runner fewer |
| 4 | Pin `opt-level` and `codegen-units` for vx-ui-slint in Cargo.toml. Main had opt-level 2. The branch lost it, so Windows builds the crate at O3 with thin LTO. | CI | S | A big cut in Windows memory and time. The 24 GB pagefile is no longer needed. |
| 5 | Make vx-ui-slint a leaf crate that depends only on slint. Today it pulls in vx-core through vx-ui-bridge, so every backend edit recompiles the UI crate. | CI | M | Backend-only commits skip the UI rebuild |
| 6 | Settings decodes all 6 built-in wallpapers at full size on the UI thread at startup, about 42 MB of RGBA. | RAM | S to M | About 38 MB less at idle, and less startup jank |
| 7 | Wallpaper pipeline: a static cache duplicates 16.6 MB, the blur runs at full 1080p, and the PNG is decoded twice. | RAM, startup | S | About 25 MB less, and a faster first frame |
| 8 | Instance covers, Discover icons and thumbnails are decoded at full size on the UI thread, again on every keystroke. Port main's `imgcache.rs`. | RAM, jank | M | Tens of MB saved per page, and no typing lag |
| 9 | Settings, Instance, InstanceMore and Panels ignore `ui-scale`, so at the default 1180×760 window they clip or sit in the wrong place. The CI tour forces 1920×1080, so this is never seen. | UX | M to L | The first-run window looks right |
| 10 | Drop `slint/image-default-formats`, which pulls in rav1e, exr, tiff and others. Keep png, jpeg and webp. | CI, size | S | About 12 s CPU in check mode (measured), and much more in release at -j1 (guess) |

## 1. Faster CI compile

### 1.1 Evidence: the generated UI crate dominates
- Only `crates/vx-ui-slint/build.rs` runs slint-build, which is good.
- 113 `.slint` files (7,377 lines) generate `app.rs` at 10.6 MB, with 115k lines and 327 component structs (measured).
- `cargo check` of that crate takes 17.6 s on 4 cores (measured).
- `CaptionLinux` and `CaptionWindows` (about 83 KB each) are both compiled on every platform.
- The CI comments confirm the cost: the 19 GB test peak, and the Windows LLVM out-of-memory that needs a 16 to 24 GB pagefile.

### 1.2 Stop the double and triple compile in test jobs (S, low risk)
- vx-ui-slint has no tests, but `cargo test` still builds a second full codegen and runs rustdoc on it. Add `[lib] test = false` and `doctest = false`.
- None of vx-shell's 21 integration tests use the native UI, but each of the ~22 test binaries links the whole UI.
- Change `build.yml:133-134` to `cargo test --workspace --exclude vx-shell` plus `cargo test -p vx-shell --no-default-features`.
- Consider `[[bin]] test = false` in `crates/vx-shell/Cargo.toml:8`.
- Then drop `CARGO_BUILD_JOBS: "1"` and the 16 GB swap (`build.yml:72-79`, `:94-101`).

### 1.3 Feature mismatch forces rebuilds (S)
- With `-p vx-ui-slint` there is no `image-default-formats`. With `-p vx-shell --features native` there is, because five page crates add it per crate.
- So the cap8 step (`build.yml:332`) and `xtask package` (`crates/xtask/src/package.rs:65-79`) compile vx-ui-slint twice.
- Fix: put the image features on the workspace `slint` dep (`Cargo.toml:18`), add a shared workspace `image` dep (png, jpeg, webp), and delete the per-crate feature lists.

### 1.4 Workflow graph (S)
- quick-check has `needs: [plan, lint-size]` (`build.yml:140`), and plan needs check (`:175`). So it runs late, and on PRs it is skipped. Change it to `needs: lint-size`.
- The linux and windows builds need plan, which needs check. Decouple them, and gate only `release` on check.
- `linux-ui` (`:77`) is covered by linux-core's workspace tests. Drop it.
- Fold `cargo fmt --check` into lint-size so it fails fast.

### 1.5 Make vx-ui-slint a leaf crate (M, medium risk)
- The chain is vx-ui-slint → vx-ui-bridge → vx-core. Edits to vx-core, the bridge or `en.json`, or the `VORTEX_BUILD_CF_PROXY_URL` env var (`vx-core/src/release_info.rs:16`), all recompile the UI crate.
- Move `vx-ui-slint/src/shell.rs` into vx-shell or a small new crate.
- Make vx-ui-discover and vx-ui-settings generic over `ComponentHandle`. They import `AppWindow` today (`vx-ui-discover/src/controller.rs:16`, `vx-ui-settings/src/controller.rs:8`).

### 1.6 Profiles (S)
- Add `[profile.release.package.vx-ui-slint] opt-level = 1` (or `"s"`) and `codegen-units = 16`. Today only Linux CI patches this, at `build.yml:311`.
- Linux ships with LTO off and Windows with thin LTO. Pick one.
- Add `[profile.dev.package.vx-ui-slint] debug = 0`.
- Remove the dev opt-level 3 overrides for swash, tiny-skia and the software renderer (`Cargo.toml:68-74`). The tests they were added for don't exist on this branch, and swash alone costs 18.8 s (measured).

### 1.7 Dependencies (S each)
- Drop `image-default-formats` (rav1e 3.0 s and exr 2.0 s in check mode, measured). Webp already comes from vx-home's `image` dep.
- Try `slint-build` with `default-features = false`. Its renderer-software default pulls swash, moxcms and tiny-skia into build-deps (guess: verify that `app.rs` is unchanged).
- Bump `roxmltree` 0.20 to 0.21 in vx-game and vx-home. The other duplicate versions come from upstream.
- The accessibility feature pulls in the zbus stack. This is a product decision, noted only as a cost.
- Merge vx-ui-downloads and vx-ui-notifications (3 lines each) into vx-ui-panels.
- vx-ui-instance, vx-ui-instance_more and vx-ui-settings_more are orphans that vx-shell does not use, but CI still compiles them.

### 1.8 Splitting the Slint UI is not recommended
Each compile unit duplicates the globals, and Rust codegen has no cross-crate component reuse. Keep one UI crate: a leaf, with a cheap profile, kept out of tests.

### 1.9 Small items
- `xtask/src/whatsnew.rs:125` rewrites `assets/changelog.json`, which nothing reads.
- 9 deprecated `viewport-width/height` uses cause warnings on every build: `settings/controls.slint:52`, `settings/wallpapers.slint:26`, `panels/instance_picker.slint:22-23`, `panels/notifications.slint:56-57`, `panels/downloads.slint:61-62`.

## 2. Lower RAM at runtime
`cargo xtask uiram` (`crates/xtask/src/uiram.rs`, 120 MB budget) is not run in CI. Main measured 65 to 67 MB at idle. Run it in the ui-shots job and add per-route samples. Guess: the branch idles well above main and may exceed the budget. Measure first. Keep the software renderer.

- **2.1 Wallpapers in Settings (S to M).** `vx-ui-settings/src/controller.rs:182-196` decodes every wallpaper at full size on the UI thread at startup (`:240-243`) and again on every settings change. Decode on a worker at about 560×336, cache, and load lazily. Shrink the bundled fallbacks (`ui/pages/settings/assets/`, about 3 MB).
- **2.2 Wallpaper pipeline (S).** The static `CACHE` (`vx-ui-skin/src/wallpaper.rs:31,73-78`) holds 16.6 MB of duplicates. The blur runs at full 1920×1080 with σ=18. The PNG is decoded twice (`shell.rs:53-56`). Decode once, blur a quarter-scale copy, and scale the Glass clip coordinates (`widgets/glass.slint:14-18`). A likely bug: a wallpaper that isn't 16:9 breaks the clip math (guess).
- **2.3 Full-size image decodes (M).**
  - Instance covers (the newest screenshot) at `vx-ui-instances/src/lib.rs:27-31` are re-decoded on every search keystroke. Slint's 5 MB cache can't hold them.
  - Discover icons are decoded on every `push()` (`vx-ui-discover/src/controller.rs:350-366`).
  - Thumbnails: `vx-ui-instance/src/thumbnails.rs:7-18`.
  - Horizon: `vx-ui-horizon/src/controller.rs:41`.
  - Fix: port main's `imgcache.rs` (decode at display size, cap 256 px per side, 8 MB LRU).
- **2.4 Duplicate rows (S).** `ui/pages/instances.slint:63-87` builds both the card and the compact row for every instance. Use `if`. The content list builds every row and hides all but 3. Use `ListView` or a sliced model.
- **2.5 Threads (S).** The vx-net runtime (`net.rs:39-44`) starts one worker per core, which is 24 on a 24-core machine. Cap it at 2 or share one runtime. `Bridge::spawn` (`vx-ui-bridge/src/lib.rs:117-131`) creates an OS thread per call. Use a pool.
- **2.6 Console buffer (S).** `vx-game/src/launch/gameproc.rs:14-15,114-119` keeps 5,000 lines as `serde_json::Value` maps and clones them. Use a plain struct.
- **2.7 Model churn (S).** `vx-shell/src/pages/panels.rs:45-84` rebuilds whole models every 2 s. Use `set_row_data` or bus events.

## 3. Visual polish
- **Tokens are barely used.** There are 790 hex literals (294 unique). `#F7F5F2FF` appears 45 times (that is `Tokens.ink`), `#B5B8C0FF` 20 times (`muted`), and `#FFFFFF18` 12 times (`hairline`). The type and space scales, `radius-control` and `header-height` are unused (`app.slint` hard-codes 86px). There are 27 distinct font sizes and 20+ radii, and two Style globals are both called `InstanceStyle`. Fix this page by page during the screenshot audit (M to L), and set `default-font-family: "Inter"` once (it is repeated 133 times).
- **The accent is inconsistent (S, likely bug).**
  - The default accent disagrees across `tokens.slint:4`, CLOUD.md #7, `config/mod.rs:150`, the settings fallback and `shell.rs:16`.
  - Startup race: `shell.rs:169-173` overwrites the user's accent with the wallpaper accent if the wallpaper finishes last (verify).
  - Hover and pressed colours are hard-coded at `instances.slint:101`, `instances/toolbar.slint:59`, `instance_more/settings.slint:86` and `diagnostics.slint:92`. Use `Tokens.accent.brighter()` and `.darker()`.
- **Error colours.** At least 4 reds are in use. Pick one.
- **Missing states.**
  - 12 page files have TouchAreas with no hover or pressed state: horizon, settings, settings_more, instance overview and mod info, account line.
  - The header tabs, icons and account button have no hover, pressed or focus state, and the tabs aren't keyboard-focusable (`chrome/header.slint:84-160`).
- **Empty and loading states.** `Skeleton` and `EmptyState` (`controls/indicators.slint:125-165`) are used only in the gallery. Use them in accounts, horizon and instances.
- **Layout.** Page offsets differ: x 86 vs 87, and y 53, 57 and 60 (`app.slint:45-55`).
- **Scaling (M to L, high impact).**
  - Settings (fixed 371×850, `settings.slint:23`), Instance, InstanceMore and PanelsHost (fixed x 990, `panels.slint:45-58`) ignore `ui-scale`.
  - The minimum size disagrees: `boot.rs:8` says 900×600, while `app.slint:29` says 960×540.
  - Add a 1180×760 pass to the screenshot audit.

## 4. Animations
There are 31 `animate` blocks, all in `controls/`, and none in `pages/`.

Missing animations (S each):
1. **Page switch.** Animate a 140 ms `y` slide (8 px to 0) on the content of the active page, and keep `visible`. Opacity on large subtrees costs a temporary layer in the software renderer.
2. **Header tabs.** Use one sliding underline with `animate x, width` instead of a per-tab `if` (`header.slint:103-107`).
3. **Popovers.** Fade and slide them in through a `shown` flag set in `init`, and fade the scrim (`panels.slint:71-100`).
4. **Download progress.** Add `animate width { duration: 1800ms; easing: linear; }` (`panels/downloads.slint:120`).
5. **Hover in page lists.** Animate the background and opacity of rows, for example at `instance/content.slint:97` and `wallpaper-card.slint:35`, and in Discover cards. A shared `HoverRow` control would be best.
6. **Wallpaper arrival.** Add a 200 ms fade. Low priority.

Problems with the current animations:
- **Reduced motion is stored but never used.** `SettingsState.reduced-motion` (`settings/state.slint:48`) does not affect any animation. Bind `ControlStyle.fast/normal` to it, and gate the `animation-tick()` users: Skeleton (`indicators.slint:132`) and the indeterminate ProgressBar (`:68`).
- **Idle wake-ups.** A 40 ms timer (`shell.rs:136-201`), a 100 ms timer (`frame_glue.rs:20-30`, which duplicates the maximize check) and a 2 s poll (`panels.rs:273-285`) add up to about 35 wake-ups per second at idle. Use `invoke_from_event_loop`, window events and bus events instead.

## 5. Other findings
- **Dead code.**
  - A duplicate `on_drag_window` (`shell.rs:124-131`).
  - The orphan i18n key `settings.run_5s_demo_task`.
  - `settings_more_unsupported` has no handler.
  - The **Design gallery row in Settings does nothing**: action `design_gallery` (`settings/interface.slint:23`) has no Rust handler.
  - A fake dropdown fixture ships in `app.slint:59-70`.
- **Misleading default.** Diagnostics shows "All good" while it is not wired up (`instance_more.slint:13`, `diagnostics.slint:8`).
- **Binary size.** `wallpaper.png` (2.18 MB) duplicates `windmill-dusk.webp` (178 KB). The settings fallbacks add 3 MB. Inter.ttf (877 KB) could be subset.
- **Process.** A local `cargo check --workspace --all-targets --keep-going` takes about 2 minutes on 4 cores, and it would have caught all four compile errors at HEAD before CI.
