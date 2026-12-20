# 07 · Instance pages: why they show "Loading instance…" and what wiring is missing

Scope: shots 24–28 at 1180 (`/home/user/shots/r3-1180/`) and 1920 (`/home/user/shots/r3-1920/`), mockups 26 (Overview), 31 (Saves), 35 (Diagnostics), 36 (Settings), 50 (Ignored). Code read in `/home/user/VortexMC` (branch `claude/project-thread-b7z9ix`). Read-only: no edits, no cargo.
Prior report: `/home/user/audit/r1/10-instance.md`.

## Short answer

Nothing in the shell ever loads instance data. The Slint pages exist and render, and `Nav.open-instance` does route to them, but:

1. No Rust code calls `InstanceController::load` (`crates/vx-ui-instance/src/lib.rs:34`) or `vx_ui_instance_more::load` / `load_into` (`crates/vx-ui-instance_more/src/lib.rs:165`, `:182`). Grep for both names outside their own crates returns nothing.
2. `vx-shell` does not depend on `vx-ui-instance` or `vx-ui-instance_more` (`crates/vx-shell/Cargo.toml`, `native` feature list at line 15 and dependency list at lines 17–32). There is no `pages/instance.rs` (the `pages/` folder has accounts, frame_glue, home, horizon, instances, panels, route, skin).
3. No Slint host global carries instance data. `pages/instance.slint` declares every datum as a plain `in property` (e.g. `instance-name` line 12, `page-status: "loading"` line 18), and `app.slint:75-88` binds only `selected-tab`, `instance-id` (Saves/Diagnostics/Settings only) and `section`. Rust has no handle to set those properties. Other pages use a `host/*.slint` global (`HorizonState`, `InstancesState`), which is the pattern to copy. There is no `host/instance.slint`.
4. `InstancePage.page-status` defaults to `"loading"` (`pages/instance.slint:18`) and is never changed, so Overview and Content show "Loading instance…" forever (`pages/instance.slint:82-85`). The header name is blank because `instance-name` is `""` (line 12, drawn at line 103).

The backend side is ready. Every bridge method the controllers call exists in a registered crate: `get_instance` (vx-content), `list_mods` and `packs_view` (vx-content/content/bridge.rs), `horizon_native_view` (vx-horizon/bridge.rs), `check_health` (vx-health/bridge.rs), `list_worlds`/Diagnostics/Settings reads (vx-ui-instance_more `Tab::method`), and the intent methods (`set_mod_enabled`, `set_pack_enabled`, `remove_mod`, `launch_instance`, `open_instance_folder`, `save_settings`, `delete_instance_to_trash` and others). The gap is glue, not missing back-end.

## What already works (so nothing needs re-plumbing)

- Routing: `Nav.open-instance(id, tab)` sets `Nav.instance-id` and `Nav.instance-tab` then calls `go("instance")` (`host/nav.slint:17-21`), which fires `Nav.route-changed("instance")`. Callers: `host/instances.slint:42-43` (card open / settings) and `pages/horizon` via `shell`/`horizon.rs:176-180`. The Rust side already has a single `route-changed` fan-out (`crates/vx-shell/src/pages/route.rs`, registered in `pages/mod.rs:31-33`), so a new page hook is one `routes.add(...)` call.
- `Nav.instance-id` is therefore available from Rust at load time (`ui.global::<Nav>().get_instance_id()`), and tab clicks only change `Nav.instance-tab` (`app.slint:80`), so they do not need a reload for Overview/Content.
- `InstanceViewModel::from_backend` (`crates/vx-ui-instance/src/model.rs:55-115`) already maps the `get_instance` JSON, mods, packs, horizon view and health into a model with `status` set to Ready / Empty. `ContentItem` carries `id, file, name, version, game_version, enabled, icon`.
- `load_thumbnails` (`crates/vx-ui-instance/src/thumbnails.rs:7`) turns item icons into `slint::Image` (UI thread only).
- Bridge calls run on their own thread (`crates/vx-ui-bridge/src/lib.rs:116-128`), and `upgrade_in_event_loop` is the return path. Both controllers were written for this, so no threading work is needed.
- `InstanceController::perform` (`crates/vx-ui-instance/src/lib.rs:65-73`) and `InstanceIntent` (lines 93-260) already encode every toggle, remove, reveal, launch and export intent with tested argument shapes.
- The Saves/Diagnostics/Settings view (`InstanceMorePage`) has the callbacks and properties for everything (see below).

