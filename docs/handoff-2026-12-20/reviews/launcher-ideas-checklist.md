# VortexMC — ideas and improvements checklist

2026-12-18

Grounded in the r3 screenshots, the mockups and the code on `claude/project-thread-b7z9ix`.

Each item is tagged with effort (S, M or L) and impact (★ to ★★★). Items marked "(review §x)" are already detailed in `reviews/launcher-optimization-review.md` and are only pointed to here. UI bugs are in `/home/user/audit/FINAL-REVIEW.md`; this file is ideas.

## Top 10 to do next
- [ ] Make text readable at the default window: open at about 1440x900 (or 80% of the screen), and never scale the canvas below 0.75; scroll instead. — M ★★★
- [ ] Wire the instance controller (u5a), so Overview, Content, Saves, Diagnostics and Settings show real data instead of "Loading…" and default values. — L ★★★
- [ ] Bundle default Steve/Alex skins and always render a 3D figure (Home hero, Skin page, account avatars) instead of the grey mannequin and the "P" letter tile. — M ★★★
- [ ] One results surface for Settings actions: a side sheet or toast for log tail, release notes, security checks, the trash list and the storage breakdown (today their results are discarded). — M ★★★
- [ ] First-run import wizard on top of `vx-import` (detect Prism, MultiMC, CurseForge, Modrinth App, ATLauncher, GDLauncher and the vanilla `.minecraft`), offered from the empty Home and Instances states. — M ★★★
- [ ] Cover art pipeline: auto-pick the newest screenshot, the modpack logo or a loader-tinted gradient. Decode on a worker at drawn size × scale and cache it (review §2.3). — M ★★★
- [ ] Crash-to-fix loop: after a non-zero game exit, open Diagnostics with `check_health` results and one-click `fix_health_issue` buttons. — M ★★★
- [ ] Update checks honour the "Check automatically" setting and the 24 h throttle; nothing on the network at startup when it is off. — S ★★
- [ ] Design-token pass: one dropdown, stepper, separator and error-state component used by every page (the Settings inconsistencies come from forks). — M ★★
- [ ] Screenshot tour waits for data (or uses fixtures) and runs at 1180, 1920 and 2560 in CI, with an image diff against the previous run. — M ★★

## Home
- [ ] Show the full instance name on the selected card; shrink the font for long names instead of eliding. — S ★★
- [ ] Order "Recently played" by `last_played`; keep only the selected card pinned. — S ★★
- [ ] Hover a compact card to show a Launch button, so the user doesn't have to select it first. — S ★★
- [ ] Show live state on the selected card: "Installing 42%", "Running 12 min", "Needs repair" with a fix button. — M ★★★
- [ ] Hero status pill: online, offline or expired account, with a "Sign in again" link when the token has expired. — S ★★
- [ ] Anchor the rail to the bottom of the window, so there is no empty band at 16:10. — S ★★
- [ ] Wallpaper pager: show the wallpaper name on hover, and right-click for "Set as default" or "Open Settings → Wallpapers". — S ★
- [ ] Optional "news" strip: Minecraft release notes, Horizon build notes and launcher updates, collapsible. — M ★
- [ ] "Continue where you left off": last world and last server as quick-join chips (quickPlay). — M ★★
- [ ] Day and night wallpaper switch by local time, using the existing presets. — S ★

## Instances
- [ ] Use the right `last_played` type (float) so "Never" and the sort are correct. — S ★★★
- [ ] Multi-select (Shift and Ctrl) with bulk actions: update, back up, move to group, delete to trash. — M ★★
- [ ] User-defined groups or folders with collapse, plus pinned favourites. — M ★★
- [ ] Duplicate instance, with options to share worlds, configs or none. — M ★★
- [ ] Export as `.mrpack` and a CurseForge zip, plus "share as code or link" for small packs. — M ★★★
- [ ] Per-instance playtime chart and session history (the data is already in the ledger). — M ★
- [ ] Right-click menu on cards: open folder, edit, duplicate, back up, export, delete. — S ★★
- [ ] Drag-drop a `.mrpack`, `.zip` or `.jar` onto the window to import or install. — M ★★★
- [ ] Show a disk size per instance on the card, with a "clean caches/logs" action. — S ★
- [ ] Search across instance names, mod names and tags ("which instance has Sodium?"). — M ★★
- [ ] A compact list view with sortable columns (name, loader, version, playtime, size, last played). — M ★

