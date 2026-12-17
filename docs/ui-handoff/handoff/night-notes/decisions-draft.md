# Overnight decisions draft (2026-12-17/18)

Source: every NIGHT-REPORT*.md under `/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-*/`.
Skipped: anything already in `/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/happy-kilby-9b9cae/decisions.md`, routine "did not compile" and "rustfmt passed" notes, and items that only repeat your accepted answers.
Where a run has two reports (night-u3, night-u6), the second "pass 2" report supersedes the first and only it is used.

## Cross-run items

- OWNER: No page is connected to the app yet. `app.slint`, shell routing and bridge-to-Slint wiring sat outside almost every run's file list, so Home, Instances, Discover, Instance detail, Skin, Accounts, Horizon, Settings, Panels, the controls gallery and the Windows frame are all unwired.
- OWNER: Nothing was compiled or tested. Every run was barred from Rust/Slint builds, so CI is the first compile check. U0 says the workspace is not expected to compile until the old crates are removed and shell and CI are rewired.
- OWNER: Several runs disagree with the B1 backend commit (6177dbc2). See the conflict items under night-u3, night-u4, night-u5b, night-u7 and night-u9a.

## night-b1 (backend gaps, 6177dbc2)

- Added an optional `server_address` argument to `launch_instance`, resolved through Quick Play. An explicit address wins over a stale saved-world request.
- Added `ui.home.selected_instance` as a new config key for the Home selection.
- Added `ui.instances.filter_tab` plus the view and sort keys, so Instances view state can persist.
- Horizon build sizes are measured from the installed files, and the field is new. Conflicts with night-u7, which says sizes are unavailable.
- Saved skins gained an `origin_id` link back to the catalog skin.
- OWNER: `list_backups` now scans each world's archive for an icon on every list call. Long backup lists may get slow.

## night-controls (shared Slint control library)

- Designed focus rings, disabled opacity, pressed feedback, tooltip, toast, modal and ring progress myself, because the screenshots do not show those states.
- The progress ring is a bordered circle, not a value-shaped arc, because Slint has no arc primitive here.
- The avatar fallback is text and a glyph. Image loading is left to the page.
- The indeterminate progress bar is a static fill for now, with no animation.
- Popups and context menus rely on the owning page for Escape and focus handling.

## night-icons (Lucide icon set)

- Minimize, maximize and close glyphs are shared across both OSes. Linux's round button backgrounds are left to styling.
- A generic geometric loader mark replaces any Minecraft-branded logo.
- Added generic file-type glyphs that the mockups do not show.
- Added Lucide icons under the ISC licence, with its LICENSE file.

## night-tests

- Did not add a test for the `search_content` installed and installing overlay. The app fixture cannot inject search results, so a test would depend on the network.
- Quick Play tests live in the Quick Play service test, because the launch response does not return the normalized address.
- Reused the existing `horizon_parts` storage test rather than duplicating it.

## night-u0 (shell skeletons)

- Kept the placeholder pages deliberately small, because each later page run owns its own page.
- OWNER: Old crates were not removed. Shell and CI still reference removed APIs, so the workspace is not expected to compile on this branch yet.

## night-u1 (Panels)

- The unpictured profile menu lists live accounts, marks the active one, and links to Accounts.
- The unpictured gear menu offers shortcuts to four Settings sections plus Open Settings.
- The unpictured refresh menu runs `check_for_updates` and shows busy and status text.
- Download percentages appear only for live tasks. None are inferred from stopped download groups.
- Notification actions map only to a whitelisted set of intents. The shell must implement their effects.

## night-u2 (Home)

- The selected instance is moved to the first, expanded card. If nothing is selected, the newest recent instance is chosen.
- Backend errors show an empty placeholder model, and a themed message appears when nothing has been played.
- Wallpaper cycling is not faked, because the backend has no wallpaper-cycle method.
- Selected-instance persistence is not wired in this page. The key `ui.home.selected_instance` now exists, per night-b1.

## night-u3 (Instances, pass 2; supersedes the first pass)

- The overflow menu offers only Open overview and Settings. No destructive action was invented.
- Recently played simply keeps the `list_instances` order, because the bridge already sorts that way.
- Instances with no icon show an accent loader glyph. `icon_data` is not decoded.
- Missing playtime shows as "0h 00m" and missing last-played as "Never".
- OWNER: Broken instances arrive as plain strings, so the page cannot offer Repair or Remove. Also, the report says view, sort and filter persistence is unavailable, which conflicts with the new config keys in night-b1.
- Kept the 1356 px width for the Instances panel, matching the mockups.

## night-u4 (Discover)

