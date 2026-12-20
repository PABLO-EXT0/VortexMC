# VortexMC full launcher review, 2026-12-19

Reviewed: branch `claude/project-thread-is4tkb` (PR 39, commit 21dde7f), the build with all the motion and glass work.
How: 10 Opus 5.5 reviewers. Six read every backend crate and the shell wiring. Four drove the real release build under Xvfb in the cloud against a seeded dummy data home (account "Pablo", six instances, worlds, screenshots, backups, servers), clicking every page, tab, button, dropdown and dialog, and capturing animation frame bursts. Nothing ran on the owner's computer.

Totals: **20 crucial, 75 broken, 123 needs fixing**, about 190 checked items good.
Area reports (full detail, file:line, repro, suggested fix): BE-CORE, BE-GAME, BE-CONTENT, BE-HEALTH, BE-HORIZON, BE-SHELL, UI-HOME, UI-INST, UI-DSA (Discover/Skin/Accounts), UI-HSS (Horizon/Servers/Settings). UI-HOME and UI-DSA were cut short by the usage limit, so their GOOD lists are partial; their findings are complete as written.

| Area | Crucial | Broken | Needs fixing |
|---|---|---|---|
| Core, net, home, install (BE-CORE) | 2 | 3 | 18 |
| Game, launch, accounts (BE-GAME) | 3 | 5 | 9 |
| Content, mods, modpacks, servers list (BE-CONTENT) | 3 | 7 | 7 |
| Health, import, worlds, backups (BE-HEALTH) | 3 | 3 | 14 |
| Horizon and hosted servers (BE-HORIZON) | 5 | 6 | 14 |
| Shell and UI wiring (BE-SHELL) | 1 | 10 | 16 |
| Home, header, panels (UI-HOME) | 0 | 7 | 7 |
| Instances and instance page (UI-INST) | 1 | 11 | 14 |
| Discover, Skin, Accounts (UI-DSA) | 0 | 11 | 13 |
| Horizon, Servers, Settings (UI-HSS) | 2 | 12 | 11 |

## Biggest problems (regressions from the motion work)

1. **Most buttons need two clicks.** `Pressable` takes keyboard focus on the first press and only acts on the second (UI-HSS-03, UI-DSA-06). The same wrapper also covers its children's click areas, so no button inside Saves cards (Back up, ..., Join, Restore, View) works (UI-INST-04).
2. **Confirm dialogs have no buttons** (UI-DSA-14, UI-INST-02/03): no delete, restore, remove-profile or "Launch anyway" can be finished.
3. **Settings dropdowns never save** (UI-HSS-06), Tab order arrows don't move tabs (UI-HSS-09), Java version can't be changed (UI-HSS-10).

## Crucial: owner decides

Product or risk decisions. Clear-cut bug fixes among them are marked *fixing tonight*; please confirm them.

1. Closing the launcher kills every running Minecraft game without asking (BE-GAME-01).
2. New hosted servers default to offline mode, so anyone can join under any name (BE-SRV-01).
3. Installing a new Horizon build moves every unpinned Nightly instance and the server onto it, with no world backup; the world upgrade can't be undone (BE-HZN-02).
4. The Horizon server runs the newest build's binary against the old build's resources (BE-HZN-03).
5. The Horizon dedicated server can't be set up from the launcher at all: no UI calls setup, logs or console (BE-HZN-01).
6. Deleting a hosted server is permanent: worlds removed with no trash or backup (BE-SRV-02).
7. Deleted worlds and instances can't be restored from the UI, though notifications say "Trash > Worlds" (BE-HEALTH-01).
8. One click on "Ignore warning" for a red finding switches off its launch block for good, no confirm (BE-HEALTH-02).
9. Import from other launchers, instance zip import, world copy/move and config reset/restore have working backends but no UI (BE-HEALTH-03). 38 bridge methods have no UI caller in total (BE-CONTENT-02).
10. There is no way to create, duplicate or manage an instance: "New instance" goes to Discover, which sends you back (UI-INST-01).
11. No game console or log viewer anywhere (BE-GAME-02).
12. Without a working keychain, refresh tokens stay in plaintext in tokens.json and new sign-ins are memory-only (BE-GAME-03).
13. Changing the data folder points the next start at an empty folder; only config.json moves (BE-CORE-02).
14. Packs that need a review can't be installed, and the error points to a page that doesn't exist (BE-CONTENT-01).
15. Discover refuses resource packs and shaders for Horizon instances, but the instance page manages them (BE-CONTENT-03).
16. "Motion & sound" has no sound settings and the app has no sounds: rename it, or build sounds? (UI-HSS-18)
17. *Fixing tonight:* Settings steppers wrap from max to min in one click (trash retention 90 to 1 day, trash limit 100 GB to 256 MB, kept backups 20 to 1), and the next prune deletes data (BE-SHELL-06). Fix: clamp at the ends and add a step-down.
18. *Fixing tonight:* the Settings confirm overlay doesn't block clicks; a click behind it changes what Continue does (the reviewer cleared caches by accident; "Forget sign-ins" was one click away) (UI-HSS-14).
19. *Fixing tonight:* the server list (servers.dat) is written as standard UTF-8; Minecraft reads Modified UTF-8, so one emoji in a server name drops the whole list (BE-CORE-01).

## Broken, by area (fixed on the fix branch unless noted)

See each area report for every item. Highlights:
- **Home:** selection never saved (config rejects `home_selected_instance_id`); after any pick from the instance picker the big card's Play is dead (an invisible panel takes the clicks); "Next wallpaper" not wired; a launch error replaces the recent rail; picker row says "Create Workshop"; Escape doesn't close header popovers.
- **Instances:** Saves buttons dead; dialogs without buttons; action errors never shown; screenshot thumbnails never load (reads `icon`, backend sends `thumb`); backups list doesn't refresh; Add/Edit server, View, Save as... do nothing; Appearance and Java dropdowns not saved or empty.
- **Discover/Skin/Accounts:** offline instance picker empty; leaving Horizon mode keeps searching Horizon; loader not synced with target; category slugs wrong (CurseForge fails); only 5 capes reachable; skin write errors show "Check your connection"; Microsoft sign-in never shows the device code; "Change skin" on another row edits the active account; Accounts page stale after header switch.
- **Horizon/Servers/Settings:** every build change fails "Pick a world" when worlds exist; setup step 3 always fails (`build_id`); "Check for new build" result thrown away; new-server type list drawn under the fields; server errors never shown; Storage overflows; View checks / Export ZIP do nothing; About Slint dead.
- **Shell:** close to tray quits on Windows (event loop ends); notification clicks only mark read; account menu "Manage" opens Settings; taskbar progress dropped.
- **Backend:** every real .tar.gz refused (automatic Java on Linux/macOS, Horizon toolchain); presets with a missing wallpaper fail; phone JPEGs with big metadata rejected; Export pack always fails; mod version switch never finishes in the UI; installs with plan warnings always fail; data packs from Discover always fail; server Remove works by index with no confirm; Stop late in Launching is ignored; two launches download the same Java and swap it under a running game; restoring a backup of a busy instance leaves an empty "(restored)" copy.

## Earlier review (Dec 18)

Most of the 7 Highs and 29 Mediums are fixed on this branch. Still present or partly: Horizon server resources path (M1), console args without `--` (L1), image decode on the UI thread for Saves thumbnails (M4), downloads driven on the calling thread (L1), updater `busy()` checked once. Each area report has a status table.
