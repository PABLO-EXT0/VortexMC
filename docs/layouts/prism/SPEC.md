# Prism Layout: specification

Status: **approved (D1-D6 as recommended); built.** Where the build differs from this spec, `FIDELITY.md` says so.
Rules: `UI_REDESIGN_RULES.md`. References and their limits: `MISSING_REFERENCES.md`, `reference/VERSION.md`.

Prism Layout makes VortexMC look and behave like [Prism Launcher](https://prismlauncher.org). It is named after Prism Launcher with its developers' consent, on the condition that it carries this name. It contains no Prism code and no Prism images.

Marks used below:
- **V** verified from a screenshot. **S** verified from Prism source (structure, labels, order, shortcuts), pixels not seen. **U** unverified.
- **ok** backed by an existing bridge method. **off** shown disabled with the tooltip "Not available in VortexMC". **out** left out. **ui** kept in saved UI settings only.

## 0. Decisions I need from you

| # | Question | My recommendation |
|---|---|---|
| D1 | Layout id | `prismlayout`. `prism` was a deleted layout and `tests/test_layout_fallback.py` asserts it loads as `vortex`; a new id leaves that test and those users alone. Display name "Prism Layout" everywhere |
| D2 | Add the id to `LAYOUTS` in `vortexmc/core/config.py` (one tuple entry; `LAYOUT_GUIDE.md` step 4) | Approve. Without it the saved choice is rejected by the schema and the layout cannot be selected |
| D3 | One saved key `ui.prismlayout` in `core/appearance_schema.py` for the state Prism has and VortexMC does not: groups, collapsed groups, instance notes, menubar/status-bar toggles, double-click behaviour (validated, capped, default `{}`; same kind of edit as `ui.page_accents`) | Approve. If you refuse, groups and notes go to the browser's local storage, which is not in the saved settings file and can be lost |
| D4 | Prism features with no backend at all (section 6) | Rule: an unbacked action inside a working screen is **off** (visible, disabled, tooltip). A whole page or tab with nothing behind it is **out**. No fake controls |
| D5 | Windows | VortexMC has one OS window. Prism's separate windows (instance window, dialogs) become windows drawn inside it: dialogs are modal and centered as in the screenshots; the instance window fills the main window and has its own title strip and Close. Real OS windows would need a backend change |
| D6 | Shared code touched | One optional `shell` field in the registry entry and one branch in `js/app.js` that loads the layout's shell instead of sidebar/top bar; `preboot.js` regex; `index.dev.html` stylesheet link; the layout picker in `pages/settings/layout.js` (the guide says the second layout brings it back). Nothing else outside `js/layouts/prismlayout/` and `css/layouts/prismlayout.css` |

## 1. Windows and dialogs (a)

Existing routes keep working: `#/instance?id=&tab=` opens the instance window on the mapped tab, `#/settings?section=` opens Settings on the mapped page, every other route opens in the "VortexMC" page host (1.6). Notifications, the palette and `?focus=` links therefore need no change.

### 1.1 Main window (V: `Home.png`, `Right_click_instance.png`, `Folders_Tab.png`, `Add_Account.png`)
| Prism part | Content | Filled by |
|---|---|---|
| Main toolbar | Add Instance, Folders ▾, Settings, Help ▾, Update, cat, spacer, account ▾ | `pages/instances/new.js` logic, `open_folder`, Settings dialog, Help menu, `check_for_updates`, account menu (`set_active_account`) |
| Instance view | grid of 48 px icons with name under, grouped, group headers collapse | `list_instances`; groups **ui** (D3) |
| Instance toolbar (right) | icon, name (click to rename), Launch ▾, Kill, Edit, Change Group, Folder, Export ▾, Copy, Delete, Create Shortcut | `launch_instance`, `stop_instance`, instance window, groups **ui**, `open_instance_folder`, export dialog, Copy **off**, `components/removal.js`, Shortcut **off** |
| News bar | latest news line, "More News" | VortexMC release notes (`get_release_notes`, Home changelog piece); "More News" opens the News dialog with the same notes |
| Status bar | left: selected instance's Minecraft version and loader; right: "Total playtime: …" | `list_instances` (`playtime_s`), `get_home_stats` |
| Menu bar (File, Edit, View, Folders, Accounts, Help) | shown instead of the toolbar when "Replace toolbar with menubar" is on; Alt shows it temporarily (S) | same actions; toggle **ui** |

Menus (S unless marked):
- **Instance context menu (V):** name header, Rename, Change Icon (**off**), Launch ▸, Kill `Ctrl+K`, Edit… `Ctrl+I`, Change Group… `Ctrl+G`, Folder, Export… ▸, Copy… `Ctrl+D` (**off**), Delete `Backspace`/`Del`, Create Shortcut (**off**).
- **Group header menu:** group name header, Create instance (preselects the group), Delete group, Rename group; Change group icon (**off**).
- **Empty space menu:** "VortexMC" header, Create instance.
- **Launch ▾:** Launch; Launch Offline (**off**), Launch Demo (**off**), Launch As ▸ (accounts: sets the active account, then launches). VortexMC additions after a separator: Launch in safe mode (`launch_safe_mode`), Quick play ▸ worlds and servers (`launch_instance` with `quick`).
- **Export ▾:** Modrinth (mrpack) **ok** (`preview_modpack_export`, `export_modpack`); Prism Launcher (zip) and CurseForge (zip) **off**.
- **Folders ▾ (V, screenshot order):** Launcher Root, Instances, Central Mods, Skins, Java, Icon Theme, Widget Themes, Cat Packs, Instance Icons, Logs. Each maps to an `open_folder` key where one exists; the rest are **off** (the key list is resolved at build and written into the fidelity report).
- **Help ▾:** Clear Metadata Cache (`clear_caches`), Report a Bug (VortexMC tracker, external-link dialog), View logs (`get_log_tail`), then News, Update, About. Matrix/Discord/Reddit/Wiki entries point to VortexMC's community URL when set, otherwise **out**. "Install to PATH" **out**.
- **Account ▾ (V):** one row per account `Ctrl+1…9`, No Default Account `Ctrl+0` (**off**: VortexMC always has an active account when one exists), Manage Accounts…, Manage Skins… (`#/skin`).
- **View:** Themes ▸ (Prism Layout looks, section 2.3), cat (**U**, see 7), Status Bar toggle **ui**, Lock Toolbars (**out**: toolbars are not movable here).

### 1.2 Instance window "Edit Instance (name)" (S, pixels U)
Left tab list with icons, page title on top, page content, bottom row: Help, Launch ▾, Kill `Ctrl+K`, Close. Prism's order first, VortexMC tabs after a separator.

| # | Tab | Prism content (S) | Filled by | Notes |
|---|---|---|---|---|
| 1 | Minecraft Log | log view; Keep updating, Wrap lines, Color lines; Copy, Upload, Clear, Find, Bottom; search field; `Ctrl+F`, `F3`, `Shift+F3` | `console_store.js`, `get_console` | Upload **off**; VortexMC "Export" (`export_console`) added at the end of the button row |
| 2 | Version | component table (Minecraft, loader) with side actions | `get_instance`, `loaderpicker.js`, `set_instance_loader` | Change Version and Install Loader **ok**; Remove (loader) **ok**; Open .minecraft **ok**; Reload **ok**; Move Up/Down, Customize, Edit, Revert, Add to Minecraft.jar, Replace Minecraft.jar, Add Agents, Add Empty, Import Components, Open libraries, Download all **off** |
| 3 | Mods | table (enable box, name, version, …), "N installed, N enabled", search, side actions | `list_mods`, `set_mod_enabled`, `remove_mod`, `check_mod_updates`, `update_mods`, `switch_mod_version`, `undo_mod_change` | Download opens the mod download dialog (1.4); Add File, View Configs, Reset Update Metadata, Verify Dependencies, Export List, Lock/Unlock Updates **off**; View Folder opens the instance folder; `Del` removes |
| 4 | Resource Packs | same page pattern | `packs_view`, `set_pack_enabled`, `remove_pack`, `add_pack_file`, `add_pack_dropped`, `check_pack_updates`, `update_packs`, `switch_pack_version`, `reorder_packs` | reorder kept as drag and `Alt+Up/Down` (VortexMC feature; Prism has no order column) |
| 5 | Shader Packs | same page pattern | same, plus `set_active_shader` | shader presets and engine offer move to a "Shader presets" button at the end of the side actions |
| 6 | Notes | one text box | **ui** (D3) | saved on blur |
| 7 | Worlds | table, side actions | `list_worlds`, `open_world_folder`, `delete_world`, `launch_instance` quick | Join, Delete, Refresh, View Folder **ok**; Copy opens the world transfer sheet; Data Packs opens the download dialog with the world as target; Add, Rename, Copy Seed, Reset Icon, Tools **off**. VortexMC actions after a separator: Back up, Back up instance, Backups…, Backups folder, Move/Copy to instance |
| 8 | Servers | table + Name, Address, Resources fields | `list_servers`, `add_server`, `update_server`, `remove_server`, `ping_servers`, quick launch | Move Up/Down and Resources **off** |
| 9 | Screenshots | thumbnail grid, side actions | `list_screenshots`, `delete_screenshot(s)`, `open_screenshots_folder`, lightbox | Upload, Rename, Copy File(s) **off**; Copy Image through the clipboard API where the WebView allows it, else **off**; VortexMC actions after a separator: Save as, Export selected, Use as background |
| 10 | Settings | sub-tabs General, Java | `update_instance` | General: Window Size **ok** (`width`, `height`); every other group **off**. Java: Java Executable, Maximum Memory, Java Arguments **ok**; the rest **off**. Tweaks, Custom Commands, Environment Variables **out** |
| — | Core Mods, Nilmods, Texture packs, Data Packs, Other Logs, managed-pack page | | | **out** except: the managed-pack page is filled by tab 13 |

VortexMC tabs (section 5 gives reasons): 11 Overview, 12 Health, 13 Modpack, 14 Performance, 15 Look, 16 Horizon (only on Horizon instances).

### 1.3 Add Instance "New Instance" (V: Custom top, Import, Modrinth list; rest S)
Header: icon button (**off**), Name, Group (editable combo, "No group"). Left source list, OK / Cancel / Help.

| Tab | Prism content | Filled by |
|---|---|---|
| Custom | version table (Version, Released, Type), filter boxes Releases/Snapshots/Betas/Alphas/Experiments, Refresh, search; Mod Loader radios + loader version table | `list_versions`, `list_loader_games`, `list_loader_versions`, `create_instance`. Loaders shown: None, NeoForge, Forge, Fabric, Quilt; LiteLoader **off** |
| Import | path field, Browse, supported-types text | `pick_modpack_file`, `pick_instance_zip`, then `review_*`/`install_*`. URL import **off** (field accepts a local path only; the text lists what VortexMC imports) |
| CurseForge | Filter options, search, list + description, sort, version | `search_content`, `list_content_versions`, `fetch_modpack`, `review_modpack`, `install_modpack` |
| Modrinth | same | same |
| ATLauncher, FTB, FTB Legacy, FTB App Import, Technic | | **out** (D4) |
| *Other launchers (VortexMC)* | | import wizard: `list_import_sources`, `pick_import_folder`, `review_source_import`, `install_source_import` |
| *Fast instance (VortexMC)* | | `fast_mode_catalog`, `create_fast_instance` |

Modpack review, risk and untrusted-file dialogs stay VortexMC's own steps, drawn in Prism's message-box chrome.

### 1.4 Download dialogs (S, pixels U)
"Download mods / resource packs / shader packs / data packs": left provider list (Modrinth, CurseForge), Filter options, search, result list, description pane, sort, "Version selected", Select for download button, then the review box ("Resources" tree) and OK. Filled by Discover's code: `search_content`, `list_content_categories`, `list_content_versions`, `plan_content_install`, `install_content`. Horizon instances show the Horizon registry as a third provider (`horizon_registry_*`).

### 1.5 Settings (V: General top; rest S)
Left page list, title, content, OK / Cancel / Help. Prism applies on OK; VortexMC saves each control as it changes. **Deviation:** changes are still saved immediately (reworking every control to stage its value would touch all shared settings code); Cancel only closes.

| # | Page | Prism content shown | Filled by |
|---|---|---|---|
| 1 | General | Instance Sorting (name / last launched / time played) **ok** `ui.instances_sort`; Instance Renaming **out**; Replace toolbar with menubar **ui**; Open Edit window on double-click **ui**; Updater: check automatically **ok** `launcher.check_updates`, interval **off**; Folders: one row, the data folder (`get_data_folder`, `choose_data_folder`); Tasks: Concurrent Download Limit **ok** `downloads.max_parallel`; other groups **out** | settings modules |
| 2 | Language | list with English | `ui.language` |
| 3 | Appearance | Theme combo (Prism Layout looks, 2.3), Icons combo (one entry), console font size, preview; cat controls **U** (7) | look engine |
| 4 | Minecraft | "When the game window opens, hide the launcher" **ok** `launcher.minimize_on_launch`; default window size and the rest **off** | `settings/launcher.js` |
| 5 | Java | Installations tab **ok** (`list_java`, `install_java`, `remove_java`); General tab **out** | `settings/java.js` |
| 6 | Accounts | table + side actions: Add Microsoft, Add Offline, Refresh, Remove, Set Default, No Default (**off**), Manage Skins, Move Up/Down (**off**) | `pages/accounts/*`, `components/login.js` |
| — | Services, Tools, Proxy | | **out** (D4) |

VortexMC pages after a separator: Look, Interface (holds the layout picker), Home, Motion and accessibility, Launcher, Downloads, Storage, Security, Updates, About. Each mounts the existing section module unchanged inside Prism's page frame, so all 156 controls stay (`tests/golden/settings_controls.json` is run against this dialog too).

### 1.6 Accounts, console, progress, messages, everything else
| Prism window | Filled by |
|---|---|
| Add Microsoft Account (button "Sign in with Microsoft", "Or", device code + copy) (S) | `components/login.js` (`start_microsoft_login`, `open_microsoft_login`) |
| Choose Offline Name (Username, OK) (S) | `add_offline_account`; "Allow invalid usernames" **out** |
| *Add Ely.by (VortexMC)*, extra side action on the Accounts page | `components/elyby_login.js` |
| Skin Upload dialog (S) | `#/skin` page content in dialog chrome |
| "Please wait…" progress dialog: status, detail, bar, sub-task bars, Skip/Abort (S) | task events; Abort calls `cancel_task` |
| Console on launch / crash | Prism opens the instance window on Minecraft Log; here too when VortexMC's game event reports start or crash |
| Message boxes (confirm delete, error, network error) | existing dialog component restyled by the layout's CSS |
| Update Available, News, About (About has an About / Credits / License tab set; Credits credits Prism Launcher) | `settings/updates.js`, release notes, `app_info` |
| Setup wizard | VortexMC's wizard unchanged, in dialog chrome |
| **VortexMC page host** (toolbar entry "VortexMC ▾", last before the spacer) | opens a full-window page with a Prism title strip and Close, mounting the existing page module: Home, Discover, Horizon, Downloads, Notifications, Trash, Security, Theme Lab, Design gallery, Command palette, Shortcuts |

## 2. Tokens (b)

All values live in `css/layouts/prismlayout.css` as `--pl-*`, each defined from a shared token so every VortexMC theme, Lite and reduced motion keep working. The measured numbers below become the layout's `look` (applied when the layout is picked, editable afterwards), not constants in components.

### 2.1 Metrics (V, measured at 1x from `Home.png`, `Import.png`, `Right_click_instance.png`)
| Token | Value | Token | Value |
|---|---|---|---|
| `--pl-font-size` | 13 px, system sans (`font: native`) | `--pl-toolbar-h` | 38 px (1 px border under it) |
| `--pl-toolbar-icon` | 24 px | `--pl-newsbar-h` | 30 px |
| `--pl-statusbar-h` | 22 px | `--pl-instbar-w` | 129 px + 1 px border |
| `--pl-instbar-icon` | 68 px | `--pl-instbar-row-h` | 25 px, 16 px icons |
| `--pl-tile-w` | 100 px | `--pl-tile-icon` | 48 px box (art 40 px) |
| `--pl-tile-label-h` | 23 px | `--pl-tile-gap` | 1 px (S); row pitch U until a multi-instance screenshot exists |
| `--pl-group-h` | 24 px, 13 px bold, chevron 12 px, rule after the text | `--pl-menu-row-h` | 25 px; menu 243 px wide, 1 px border |
| `--pl-dialog-pad` | 12 px | `--pl-field-h` | 24 px |
| `--pl-button` | 78 x 24 px min, 1 px border | `--pl-sidelist-w` | 132 px, 32 px rows, 24 px icons |
| `--pl-page-title` | 15 px bold | `--pl-radius` | 2 px (`radius: 2`) |
| `--pl-dialog-new` | 730 x 451 (V); max height 710 (S) | `--pl-settings` | about 636 x 686 (V, blurred capture) |

### 2.2 Colors of the reference look ("Prism System Dark", V)
| Token | Value | Shared token it sets |
|---|---|---|
| `--pl-window` | `#323232` (toolbar `#333333`) | surface |
| `--pl-base` | `#242424` | background / input |
| `--pl-highlight` | `#308cc6`, text white | accent |
| `--pl-text` | `#f0f0f0` | text |
| `--pl-text-dim` | `#9e9e9e` (group headers, menu header) | muted text |
| `--pl-text-disabled` | about 45 % of text | disabled |
| `--pl-border` | `#575757` (buttons), `#7a7a7a` (bar separators) | border |
| `--pl-button` | `#414141` | control |
| `--pl-menu` | `#262626`, border `#212121` | popover |
| `--pl-group-rule` | `#2e2e2e` | divider |
| tooltip | **U** (captured half transparent) | tooltip |

### 2.3 Looks offered in Prism's Theme list
"System Dark" (above, default), "Dark" and "Bright" (S: palette numbers from source: Dark window `#313131`, base `#222222`, highlight `#96db59` with black text, link `#2fa3c6`; Bright window `#ffffff`, base `#fafafa`, text `#111111`, highlight `#89cf54`). After them, every VortexMC theme and saved theme. A look is an ordinary VortexMC look record, so presets, accent, per-page accent, glass and background keep working; the layout's CSS reads only tokens. Prism's Fusion and custom widget themes and its icon themes: **out**.

Lite and reduced motion: the layout has no blur, no grain and no animation except the group collapse (120 ms, off under reduced motion).

## 3. Behaviours (c)
| Behaviour | Prism (S) | Prism Layout |
|---|---|---|
| Select | click; arrows move between tiles and across groups; type to search by name | same |
| Activate | double-click or Enter launches; with "Open Edit window on double-click" it opens Edit | same (Enter is commented out in Prism's source but works through item activation: **U**, I will enable it) |
| Rename | `F2`, context menu, or click the name in the instance toolbar | same, `update_instance` name |
| Delete | `Del` / `Backspace`, confirm box; Edit ▸ Undo Last Instance Deletion `Ctrl+Z` | VortexMC removal dialog (trash) and its Undo |
| Refresh | `F5` | reloads `list_instances` |
| Groups | header click collapses; state saved; Change Group dialog (combo, type a new name) | same, **ui** |
| Drag and drop | drag a tile onto a group to move it; drop a file or URL on the window to import | tile drag between groups **ui**; dropped `.mrpack`/`.zip` starts Import; URLs **off** |
| Context menus | right-click, `Shift+F10`, Menu key | same, through `components` context-menu helper |
| Shortcuts | `Ctrl+N` Add Instance, `Ctrl+,` Settings, `Ctrl+K` Kill, `Ctrl+I` Edit, `Ctrl+G` Change Group, `Ctrl+D` Copy, `Ctrl+1…9` account, `Ctrl+0` no default, `Ctrl+Shift+O` offline, `Ctrl+W` close window, `Ctrl+Q` quit, `Ctrl+F`/`F3` in logs | same where the action is **ok**. `Ctrl+W` closes the top in-app window |
| Shortcut clash | | In Prism Layout `Ctrl+K` is Kill, as in Prism; the palette moves to `Ctrl+Shift+P` and stays in the VortexMC menu. `Alt+1…9` presets, `?`, `Esc` unchanged |
| Tab order | toolbar, view, instance toolbar, news bar; in dialogs: header fields, side list, page, buttons; mnemonics with Alt | same order; mnemonic underlines shown while Alt is held |
| Focus | Qt focus frame | 1 px highlight-color outline (U against Prism) |
| Tooltips | on every action (texts from the `.ui` files are rewritten in our own words where longer than a label) | same |

## 4. Flows (d)
| Flow | Prism | Prism Layout | Difference |
|---|---|---|---|
| Launch | select, Launch (or double-click); progress dialog; console window if set | same; progress dialog from task events; instance window opens on Minecraft Log when VortexMC reports a start with console wanted or a crash | VortexMC's risk / safe-mode prompts appear as message boxes before launch |
| Create instance | Add Instance, Custom, pick version and loader, OK | same | LiteLoader off; icon picker off |
| Import modpack | Add Instance, Import, Browse or paste URL, OK | Browse, OK, VortexMC review step, install | no URL import; one extra review box |
| Add account | account ▾, Manage Accounts, Add Microsoft, sign in | same | extra "Add Ely.by" action |
| Edit instance | Edit, tab list, Close | same, in-app window (D5) | not a separate OS window |
| Install mod | Edit, Mods, Download, pick provider and mod, Select, OK, review, OK | same | Horizon registry as extra provider on Horizon instances |
| Export | Export ▾, format, dialog, OK | Export ▾, Modrinth (mrpack), VortexMC export dialog | zip and CurseForge formats off |
| Change settings | Settings, page, OK | same pages; saved on change | Cancel does not revert |

## 5. VortexMC-only features and where they live (e)
All use Prism's widgets (side action bar, tables, group boxes, tab list) and come after Prism's own entries, under a separator, with "(VortexMC)" in the tooltip.

| Feature (UI_INVENTORY.md) | Placement | Reason |
|---|---|---|
| Home: hero and skin scene, changelog, stats, home servers, Horizon card, community, broken-folders notice, `?focus=updates` | VortexMC ▾ ▸ Home (page host). Changelog also feeds the news bar; broken folders also show as a warning row in the status bar | Prism has no home page |
| Discover (mods, modpacks, filters, Horizon) | VortexMC ▾ ▸ Discover; also Prism's download dialogs and Add Instance tabs | browse without an instance |
| Horizon runtime and dedicated server | VortexMC ▾ ▸ Horizon | no Prism counterpart |
| Horizon instance: builds, native mods, sets, configs, prepare, pack, convert | instance window tab 16 "Horizon" with sub-tabs | no Prism counterpart |
| Instance Overview | instance tab 11 | summary cards |
| Health: issues, ignore, repair, reinstall loader, reset/restore config, verify files, safe mode | instance tab 12 | no Prism counterpart |
| Modpack info and update | instance tab 13 (Prism's managed-pack slot) | |
| Performance: JVM presets, fast mods | instance tab 14 | |
| Per-instance look binding | instance tab 15 "Look" | |
| World backups, transfer, world trash | Worlds side actions; trash under VortexMC ▾ ▸ Trash | |
| Pack reorder, shader presets, shader engine | Resource/Shader pack pages | |
| Screenshots: save as, export, set background | Screenshots side actions | |
| Console export | Minecraft Log button row | |
| Other-launcher import, Fast instance | Add Instance extra tabs | |
| Ely.by accounts, skin page, capes | Accounts side action; Manage Skins | |
| All 11 settings sections, presets, theme editor, background, fonts, density, radius, motion, sounds, tray, Discord, storage, trash limits, setup re-run, diagnostics | Settings pages after Prism's | |
| `nav`, `nav_compact`, `tabs_order`, `tabs_hidden` | Settings ▸ Interface, with a note that they apply to the VortexMC layout | not meaningful here, values kept |
| Drawn title bar | unchanged, above the Prism toolbar | |
| Downloads pill/panel, notifications bell, task tray | icons at the right end of the status bar; panels open above it; also in VortexMC ▾ | |
| Command palette, shortcuts dialog (`?`), preset chip, `Alt+1…9` | VortexMC ▾; palette `Ctrl+Shift+P` | |
| Security, Trash, Theme Lab, Design gallery, first-run wizard | VortexMC ▾ / Settings ▸ Security, Storage, About | |
| Toasts with Undo, lightbox, world transfer sheet, risk/external/safe-mode dialogs | unchanged components, restyled by the layout's CSS | |

A test walks `UI_INVENTORY.md` routes, the 156 settings controls and the shortcut list and fails if one cannot be reached in Prism Layout.

## 6. Prism features with no backend or bridge support (f)
Nothing here will be built by changing Python or the bridge. Per D4 they are **off** or **out** unless you approve backend work later.

| Prism feature | Missing | Plan |
|---|---|---|
| Groups, collapse state, group rename/delete | no instance field | **ui** (D3) |
| Notes | no instance field | **ui** (D3) |
| Instance icon, Change Icon, icon picker, group icons | no bridge | off; tiles use the icon VortexMC already draws per instance |
| Copy instance | no bridge | off |
| Create Shortcut | no bridge | off |
| Launch Offline, Launch Demo, profilers | no bridge | off |
| Export as Prism zip / CurseForge zip | `export_modpack` writes mrpack only | off |
| Version page component editing (order, customize, jar mods, agents, JSON) | no bridge | off |
| Mods: Add File, Export List, dependency check, lock updates, metadata reset | no bridge (Add File exists only for Horizon) | off |
| Core Mods, Nilmods, Texture packs, global Data Packs, Other Logs | no bridge | out |
| Worlds: Add, Rename, Copy Seed, Reset Icon, Tools | no bridge | off |
| Servers: reorder, resource-pack policy | no bridge | off |
| Screenshots: Upload, Rename, Copy File(s) | no bridge | off |
| Instance settings: console window, game time, account override, auto-join, loaders override, tweaks, custom commands, environment variables, min memory, PermGen | `EDITABLE` is name, memory, width, height, java path, JVM args | off / out |
| Add Instance: ATLauncher, FTB, FTB Legacy, FTB App Import, Technic, import by URL, LiteLoader | no bridge | out / off |
| Settings: Services, Tools, Proxy, languages, instance renaming rule, updater interval, extra folders, mod options, log limit, task limits other than downloads | no bridge | out / off |
| No Default Account, account reorder | no bridge | off |
| Log upload (paste service) | no bridge | off |
| Separate OS windows, movable toolbars | one WebView window | D5 |
| Cat packs, widget and icon theme folders | no bridge | off |

## 7. Unverified items (carried into the fidelity report)
1. Pixels of every window without a screenshot (instance window and all its tabs, Settings pages except General, Accounts page, login dialogs, console, progress, message boxes, download dialogs, News, About, Update).
2. Hover, pressed and keyboard-focus styles; tooltip colors.
3. Grid row pitch and wrapping with many instances; collapsed group look; long-name eliding.
4. Prism version and icon theme of the screenshots; Folders menu order differs between screenshot and source.
5. Looks "Dark" and "Bright" (numbers from source, never seen).
6. The cat: I can only add it as a toggle with art we draw ourselves; proposed for the last build step and off by default. Say if you want it left out.
7. Enter-to-launch.

## 8. Build plan after approval (Step 2)
Module: `vortexmc/ui/js/layouts/prismlayout/` (entry, shell, windows, widgets, icons as our own SVG), `css/layouts/prismlayout.css`, `docs/layouts/prism/ASSETS.md`, i18n keys `prismlayout.*`. Order and one commit each: registry + selection + migration test (saved `prismlayout` loads; unknown ids and the old `prism` still fall back to `vortex`; switching back keeps every other setting), main window, instance window, Add Instance, Settings, Accounts, Console, the rest. After each: `tools/ui_qa.py` at 900/1100/1400, side-by-side with the reference where one exists, difference list, all themes plus Lite and reduced motion, tests, `tests/perf_budget.py`, `python tools/build_ui.py`, `PROGRESS.md` and `UI_INVENTORY.md`. The layout's code is a lazy chunk, so the VortexMC layout's start-up numbers must not change. Ends with `docs/layouts/prism/FIDELITY.md`.

`graphify-out/` does not exist; I will build the graph before Step 2 (or use the Prowl index if you prefer).

## 9. Additions after approval (requested 2026-11-13)
- **Prism-native pages:** instance pages, Settings pages and Accounts rebuilt as Prism tables with the actions toolbar and Prism's group boxes instead of hosting VortexMC's cards (VortexMC's cards stay reachable on its own pages and tabs).
- **Movable, resizable dialogs:** every dialog in the layout can be dragged by its title and resized; it reopens at its last size (browser storage, a convenience). The resource browser has Prism's splitter between list and description.
- **Project pictures:** the resource browser shows each project's icon from Modrinth or CurseForge (allowed by the existing image policy), with VortexMC's generated mark when there is none.
