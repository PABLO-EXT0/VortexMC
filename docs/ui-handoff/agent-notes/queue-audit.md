# Queue audit (read-only), worktree brave-chatelet-eec0fe

Paths below are relative to the worktree root /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/brave-chatelet-eec0fe unless absolute.
Method: Grep/Glob/Read only. No Bash tool was available, so git status/log were not run. Cargo.lock was not checked.

## Section 2: fix-u0b items (re-checked against current code)

- #13 Space Grotesk: PARTIAL. 37 `font-family: "Space Grotesk"` hits across 24 files (ui/pages/*). Named files now use it: accounts.slint (6), horizon.slint (5), discover/filter_panel.slint:55, instances/toolbar.slint. Heading use per page not audited one by one.
- #16 widgets/page.slint: DONE. File exists; title Text with Space Grotesk at ui/widgets/page.slint:6. Usage by pages not confirmed (no `Page` import found in the sampled grep).
- #17 docs/ui/HOWTO.md: DONE. 83 lines, covers colour order, fonts, visible-not-if, line caps.
- #19 alpha-first hex: DONE for the FFFFFF/000000 forms. Remaining matches (e.g. buttons.slint:18 `#FFFFFF16`, rows.slint:16 `#FFFFFF1E`) are already CSS order. Not checked: alpha-first values with other RGB (e.g. #28xxxxxx style).
- Close hover: DONE. frame/caption-windows.slint:63 is `#E81123FF` (digest said #C42B1C). caption-linux.slint:60 is `#E5534BFF`.
- app.slint:23: OPEN (verify when compiling). The export statement `export { Nav, ..., DiscoverResult }` has no trailing `;` before the `import` on line 24.
- .git/info/exclude line 16 `NIGHT-REPORT*.md`: DONE. Common dir is /mnt/storage/VortexMC/GITCLONE/VortexMC/.git (commondir `../..`).

## Section 3: queue items

### SettingsState (u9a)
- OPEN. Missing:
  1. app.slint:23 export list does not include SettingsState. The global is defined at ui/pages/settings/state.slint:3.
  2. crates/vx-shell/src/pages/mod.rs:21-29 never calls `vx_ui_settings::attach(ui, &bridge)`.
  3. crates/vx-ui-settings/src/controller.rs:8 imports `SettingsState` from `vx_ui_slint`. This will not compile until item 1 is fixed.
- DONE: crates/vx-shell/Cargo.toml:35 has `vx-ui-settings` (optional) and line 15 lists `dep:vx-ui-settings` in the native feature.
- Also: vx-ui-settings_more has no attach anywhere. SettingsPage is placed at app.slint:52 (x 86, y 57).

### Discover icons
- OPEN. Current code:
  - controller.rs:288-301 `row()` does `slint::Image::load_from_path(Path::new(&item.icon)).unwrap_or_default()`. `item.icon` is an https URL (model.rs:126), so every card is blank.
  - Helper that exists: `vx_net::icon_cache::IconCache` (crates/vx-net/src/icon_cache.rs:24-102). `IconCache::new(folder)`, `get(url) -> Option<(PathBuf, String)>`. Allowlist HOSTS at :11 (cdn.modrinth.com, forgecdn.net, horizon-rust.github.io). 1 MiB cap, 7-day keep, no redirects.
  - Cache dir: `vx_core::paths::Paths::cache_dir()` (crates/vx-core/src/paths.rs:27, "cache"). native.rs:224-229 already builds `cache_dir().join("icons")`.
  - Not plumbed: native.rs:228 wraps the cache into `NativeHost.icons` (vx-ui-core/src/host.rs:73-74). vx-ui-slint/src/shell.rs:19-30 destructures NativeHost with `..` and never reads `icons`. `pages::attach(ui, bridge)` (pages/mod.rs:21) gets no resolver, and `vx_ui_discover::attach(ui, bridge)` (controller.rs:32) takes none.
  - Gotcha: `IconCache::get` is blocking (`block_on`, icon_cache.rs:117). It must run on a worker thread, then set the Image on the UI thread via upgrade_in_event_loop. Do not call it inside row() or push().

### u3 (instances)
- PARTIAL. Wiring is DONE: vx-shell/src/pages/instances.rs:77 `attach`, called from pages/mod.rs:26.
- The controller lives in vx-shell, not in vx-ui-instances (which has no attach/apply/bind). vx-ui-instances depends only on vx-ui-bridge and vx-ui-core (Cargo.toml:9-10).
- vx-ui-slint does NOT depend on vx-ui-instances (ui-slint Cargo.toml lines 6-12). Not needed: vx-shell/Cargo.toml:32 already depends on it.
- Placement: app.slint:48 `InstancesHost` at x 86, y 60*scale. The queue says y 146. Verify against the mockup.

### u6-2 (skin)
- OPEN. Missing:
  1. crates/vx-ui-skin/src/lib.rs:4-12 declares only `motion`, `page`, `wallpaper`. There is no `pub mod figure;` and no `pub use figure::{Figure, Job};`.
  2. crates/vx-ui-skin/src/figure.rs does not exist (Glob). motion.rs does exist. The night-u6 uncommitted figure.rs is not in this worktree.
  3. SkinPage (app.slint:49) has no controller. vx-shell/src/pages/mod.rs has no skin attach, and no `attach` exists in vx-ui-skin.
- DONE: `if X: Y {} else: Z {}` syntax is gone from ui/pages/skin (grep for `else:` returned nothing). The fixlist item is done.
- DONE: `pub fn screenshot_states()` exists at vx-ui-skin/src/page.rs:487.
- NIGHT-REPORT.md exists at the worktree root (Glob). A grep for `inventory|done` matched only one line, so the per-element inventory is not written.

### u5b (instance more)
- OPEN. Pieces:
  - Thumbnails (6), underline text width (15): not checked.
  - Servers join: `join_server` exists at crates/vx-ui-instance_more/src/lib.rs:492. It has no caller in vx-shell, and vx-ui-instance_more has no attach.
  - Launch safe mode: `launch_safe_mode` at lib.rs:508 (back-end key `launch_safe_mode` exists in vx-health/src/services.rs:37,226). Not wired (no caller).
  - java-options and save-error are declared (instance_more.slint:17-18, instance_more/settings.slint:14,21) but nothing in Rust sets them.
  - Maintenance callback: DONE (removed; no hits).
  - field.slint promotion: NOT DONE. FieldBox (:5), DropdownBox (:50) and OptionList (:89) are still in ui/pages/instance_more/field.slint. No ui/controls/field.slint.
  - #18 "Open content" for a finding id: BLOCKED. No back-end method takes a finding id. `open_content_page` (vx-content/src/content/bridge.rs:23,235) exists, but it is a content-page call, not a health finding. Confirm before using.
  - #19 per-instance appearance preset: BLOCKED. Appearance settings are global (vx-core config/mod.rs:149). No per-instance key exists.

### u2 (Home)
- PARTIAL. Wired: HomeHost app.slint:46; home::attach at pages/mod.rs:23 (pages/home.rs:84).
- DONE: account-type badge with green dot. ui/pages/home/hero.slint:5 (`account-type`), :26-30 (status dot, "Offline" fallback). pages/home.rs:31 sets it.
- OPEN: "Send bound". No `send` identifier anywhere in ui/*.slint or crates/vx-ui-home/src (only unrelated `Send` trait bounds). Unclear what the Send control is. Ask the owner.

### u7 (accounts, horizon)
- PARTIAL. DONE: accounts.rs:151-169 sets elyby_busy true/false and elyby_error from sign_in_elyby. DONE: horizon.rs:79 set_loading(true), :84 false, for the horizon status load.
- Not checked: pixel inventory 23-25, focus rings on link-style TouchAreas.

### u5a (instance page)
- PARTIAL.
  - DONE: root Cargo.toml:3 is `members = ["crates/*"]`, so the explicit member line is gone. Line 40 still has a workspace dep entry for vx-ui-instance (harmless).
  - DONE: app.slint:4 imports InstancePage, placed at app.slint:53-57.
  - OPEN: no attach for vx-ui-instance anywhere (no `pub fn attach` in that crate; no call in vx-shell).
  - OPEN: choose-runtime, choose-build, add-content callbacks exist (ui/pages/instance.slint:57-64, instance/content.slint:28-36) but no bridge method names for them in docs/rust-rewrite/ledger/api.json. Needs back-end method names.

### u9b (About demo)
- OPEN. ui/pages/settings_more/about.slint:11 sends action `"background_demo"`. There is no api.json entry and no Rust handler in the repo. Either add a back-end method plus handler, or remove the row.

### win (frame)
- DONE. lib.rs:9 `pub mod frame`. pages/frame_glue.rs:6-30 calls frame::setup, on_resize_edge to start_resize, and sync_state for window_maximized. Attached at pages/mod.rs:22.
- Header placement: chrome/header.slint:175-186. CaptionWindows at x = width-201px, CaptionLinux at x = width-181px. Height 86 not checked.

### u4 (Discover)
- PARTIAL.
  - DONE: DiscoverState and DiscoverResult exported (app.slint:23). vx_ui_discover::attach at pages/mod.rs:28. DiscoverPage uses `visible` (app.slint:47).
  - Not checked: Cargo.lock deps; page items 11, 16, 17, 21, 30, 31.
  - OPEN: create-horizon-request and create-instance-request (pages/discover/state.slint:33-34) are not bound in controller.rs.
  - NOT BLOCKED: navigation exists. Nav.go is a public function on exported Nav (ui/host/nav.slint:12), callable from Rust as invoke_go.

### u1 (panels)
- PARTIAL. DONE: "panels" in PAGE_ROUTES (native.rs:26). PanelsHost at app.slint:74. PanelsState exported (app.slint:23). any-resumable set at pages/panels.rs:51. dismiss_notification wired at pages/panels.rs:235, back-end in vx-ui-panels/src/lib.rs:113.
- Not checked: view rows mapped to panels/types.slint structs (glue views.rs). Menu metrics are provisional.

## Counts
- DONE: ~9 (win, Discover wiring, panels routes and dismiss, #16, #17, close hover, #19, NIGHT-REPORT exclude, u2 badge).
- PARTIAL: u3, u2, u7, u5a, u4, u1, #13.
- OPEN: SettingsState, Discover icons, u6-2, u5b, u9b, app.slint:23 gotcha.
- BLOCKED: u5b #18 (finding-id method), u5b #19 (per-instance key).
