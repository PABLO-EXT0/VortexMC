# Prism Layout: fidelity report (grows with each page)

Screenshots: `python tools/prismlayout_qa.py` writes each window at 900/1100/1400 and a side-by-side with the reference to `ui_qa_out/prismlayout/` (git-ignored). "U" marks items never seen in a reference (see `MISSING_REFERENCES.md`).

## Whole layout
- Icons are Lucide line icons in the highlight colour, not Prism's colourful icon theme (no Prism art is used; `ASSETS.md`).
- Instance icons are VortexMC's generated skyline on a tinted square, not Prism's block icons. Change Icon is disabled.
- One OS window: Prism's separate windows are drawn inside it (SPEC.md D5).
- Dim text (`#c0c0c0`, Prism `#9e9e9e`) and the danger colour are lighter than Prism's so the look passes VortexMC's 4.5:1 contrast check.
- Font is the system UI font at 13 px; Prism's own font in the screenshots is unknown.
- Disabled entries have no tooltip inside menus (the shared menu has none); toolbar entries say "Not available in VortexMC".

## Main window (compared with `Home.png`, `Right_click_instance.png`, `Folders_Tab.png`)
Matches: toolbar height 38 px and entry order, group header with chevron and rule, 100 px tiles with 48 px icon box and highlighted name, 129 px instance toolbar with Prism's entries in order and 25 px rows, news bar 30 px, status bar texts, context-menu entries, order, shortcuts and 25 px rows, Folders entries in the screenshot's order.
Differences:
1. Toolbar has one extra entry, "VortexMC" (pages Prism does not have), and no cat button (SPEC.md 7.6, not built).
2. The account button is VortexMC's account menu (initial in a square, account type shown), not Prism's head icon. Rebuilt in the Accounts step.
3. News bar shows VortexMC's version line, not a news feed; both entries open Home's updates.
4. Status bar also holds VortexMC's palette button, preset chip, notifications and downloads.
5. Folders menu: six Prism folders VortexMC does not have are disabled; three VortexMC folders are added under a "VortexMC" heading.
6. Launch menu: Offline and Demo disabled; "Start in safe mode" added. Quick play (worlds, servers) is not in the menu yet.
7. Export menu: only Modrinth (mrpack) works.
8. Tiles carry a small state dot (running, crashed, needs a look), which Prism does not draw.
9. Group headers: Prism's exact collapsed look, long-name eliding and row pitch with many instances are U. Names wrap to two lines here.
10. Dragging a tile onto a group moves it; dropping files or URLs on the window does nothing yet.
11. The selected tile keeps the full highlight when the view is not focused (Prism dims it in an inactive window).
12. Hover and focus styles are U.

## Instance window (no reference screenshot: structure from Prism's source, pixels U)
Matches: title "Edit Instance (name)"; page list on the left with icons, 32 px rows and the selected page highlighted; Prism's pages in its order (Minecraft Log, Version, Mods, Resource packs, Shader packs, Notes, Worlds, Servers, Screenshots, Settings); opens on Minecraft Log; page title above the page; Launch, Kill (Ctrl+K), Close at the bottom right.
Differences:
1. **The pages hold VortexMC's cards, not Prism's table with a side action bar.** Every action is there and works (toggle, update, change version, remove, add, back up, ping and so on), but as VortexMC rows and buttons. The disabled Prism-only actions listed in SPEC.md 1.2 (Move Up/Down, Customize, Add to Minecraft.jar, Export List, Copy Seed, ...) are therefore not shown at all. This is the largest deviation from the approved spec; rebuilding each page as a Prism table is a separate piece of work.
2. Version: a two-row component table (Minecraft, loader) above VortexMC's loader card.
3. Resource packs and Shader packs are VortexMC's Packs page, one tab each.
4. Notes are saved in VortexMC's settings file, not in the instance folder.
5. Settings is VortexMC's instance settings card (name, memory, window size, Java, JVM arguments, look binding, delete), without Prism's sub-tabs.
6. Prism's Help button, Core Mods, Nilmods, Texture packs, Data Packs and Other Logs are not there. The Launch button has no dropdown.
7. VortexMC pages after a divider: Overview, Health, Modpack, Performance (Horizon instead of the last two on a Horizon instance). No "Look" page: the look binding is inside Settings.
8. It is drawn inside the main window, not as its own OS window.

