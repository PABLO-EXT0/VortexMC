# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org). The version lives in `Cargo.toml` (`[workspace.package]`).

## [Unreleased]

## [1.3.8] - 2026-12-31

### Added
- **Drag to reorder:** Drag instances or Home islands to arrange them. The sidebar follows, and Instances has a new "My order" sort.
- **Launch timer:** While a game is starting, the Play button shows how long it has been.

### Fixed
- **Windows:** The launcher opens maximized, and the taskbar bar and "Running" label go away when you close the game.
- **Skins and arrows:** Skins that stayed blank load again, and Home islands slide the way you press.

## [1.3.7] - 2026-12-27

### Fixed
- **Upside-down background:** The blurred wallpaper behind the Instances page is the right way up.
- **Native Horizon instances:** New instance now asks whether a Horizon instance is Nightly or Native. Until now it could only make Nightly ones, so there was nowhere to add Horizon mods.

## [1.3.6] - 2026-12-26

### Added
- **Blur slider:** The background blur is now a percentage, from sharp to very soft.

### Fixed
- **Horizon instances:** New instance has a Horizon choice again, and the Horizon and Discover pages open it. Since 1.3.4 nothing in the window could create one.

## [1.3.5] - 2026-12-23

### Fixed
- **Windows title bar:** Windows no longer shows an old title bar over the top of the launcher.
- **Taskbar:** The window now opens clear of the taskbar instead of reaching under it.

## [1.3.4] - 2026-12-22

### Added
- **A new look, Skylands:** The whole launcher is redrawn. Each instance is a floating island, the scenery changes every day, and the colours follow it.
- **Your own servers:** Create and run a Minecraft server on this computer from the Servers page.
- **Player page:** Skins and accounts are on one page. The catalog shows whole skins in 3D, and a skin you choose shows at once.
- **Horizon progress:** A bar at the top of every page shows how far a Horizon build is and says when it is ready to play.
- **Sidebar editing:** Drag pages and instances into the order you like, or hide them.

### Changed
- **Horizon builds:** Use switches the build of the instance you choose, and each build says which instances use it. Modded instances need Build mods again after a switch.
- **Notifications:** Each one says what happened, to which instance, and how long it took.
- **Settings:** Theme presets, dimming and opacity now take effect. Settings that did nothing are removed.
- **Accent colour:** The accent follows your wallpaper after this update. To keep one colour, pick it in Settings.

### Fixed
- **Pop-ups:** Text no longer runs out of its box or gets cut off.
- **Accounts:** The name and skin change as soon as you switch account.
- **Settings file:** A settings file that is busy or cannot be read is left as it is instead of being replaced.
- **Security:** Two libraries that read downloaded data are updated to versions with security fixes.

## [1.3.3] - 2026-12-16

### Added
- **Refresh anywhere:** Use Refresh beside Downloads, or press F5, to retry the current page after reconnecting.
- **Discover Worlds:** Browse and search CurseForge worlds from Discover. World downloads open in the browser.
- **Instance warnings:** Dismiss unreadable-folder alerts for the session, snooze them for 24 hours, or open suggested fixes and retry the scan.

### Changed
- **Windows title bar:** Minimize, maximize, and close are now in the themed launcher header by default. The native title bar remains available in settings.

### Fixed
- **Custom skins:** Choose PNG and New skin now open a file picker.
- **Windows file dialogs:** Choosing a background or skin no longer opens a PowerShell window.

## [1.3.2] - 2026-12-15

### Fixed
- **Horizon mod bundles:** Allowed `icon.png`, root license/doc files (`README*`, `LICENSE*`, `ARTWORK_LICENSE.md`, etc.), and UTF-8 BOM in `horizon-mod.toml` inside `.hmod` bundles.
- **Horizon registry compatibility:** Accepted `.hmod` files for `native-mod` entries and `.zip` for `shaderpack` and `datapack` in Horizon registry downloads.
- **Horizon Overview:** Shown `Prepare` + `Check for a new build` buttons on the Horizon Overview card when a newer build is installed but not yet prepared.

## [1.3.1] - 2026-12-15

