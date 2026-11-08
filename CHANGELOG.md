# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org). The version lives only in `vortexmc/__init__.py`.

## [Unreleased]


## [1.0.6] - 2026-11-08

### Added
- Ely.by accounts: sign in with username or email, password and two-factor code; tokens stay in the system keychain, the password is never kept.
- Online play for Ely.by accounts through authlib-injector 1.2.8 (downloaded on first use, SHA-256 pinned).
- Ely.by skins are read from Ely.by, shown on Home, Accounts and the skin page, and changed on ely.by.
- Horizon shows the skin of offline and Ely.by accounts.

### Changed
- Better and smarter import from file.
- Health checks now support detecting low memory if it is the bottleneck for lag.
- UI fixes and smoother instances menu.
- Horizon profiles for when rebuilding with mods.

## [1.0.5] - 2026-11-07

### Added 
- Better liquid glass themes
- Other launcher layouts
- Added more launchers options for when importing [Sklauncher, Tlauncher, Crit launhcer, Lunar client, Fast cleint, More in the future]

 ### Changed
- Removed old skin preview and mapped it as 2d for windows compatibility
- Fixed windows drop down menu glitch 

## [1.0.4] - 2026-11-07

### Added 
- Fix open folder menu for linux
- FIxed occasional can't start crash

 ### Changed
- Compile non official horizon mods from the list outside the site. [ Sercurity RISK, Caution advised ]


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

### Security (final hardening)
- Every download and redirect hop is limited to HTTPS and the trusted sites.
- Loader installers run only when their published checksum matches.
- Java and Horizon archives go through the shared extractor (caps, links, device files).
- Child processes no longer inherit VortexMC's own keys. Console exports are redacted.
- CurseForge files are never bundled into exported packs.

### Fixed
- The page could not reach the backend in a real window: the content security policy blocked what pywebview's bridge needs.
- A damaged cache database could stop the launcher from starting. Damaged settings, instance, account and content files now recover from a last-good copy.
- Closing the launcher now stops games and helper processes with their children, records playtime and keeps downloads resumable.
- Writes are flushed to disk before they replace a file, and two writers can no longer collide.