## Instance pages and modding workflow
- [ ] Mods list with enable/disable toggle, update-available badges and "update all" with a changelog preview (`update_mods`). — L ★★★
- [ ] Dependency awareness: warn about missing dependencies and incompatible pairs before launch, and offer to install them. — L ★★★
- [ ] Snapshot before updating mods (`backup_instance`), with a one-click rollback. — M ★★★
- [ ] Profiles or loadouts: named mod sets (e.g. "performance", "shaders") switchable per launch. — L ★★
- [ ] Switch a mod's version from its info sheet (`switch_mod_version`), showing the version's loader and MC compatibility. — M ★★
- [ ] Unknown-jar identification by hash against Modrinth and CurseForge, adding names, icons and update tracking. — M ★★
- [ ] Config file editor with search for `config/`, with JSON/TOML syntax checks. — L ★
- [ ] Live game console during play, with filter, search, copy and "upload log" (redacted). — M ★★★
- [ ] Launch options: safe mode, demo, quickPlay world or server, custom resolution, wrapper command (gamemode, mangohud). — M ★★
- [ ] Performance tab using `get_performance`: RAM and FPS over the last session, with a memory recommendation. — M ★★
- [ ] Show the full instance name, loader and version in the header (it is empty today). — S ★★
- [ ] Worlds: back up, restore, copy to another instance (`start_world_transfer`), and open in a file manager. — M ★★
- [ ] Screenshots gallery with a lightbox, copy-to-clipboard and "set as cover". — M ★★
- [ ] Servers tab: ping, player count, MOTD icon, "join directly". — M ★★
- [ ] Resource packs and shaders with previews and ordering by drag. — M ★★

## Discover
- [ ] Result cards show downloads, follows and the last update, and a "works with <instance>" badge. — S ★★
- [ ] Project detail sheet: gallery, description (markdown), versions table, dependencies, links. — L ★★★
- [ ] Install-with-dependencies in one click, with a summary of what will be added. — M ★★★
- [ ] Remember filters per instance; "Install to" defaults to the selected Home instance. — S ★★
- [ ] Infinite scroll or "Load more" with a skeleton grid (today the error/empty state is the only thing tested). — M ★★
- [ ] Offline mode: show cached last results with an "offline" banner instead of a blank error panel. — M ★★
- [ ] Modpack browsing with "Create instance from pack" and a version picker. — M ★★★
- [ ] Debounced search while typing; Enter isn't required. — S ★★
- [ ] Unify the error-state component with Skin (same icon, title, hint and button). — S ★

## Skins and capes
- [ ] Live 3D preview, rotatable with drag, poses, an elytra toggle and the cape shown. — L ★★★
- [ ] Skin history: every applied skin is saved locally, so reverting takes one click. — S ★★
- [ ] Drag-drop a PNG onto the preview; validate the 64x64 or 64x32 format and show the slim/classic guess. — S ★★
- [ ] Apply the same skin to several accounts. — S ★
- [ ] Offline accounts get a local skin and cape shown in-game via the existing `set_offline_cape`. — M ★★
- [ ] Merge the error text into one line: "Can't reach laby.net. Check your connection." — S ★

## Accounts
- [ ] Provider logos on the Microsoft and Ely.by buttons, and a status per account (valid, expired, offline). — S ★★
- [ ] Device-code sign-in fallback with a QR code for machines without a browser. — M ★★
- [ ] Per-instance default account ("always launch this pack as Alt"). — M ★★
- [ ] Quick account switch from the header chip with skin faces. — S ★★
- [ ] Size the "Other players" panel to its content; put the empty state's call to action next to "Add a profile". — S ★

## Horizon
- [ ] Explain each step of the stepper on hover ("Install tools: JDK + build tools, ~300 MB"). — S ★★
- [ ] Build progress with an ETA and a streaming log; notify when done. — M ★★
- [ ] Keep N builds with automatic pruning, showing disk use per build. — S ★★
- [ ] Changelog diff between the installed build and the new build. — M ★
- [ ] Replace "0 KB" with "—" and empty states with a single clear next action. — S ★

## Settings
- [ ] Settings search actually filters rows across sections, with highlight and a jump-to. — M ★★
- [ ] Helper text under each row (the mockups have it) and a "Reset to default" per row. — M ★★
- [ ] Global Java manager: install Temurin 8, 17 or 21 with one click; auto-pick per MC version; show the vendor as "Temurin 21 (system)". — M ★★★
- [ ] Memory slider shows the system RAM and a recommended range; warns above 75% of RAM. — S ★★
- [ ] Default JVM argument presets (Aikar, ZGC) via `apply_jvm_preset`, with an explanation. — S ★★
- [ ] Export and import all settings as a file (Settings sync step one). — M ★
- [ ] Show local time or relative time everywhere ("checked 2 min ago"), never UTC. — S ★★
- [ ] "Reduce motion" really disables animations (review §4). — S ★★
- [ ] Usage and Audit log sections reachable from the nav (they exist in code and mockups 52 and 53). — S ★
- [ ] Clear Storage → "Clean up" wizard: old logs, crash reports, unused libraries and assets, orphaned Java runtimes. — M ★★

