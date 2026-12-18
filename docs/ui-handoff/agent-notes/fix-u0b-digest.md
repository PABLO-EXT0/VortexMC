# fix-u0b audit (read-only) of worktree brave-chatelet-eec0fe

Paths below are relative to crates/ or the worktree root /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/brave-chatelet-eec0fe/.

## 1. fix-u0b.md items
- 1 i18n dup: DONE. vx-ui-bridge/src/lib.rs:7 only `pub mod i18n;`
- 2 vx-ui-bridge dep: DONE. vx-ui-core/Cargo.toml:8
- 3 icons::hash: DONE. vx-ui-core/src/single.rs:17-20 local FNV fn, no `icons::` ref
- 4 serde_json: DONE. vx-ui-slint/Cargo.toml:11
- 5 Send bound: DONE. vx-ui-core/src/lib.rs:34 `f: impl FnOnce(T) + Send + 'static`
- 6 home_api split: DONE. tests/home_api.rs:1-2 include!("home_api/part{1,2}.rs"); no root-level part files
- 7 set_title: DONE. shell.rs:195-197 uses Chrome.set_window_title; nav.slint:33 window-title
- 8 String across threads: DONE. shell.rs:93-99
- 9 V logo: DONE. header.slint:68-77 gradient Rectangle + Text
- 10 wordmark 22px/600: DONE. header.slint:80-81
- 11 bell + dot: DONE. header.slint:133, HeaderIcon dot 20-26; icons/bell.svg exists
- 12 account avatar/name/chevron: DONE. header.slint:138-168
- 13 Space Grotesk title: PARTIAL. home uses HomeHero (pages/home.slint:2,33; home/hero.slint:24 54px). Other pages still ad-hoc (accounts.slint:45, horizon.slint:62, discover/filter_panel.slint:55, instances/toolbar.slint:20)
- 14 glass border/clip: DONE. widgets/glass.slint:11-13
- 15 tokens spacing/type: DONE. tokens.slint:17-31
- 16 widgets/page.slint: NOT DONE. file does not exist; no Page component
- 17 docs/ui/HOWTO.md: NOT DONE. still 9 lines
- 18 Linux close hover split: DONE for OS split (caption-linux.slint:60 #E5534B; caption-windows.slint:63 #C42B1C, spec says #E81123, so value differs)
- 19 alpha-first hex in header/app/glass: DONE for header.slint, app.slint:61, glass.slint:5, tokens.slint:7-11. NOT DONE elsewhere: controls/buttons.slint:18,58,66,107-109,160-161 and 30 files use #RRGGBB-alpha-first values (grep `#[0-9A-F]{2}(FFFFFF|000000)`)
- 20 tab 20px/500: DONE. header.slint:100-101
- 21 tab x positions: DONE. header.slint:85-93
- 22 underline 3px: DONE (y = height-3px, header.slint:105-106; spec y84-86 so ~1px off)
- 23 Linux 40px circles: DONE. caption-linux.slint:14,34,54 (x 0/58/116 in 181px → centres 1759/1817/1875)
- 24 nested TouchArea: DONE. header.slint:142-168 explicit sizes
- 25 drag on pressed: DONE. header.slint:49-57 (pointer-event down)
- 26 Header width: DONE. header.slint:45 width: 100%
- 27 lowercase routes: DONE. app.slint:46-52, header.slint:85-93
- 28 tour ms env: DONE. shell.rs:217-221
- 29 lint_size cap: DONE. xtask/src/main.rs:182, 212-214
- 30 .gitattributes: DONE. no reference to vx-ui/tests remains

## 2. HomeInstance
- Defined: ui/pages/home/types.slint:1 (`export struct HomeInstance`)
- Imports: ui/app.slint:18 (export), ui/pages/home.slint:5-6 (import + re-export), ui/host/home.slint:2, ui/pages/home/instance_picker.slint:3, ui/pages/home/recent_rail.slint:5
- Rust: vx-shell/src/pages/home.rs:5 imports from vx_ui_slint (lib.rs include_modules). Looks valid. Not compiled (no cargo, per brief).

## 3. Globals
- Rust uses (ui.global::<X>): Tokens, Chrome, Nav, HomeState, HorizonState, InstancesState, PanelsState, AccountsState, DiscoverState, SettingsState
- app.slint exports: Tokens(17), Nav/Chrome/HomeState/AccountsState/HorizonState/PanelsState/InstancesState/DiscoverState/DiscoverResult(23)
- MISSING from app.slint: SettingsState (defined pages/settings/state.slint, imported only by pages/settings.slint:7)
- Gotcha: app.slint:23 export statement has no trailing `;` before line 24 import. Verify compile.

## 4. attach() call sites
- Called: vx-shell/src/pages/mod.rs:22-28 (frame_glue, home, accounts, horizon, instances, panels, vx_ui_discover)
- Defined but NEVER called: vx_ui_settings::attach (vx-ui-settings/src/controller.rs:240, re-exported lib.rs:5). Settings controller not wired.
- Other vx-ui-* page crates (home, accounts, horizon, instances, panels, skin, instance*, settings_more) have no attach fn; their wiring lives in vx-shell/src/pages/*.rs.
- Shell entry: vx-ui-slint/src/shell.rs:10-13 run(host, attach); called from vx-shell/src/native.rs:240

## 5. lint-size fontconfig
- FIXED. .github/workflows/build.yml:54-55 comment + `apt-get install -y pkg-config libfontconfig1-dev && cargo xtask lint-size`

## Not checked
- upgrade_in_event_loop callers (audit of 26 call sites for non-Send captures)
- frame setup/resize wiring details beyond frame_glue.rs
- Icon SVG contents; wallpaper-placeholder.png existence
