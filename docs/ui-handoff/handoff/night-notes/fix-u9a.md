# Fix list: u9a Settings part A (worktree /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a)

Kinds: C = compile, M = missing, L = layout, S = size/process. Line numbers are from the reads; where unsure the construct is named instead.

## Compile errors

1. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-slint/ui/pages/settings/controls.slint, ToggleControl (line ~39): `in property<bool> checked` is assigned in key-pressed and clicked (`root.checked = !root.checked`). Fix: change to `in-out property<bool> checked`.
2. C - same file, SettingRow range branch (line ~74-94): `RangeControl changed(value) => { root.changed(root.label, value); }` passes an int to a string callback. Fix: `root.changed(root.label, "" + value);`.
3. C - same file, RangeControl (line ~52-73): PointerEventKind.move may not exist (verify against Slint 1.19 docs; use the member that exists, e.g. the pointer-move handling in TouchArea `moved`). Float-to-int assignment without rounding. Fix: wrap with `round(...)` and use `moved` if `move` is not a member.
4. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-slint/ui/pages/settings/appearance.slint, ThemePanel glass and WallpapersPanel dimming: int passed to string callbacks. Fix: `"" + value` on each callback argument.
5. C - appearance.slint, Text `root.amount + "%"` (int + string) in RangeControl/amount labels. Fix: `round(root.amount) + "%"` only if the type is int-compatible; otherwise use `"\(round(x))%"` form per Slint syntax, verified against 1.19.
6. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-slint/ui/pages/settings/interface.slint (28 lines): NumberStep passes int `value` to root.changed(string,string). Fix: `"" + value`.
7. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-slint/ui/pages/settings/tab-order.slint (29 lines): `root.visible-tabs[index] = value;` assigns an array element (not supported in Slint). Fix: build a new array in a function and assign the whole property, e.g. `root.visible-tabs = [...]` via a model that is rebuilt.
8. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-settings/src/lib.rs, SettingsController save/load/save_tab: `apply` closures are `impl FnOnce(T, ...) + 'static` without Send, but Bridge::spawn requires `done: impl FnOnce(...) + Send + 'static`. Fix: add `+ Send` to the closure bounds (and check T is Send).
9. C - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-core/src/lib.rs, upgrade_in_event_loop (line ~64-74): `f: impl FnOnce(T) + 'static` is passed into slint::invoke_from_event_loop, which requires Send. Fix: add `+ Send` to `f` and to T's usage, or pass a Send wrapper. Foundation file: report to the manager, do not edit from this slot.
10. C - crates/vx-ui-settings/src/lib.rs: dead branch `id == "settings"`. Fix: remove the branch.
11. C/S - crates/vx-ui-settings/src/lib.rs: duplicate logic between move_tab and tab_patch. Fix: have tab_patch call move_tab. (Quality, not a build break.)

## Missing features and wiring

12. M - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-settings/src/lib.rs: config_patch supports only ui.splash, ui.reduced_motion, ui.lite, ui.track_outside, ui.title_bar, launcher.start_on, ui.tabs_order. Everything else (appearance.*, interface, home, sound keys) returns Unsupported, so those controls cannot save. Fix: add patch keys for each control on mockups 37-42 and 51 (per 05-settings.md "Proposed NEW minimal appearance config schema"), or leave those controls disabled with a note.
13. M - crates/vx-ui-settings/src/lib.rs: the controller only uses get_config and set_config. The appearance bridge methods (list_wallpapers, add_wallpaper, remove_wallpaper, next_wallpaper, current_wallpaper, presets, reset_appearance) are not called. Fix: wire them in SettingsController for the Wallpapers and Presets panels. Note: api/ ledger in this worktree has no wallpaper entries (grep count 0); those methods exist only in the night-b2 worktree (crates/vx-shell/src/home.rs). Add ledger entries before wiring.
14. M - crates/vx-ui-settings/src/lib.rs: SettingsModel is never pushed into Slint. No wiring found from app.slint or vx-ui-slint/src/shell.rs (shell.rs only sets route "Home"). Fix: in vx-ui-slint shell, create the SettingsModel, call SettingsController::load, and set the Slint properties (sections, state, values) through upgrade_in_event_loop.
15. M - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a/crates/vx-ui-slint/ui/pages/settings.slint: callback `navigate` is declared but never invoked. StartupView "Manage skins" calls root.action("navigate","Skin"), which goes through appearance-action. Fix: route that action to `navigate` in SettingsPage and forward it to Header/AppWindow route setter.
16. M - appearance.slint: wallpaper cards are hard-coded (Aurora active statically). Fix: bind to the wallpaper list from the model (list_wallpapers), and set active from current_wallpaper.
17. M - appearance.slint: "Hello, Pablo" is hard-coded text. Fix: remove the name or bind to a non-personal value from config; do not ship a personal name.
18. M - appearance.slint / tokens.slint: Tokens.accent default #FFD277; mockup Lakeside accent is #FFBC79. Fix: derive accent from the selected wallpaper (match-accent setting) rather than the global default; update the default to #FFBC79 only if the spec says so (check 01-home-chrome.md).
19. M - interface.slint: single-value dropdowns (VortexMC/Compact/Classic, Top tabs/Side navigation) are not wired to tokens. Manager note requires real on-theme options that change tokens. Fix: add options and bind to Tokens or config keys.
20. M - motion.slint (14 lines): rows are static and not bound to config. Volume label uses root.amount, which does not update during drag. Fix: bind checked values to config and update the label from the live value.
21. M - startup.slint (15 lines): toggles have static checked values. Fix: bind to launcher.start_on and ui.* keys.
22. M - tab-order.slint: reorder does not update the displayed order in Slint. Fix: rebuild the visible model after move_tab returns.
23. M - tab-order.slint: emits key "ui.tabs_hidden", which config_patch does not support. Fix: use ui.tabs_order (or add the key in config_patch) so the save actually applies.
24. M - tab-order.slint: Home toggle is not disabled although lib.rs says Home cannot be hidden. Fix: set the Home row toggle `enabled: false` (or disabled-style) and keep checked true.
25. M - settings.slint: state overlay `if root.state == "loading"` is present, but the Rust side never sets state other than through screenshot names. Fix: set state to "loading" before load, and "ready" or "error" after the apply callback.

