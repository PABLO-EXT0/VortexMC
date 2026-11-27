# VortexMC redesign (approved by the owner 2026-11-27)

## Goal
Revamp the VortexMC layout so it looks modern, with everything grouped clearly, and instance content managed in one place. Prism, XMCL, Crit and Leather stay untouched, in both looks and behaviour. No 1.2.0 release.

## Look
- Home: the C "Bento" tile mosaic from `docs/native-ui/shots/revamp/`.
- All other pages: the A "Cinema" arrangement.
- Colours: A's dark blue-black everywhere, including Home.
- Menu: A's top bar with search and profile on every page.
- Dialogs: redesigned to match. "Change icon" becomes a grid of real icons.

## Home
- Add real weekly play-time tracking with its chart.
- Show installed mod counts and available updates.
- News tile: release notes of exactly the installed version from `PABLO-EXT0/VortexMC-releases`, cached for offline use, changing when the app updates.

## Discover
- All content for all instances: mods, modpacks, shaders, resource packs, data packs and Horizon mods.
- Loader filter: Fabric, Forge, NeoForge, Quilt, Horizon and any other loader the app supports.
- No instance chosen: Install asks which instance.
- Instance chosen: compatible items go straight to it. Incompatible ones are refused unless the user clicks "Add anyway".
- Never allow cross-loader installs, even with Add anyway (e.g. Fabric cannot take Horizon mods, or the reverse).
- After adding a Horizon mod, show an alert: go to Instances -> the instance -> Content, then Rebuild. Never rebuild automatically.

## Instance pages
- Groups: Overview, Content, Saves (worlds, screenshots), Diagnostics (console, health), Settings (including appearance).
- Content has sub-tabs with counts: Mods, Resource packs, Shaders, Data packs.
- For Horizon instances, Content also holds everything about builds: version and channel, install, update, remove, mod adjustments and Rebuild. No visit to the Horizon page is needed.
- Keep the trust confirmation before any native build.

## Horizon page
- Overview tab: every Horizon instance with health, mod count, commit or version (Nightly or Native), conflicts and alerts; also shared first-time setup status and disk use.
- Dedicated server tab: the existing Horizon server, working as it does today.

## Settings
Keep the groups Look, Game, Your data, VortexMC. Split each page into titled cards in the new style.

## Not now
No server hosting work until the owner says so. Saved for later: a top-bar Servers page linked to a Servers tab in each instance; hosting on this PC with an optional tunnel (service shown to the owner first); Vanilla, Paper, Fabric, Quilt, Forge, NeoForge, Horizon; copy server-side mods or start empty.

## Stages
Owner approval after each of stages 1-5, using live preview screenshots.
0. Combine the final branch, UI fixes and mockups into one redesign branch; fix the failing tests and ledger check.
1. New look, top bar and Home.
2. Discover.
3. Instance pages, including Horizon builds.
4. Horizon page.
5. Settings, Skins, Accounts, remaining pages, dialogs and popups.
6. One final app build and a real-window test checklist.

## Working rules
- Every task runs in a new session that reports to the coordinating session. Compact a session before reusing it; archive sessions no longer needed.
- Use graphify wherever possible.
- No app builds until stage 6. Each stage runs `cargo check` and tests once before review, one compile at a time with gentle limits.
- Tools, skills and online research are allowed, from trusted sources; report what was added.
- Never push. Ask before touching `main`. No Claude co-author or "Generated with" lines. No force deletes. Never test against the real data folder.
- Ask when anything is unclear; don't guess.
- Include the completion percentages in every update.

## Assumptions accepted with the approval
1. Horizon stays in the top bar only when available to the player, as now.
2. Saved servers to join stay in each instance, under Saves.
3. Adding a data pack asks which world; adding a modpack creates a new instance.
4. Light theme and accent colour keep working.
5. Play time is stored only on this computer, counted from when the feature is added.
6. If release notes cannot be downloaded, Home shows the notes bundled with the app.
