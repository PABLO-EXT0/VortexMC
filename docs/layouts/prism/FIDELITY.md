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
Matches: title "Edit Instance (name)"; page list with icons in Prism's order (Minecraft Log, Version, Mods, Resource packs, Shader packs, Notes, Worlds, Servers, Screenshots, Settings); opens on Minecraft Log; Launch, Kill (Ctrl+K), Close at the bottom right. Every Prism page is rebuilt in Prism's shape: an item table on the left (multi-select with Ctrl/Shift, arrows, Enter, right-click menu) and the actions toolbar on the right in Prism's order; actions without a VortexMC backend stay visible and disabled with "Not available in VortexMC". VortexMC's extra actions sit under a "VortexMC" heading at the end of the toolbar.
- **Minecraft Log:** Keep updating, Wrap lines, Color lines, Copy, Upload (disabled), Clear, search with Find, Bottom, Ctrl+F, F3, Shift+F3. Added: Export. Differences: shows the newest 5000 lines; colours come from the line level VortexMC reports, not Prism's own log parser.
- **Version:** component table (Minecraft, loader) with Prism's actions; Change Version and Install Loader open VortexMC's loader picker, Remove removes the loader, Open .minecraft, Reload. The Minecraft version itself cannot be changed (no backend).
- **Mods, Resource packs, Shader packs:** columns Enable, (Image for packs), Name, Version, Provider, Size; "N installed, N enabled"; search. Download opens Prism's download dialog; Check for Updates shows the updates with boxes and applies the ticked ones; Change Version is VortexMC's version picker in a Prism window; Add File works for packs and dropped files are added. Shaders have one active pack (VortexMC's model), so Enable/Disable read "Use" and "Turn Off". Added: Move Up/Down (resource-pack order), Shader Presets, Install Iris, Undo Last Change. Not available: Lock/Unlock Updates, View Homepage, Export List, View Configs, Add File for mods, Prism's columns Last Modified, Side, Loaders, Minecraft Versions.
- **Worlds:** Name, Game Mode, Last Played, Size, Info; Join, Copy (VortexMC's move/copy sheet), Delete, Refresh, View Folder, Data Packs (download dialog). Added: Back Up World, Back up instance, Backups... (restore/delete), backups folder, Move to. Not available: Add, Rename, Copy Seed, Reset Icon, Tools.
- **Servers:** Icon, Name, Address, Version, Players, Ping; Name and Address fields save when you leave them; Add, Remove, Join, Refresh. Not available: Resources policy, reorder.
- **Screenshots:** thumbnail grid; Delete (with Undo), View Folder, Copy Image. Added: View, Save As, Export, Use as Background. Not available: Upload, Rename, Copy File(s).
- **Settings:** "Open Global Settings", tabs General and Java with Prism's group boxes; window size, Java executable, maximum memory and Java arguments work; the rest is disabled; Tweaks, Custom Commands and Environment Variables tabs are disabled. Added: a VortexMC tab (name, the look bound to the instance, delete).
- **Notes:** saved in VortexMC's settings file, not in the instance folder.
- VortexMC pages after a divider: Overview, Health, Modpack, Performance (Horizon on a Horizon instance). A Horizon instance's Mods page is VortexMC's Horizon mods card.
- Drawn inside the main window, not as its own OS window. No Help button; the Launch button has no dropdown.

## New Instance (compared with `Create_Instance.png`, `Import.png`, `Modrinth_modpacks.png`)
Matches: icon box with Name and Group beside it and a rule under them; source list with the selected source highlighted; page title; Custom's version table (Version, Released, Type) with the latest release selected, the Filter column (Releases, Snapshots, Betas, Alphas, Experiments, Refresh), search under the table, Mod Loader radios in Prism's order with a loader version table; Import's centred list of file types; the pack pages' search, list beside a description pane, sort and "Version selected"; OK disabled until something can be created; after creating, the main window shows the new instance selected, in its group.
Differences:
1. Sources: ATLauncher, FTB, FTB Legacy, FTB App Import and Technic are not there (no backend). "More" (VortexMC) is added: Fast and Horizon instances through VortexMC's own dialog, and import from another launcher.
2. The icon button is disabled and shows a generic box; no star marks the recommended version; the Group field is a text box with suggestions, not a combo with an arrow.
3. Import has two Browse buttons (modpack, instance zip) and no path or URL field; Technic is not listed.
4. Pack pages: project pictures, the description beside the list behind a draggable splitter, the next page loads when the list is scrolled to its end, sort by relevance, downloads, last updated or newest. No "Filter options" button (the Download dialog has "Only for this instance"); the description is the project's summary, not its full page.
5. A modpack's Name and Group fields are not used: VortexMC's own review step names it, and it lands ungrouped. After installing, the instance window opens (VortexMC's flow), not the main window.
6. Experiments and LiteLoader are shown disabled. Memory is VortexMC's default (4 GB); change it in the instance's Settings.
7. There is no Help button; the dialog has a title bar with a close button (it is drawn in the main window).

## Settings (compared with `Settings.png`)
Matches: page list General, Language, Appearance, Minecraft, Java, Accounts in Prism's order; General with Prism's group boxes (User Interface, Updater, Folders, Mods and Modpacks, Console, Tasks), radio buttons, check boxes and Browse rows; page title above the page.
Working: instance sorting, "Replace toolbar with menubar", "Open Edit window on instance double-click", check for updates, the download limit, the theme list (the Prism look, VortexMC's themes and saved themes), hide the launcher when the game opens, Java installations (Download, Remove, Refresh). Everything else Prism has there is disabled. Services, Tools and Proxy are not listed (no backend).
Differences:
1. VortexMC's eleven sections follow under a "VortexMC" heading, unchanged inside, plus a Search page; two share a Prism name and say "(VortexMC)".
2. A window with Close instead of a dialog with OK / Cancel / Help; changes are saved as they are made.
3. Folders shows the instances folder read-only; VortexMC keeps everything in one data folder (Storage).
4. The Language page lists English only.

## Accounts and its dialogs
Prism's Accounts page: table (Default, Username, Type, Status) and toolbar Add Microsoft, Add Offline, Refresh, Remove, Set Default, No Default, Manage Skins, Move Up/Down. Working: Add Microsoft (VortexMC's sign-in dialog; disabled in builds without Microsoft sign-in), Add Offline (Prism's "Choose Offline Name"), Remove, Set Default (also double-click), Manage Skins (VortexMC's skin page). Added: Add Ely.by, Sign In Again, Sign Out. Not available: Refresh, No Default, Move Up/Down, "Allow invalid usernames". `#/accounts` and the account menu's "Manage accounts" open Settings on this page.

## Dialogs
Every dialog in the layout, VortexMC's own included, is drawn as a Prism window: flat frame, title bar you can drag to move it, a resize grip, and it reopens at its last size (kept in this browser's storage). New Instance and Download fill the window, so their lists grow with it, and the browser's splitter remembers where it was left.

## Shell
- Menu bar (Settings > General > Replace toolbar with menubar): File (Add Instance, the selected instance's actions, Settings, Close Window), Edit (Undo Last Instance Deletion), View (Status Bar, menu bar, Lock Toolbars disabled), Folders, Accounts, Help, VortexMC.
- View > Status Bar hides the status bar; VortexMC's palette, preset, notification and download buttons then move up beside the account menu.
- More News and the news line open a News dialog with VortexMC's release notes.
- When a game crashes, its instance window opens on Minecraft Log (Prism's default). Showing the console on launch is not done.
- Launch progress is VortexMC's task pill and tile state, not Prism's "Please wait" dialog. Message boxes, the update flow, the first-run wizard, toasts and the lightbox are VortexMC's, in Prism's dialog frame.
- No cat; dropping files on the main window does nothing.

## Unverified items
See SPEC.md 7. Nothing in that list has been verified since.