### Fixed
- **Horizon mod bundles:** Allowed `Cargo.lock`, `Cargo.toml`, `mod.wasm`, `uses.json`, docs, and `src/` source files inside modern Horizon `.hmod` and `.hnmod` packages so registry mods no longer fail with `"The mod holds an unexpected file: Cargo.lock"`.

### Changed
- **Horizon release fallback:** Kept `horizon-rust/horizon` as primary and `dl.playhorizon.dev` as mirror, and added `PABLO-EXT0/horizon-backup` as a final signed fallback.

## [1.3.0] - 2026-12-15

### Changed
- **Default Vortex layout revamp:** Added 3-tier surface depth with subtle top-edge light highlights, ambient atmospheric glow on Home and Instance Detail, grounded 3D skin pedestal lighting, uppercase eyebrow typography, and unified active pill/tab/sidebar indicators across the launcher.
- **Living Launchpad Home:** Surfaced the active instance health pill and launch progress strip directly on the Home hero, made the full 6-tile grid responsive at compact sizes (`860×620`), prevented premature `Recent` tile title truncation, and refined Light theme hero controls and `What's new` contrast.
- **Instance Detail & Instances:** Switched `CinemaCard` artwork to `image-fit: cover` with rounded clipping and a smooth footer gradient fade, consolidated Instance Detail's stacked group/sub-tab bars into a single-tier navigation strip on wide windows, added a protective hero gradient scrim, and balanced the Overview bento layout.
- **Discover storefront:** Streamlined header and filter chrome so up to 9 cards fit above the fold, and rebalanced card headers so author and download counts display without premature truncation.
- **Accounts, Skin & Settings:** Balanced two-column layouts, unified disabled primary button styling (e.g. `Apply` on Skin), and replaced floating text actions with consistent button chrome.

## [1.2.4] - 2026-12-11

### Changed
- Menus, dialogs, the search palette and toasts arrive with a clearer direction. Cards, lists, the Play button and page changes have new motion.
- A new Motion setting, Motionless, removes all movement from popups and pages. Reduced motion still works as before.

## [1.2.3] - 2026-12-03

### Fixed
- Installing an update from Settings failed with "there is no reactor running". Versions 1.2.0 to 1.2.2 cannot update themselves: download the new version once by hand.

## [1.2.2] - 2026-12-03

### Changed
- When Horizon's GitHub release cannot be reached, the Nightly is downloaded from dl.playhorizon.dev, Horizon's own site. It must be signed with the same release key. GitHub is used again as soon as it answers.

## [1.2.1] - 2026-11-29

### Changed
- The start-up screen no longer has a minimum time: it leaves as soon as VortexMC is ready, with a shorter fade.

### Added
- VortexMC is also available as a Flatpak for Linux, from flatpak.vortexmc.space.
- In the Flatpak, file dialogs open through your desktop, and updates come from Flatpak instead of the launcher.

## [1.2.0] - 2026-11-27

### Changed
- A new native window. VortexMC no longer runs inside a web browser engine: the whole interface is drawn natively, so it starts faster and idles at about 70 MB of memory instead of about 800 MB. The WebView2 runtime (Windows) and WebKitGTK (Linux) are no longer needed.
- The VortexMC layout is redesigned: a top bar, new dark and light colours, a Home page of tiles, and new Discover, instance, Horizon, Instances, Accounts, Skin and Settings pages.
- Every app layout and theme is carried over: Crit, Prism, XMCL, Leather and the others, with your colours, accent, density and navigation.
- Discover is one page for mods, modpacks, shaders, resource packs, data packs and Horizon mods, and says why something cannot be installed.
- Instance pages group their tabs, list and remove data packs, and offer twelve new block icons.
- Your instances, worlds, accounts and settings are untouched; the installer upgrades the previous version in place.
- Pointer effects are removed for now and will return in a future update.

### Fixed
- Windows display scaling: the sidebar highlight now stays behind the selected page. The 1.1.1 fix is replaced by the new native window, where the highlight is part of the row itself.
- Settings > Appearance > UI scale takes effect at once, keeps the page filling the window, and stays set when the window moves to a screen with another scale.
- Importing a modpack: tick boxes show their tick and can be unticked, files that cannot be downloaded show their mod picture, and text boxes in dialogs have their label.
- With no instances, the Instances page keeps its heading at the top.
- Windows: the title bar shows the VortexMC icon.

