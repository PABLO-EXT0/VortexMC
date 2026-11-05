# Changelog

All notable changes are listed here. Versions follow [Semantic Versioning](https://semver.org). The version lives only in `vortexmc/__init__.py`.

## [Unreleased]

First public release candidate.

### Added
- Instances with Vanilla, Fabric, Quilt, Forge and NeoForge; Java manager; Horizon support.
- Discover (Modrinth and CurseForge), mod manager, modpack install, update and export.
- Compatibility check, repair, crash analyzer, Safe mode, provenance badges, audit log, redacted diagnostics.
- Fast mode, worlds, backups, screenshots, servers, quick play, Discord presence, tray, signed self-update.
- Design system, themes, immersive home, onboarding, notifications, trash and undo, resumable downloads, accessibility and localization groundwork.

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