## Exact missing wiring

### A. Slint (new globals, bindings)

| What | Where | Note |
|---|---|---|
| New `host/instance.slint` with `export global InstanceState` | new file | Mirror every `in property` of `InstancePage` (`pages/instance.slint:9-50`) as `in-out` on the global: instance-id, instance-name, subtitle, cover (image) + a `has-cover` bool, page-status, error-message, playtime, sessions, worlds, screenshots, minecraft-version, loader, instance-type, base-build, build-profile, last-played, health-title/detail/tone, mod-name/version/file/game-version/build/enabled/icon/state, item-ids/names/details/files/enabled/thumbnails, operation-state, content-tab, detail-mode, profile-menu-open, item-scroll-offset, is-horizon. About 40 properties. Plus the 16 callbacks at `pages/instance.slint:51-66`. ~60 lines. |
| `export component InstanceHost inherits InstancePage` (same file) | new | One binding per property, same pattern as `HorizonHost` in `host/horizon.slint:35-40`. Two-way (`<=>`) for `content-tab`, `detail-mode`, `profile-menu-open`, `item-scroll-offset` if the page writes them. ~45 lines. |
| `InstanceMorePage` state global, e.g. `InstanceMoreState` | new, in `host/instance.slint` | Properties at `pages/instance_more.slint:6-33`: rows, diagnostic-rows, ignored-rows, findings, status, summary, last-check, checking, saving, java-options, save-error, show-ignored, instance-name, memory-mb, java-path, jvm-args, window-width, window-height, appearance-preset, and the `original-*` values. Callbacks at lines 35–49. ~55 lines. |
| `app.slint:75-88` | edit | Replace `InstancePage {` with `InstanceHost {`, `InstanceMorePage {` with `InstanceMoreHost {`, and add `instance-id: Nav.instance-id` to the InstancePage (it is only on the More page today). Export the two globals from the `export { ... } from` line at `app.slint:25`. ~10 lines changed. |
| `app.slint:93` Header `route:` | edit | See finding P2 below. One-line change. |
| `pages/instance.slint:125` tab label `width` | edit | Visual regression from r1; see P1 below. One line. |

### B. Rust (new code)

