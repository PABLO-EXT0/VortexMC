# Prism Layout: reference audit (Step 0)

Audited 2026-11-12 against `docs/layouts/prism/reference/` (7 PNGs). No code written.

## Update, same day: Prism source supplied
You added `PrismLauncher-develop.zip` (version 12.0.0 in its `CMakeLists.txt`, Qt 6) and `Right_click_instance.png`, and told me to work the rest out. What that changes:
- **Structure, labels, order, shortcuts and menus are now verified from source** for every window in the "Essential" list below: all `.ui` files (64) and `MainWindow.cpp`, `InstanceWindow.cpp`, `InstancePageProvider.h`, `instanceview/*`, `themes/*`. The source was read for facts only; nothing is copied (Prism is GPL-3.0, VortexMC is MIT). The zip stays out of this worktree and should not be committed.
- **Pixels are still verified only where a screenshot exists.** Every window without one is built from the measured widget tokens (toolbar, list, table, button, field, menu, group box, tab list) and marked "unverified (pixels)" in SPEC.md.
- **Version mismatch.** The source is the develop branch (12.0.0); the screenshots come from a build I cannot identify (see `reference/VERSION.md`). One visible difference: the Folders menu order in `Folders_Tab.png` is not the order in the develop `.ui`. Where they disagree, the screenshot wins.
- The screenshots are not Prism's built-in "Dark" theme (its highlight is green, `150,219,89`; the screenshots use blue `#308cc6` on `#242424`). They look like the "System" theme under the desktop's Qt style. SPEC.md treats the screenshots as the default look and takes Dark and Bright from the palette numbers in source.
- `Right_click_instance.png` covers the instance context menu. Group and empty-space menus are verified from source only.

Still unverified after this: hover, focus and pressed states; the cat; every theme other than the one in the screenshots; all pixel detail of the instance window, Settings pages other than General, Accounts, console, progress and message boxes.

## What the references cover

| File | Shows | Usable for |
|---|---|---|
| `Home.png` (1880x998) | Main window, dark theme, grid view, one instance selected in the "Ungrouped" group, instance toolbar on the right, news bar, status bar | Main-window metrics, toolbar, group header, selected tile, instance toolbar entries (Launch, Kill disabled, Edit, Change Group, Folder, Export, Copy, Delete, Create Shortcut), status bar |
| `Folders_Tab.png` | Folders dropdown open (Launcher Root, Instances, Central Mods, Skins, Java, Icon Theme, Widget Themes, Cat Packs, Instance Icons, Logs) and one tooltip | Menu and tooltip style, Folders entries |
| `Add_Account.png` | Account dropdown (Pablo Ctrl+1, No Default Account Ctrl+0, Manage Accounts...), semi-transparent mid-animation capture | Account menu entries and shortcuts only. It is not the Add Account dialog |
| `Create_Instance.png` | Add Instance, Custom tab: icon button, Name, Group, source list (Custom, Import, ATLauncher, CurseForge, FTB, FTB Legacy, FTB App Import, Modrinth, Technic), version table, filter checkboxes, Refresh, top of Mod Loader, OK/Cancel/Help. Dimmed, with a desktop notification over the corner | Dialog chrome, side list, table, checkbox, default/disabled buttons |
| `Import.png` (730x451) | Add Instance, Import tab, clean crop, OK disabled | Best source for dialog metrics and colors |
| `Modrinth_modpacks.png` | Add Instance, Modrinth tab: Filter options, search, result list, empty description pane, sort, version selector | Pack browser layout (no pack selected) |
| `Settings.png` | Settings, General page top (User Interface, Updater, Folders), page list (General, Language, Appearance, Minecraft, Java, Accounts, Services, Tools, Proxy) | Settings chrome, group boxes, radio, checkbox, spin box, Browse rows |

`VERSION.md` is **missing**. The news bar reads "Prism Launcher Release 11.1.1, now available" and the OS is Linux, but I will not guess the version from that.

## What they do not cover