## [1.1.1] - 2026-11-22

### Fixed
- Fixed scaling issue on windows
- More optimized RAM usage [ Rust rewrite coming soon]

## [1.1.0] - 2026-11-13

### Added
- Skins and capes library LabyMod and Critical catalogs, My skins, and capes. Apply works for every profile; offline profiles need no sign-in. [Inspired by CritLauncher, Shoutout chez pookie]
- Offline profiles can wear a catalog cape in every instance: Horizon and Java (through the local skin server).

### Fixed
- Java: an offline player's skin and cape no longer share one cached texture file, and a changed skin is no longer served from the old one's cache.

## [1.0.9] - 2026-11-13

### Fixed
- Complete layout rework, Removed all layouts and added Prism,XMCL layouts with great accuracy, More will be added to the future to ensure each layout is 1:1 of the original preset,Optimized the Interface and shell and recreated the settings menu
- Offline players now show the launcher's skin in vanilla and mod-loader games. A skin-loading mod in the instance still wins; with none, the launcher's skin is used.
- A skin-loading mod (CustomSkinLoader, SkinPort, Offline Skins) in an instance now wins over the launcher's skin on Horizon launches; with none enabled the launcher's skin is used as before.
- Settings > Interface: the App layout cards now take the full row with equal heights and reflow cleanly at narrow, medium and wide windows.
- The App layout cards and the mod loader tiles in Create Game now show icons.

## [1.0.8] - 2026-11-10

### Added
- Eleven more app layouts in Settings > Layout: Prism Launcher, Modrinth App, CurseForge, Official Launcher, SKLauncher / TLauncher, Badlion Client, PCL2 / HMCL, ATLauncher, GDLauncher, Console and Minimal. Picking a layout now also sets its navigation (sidebar or top tabs) and density, next to its colours; all three stay editable, Some are still buggy and underdeveloped, Please report in discord for patches if you encounter issues.

### Fixed
- Top tabs now work as well as the sidebar in every layout. The icon-only layouts (Crit, Lunar Client, Modrinth App, Badlion Client, GDLauncher, Minimal) keep their icons in a roomy row in top tabs and name each one under it on hover (beside it in the sidebar), Crit keeps its groups (your pages, Horizon, then Accounts and Settings at the far end), FastClient keeps its labels under the icons, and Home is sized to what is left of the window, so Crit's Launch bar sits where it does with the rail.
- The Home hero no longer puts its heading on the character when it is narrow (Prism Launcher, PCL2 / HMCL, ATLauncher, Console, Badlion Client and smaller windows): the heading moves above the figure. Prism Launcher's side panel is now just its buttons, and the side columns of Prism, ATLauncher and Badlion stay one column in narrow windows instead of overflowing.
- Light glass looked like a blank white wallpaper bug fixed, It should feel more glassy while keep note that glass dark is suggested as it looks better imo lol

### Changed
- New app icon
- App layouts are data and not exact replicas for copyright and licensing purposes "no money for lawyer, don't sue me lol, thanks"

## [1.0.7] - 2026-11-08

### Added
- Settings > Storage > Disk usage: see where the space goes by type (worlds, instance files, Java, backups, cache, trash), the biggest worlds first, and every instance's size, with a link to open each. It only measures; nothing is deleted or moved.

### Fixed
- The Home quick-action tiles showed raw text keys instead of their titles.
- The Home "Latest changelog" card was stuck on v1.0.1. It now shows the current release.

## [1.0.6] - 2026-11-08

### Added
- Ely.by accounts: sign in with username or email, password and two-factor code; tokens stay in the system keychain, the password is never kept.
- Online play for Ely.by accounts through authlib-injector 1.2.8 (downloaded on first use, SHA-256 pinned).
- Ely.by skins are read from Ely.by, shown on Home, Accounts and the skin page, and changed on ely.by.
- Horizon shows the skin of offline and Ely.by accounts.
- Horizon build profiles (Performance, Dev, Release) for when rebuilding with mods.

### Changed
- Import from file is better and smarter at detecting the loader and Minecraft version.
- Health checks now detect when low memory is the likely cause of lag.
- Smoother instances menu and other small UI fixes.