## Layout mismatches (Linux mockups, absolute px)

26. L - appearance.slint: tab x positions use a fixed 101px pitch. Presets should be at x 764 absolute (Theme 520, Wallpapers 622, Presets 764). Fix: place the tabs at 520, 622, 764 (relative to the content panel x 478, so 42, 144, 286). Verify the subtraction against the panel origin before committing.
27. L - appearance.slint: tab underline widths are 90 and 65; the mockup is about 106 and 70. Fix: set widths to 106 and 70.
28. L - tab-order.slint: toggle x 837 (right edge 1405). Mockup right edge 1410, so x 842 (width 48 gives 1362-1410 only if the x is 1362 in the absolute frame; check the relative offset). Fix: set the toggle right edge to 1410.
29. L - tab-order.slint: chevrons are off by about 4-5 px. Mockup chevron centres: up 1195, down 1257. Fix: move the chevron centres to 1195 and 1257.
30. L - tab-order.slint: missing hairline under the title (mockup 51 has one at y 252). Fix: add a Rule at y 252.
31. L - tab-order.slint: handle glyph "☷" differs from the mockup (three bars). Fix: draw three 2px-high rectangles, or use an icon, matching x ~535.
32. L - controls.slint, SettingRow: always draws Rule at y 86, adding a divider under the "Match accent" row on the wallpapers page where the mockup has none. Fix: add a `show-rule` property (default true) and set it false on that row.
33. L - controls.slint, ToggleControl: knob is #FFFFFF when checked; the mockup shows a dark knob. Fix: use the dark knob colour from the mockup (sample from 37-Settings-Appearance.png at the knob).
34. L - appearance.slint: glass and dimming labels are literal "72%" and "35%" and not bound to their sliders. Fix: bind the label text to the slider value (rounded).
35. L - appearance.slint: wallpaper cards use assets lakeside.jpg, cherry-dusk.png, aurora.jpg. Manager note says Windmill, Cherry Grove, Lakeside, 01/02/04 scenes from /mnt/storage/VortexMC/VortexMC-UI-Final/References/. Fix: copy the matching references into assets/ and reference them. Unverified which set is correct; confirm with the manager note.
36. L - Row pitch: the MANAGER NOTE in mockup-audit.md says one pitch of 80, but the measured pitch is 86.4 on screens 37/40/41/42/51 and 97 on 39 (presets). Fix: use 86.4 for those screens and 97 for presets; do not use 80 except on 38 (Rotate 357, Match 437, pitch 80). Flag the note as wrong to the manager.
37. L - Wallpaper card layout: cards at x 520-800, 822-1102, 1125-1405; image y 595-762; names y ~796; colour dot before each name; check at x ~1383. Add image button at 1207-1410, y 514-561. Verify each in the code against these values.
38. L - Control right edge: 1410 for Settings controls (per mockup-audit canonical). Glass slider track 1118-1330, label right edge 1409. Check the current code against these.

## Size and process

39. S - No size breaches found: all settings .slint files are under 500 lines (max 110), settings.slint is 74 lines, vx-ui-settings/src/lib.rs is 323 lines (crate limit 4000).
40. S - /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u9a: NIGHT-REPORT.md is missing (required by brief). HEAD is 71afafe6 ("Work in progress: u9a-2 stopped at the Codex usage limit, unfinished"), so the slice is an unfinished WIP commit. Fix: finish the work and write NIGHT-REPORT.md.
41. S - Root Cargo.toml line 3: `members = ["crates/*", "crates/vx-ui-settings"]` duplicates the glob. Harmless. Fix: remove the extra entry for clarity.
42. S - Unverified Slint assumptions (no compiler available to read): 8-digit hex alpha byte order (the code uses AARRGGBB, consistent with repo tokens such as #D9141A24); confirm with the verifier build on GitHub, not locally.