| What | Where | Size estimate |
|---|---|---|
| Cargo deps: `vx-ui-instance = { workspace = true, optional = true }`, `vx-ui-instance_more = { workspace = true, optional = true }`, both added to the `native` feature list | `crates/vx-shell/Cargo.toml:15` and deps block (after line 32) | 3 lines |
| `mod instance; mod instance_more;` and `instance::attach(ui, &bridge, &mut routes); instance_more::attach(...)` | `crates/vx-shell/src/pages/mod.rs:6-17` and `:30-40` | ~4 lines |
| New `pages/instance.rs`: owns an `InstanceController::new(bridge.clone())`. A `routes.add` hook on `"instance"` reads `Nav.instance-id`, sets `page-status` to `"loading"`, and calls `controller.load(weak, id, apply)`. `apply` maps `Ok(model)` into `InstanceState` (about 40 setters: name, subtitle, `Image::load_from_path(model.cover)` for the cover, the `minecraft-version`/`loader`/`playtime`/`sessions`/`worlds`/`screenshots`/`last-played`/health/base-build/build-profile strings), and sets `page-status` to `"ready"`/`"empty"` from `PageStatus`. `Err` gives `"failed"` plus `error-message`. Item arrays are built from `model.mods` / `resource_packs` / `shaders` (chosen by `content-tab`, with `load_thumbnails` for thumbnails and `"version · game_version"` for details). Callbacks: `launch-instance` → `perform(Launch{confirmed:false})`, `toggle-item` → `ToggleMod` / `ToggleHorizonMod` / `TogglePack` by content tab, `navigate-content` → re-slice arrays, `retry-load` → reload, `open-folder` → `OpenInstanceFolder`, `remove-item` → `RemoveMod` / `RemoveHorizonMod`, `reveal-item` → `RevealMod`, `check-updates` → `CheckUpdates`, `choose-build` / `check-base` / `prepare-game` / `build-mods` → the Horizon intents, `select-profile` → `SetBuildProfile`. Also the stale-response guard: drop a result whose id no longer equals `Nav.instance-id`. | ~220–260 lines |
| New `pages/instance_more.rs`: `vx_ui_instance_more::load_into` for Worlds, Screenshots, Servers, Backups, Diagnostics, Settings, triggered on `Nav.instance-tab` change (a `changed instance-tab` hook in Slint, or from the route hook plus `navigate-tab`). Callbacks: `section-changed` → load that tab, `run-check` → `run_check`, `ignore-warning` / `restore-warning` → their helpers (lines 424, 441), `save-settings` → `save_settings` with `settings_need_confirmation`, `cancel-settings`, `delete-instance` → `instance_delete_info` then `delete_instance_to_trash`, `open-content` → `Nav.open-instance(id, "content")`, `launch-safe-mode` → `launch_safe_mode`, `retry`, `row-action` / `row-menu-action` for world, screenshot, server and backup intents (`delete_world`, `backup_world`, `restore_backup`, `delete_backup`, `remove_server`, `update_server`, `delete_screenshot`). | ~180–220 lines |
| Total Rust | 3 files changed, 2 new | ~400–480 lines |

Total for the instance page, all Slint plus Rust: roughly 550–650 changed lines in about 10 files (4 Slint edits, 2 new Slint files, 3 Rust edits, 2 new Rust files). I have not compiled anything, so treat that as a plan-level estimate. The risky parts are the typed array properties (`[image]`, `[string]`, `[bool]` must stay the same length) and the Horizon branch, which needs a real Horizon instance to test.

### C. Things the owner should know

- The screenshot tour does not use fixtures. `vx_ui_instance::load_fixture` (`crates/vx-ui-instance/src/screenshot.rs:34`) is never called, so the tour in `crates/vx-ui-slint/src/shell.rs:373-440` cannot show data either. After wiring, the tour will show live seeded data (`horizon-7f3a21`, `create-workshop-b81d57`), which is correct. The `instance/<tab>` form (no id) sets the route without `route-changed`, so it will not load. Use `instance=<id>/<tab>` for the tour.
- The Launch button uses `launch_instance`, which may return a confirm-required state. I did not read `crates/vx-game/src/launch/bridge.rs` to confirm the contract. Needs a check before wiring Launch.
- Health is optional (`call_optional`), which is fine.

## Visual audit of shots 24–28 (round 2 check of r1 P1/P2 for instance pages)

Round 1 items confirmed fixed: the header frame now shows on Saves, Diagnostics and Settings (shots 26–28); the panels sit at the correct y (≈203 px at 1180, i.e. 332 canvas px); the double-drawn container is gone; the back arrow, cover and Launch play glyphs are now icons; the Check history tab exists (shot 27); the tab x positions match mockup 26 at 1920 (Content 254, Saves 367, Diagnostics 461, Settings 608).

Round 1 item that regressed: the tab font was raised to 19.5px but the tab widths were not, so labels clip.

