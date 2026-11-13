# XMCL layout: plan (step 1, no code)

Status: **waiting for your approval.** Nothing has been built.
Rules: `UI_REDESIGN_RULES.md`, `LAYOUT_GUIDE.md`, pattern: `docs/layouts/prism/SPEC.md`.

Inputs: the 24 screenshots in `docs/layouts/xmcl/reference/` (all viewed) and the XMCL source (unzipped to `/tmp/xmcl-src`, outside the repo, nothing committed). The source is Vue + Vuetify; I read it only for tokens and structure.

Marks: **V** seen in a screenshot. **S** from the source only. **U** unverified guess. **ok** a VortexMC bridge method exists. **off** shown disabled, tooltip "Not available in VortexMC". **out** left out.

Proposed id: `xmcllayout`, display name "XMCL Layout" (same reasoning as `prismlayout`: no collision with anything deleted). Not a name decision I can make for you, see Q1.

## 1. Screen map

Window size of the references: Home, Createinstance, GlobalInstance(2), Appearance(1-3), Settingsmenu, BackupRestore, about, ModpackMarket, Modpackinstallpage(1-3), TaskManager, ContentMenu*, InstanceTopMenu are 1573x902 (the last one 1435x811); InstanceSettings(1-3) are 1371x915; Instancesettings(4-6) 1371x915 and 1390x1025. QA will use each shot's own size.

