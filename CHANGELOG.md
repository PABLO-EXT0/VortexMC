# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org). The version lives only in `vortexmc/__init__.py`.

## [Unreleased]

First public release candidate.

### Added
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

### Fixed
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