## New Instance (compared with `Create_Instance.png`, `Import.png`, `Modrinth_modpacks.png`)
Matches: icon box with Name and Group beside it and a rule under them; source list with the selected source highlighted; page title; Custom's version table (Version, Released, Type) with the latest release selected, the Filter column (Releases, Snapshots, Betas, Alphas, Experiments, Refresh), search under the table, Mod Loader radios in Prism's order with a loader version table; Import's centred list of file types; the pack pages' search, list beside a description pane, sort and "Version selected"; OK disabled until something can be created; after creating, the main window shows the new instance selected, in its group.
Differences:
1. Sources: ATLauncher, FTB, FTB Legacy, FTB App Import and Technic are not there (no backend). "More" (VortexMC) is added: Fast and Horizon instances through VortexMC's own dialog, and import from another launcher.
2. The icon button is disabled and shows a generic box; no star marks the recommended version; the Group field is a text box with suggestions, not a combo with an arrow.
3. Import has two Browse buttons (modpack, instance zip) and no path or URL field; Technic is not listed.
4. Pack pages: no "Filter options" button and no pack icons; the description is the short summary, not the full page; sort offers Relevance and Downloads.
5. A modpack's Name and Group fields are not used: VortexMC's own review step names it, and it lands ungrouped. After installing, the instance window opens (VortexMC's flow), not the main window.
6. Experiments and LiteLoader are shown disabled. Memory is VortexMC's default (4 GB); change it in the instance's Settings.
7. There is no Help button; the dialog has a title bar with a close button (it is drawn in the main window).

## Settings (compared with `Settings.png`)
Matches: a page list on the left with icons and the selected page highlighted, the page title, the page beside it at every window size.
Differences:
1. **The pages are VortexMC's eleven sections, not Prism's nine pages.** Prism's General, Language, Minecraft, Java, Accounts, Services, Tools and Proxy pages with their group boxes are not rebuilt; the controls that exist in VortexMC (instance sorting, update check, download limit, hide launcher on launch, Java installations, the data folder) are in VortexMC's sections under VortexMC's names. Second-largest deviation from the approved spec, for the same reason as the instance pages: rebuilding them means copying each control out of its section module.
2. It is a window with a title strip and Close, not a dialog with OK / Cancel / Help; changes are saved as they are made.
3. Section group titles (Look, Game, Your data, VortexMC) and the search box are VortexMC's.
4. Navigation, compact sidebar and tab order/visibility are still editable here but only show in the VortexMC layout; the page does not say so.

## Accounts, console, everything else
1. Accounts is VortexMC's Accounts page in a window (`#/accounts`), reached from the account button's "Manage accounts". Prism's account table with a side action bar, its Microsoft and offline dialogs and Ctrl+0 "No Default Account" are not rebuilt. Ctrl+1..9 switch accounts in the main window.
2. The account button is VortexMC's account menu.
3. The console is the instance window's Minecraft Log page (VortexMC's console card: follow, wrap, search, copy, export). It does not open by itself on launch or crash; a crash shows VortexMC's toast, and the instance tile gets a red dot.
4. Launch progress is VortexMC's task pill and tile state, not Prism's "Please wait" dialog. Message boxes, the update flow, the first-run wizard, toasts and the lightbox are VortexMC's own dialogs, unrestyled.
5. Help has "About Prism Layout" (the credit) and VortexMC's About; no News dialog, no cat, no menu bar mode, no status-bar toggle, no "Open Edit window on double-click" switch (the saved key exists, no control sets it yet).
6. Dropping a file on the main window does nothing.

## Not built from the approved spec (needs your decision)
- Prism-style tables with side action bars inside the instance pages, and the disabled Prism-only actions they would list.
- Prism's own Settings pages and its Accounts page and dialogs.
- Prism's progress dialog, console-on-launch, News dialog, menu bar mode, status-bar toggle, double-click-to-edit switch, cat, file drop, quick play in the Launch menu, Launch dropdown in the instance window.
- The other Prism looks ("Dark", "Bright") in a theme list. Every VortexMC theme works with the layout; the measured look is the default.

## Unverified items
See SPEC.md 7. Nothing in that list has been verified since.