- Six filters each get an equal 210 px width, to fix the uneven widths in the mockup.
- Horizon's "Relevance" maps to the backend `downloads` sort. "Recently updated" maps to `newest`, because Horizon accepts only those three sorts.
- "Horizon mods" maps to the registry kind `native-mod`. Infinite paging is turned off in Horizon mode, because that API has no page argument.
- The Minecraft version defaults from the chosen instance. Installs stay disabled with a prompt when no instance is chosen.
- A create-instance action appears when no instances exist, and a create-Horizon-instance action appears when Horizon has no target.
- Malformed or missing update timestamps show "date unavailable".
- OWNER: Install-to ignores last-used persistence and uses the first instance. That conflicts with the `ui.instances.last_install_to` key added in night-b1.
- OWNER: The report says Space Grotesk is not present in its worktree, even though decisions item 5 says the fonts are bundled. Confirm the font asset landed.

## night-u5a (Instance detail)

- OWNER: The content column is 1392 px wide, while the Instances page uses 1356 px. That breaks decision 12's one-frame-per-family rule. Confirm which width is right.
- A failed health load shows "Health unavailable", not a clean state.
- Shaders are a single-active selection.
- Lists longer than three rows use a compact up and down pager.
- Saves, Diagnostics and Settings render through a generic children slot, so the caller must pass the matching component.
- Thumbnails and the cover use a themed glyph until images are bound.
- Build profile offers only the three values in the mockup. There is no Horizon runtime or build picker.

## night-u5b (instance_more)

- OWNER: Join is hidden because "launch_instance does not accept a server address". That is wrong now, since night-b1 added `server_address`. Decide whether to show Join.
- The Appearance preset row was removed from Settings, because per-instance appearance is not supported.
- Server address and ping and player counts replace the mockup's last-played line.
- Delete, restore and ignore emit callbacks only. Their confirmation dialogs are not built.
- There is no bridge method to open the worlds folder. The screenshot View action only emits a callback.
- Long lists use a scrollable region with a 144 px row pitch.
- Thumbnails use neutral placeholders, not mockup artwork.

## night-u6 (Skin, pass 2; supersedes the first pass)

- Cape tiles use a generic star glyph, not per-cape artwork. Map live capes to artwork if the mockup names should stand for live capes.
- The active cape has no accent border yet, even though the data is parsed.
- The page sits at x=87, one pixel right of the mockup's x=86. It could not be fixed under the file allowlist.
- The custom category menu and Load more lack keyboard focus handling.
- Catalog Apply and Save chain two bridge calls: `skin_texture`, then `upload_skin` or `save_skin`.
- `vx-ui-skin/src/lib.rs` was already over the 800-line cap before this work.

## night-u7 (Accounts and Horizon)

- The "Delete folder" button was renamed "Remove", and it now asks for confirmation, because `remove_account` removes the account record.
- Sign out appears only for Microsoft accounts, because the bridge rejects other account types.
- Accounts with no usable skin texture show initials as the avatar.
- The Horizon instance list is capped at three entries, with a fixed Instances link.
- Installed build sizes show an em dash, because the report says the backend has no per-build sizes. This conflicts with night-b1.
- The Play action maps to a route-level callback.

## night-u9a (Settings)

- OWNER: The report removes the single-value dropdowns and the Design gallery, following Q47. That contradicts decisions item 3, which says those dropdowns get real options. Decide which applies.
- OWNER: Wallpaper cards use flat theme colours, not the mockup scene images. That contradicts decisions item 4.
- OWNER: The wallpaper and preset wrappers call bridge methods that do not exist yet (`list_wallpapers`, `add_wallpaper`, `remove_wallpaper`, `next_wallpaper`, `current_wallpaper`, `presets`, `reset_appearance`) and pass guessed payloads (`{path}`, `{id}`).
- Tab order and visibility opens from the Interface row, and Interface stays highlighted in the sidebar.
- The sidebar search field is not connected to the navigation filter yet.

## night-u9b (Settings, more sections)

- Data folder and update status show empty values until live data arrives. No screenshot values are fabricated.
- Java runtime details and audit rows show loading copy until data arrives.
- The Usage screen does not render category bars from `horizon_parts` yet.
- Config get and set, and destructive confirmations, are visual only for now.

## night-win (Windows and Linux frameless window)

- The close hover colour is `#C42B1C`, following the task. The scout checklist had `#E81123` from an older mockup estimate.
- Windows keeps the thick-frame and system window styles, so resize, DWM shadow and Snap still work. Runtime behaviour is unverified.
- Windows corners request the rounded-corner attribute, but Windows decides the corner appearance itself.
- The Linux frame code is used for every Unix target. Other targets need their own implementation.
- The close button only hides the window. Any quit-confirmation flow must run in the shell's close callback.
- The resize hit area is 8 px at the corners, overlapping the 6 px edges, so diagonal resize is easy to grab.
- OWNER: The Windows exe icon needs the `embed-resource` build dependency, which is not added. The snippet writes a temporary .rc file. Its API and version are unverified.
