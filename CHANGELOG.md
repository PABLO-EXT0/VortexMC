# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org). The version lives only in `vortexmc/__init__.py`.

## [Unreleased]

### Added
- Eleven more app layouts in Settings > Layout: Prism Launcher, Modrinth App, CurseForge, Official Launcher, SKLauncher / TLauncher, Badlion Client, PCL2 / HMCL, ATLauncher, GDLauncher, Console and Minimal. Picking a layout now also sets its navigation (sidebar or top tabs) and density, next to its colours; all three stay editable.

### Fixed
- Top tabs now work as well as the sidebar in every layout. The icon-only layouts (Crit, Lunar Client, Modrinth App, Badlion Client, GDLauncher, Minimal) keep their icons in a roomy row in top tabs and name each one under it on hover (beside it in the sidebar), Crit keeps its groups (your pages, Horizon, then Accounts and Settings at the far end), FastClient keeps its labels under the icons, and Home is sized to what is left of the window, so Crit's Launch bar sits where it does with the rail.
- The Home hero no longer puts its heading on the character when it is narrow (Prism Launcher, PCL2 / HMCL, ATLauncher, Console, Badlion Client and smaller windows): the heading moves above the figure. Prism Launcher's side panel is now just its buttons, and the side columns of Prism, ATLauncher and Badlion stay one column in narrow windows instead of overflowing.
- Light glass looked like a blank white wallpaper: its built-in backdrop was almost white, so the frosted panels had nothing to frost. The backdrop is now a mid-tone gradient in the accent and cool blues, the base under it is that gradient instead of a flat colour, light glass starts a little clearer, and the Home hero uses the same fill as the other panels. Text contrast is still guaranteed by the same floors, and your own background picture still replaces all of it.

### Changed
- New app icon: the orange swirl, for the window, tray, installer and AppImage, and as the one-colour mark inside the app (it takes your accent). `tools/make_icon.py` and `tools/trace_mark.py` rebuild them from `tools/icon_source.png`.
- App layouts are data: one registry entry per layout (regions, which Home pieces go where, navigation, density, default look, css class). One function draws Home from it, the Settings cards are drawn from the same region data, and the layout list is derived from the registry, so a layout can no longer be added in one place and forgotten in another. Existing layouts look and behave as before.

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