## Notifications, downloads and panels
- [ ] Downloads panel: per-file speed and ETA, pause and resume, retry failed, "open file". — M ★★
- [ ] Notification actions inline: "Update 3 mods", "Open crash report", "Sign in again". — M ★★
- [ ] Desktop notifications when a long task finishes while the window is hidden or minimised. — S ★★
- [ ] Taskbar or dock progress for downloads (`WindowCmd::Progress` exists but is a no-op). — M ★★
- [ ] Global task center: every running task with cancel (`cancel_task` exists). — M ★★

## Onboarding
- [ ] Three-step first run: theme and wallpaper → account → import or create the first instance. — M ★★★
- [ ] Detect existing `.minecraft` saves and offer to link worlds into a new instance. — M ★★
- [ ] Hardware check on first run (RAM, GPU driver, Java) with suggested defaults. — M ★★
- [ ] An empty-state illustration plus a single primary action on every empty page. — S ★★

## Accessibility and input
- [ ] Full keyboard navigation for the header tabs, cards and dialogs, with visible focus only for keyboard use (no sticky rings after a click). — M ★★
- [ ] Shortcuts: Ctrl+K command palette (search instances, settings and actions), Ctrl+L launch selected, Ctrl+, settings. — M ★★★
- [ ] Text-size setting (90–130%) independent of window size. — M ★★★
- [ ] Minimum contrast 4.5:1 for all body text; check it in CI with a token contrast test. — S ★★
- [ ] Screen-reader names (`accessible-label`) on icon-only buttons (settings, refresh, downloads, bell, pager). — S ★★
- [ ] Localisation pipeline (the i18n keys exist) with the first non-English locale. — L ★★

## Performance and RAM
- [ ] Settings wallpaper thumbnails decoded on a worker at thumbnail size (review §2.1). — S ★★★
- [ ] Wallpaper pipeline: decode once, drop the static duplicate cache, blur at quarter size (review §2.2). — S ★★
- [ ] Image LRU cache shared by covers, icons and thumbnails (review §2.3). — M ★★★
- [ ] Settings reload only the changed section instead of about 13 serial bridge calls per toggle. — S ★★
- [ ] Zero idle wake-ups: replace the timers with events (review §4). — M ★★
- [ ] Run `xtask uiram` in CI with a per-route budget and fail on regressions (review §2). — S ★★
- [ ] Lazy-instantiate pages (`if` instead of `visible`) so hidden pages hold no models. — M ★★
- [ ] Unload the wallpaper while the game runs and the launcher is minimised. — S ★★

## Reliability
- [ ] Atomic config writes with a backup copy and recovery on corrupt JSON. — S ★★
- [ ] Download verification by hash for every file, with automatic re-download of corrupt libraries ("Repair instance"). — M ★★★
- [ ] Network: retry with backoff, mirror fallback for Mojang and Modrinth, and a clear offline banner app-wide. — M ★★
- [ ] Crash reporter for the launcher itself: redacted bundle via `report_ui_error`, opt-in upload. — M ★★
- [ ] Single-instance guard that brings the existing window forward (the claim exists; verify it focuses). — S ★
- [ ] Safe shutdown: block quit while an install or backup writes, or resume it next start. — M ★★

## Window and visuals
- [ ] Ship a 2560x1440 (or 4K) wallpaper source and per-monitor HiDPI scaling (OS scale × fit). — S ★★
- [ ] Decode covers at drawn size × window scale factor, and re-decode on scale change. — S ★★
- [ ] Remember the window size per monitor, and open centred on the monitor under the cursor. — S ★
- [ ] Logo: settle on one mark (mockup V-vortex glyph or the swirl) across the header, window icon and installers. — S ★★
- [ ] Light theme and a high-contrast theme from the same tokens. — M ★
- [ ] Wallpaper-matched accent with a contrast guard, so the accent never fails on buttons. — S ★

## Packaging and updates
- [ ] Delta updates for the AppImage (zsync) and an in-app "What's new" after updating. — M ★★
- [ ] Flatpak, AUR and winget/Scoop manifests generated by xtask. — M ★★
- [ ] Update channel setting (stable or beta) with signed manifests (signing already exists). — S ★★
- [ ] A portable mode: data folder next to the executable when a `portable.txt` exists. — S ★

## Developer and CI
- [ ] CI screenshot tour at 3 sizes, with fixtures for panels and instance pages, and an HTML contact sheet artifact. — M ★★★
- [ ] Visual diff gate: fail when a page differs from the approved baseline by more than N% without a label. — M ★★
- [ ] Lint for Slint: forbid hex literals outside tokens, and forbid fixed-width Text without `overflow` or `wrap`. — M ★★
- [ ] `cargo check --workspace --all-targets` as a pre-push hook (review §5). — S ★★
- [ ] Contract tests between bridge JSON and UI parsers (would have caught the `last_played` float/int bug). — M ★★
- [ ] Storybook-style gallery route for every control state (the gallery exists; add it to the tour). — S ★
- [ ] Faster CI via the items in review §1 (test=false, profiles, workflow graph). — S ★★★