### Essential (blocks SPEC.md)
1. **`VERSION.md`**: Prism version, OS, Qt widget style, Prism theme and icon theme in use.
2. **Instance window (Edit)**: nothing at all. Needed: the window with its side tab list, and each tab: Version, Mods, Resource packs, Shader packs, Notes, Worlds, Servers, Screenshots, Settings (its sub-tabs), Other logs / Minecraft Log. This is where most of UI_INVENTORY.md has to live, so I cannot map or measure it from memory.
3. **Right-click menus**: instance, group header, empty space.
4. **Main window with real content**: several instances in 2+ groups, one group collapsed, long names, a running instance. One tile is not enough to measure grid spacing, wrapping or group behaviour.
5. **Settings pages**: only the top of General. Needed: rest of General, Language, Appearance, Minecraft (all sub-tabs), Java, Accounts, Services, Tools, Proxy.
6. **Accounts**: the Accounts page with its buttons, and the Microsoft and offline add-account dialogs (the file named `Add_Account.png` is the dropdown menu).
7. **Console / log**: the log page while the game runs (toolbar, wrap, search, colors).
8. **Launch progress and failure**: the launch progress dialog, a crash/"instance crashed" state, a generic error message box and a confirm box (Delete instance).
9. **Mod download dialog**: "Download mods" from the Mods tab (Modrinth/CurseForge pages, selected mod with description, review-and-confirm dialog).

### Small (I would take these from Prism's public documentation and mark them "unverified" in SPEC.md)
- Add Instance tabs: CurseForge, ATLauncher, FTB, FTB Legacy, FTB App Import, Technic; the lower half of Custom (Mod Loader list); Modrinth with a pack selected; Filter options popup.
- Help menu contents; Launch and Export dropdowns; Change Group, Copy Instance, Create Shortcut, Export, icon-picker dialogs.
- Update dialog; News dialog ("More News").
- Main window in list-less states: search-as-you-type filter, empty launcher, rename in place.
- Themes: only Dark is shown. Bright, System, Fusion and the other built-in widget themes, plus the icon themes, are not.
- Hover, keyboard-focus and pressed states; disabled is visible only for Kill and OK.
- Cat (the toolbar cat button is visible, its on state is not).

## Found while auditing (need a decision; listed again in SPEC.md 1f)
These Prism features have no bridge method or saved field today (checked `UI_INVENTORY.md` section 7 and `services/instances.py`). Rules forbid me to add them:
- **Groups** (Change Group, group headers, collapse, drag between groups) and **instance notes**. No field in an instance.
- **Copy instance**, **Create Shortcut**, **custom instance icon**. No bridge method.
- **Kill** maps to `stop_instance`; total playtime exists (`playtime_s`). These are fine.
- Add Instance sources ATLauncher, FTB, FTB Legacy, FTB App Import, Technic have no backend. Vortex has Modrinth, CurseForge search and file/folder import.
- Settings pages Proxy, Services (paste service, API keys), Tools (profilers), Language list, cat packs: no backend.

Options for each: show it disabled with a "not available in VortexMC" tooltip, leave it out, keep it UI-only in saved `ui.*` settings (possible for groups and collapse state, needs a schema key in `core/appearance_schema.py`), or approve a backend change.

## Other things that need your decision before the spec
- **Layout id.** `prism` was one of the 14 deleted layouts; `tests/test_layout_fallback.py` asserts a saved `prism` loads as `vortex`. Reusing `prism` silently moves those old users onto the new layout and means editing that test. A new id (for example `prismlayout`) avoids both. The display name is "Prism Layout" either way.
- **Python edit.** `LAYOUT_GUIDE.md` step 4 needs the id added to `LAYOUTS` in `vortexmc/core/config.py`. It is one tuple entry, but it is a backend file, so I need your approval as you gave for the removal.
- **Registry reach.** The registry today only arranges Home pieces. A layout that replaces the shell, navigation and windows needs one new optional field in the registry entry (a `shell` module the app loads instead of the sidebar/router chrome) and one hook in `app.js`. That is the only shared code I expect to touch.
- **Graphify.** `graphify-out/` does not exist in this worktree or in the main checkout, so there is no graph to consult. I can build it first or use the Prowl index instead.
- The reference folder is untracked in the main checkout; I copied it into this worktree unchanged and have not committed it.