## [1.0.5] - 2026-11-07

### Added
- Better liquid glass themes.
- Other launcher layouts.
- Import from more launchers: SKLauncher, TLauncher, Crit Launcher, Lunar Client and FastClient.

### Changed
- Removed the old skin preview; the skin is now drawn in 2D for Windows compatibility.

### Fixed
- A glitch in the drop-down menus on Windows.

## [1.0.4] - 2026-11-07

### Changed
- Horizon mods that are not on the official list can now be compiled from outside the site. This is a security risk: only build mods you trust.

### Fixed
- The open-folder menu on Linux.
- An occasional crash that stopped the launcher from starting.

## [1.0.3] - 2026-11-07

### Added
- Copy or move worlds to and from Horizon instances, with a Worlds tab on Horizon.

### Changed
- Smaller Linux download: only the GTK web view is bundled.
- The Updates card no longer runs two sentences together.
- Releases are now published automatically, with the update feed included.

## [1.0.1] - 2026-11-06

### Changed
- Maintenance release; also checks the in-app updater end to end.

## [1.0.0] - 2026-11-06

First stable release.

### Added
- Microsoft sign-in, on by default and locking nothing: device code, several accounts, silent renewal, sign out, a designed state for every failure, and "Sign in again" tied to the account it is for. `VORTEX_MS_LOGIN=0` turns it off.
- Horizon owner gate, on its own switch and off until M21 (`VORTEX_OWNER_GATE=1` to test): asked again at every launch, the selected account first. An offline name plays behind an owner and never borrows its session.
- Import from other launchers: the official launcher, Prism, MultiMC and PolyMC, or any game folder, with a review, copy or move, and an optional Modrinth lookup so mods can update.
- Packs page: resource packs with order, format warnings and updates; shader packs with the active pack, presets and one-click Iris; drag-and-drop install; Horizon resource packs and `.hshader`.
- Horizon: Screenshots tab with live updates, viewer actions and zip export; registry browser with project pages; updates with rollback; mod sets; Safe mode; `.hpack` review and export; mod config editing; Horizon health rules.
- Instances with Vanilla, Fabric, Quilt, Forge and NeoForge; Java manager; Horizon support.
- Discover (Modrinth and CurseForge), mod manager, modpack install, update and export.
- Compatibility check, repair, crash analyzer, Safe mode, provenance badges, audit log, redacted diagnostics.
- Fast mode, worlds, backups, screenshots, servers, quick play, Discord presence, tray, signed self-update.
- Design system, themes, immersive home, onboarding, notifications, trash and undo, resumable downloads, accessibility and localization groundwork.

- Horizon native mods: install .hnmod/.hmod/.hpack/.hshader files or browse Horizon's registry, build a modded game with VortexMC's own Rust toolchain, no Horizon launcher needed. Every build needs your confirmation.
- Horizon build channels: Nightly updates in place and plays unmodified, Native is built from its own mods and pinned. Convert to a new instance to move between them.

### Changed
- Sign-in tokens live only in the system keychain. The private `tokens.json` fallback is gone: with no keychain a sign-in lasts until VortexMC closes, and an old file is moved in and deleted.

### Fixed
- Very long file paths no longer fail on Windows.
- A locked keychain no longer reads as signed out, and a sign-out the keychain refuses says so.
- The console keeps every line while the instance page is closed and repairs any it missed.
- The Mods tab stays sharp over glass themes and background images.
- The page could not reach the backend in a real window: the content security policy blocked what pywebview's bridge needs.
- A damaged cache database could stop the launcher from starting. Damaged settings, instance, account and content files now recover from a last-good copy.
- Closing the launcher now stops games and helper processes with their children, records playtime and keeps downloads resumable.
- Writes are flushed to disk before they replace a file, and two writers can no longer collide.

### Security (final hardening)
- Every download and redirect hop is limited to HTTPS and the trusted sites.
- Loader installers run only when their published checksum matches.
- Java and Horizon archives go through the shared extractor (caps, links, device files).
- Child processes no longer inherit VortexMC's own keys. Console exports are redacted.
- CurseForge files are never bundled into exported packs.