| XMCL screen (file) | What it is | VortexMC page / source | Status |
|---|---|---|---|
| Home (`Home.png`) | Left card: account + 3D skin + friends. Right: News carousel, "Current Instance" with empty state "Create Game" | `#/` (account card, skin hero via `pages/home/*`), News = VortexMC release notes (`get_release_notes`), Current Instance = last/selected instance with Launch | ok; friends panel **out** (needs Microsoft Xbox friends, no backend) |
| Create Game dialog (`Createinstance.png`) | Name, Author, Description, Mod Loader tiles (Vanilla/Forge/Fabric/Quilt/NeoForged/OptiFine/LabyMod), Minecraft + Local Version pickers, Advanced (Java, Min/Max memory), Import Modpack, "Import from other launcher" | `pages/instances/new.js` logic: `list_versions`, `list_loader_games`, `list_loader_versions`, `create_instance`; Import: `pick_modpack_file`, `review_modpack`, `install_modpack`; other launcher: `list_import_sources`, `review_source_import` | ok for Vanilla/Forge/Fabric/Quilt/NeoForge (as VortexMC's loaders allow); OptiFine, LabyMod, Author, Description, Local Version: see section 6 |
| Global setting: General (`Settingsmenu.png`) | Language, Store Location, telemetry, GPU, Discord presence, Developer mode, Streaming mode, Quick Action shortcut | Settings sections launcher, storage (data folder), about, appearance (language) | partly ok, see section 4 |
| Appearance 1-3 (`Appearance*.png`) | Sidebar Style, Position, Alignment, Auto-hide, Scale, Pinned only; Theme, color, Background type (Halo), overlay, music, rounded corners, font, custom CSS, share theme, theme store, native title bar | Settings > Appearance, Interface, Motion (theme engine, `export_theme`/`import_theme`, presets) | ok for theme/font/radius/export/import/save; Halo background: new CSS-only effect inside the layout; music, custom CSS, sidebar position/alignment/scale: see section 4 |
| Global Instance 1-2 (`GlobalInstance.png`, `Globalinstance2.png`) | Quick launch, Authentication (authlib), Java, Java Memory, Advanced Java options, Env variables, Minecraft options, Resolution | Settings sections launcher/java and the instance settings fields (`get_config`/`set_config`, `list_java`) | ok where VortexMC has the setting; rest off (section 4) |
| Network settings, Backup & Restore (`BackupRestore.png`) | BMCL API, HTTP proxy, max sockets; Create Backup, Restore Backup | Downloads section (max parallel); backups: `Backups` service exists in Python, bridge method not in the 247 listed | network proxy/BMCL **out**; backup: see Q5 |
| About (`about.png`) | Update (ownership dropdown, Latest version), XMCL Account (link Microsoft/Modrinth/Google/Discord), project card with licence | Settings > updates + about (`check_for_updates`, `install_update`, `app_info`) | update + about ok; XMCL Account **out** |
| Instance page (`InstancecTopMenu.png`, `ContentMenuBottomLeft*`) | Big title, Version / Playtime / Last played, header icons (Screenshot Manager, Log, Folder, Share), content card (Content / Updates tabs, "49 Mods enabled", "0 resource packs enabled", shader/world/blueprint rows), Launch/Pause button bottom right with progress | `#/instance?id=` overview: `get_instance`, `list_installed_content`, `list_screenshots`, `get_console`, `open_instance_folder`, `export_modpack`, `launch_instance`, tasks | ok; Blueprints row **out** |
| Instance Settings 1-3 (`InstanceSettings*.png`) | Left menu General / Modpack / Launch server / Appearance, header strip with Version / Mod loader / Playtime, General cards (Profile name, Quick launch, Authentication, Versions, Java, Memory, JVM, env, Minecraft options, resolution, launch args preview, server list) | `#/instance?id=&tab=settings` fields: name, loader (`set_instance_loader`), Java, memory, JVM args (`update_instance`), servers (`list_servers`...) | ok for fields VortexMC stores; "Global" badges: only where a global default exists |
| Instance Settings 4-6 | Modpack page (version, author, description, URL, Modrinth project bind, export CurseForge/Modrinth/Packwiz toggles, files to include tree), Server list | `preview_modpack_export`, `export_modpack` (mrpack), `get_modpack_info`, `list_servers` | ok for mrpack export + file tree; CurseForge zip, Packwiz, Modrinth bind **off/out** |
| Modpack market (`ModpackMarket.png`) | Search, Source tiles (Modrinth/CurseForge/FTB), Sort, Game versions, Mod loaders, Category lists, Trending carousel, "Latest Minecraft Version" cards | `#/discover` (`search_content`, `list_content_categories`) | ok for Modrinth/CurseForge; FTB **out**; Trending carousel from sort-by-downloads |
| Modpack install page 1-3 | Project hero (gallery, title, tags, stats, Install), side column (links, members, technical info), description, Install dialog (version list with filters Game versions / Mod loaders / Status), version detail with changelog + dependencies | `#/discover` project detail, `list_content_versions`, `plan_content_install`, `install_content`, `installFromSite` | ok; "How to install"/Discord buttons only when the project has the link |
| Task manager (`TaskManager.png`) | Dialog from the top-bar clipboard icon: Tasks (n) / Network connections (n) tabs, rows with kind chip (INSTALL, DOWNLOAD), name, subtitle, % ring, Completed chip, Clear Finished Tasks | task pill/panel: `list_tasks`, `task` event, `cancel_task`, `list_downloads`, `pause_download`, `dismiss_downloads` | ok; "Network connections" tab: see section 6 |

## 2. Tokens

Source files read: `xmcl-keystone-ui/src/vuetify.ts`, `composables/theme.ts`, `composables/surfaceTokens.ts`, `assets/common.css`, `assets/scroll.css`, `views/AppSideBar*.vue`. Hex values marked "(shot)" are sampled by eye from screenshots, not from source.

| Token | XMCL value | Maps to VortexMC token |
|---|---|---|
| Primary | `#4caf50` | accent (look) |
| Accent | `#00e676` | accent-2 (progress highlight) |
| Info (Pause/progress button) | `#2196F3` | info (the running-task Launch button is blue, V) |
| Error / warning / success | `#FF5252` / `#FB8C00` / `#4CAF50` | danger / warn / ok (checked against `theme_audit.js` contrast; may be lightened like Prism's) |
| Page background (dark) | `#121212` at ~65% over a background effect (source `#121212A5`); shows near `#0f0f0f` (shot) | bg |
| App bar / sidebar | `#111111` solid / `#11111166` sidebar | bg-2 |
| Card (source `--card-*`) | Vuetify dark surface, solid, shows `#212121` (shot) | surface |
| Card tiers | radius 16 (card), 12 (subsection), 10 (row/item), 24 (prominent, store tiles) | radius-lg / md / sm |
| Dialog radius | 32 | radius-xl |
| Pill | 9999 (Launch, Create, chips) | radius-pill |
| Button radius | Vuetify `lg` = 8 | radius-md |
| Menu padding / item radius | 6 / 10 | |
| Tooltip radius | 10; black bubble (shot) | |
| Surface border | `1px rgba(on-surface, .10)`; row 0.08; row hover primary 0.45; clickable card hover primary 0.35 | border |
| Surface shadow | `0 12px 40px -8px rgba(0,0,0,.35)`; card hover `0 12px 24px -8px rgba(0,0,0,.25), 0 4px 12px -4px rgba(0,0,0,.15)` | shadow |
| Dialog/menu glass | `rgba(surface, .82)` + blur 48 px (Task Manager and Install dialog show it, V) | surface-glass, blur |
| Font | Roboto 400/500/700 (vendored woff2 in source) | font stack: Roboto if allowed (Q2), else system |
| Icons | Material Symbols Outlined (filled variant in sidebar) | VortexMC's icon set (Q2) |
| Type scale (shot) | page title 40 px (instance title, top-menu shot) / 20 px (instance settings header); section title 22 px with 28 px green icon; row title 14 px 500; row hint 13 px, 60% opacity; overline 11 px uppercase, letter-spacing .08em (INSTANCE SETTINGS, SOURCE, MOD LOADERS); chip/code 12 px; body 14 px | type tokens |
| Spacing (shot) | sidebar 80 px wide, items 40x40 with 8-12 px gap; page gutter 24-32 px; card padding 16-24 px; row height 56-97 px; settings left menu 195 px wide (v-list in a rounded card) | space tokens |
| Top system bar | 30 px, transparent, drag area; right: Quick Action (+ `Ctrl+Shift+C` kbd chip), task icon (+ "2 tasks are running" / "3.04MB/s"), Help, Feedback, window buttons | titlebar |
| Sidebar (Classic) | 80 px wide, `blur(var(--blur-sidebar))`; item icon 23-28 px; active item: 48 px rounded-square, filled primary, with a 4 px white indicator bar on the left edge (V Home, Settings); selected instance: avatar 48 px with 2 px primary ring | |
| Motion | 0.15-0.2 s ease (hover, border), 0.3 s `cubic-bezier(.4,0,.2,1)` (clickable card lift -4 px, shadow), list move 0.5 s `cubic-bezier(.55,0,.1,1)`, card press scale .98, scrollbar fade 1 s, scrollbar radius 2 | motion tokens (all scaled by `--motion-scale`, off in Lite / reduced) |
| Highlight | `#fbc02d` (selected-tab underline in the content card, V yellow) | accent-3 |
| Backgrounds | "Halo" (blurred radial ring, V in Home, Task Manager, Appearance) | one CSS radial-gradient layer, off in Lite |

## 3. Shell structure

Drawn by `js/layouts/xmcllayout/index.js` through the registry `shell` field, like Prism. VortexMC's account menu, palette, preset chip, notifications and downloads pill are moved into it, not rebuilt.

1. **Title bar (30 px):** back arrow (history back, V) at the far left of the rail; right: Quick Action (opens VortexMC's command palette, label "Quick Action" + `Ctrl+Shift+C` chip; VortexMC's own Ctrl+K stays), task icon with live count/speed text, Help (menu: shortcuts, logs, about), Feedback (VortexMC's issue link in the external-link dialog), minimize/maximize/close (`window_action`).
2. **Sidebar (80 px, left):** back; account avatar (opens account menu / Home); Store (Discover); [robot item: see section 6]; separator; one avatar per **pinned/recent instance** (selected has the ring + bar); `+` (Create Game); spacer; Multiplayer hub icon (see section 6); Settings. Active item = filled green rounded square. Tooltips on hover, dark bubble.
3. **Instance top menu (V `InstancecTopMenu.png`):** big title (40 px), header icons Screenshot Manager / Minecraft Log / Folder / Share (tooltip on hover), meta strip Version | Playtime | Last played (overline label + value, divided by 1 px lines), content card at bottom left (see 4), Launch pill bottom right.
4. **Bottom-left content menu (V both ContentMenu shots):** a 450 px card at the lower left of the instance page: banner carousel (screenshots, `<`/`>` arrows, copy and open icons on hover), tabs **Content** / **Updates** (yellow underline on the active one), an expand icon, then rows: "49 Mods enabled", "0 resource packs enabled", "No shader pack allocated", "You have 0 worlds", "Blueprints"; each has a download icon at the right and an "Install" text button appearing on hover. NoHover shows 2 rows + banner collapsed; OnHover expands to all rows and shows the banner overlay buttons.
5. **Launch button (V):** pill 64 px high, bottom right of instance pages: green "Launch" with play circle at the left and a gear split on the right (instance settings). While a task runs it turns blue "Pause" with a spinner and shows "Install Java Runtime Library / 42.99MB / 110.10MB" with a thin progress bar above it.
6. **Task manager panel (V `TaskManager.png`):** dialog (radius 32, frosted) opened by the top-bar clipboard icon: header icon + "Task Manager" + status line ("4 tasks are running · 514.51MB remaining · ~2.73 minutes left · 3.14MB/s"), tabs **Tasks (7)** / **Network Connections (3)**, rows in 12 px-radius cards with a kind chip, name, subtitle, % and a ring (completed: green "Completed" chip), footer "Clear Finished Tasks".
7. **Settings shell (V):** "GLOBAL SETTING" overline card with 6 items (General, Appearance, Global Instance, Network Settings, Backup & Restore, About), content as stacked cards with a 28 px green icon + 22 px title; Appearance's sidebar preview ("Live Preview" card).

Pages without their own XMCL shell part keep their `#view` inside the sidebar/title bar frame.

## 4. States seen (V)

- **Sidebar item:** rest = icon only; hover = tooltip (dark, 10 px radius) and subtle fill; selected = filled primary rounded square + white 4 px left bar; instance item selected = 2 px primary ring; pending Java/AI states = spinner replaces icon.
- **Buttons:** primary = solid green pill/rounded 8; secondary = outlined 1 px light border, text white; tonal = dark grey fill (Browse, Change, Import Java); text button green (Read More); focus: Vuetify 2 px outline in primary (S `driver.css` shows `outline: 2px solid primary .8`; I will use VortexMC's focus ring in primary).
- **Inputs:** outlined 1 px, 8 px radius, label floats into the border on focus (Name / Java Location / Resolution Preset, V), helper text under (13 px, 60%). Focused: 2 px primary-ish (white in Createinstance, V).
- **Switch:** inset pill, on = dark green track + lilac thumb, off = grey track + lilac thumb (V). Checkbox: square, white check on dark (selected), 2 px border (empty).
- **Chip:** "Global" violet pill with globe icon on instance-setting rows where the value follows the global default.
- **List rows:** bottom hairline separator; hover on mod/instance rows raises a primary 0.45 border (S).
- **Cards:** 16 px, border 1 px 10%, clickable cards lift 4 px with shadow on hover and press to .98 (S).
- **Empty states (V):** Home "Create a new instance from scratch" with gamepad icon + green "Create Game"; friends locked card with lock icon + "Sign in with a Microsoft account to use friends"; servers "No servers in this instance's servers.dat yet. Add one to get started."; theme store "No saved themes yet"; Network "0 servers".
- **Error/warning state (V):** Java "Missing Java" red icon tile with red title and a "Import Java From File" / "Change" actions; Java memory section has "Unassign / Auto / Manual" segmented control.
- **Loading/progress:** Pause button + bar; task rows with % ring (teal), "Completed" green chip; carousel dots under News/Trending.
- **Dialogs:** frosted, radius 32, header with tonal icon tile + title + right-side action (X or text), footer with Cancel (text) left and primary right; select menus open as a floating list with the active option highlighted (V Install dialog's Status filter).

Focus and selected states I could **not** see (no screenshot): keyboard focus on sidebar items, disabled buttons, error state of inputs, hover on settings menu items. I will take them from the Vuetify defaults in the source and VortexMC's focus-ring token. Said here so you can object.

## 5. VortexMC pages with no XMCL screenshot, and how each should look

All of these open inside the XMCL frame (title bar, sidebar) using XMCL cards, section headers and buttons, with VortexMC's existing page content.

| Page | Proposal |
|---|---|
| `#/accounts` | XMCL has the account card on Home and "Me" page (S: `Me.vue`). Proposal: Home's left card is the account switcher; `#/accounts` is a Settings-style page "Accounts" with one 16 px card per profile (avatar, name, type chip, Set active / Sign out), "Add" tonal buttons (Microsoft, Offline, Ely.by) styled like the About "Link account with" tiles (V) |
| `#/skin` | Full-height page: the 3D skin in a card (same frame as Home's skin card), controls in the settings card style |
| `#/horizon`, `#/horizon-project` | VortexMC's own feature: sidebar item below Store, content in XMCL cards; hero as Trending-style banner |
| `#/security`, `#/trash` | Settings sub-pages: same rail as Settings (Global Instance etc.), `Security` and `Trash` added after About, stacked cards |
| `#/packs` (resource/shader packs) | Instance sub-page like Modpack: title + header meta strip + card list; the content card's "resource packs / shaders" rows link here |
| Instance worlds / health / performance / console tabs | Left "INSTANCE SETTINGS" menu gets VortexMC items below Appearance: Mods, Worlds, Health, Performance, Console (VortexMC cards inside XMCL section cards) |
| First-run wizard | Unchanged component, frosted XMCL dialog frame |
| Splash, toasts, palette, shortcuts dialog, lightbox, notifications, update prompt | Re-skinned through tokens only: toast = surface-bg card radius 16 at bottom center; palette = frosted dialog radius 32 |
| `#/design`, Theme Lab | Reachable from Settings > About, in XMCL's settings frame |

## 6. XMCL screens/features with no VortexMC equivalent

Skipped, not faked. Where marked **off**, the control is shown disabled with a tooltip; **out** = not shown.

| Feature | Treatment |
|---|---|
| Friends / Xbox presence panel (Home) | **out** (the Home left card shows only the account and skin) |
| AI Agent (sidebar robot item, Settings "AI Agent" rows seen in the Task Manager shot) | **out** |
| Multiplayer "Together" hub (sidebar hub icon) | **out** (VortexMC has Horizon server tools, a different thing; not mapped) |
| XMCL Account linking (Microsoft/Modrinth/Google/Discord) in About | **out** |
| FTB source in the store, CurseForge `.zip`/Packwiz export, Modrinth project bind/create | **out** (FTB, Packwiz), **off** (CurseForge zip, bind project) |
| BMCL API, HTTP proxy, max HTTP sockets | **out** (no backend setting) |
| Dedicated GPU, Streaming mode (hide email), Developer mode, Disable telemetry | **off**, unless a matching VortexMC setting exists (checked at build; Discord presence exists) |
| Custom CSS, Theme background music, "native title bar" | **out** (security: no user CSS injection; no audio backend for music; native bar is a window flag), listed for you in Q4 |
| Sidebar position (right/top/bottom), alignment, notch style, auto-hide, scale | Classic left only first; position/auto-hide/scale **off** pending Q3 |
| Blueprints row, "Launch server" instance menu item (server run/service) | **out** (Launch server: VortexMC has Horizon server controls; Q6) |
| "Network connections" tab in Task Manager | **off** unless `list_downloads` gives per-connection data (I expect it does not) |
| Check Integrity (Versions card) | maps to `verify_instance_files`: **ok** |
| Launch arguments preview (Server/Client copy/print) | **off** (no bridge method returns the command line) |
| Per-instance "Global" override badges | shown only for fields with a global default |
| Backup & Restore | see Q5 |
| Auto-update ownership (AppImage) | **out** |

## 7. Registry and code plan (for step 2, no change yet)

- Module `js/layouts/xmcllayout/` (`entry.js`, `index.js` shell, `home.js`, `instance.js`, `create.js`, `settings.js`, `tasks.js`, `market.js`, `kit.js`), `css/layouts/xmcllayout.css` and `css/layouts/xmcllayout/pages.css`, all scoped to `html[data-layout="xmcllayout"]`, tokens only.
- Same shared-code edits as Prism, nothing else: add `xmcllayout` to `LAYOUTS` (`core/config.py`), the `preboot.js` regex, `index.dev.html` link, `layouts.<id>_hint` string in `en.json`, `tools/build_ui.py` rebuild, the layout picker already lists every registry entry. **Python:** a saved key `ui.xmcllayout` in `core/appearance_schema.py` only if I need saved state (instance pins, sidebar style); otherwise none (Q7).
- Home uses the registry `shell` and replaces the Home page module the way Prism replaces Instances (no change to shared Home).
- Tests: `tests/test_xmcllayout.py` (+ `_pages.py`), layout/registry tests (`test_layouts.py`, `test_layout_fallback.py`, token-only check), themes x Lite x 3 widths.
- QA: `tools/xmcllayout_qa.py` mirroring `prismlayout_qa.py`: screenshots at each reference's own size, side by side, differences into `docs/layouts/xmcl/FIDELITY.md`.
- Order: shell + Home -> Task manager -> Create Game -> instance page (top menu, content card, launch button) -> instance settings -> Discover/market + install dialog -> Settings -> remaining VortexMC pages. One commit per page, `dist/` rebuilt each time.

## 8. Questions for you

1. **Name/id:** "XMCL Layout" / `xmcllayout`? Prism's author consented to the name; XMCL's source is MIT and was shared with permission, but the **name and logo** are theirs. Do you have XMCL's consent for the name, and should it carry credit in Help > About (as Prism does)? I will not draw the XMCL logo (the About card's "X" mark) either way.
2. **Licences of assets I would like to use** (you asked me to tell you first, I have not copied anything):
   - Roboto (woff2 in `src/assets`): Apache-2.0. Allowed to vendor if I keep the notice in `THIRD_PARTY_LICENSES`. Alternative: VortexMC's system stack (less faithful).
   - Material Symbols Outlined (`google-symbols.woff2`, `material-symbols-outlined.woff2`): Apache-2.0. Same option; alternative is VortexMC's own icon set (shapes differ).
   - Mod loader images (`forge.webp`, `fabric.webp`, `quilt.svg`, `neoforged.webp`, `optifine.webp`, `labymod.webp`, `iris.webp`, `oculus.webp`, `minecraft.webp`, `mmc.webp`, `prism.png`), `kofi.webp`, `logo.webp`: **trademarks of other projects**, the XMCL repo's MIT licence does not cover them. Proposal: do not copy any; draw simple original glyphs for the loader tiles.
   - Steve skin (`steve_skin.png`): Mojang's. Not copied (VortexMC already renders skins).
   - The UI text strings in the screenshots ("Create a new instance from scratch", etc.): short, functional; I will write my own wording through i18n where they differ in meaning.
3. **Sidebar styles:** build only **Classic** (left rail, as in every screenshot but Appearance's "Notch") now, with Notch/position/alignment/auto-hide/scale left **off**? Or build Notch too (S, no screenshot, `AppSideBarNotch.vue` only)?
4. **Custom CSS and background music:** skipped (see section 6). OK?
5. **Backup & Restore:** VortexMC has a `Backups` service in Python but no bridge method in the frozen list (`UI_INVENTORY.md` section 7). Show the page **off**, or leave it out? (I will not add a bridge method without your say, rule 1.)
6. **Instance "Launch server" menu item:** out, or map to Horizon's server start/stop (`horizon_server_*`) only for Horizon instances?
7. **Saved state:** pinned instances in the rail, sidebar style and the "Global" badges need ~3 small fields. OK to add one `ui.xmcllayout` key (same kind of edit as `ui.prismlayout`)? Otherwise I keep them in browser storage and they can be lost.
8. **Shortcut conflict:** XMCL uses Ctrl+Shift+C for Quick Action; VortexMC uses Ctrl+K. I propose both open the palette while the layout is on.
9. **Halo background** (blurred ring behind pages, in four shots): a CSS-only gradient layer, disabled in Lite/reduced transparency. OK, or skip?
10. **Screenshot sizes:** I will compare at each file's own size; several (Instance settings) are at 1371 px wide, below VortexMC's smallest QA width of 900 only in height. Is a fixed window size per shot fine, or do you want 900/1100/1400 comparisons as for Prism?

## 9. What I did not do or could not check

- No code, no builds, no tests were run; no change to any tracked file except this document.
- I saw 24 stills only: no hover/focus animations, no scrolled content beyond what each shot shows, no light theme, no Notch sidebar, no instance "Appearance" settings page, no store "FTB" page.
- Token values from the source are exact; values read from screenshots (type sizes, spacing, row heights) are measured by eye and will be corrected during side-by-side QA.

## 10. Decisions from your reply (revision 2)

- **Name:** "XMCL layout" (id `xmcllayout`).
- **VortexMC-only features live in tabs that match their VortexMC feature**, inside the XMCL frame. Nothing is removed and nothing is hidden behind a disabled control:
  - Instance page: XMCL's left menu (General, Modpack, Launch server, Appearance) stays; VortexMC's features get tabs beside it: **Mods, Resource packs, Shader packs, Worlds, Servers, Screenshots, Console, Health, Performance, Modpack update, Horizon** (Horizon instances only). Each tab hosts the matching VortexMC page content in XMCL cards.
  - Settings: XMCL's six items stay; VortexMC's eleven sections (Launcher, Java, Downloads, Storage, Security, Updates, Motion, Home, Interface, Appearance extras, About extras) become tabs under the matching XMCL item (Launcher/Java/Downloads under Global Instance, Storage/Security/Trash under Backup & Restore, Updates under About, Theme Lab/Design gallery under Appearance).
  - Rail: Home, Store (Discover), Horizon, instances, Accounts and Skin keep their own rail items or tabs on the account card; no VortexMC page becomes unreachable.
  - Golden test: all 100 settings control keys and every route in `UI_INVENTORY.md` section 1 must still be reachable under this layout.
- **Assets:** reuse XMCL's own files wherever the licence allows (Roboto, Material Symbols). Section 2 of the plan still applies to the rest, see the message that accompanied this revision.