## Instance chrome (all tabs, shots 24–28)
- [P1] Tab labels are clipped on every instance tab: "Content" reads "Conten", "Saves" reads "Save s", "Diagnostics" reads "Diagnostic" at both 1180 (shots 24–28) and 1920 (shot 24). Mockup 26 has the full words. The label box is `parent.width - 16px` where the parent is `tab.w + 16`, so the text box is only `tab.w` wide (71 / 52 / 105 px) at the new 19.5 px size. The x positions are correct; only the widths are too small. — `crates/vx-ui-slint/ui/pages/instance.slint:122` (`w` values) and `:125` (`width: parent.width - 16px`) — fix: change line 125 to `width: parent.width;` and set the `w` values to the mockup 26 text widths at 1920: Overview `88px`, Content `74px`, Saves `54px`, Diagnostics `108px`, Settings `76px`. The underline at line 126 uses `tab.w`, so it follows automatically.
- [P2] Header nav "Instances" is not highlighted on the instance page. Mockup 26 has it accent-coloured with a 3 px underline at x 517–607. The header's active tab only matches `route == "instances"` (`chrome/header.slint:94-99` for the underline, `:117`/`:123` for colour), and `Nav.route` is `"instance"` on this page. — `crates/vx-ui-slint/ui/app.slint:93` — fix: `route: Nav.route == "instance" ? "instances" : Nav.route;`.
- [P1] Saves, Diagnostics and Settings show default data that reads as real. Saves says "No worlds yet / Play the instance to create a world." (shot 26) because `InstanceMorePage` defaults to `status: "ready"` with empty rows (`pages/instance_more.slint:12`). Diagnostics says "All good" in green, "Last check / Not checked yet" and "Warnings 0 / No warnings to review" (shot 27), because `summary` defaults to "All good" (`pages/instance_more.slint:13`). Neither tab has loaded anything. This is a lie until the data is wired. — `crates/vx-ui-slint/ui/pages/instance_more.slint:12-13` — fix: default `status: "loading";` and `summary: "Not checked";` (and make the summary colour neutral while `last-check == "Not checked yet"`). Show the "Loading…" text while `status == "loading"`.
- [P1] "Loading instance…" never resolves on Overview and Content (shots 24–25 at both sizes). No Rust code sets `page-status`. This is the wiring gap in section 1–4 above. Noted once, per brief.
- [P2] Instance header name and subtitle are blank on every tab (shots 24–28). Same cause: `instance-name` and `subtitle` have no source. Also Settings fields are blank (shot 28): Instance name, Memory limit reads "4096 MB" only because it is the default, Window size reads "0 × 0", and Java path/JVM args show placeholders. Data-driven, not visual; covered by the wiring plan above.

## Settings (shot 28, 1180)
- Verified OK: row pitch, dividers and "Delete instance / Cancel / Save changes" placement match r1 and mockup 36 at the layout level.
- Values are data-driven and could not be judged; re-check after wiring.

## Mod information (not in shots 24–28)
- Not checked in this round.

## Files to change
- `crates/vx-ui-slint/ui/pages/instance.slint` (line 122 widths, line 125 text width)
- `crates/vx-ui-slint/ui/pages/instance_more.slint` (lines 12–13 defaults)
- `crates/vx-ui-slint/ui/app.slint` (lines 25, 75–88, 93)
- `crates/vx-ui-slint/ui/host/instance.slint` (new: `InstanceState`, `InstanceHost`, `InstanceMoreState`, `InstanceMoreHost`)
- `crates/vx-shell/Cargo.toml` (native feature list line 15; deps)
- `crates/vx-shell/src/pages/mod.rs` (module list and attach calls)
- `crates/vx-shell/src/pages/instance.rs` (new)
- `crates/vx-shell/src/pages/instance_more.rs` (new)
- Read only for the Launch contract: `crates/vx-game/src/launch/bridge.rs`

Summary: P1 ×2 (tab label clipping; default "No worlds yet" / "All good" data), P2 ×1 (header nav not highlighted), plus the wiring gap (not a P-level finding).
