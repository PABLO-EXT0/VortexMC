# Crit layout: plan (step 1, no code)

Status: **approved, all questions answered (Q1-Q16, see Revision 2 and 9b/9c).** Step 2 was started with `PROMPTS/01-crit.md`: steps 1-3, Addons, the Settings and Accounts modals and the golden test are built. **Plan step 5 (Skins and Capes) is built. What is left is in `NEXT.md`; continue with `PROMPTS/01c-crit-finish.md` (steps 2 to 7).** Decisions made after this plan (they override it): Home's card is the Changelog alone; Rename reuses `update_instance`; a custom instance icon is one upload per instance; instance looks are kept per layout.
Rules: `docs/layouts/Crit/PROMPTS/SHARED.md`, `UI_REDESIGN_RULES.md`, `LAYOUT_GUIDE.md`. Pattern: `XMCL_LAYOUT_PLAN.md`, `docs/layouts/prism/SPEC.md`.

## Revision 2 (after your reply and 9 new references) — supersedes anything below that disagrees

New references viewed: `AddAccout.png`, `AddAccount2.png`, `Console.png`, `GridView.png`, `GridView2.png`, `ScreenshotButton.png`, `ViewAddonbutton.png`, `ViewAddonChangeVersion.png`, `MojangArtWork.png` (22 shots in all).

**Your decisions**
- **No per-instance page.** Crit has none; everything is the Instances page plus modals (V). My old section 5 "instance detail page, built unverified" is withdrawn.
- **Row icons (corrects my Q2 guess), V in `ScreenshotButton.png`:** list view = green **Launch**, then Add to desktop (display icon), Screenshots, View addons, Console, Open game folder, Delete. Grid view (V `GridView.png`) = card with icon tile, name, "Fabric 26.2", status dot + Ready, check badge on the current instance, buttons **Play / Mods / Screenshots / ⋮**, plus a dashed "CREATE INSTANCE" card. ⋮ menu (V `GridView2.png`): Rename, Change icon, Add to desktop, View addons, Open console, Open game folder, —, Delete.
- **Add to desktop: removed** (not shown in the ⋮ menu or the list row).
- **Rename and Change icon: new bridge methods, global** (work in the VortexMC layout's instance cards and menu too, not only Crit). I port from `crit_launcher/instances/api_icons.py` (`set_instance_icon`, custom icon add/list/delete; icon keys `box, shirt, cloth, scroll, flame, hammer, circle, triangle, star, ...`) and add an instance rename. Python + tests; you approved the bridge change.
- **VortexMC-only instance features (Health, Performance, Worlds, Instance settings, Packs, Modpack update, Horizon tabs) = extra ⋮ menu items, each a modal** in the same frame as Console and View addons.
- **Mojang artwork shipped as the Home background** (resized, listed in `ASSETS.md` as Mojang artwork used with your OK, overriding SHARED rule 5 for this one file). Everything else of Mojang's (panoramas, textures) stays out.
- **Skins/capes library ported** (new bridge methods from `crit_launcher/skins`: `catalog_laby`, `catalog_all`/Critical catalog, `catalog_fetch_skin`, saved skins list/save/delete, capes) and the page is **global**: the same shared module renders in every layout, including VortexMC's.

**What the new shots add (V)**
| Shot | What | VortexMC mapping |
|---|---|---|
| `Console.png` | Large modal (1240 x ~760): icon tile, "Modded 26.2 · Console", "Not running", **Clear** and **Copy**, X; dark mono log box | `get_console`, console events; Clear/Copy local |
| `ScreenshotButton.png` | Modal "Modded 26.2 · Screenshots" with dashed empty "No screenshots yet. Press F2 in-game to take one."; toast bottom right (error with ! icon) | `list_screenshots` (+ open/delete as VortexMC has) |
| `ViewAddonbutton.png` | Modal "Modded 26.2 · View addons": cube tile, "26.2 · Fabric 0.20.1", segmented **Mods / Resource packs / Shaders**, Filter field, "5 mods", rows (icon, name + version chip, "beta" chip, description, "by authors · file.jar"), two icon buttons per row (open link, change version) | `list_installed_content`, `set_content_enabled`... (to confirm), `list_content_versions`, `plan_content_install` |
| `ViewAddonChangeVersion.png` | Version view: back button, mod name, "installed 15.1-Universal", "3 versions compatible with Fabric 26.2 among the newest 150 of 186 · Show compatible only", rows with chips (Installed, Compatible, red "Not for Minecraft 26.2", "Not for Fabric 26.2"), **Switch** button, current row outlined | `list_content_versions`, `install_content` |
| `AddAccout.png` | "Accounts" modal: text, **Add** (light button), row (avatar, name, "Offline account", trash) | `list_accounts`, `remove_account`; replaces my "Accounts page" |
| `AddAccount2.png` | "Add account" modal: **Ely.by**, **Microsoft** (coloured 4-square mark, a Microsoft logo: I draw a plain grey glyph instead, rule 5), **Offline**, chevrons | `signInElyby`, Microsoft login, offline profile |

Also visible in the new shots: the **primary buttons are light/white** (Play, New, Add, check badge) in the Instances shots (`GridView.png`, `ScreenshotButton.png`, accounts modals), unlike the green of the older shots. The new Instances and modal shots show a **neutral (white) accent** while Home/Addons/Skins show green; I treat green as the default accent and white as the "White" accent preset (V `ThemesLeather.png`), so the same CSS serves both. The rail's selected item in the white-accent shots shows a **white 3 px bar and a light tile**. QA compares at the matching accent per shot.

Section 5 rows now read: Accounts = the two modals above (rail user icon opens "Accounts"); Skin = global page (see below); Horizon/Security/Trash/Design/Packs = as before except Packs, Health, Performance, Worlds, Instance settings, Modpack, Horizon-instance = **⋮ menu modals**.

**Still open, need your answer:** see section 9 "Revision 2 questions" (Q12-Q15). Nothing is built.

---

Inputs: the 13 screenshots in `docs/layouts/Crit/Reference/` (all viewed) and Crit's source (unzipped to `/tmp/crit-src`, outside the repo; `index.linux.html`, 9,583 lines, MIT, yours). Marks: **V** seen in a screenshot, **S** from the source only, **U** unverified guess. **ok** a VortexMC bridge method exists, **off** shown disabled with the tooltip "Not available in VortexMC" (only where a screenshot shows the control), **out** left out.

Proposed id `critlayout`, name "Crit layout" (your instruction; it is your own project, so no naming question).

## 0. What the screenshots are (read this first)

- Window size: all shots are 1373x853 except `Settings.png` (1373x853, modal over Servers) and `ThemesLeather.png` (1373x853, **Leather theme underneath**, see below). QA compares at that size plus 900/1100/1400.
- The rail is **80 px wide in every shot**. In the source that is `body.compact` (`--sidebar-w-collapsed: 80px`); the full width is 228 px with labels (`--sidebar-w: 228px`). The screenshots are the spec, so the layout is the 80 px icon rail (V). The 228 px labelled rail is S only (see Q3).
- `Instancepage.png` is **the Instances list**, not an instance detail page. **There is no screenshot of an instance detail page** (mods, worlds, console...). Rule 2 pages go somewhere I cannot copy; see section 5 and Q2.
- `ThemesLeather.png` shows the Settings > Themes page, but with the **Leather** theme active behind and in the nav (grey rail, no green bar). The modal's own frame, the Themes card grid and the accent row are what I take from it; the Leather look itself belongs to prompt 02. In the default theme the nav's selected row is green-tinted with a green left bar (V in `Settings.png`).
- Home, Addons and Skins show **Minecraft artwork** (panorama with Steve/Alex/mobs, mod icons, skin renders). None of it is copied (rule 5); see section 7.

## 1. Screen map

| Screenshot | What it shows | VortexMC page / bridge | Mark |
|---|---|---|---|
| `Home.png` | Rail, header "Home" + back/forward arrows, account chip (OFFLINE / Pablo), full-bleed background, 3D skin left with name tag, Changelog card (list icon, "Changelog", `v1.7.1` chip, date right, bold title, one line body), big green LAUNCH pill (subtitle "Modded 26.2 · 26.2") with a split dropdown showing the instance icon + chevron | `#/` pieces `hero`, `account`, `changelog`, `launch`, `banner`; `get_release_notes`, `list_instances`, `launch_instance`, `get_config` | V |
| `Changeinstancebutton.png` | Same Home, dropdown open above the split: rows (instance icon, name, MC version at right, check on the current), 2 instances | `list_instances`; picked instance = VortexMC's "main/last instance" setting (`get_config`/`set_config`) | V |
| `Instancepage.png` | Instances list view: title + subtitle, grid/list toggle, **Import** and green **New**, one row per instance (icon tile, name, "26.2 · Fabric 0.20.1 · ● Ready"), actions: green **Launch**, then 6 icon buttons (display, image, list, terminal, folder, trash); first row has a green border (current) | `#/instances`: `list_instances`, `launch_instance`, `open_instance_folder`, `delete_instance`; the 6 icons -> see section 5 for which pages they open | V (icons' meaning U: no tooltips visible) |
| `Createinstance.png` | "New instance" with back arrow: Name, "Use Crit Client" toggle (off), Loader segmented (Vanilla, Fabric, Forge, NeoForge, Horizon), Minecraft version select, "Show snapshots and old versions" checkbox, full-width green **Create instance** | `pages/instances/new.js` logic: `list_versions`, `list_loader_games`, `list_loader_versions`, `create_instance`; Horizon = VortexMC's own loader | V; "Use Crit Client" **off** (no backend, shown disabled because the screenshot shows it) |
| `Importinstance.png` | Import: title, "Bring instances over from other launchers already on this PC.", **Use custom folder** + **Rescan**, overline "PRISM LAUNCHER · 1 FOUND", row (icon, name, "26.3 · Vanilla", chevron) | `#/instances` import wizard: `list_import_sources`, `review_source_import`, `import_source`; modpack file import (`pick_modpack_file`, `review_modpack`, `install_modpack`) as a second block on the same page | V |
| `Addons.png` | Header title "Addons"; instance picker at top left (icon, name, "Fabric 26.2", chevron; open list shows the instances with a check), type select "Mods", source toggle **Modrinth / CurseForge**, search field + green **Search**, 3-column grid of cards (icon, name, "by author", 2-line text, downloads, **Install**, **With dependencies**) | `#/discover`: `search_content`, `list_content_categories`, `install_content`, `plan_content_install` (With dependencies = the dependency plan) | V |
| `Addons1.png` | Type select open: Mods, Resource Packs, Modpacks, Shaders, Data Packs (check on current) | `#/discover` tabs (mods, resource packs, modpacks, shaders, data packs) | V |
| `Servers.png` | "Servers" + text "Host Vanilla, Paper or Fabric servers right from the launcher. Click a server to open its console, performance and players.", green **New**, dashed empty card "No servers yet. Create one to get started." | `#/horizon` dedicated-server area (`list_servers` and Horizon server calls) | V; Crit's "Paper/Fabric servers" wording differs from VortexMC's; see Q5 |
| `SkinsCarousel.png` | Skins page: left card (3D preview "Default skin", name, "Classic arms" chip); right: provider toggle **LabyMod / Critical**, tab bar Skins / Capes, view toggle (shirt / grid), search "skin tags", sort "Most used", grid of 5-per-row skin cards (render, name, "uses · arms", green **Apply**, yellow star) | `#/skin`: `list_skins`..., apply = `set_skin`; library source: see section 6 | V; LabyMod/Critical sources U (see Q6) |
| `CapesCarousel.png` | Capes tab: "No cape" card (disabled green "No cape" = current), then cape cards with **Equip** | `#/skin` cape list (`list_capes`, `set_cape`) | V |
| `SkinImport.png` | "My skins" view (shirt toggle): search "Search my skins...", dashed **New skin** (+) card | `#/skin` custom skin import (file) | V |
| `Settings.png` | Settings modal over the page (x 247-1127, y 107-747 = **880 x 640**), left nav 216 px: gear + "Settings", General / Personalization / Themes / Credits (selected = green tint + green bar); close X top right. **General**: title + "Tune how the game runs.", cards: Main installation select (+ "This is the instance the sidebar Play button launches."), Maximum / Initial memory sliders (2048 MB / Auto), Custom Java path, Extra Java arguments, Game window (size) ... continues below the fold | `get_config` / `set_config`; `list_java`; Settings sections launcher + java | V (top part only; below the fold U) |
| `ThemesLeather.png` | Themes page scrolled: card "Theme" (icon, text "Pick how the whole launcher looks and is laid out. Switching runs a quick loading screen."), 2x3 grid: Default, Minecraft, Modrinth, FastClient, SKlauncher, Leather (each: preview thumbnail, name, URL; selected has a white ring + check), card "Accent colour": 7 round swatches (green, blue, purple, red, orange, pink, white) + rainbow custom, chip "White #E8E8EA" | `pages/settings/layout.js` (layout cards) + Appearance accent | V |

**Not seen (no screenshot):** Personalization page, Credits page, rest of General (Game window, and anything under it), Themes page top (above "Theme" card), the Accounts page (rail icon), Screenshots page (rail slot hidden in the default style in source), instance detail page, light theme, hover/focus states, loading/launching state of the Launch pill, error states. Sections 4 and 5 say what I will do for each.

## 2. Tokens

From the source (`:root` in `index.linux.html`, exact) unless marked (shot) = measured from a screenshot, to be corrected in QA.

| Token | Crit value | Maps to VortexMC |
|---|---|---|
| Page bg `--bg` | `#0b0c0e` | bg |
| Panel `--panel` / `-2` / `-3` | `#111318` / `#171a20` / `#1e222a` | surface / surface-2 / surface-hover |
| Border `--border` / soft | `#242831` / `#1b1e25` | border |
| Text / dim / faint | `#e8eaed` / `#8b929c` / `#5d646e` | text / text-dim / text-3 |
| Accent (green) | `#4ade80`, ink `#06180d`, hover `#6ee7a0`, light `#86efac`, soft `rgba(accent,.12)` | accent (+ derived) |
| Other presets | blue `#60a5fa`, purple `#a78bfa`, red `#f05252`, orange `#fb923c`, pink `#f472b6`, white `#e8e8ea` (light mode `#3a3b40`) | accent presets list in the layout's settings card |
| Danger / warn | `#f87171` / `#fbbf24` | danger / warn |
| Ease | `cubic-bezier(.22,.8,.24,1)`; width transition .34 s | motion tokens (scaled by `--motion-scale`) |
| Font | stack `"Segoe UI", -apple-system, "Inter", ...`; the shots render as **Inter** (V). Mono for code: `ui-monospace, "Cascadia Mono", Consolas` | VortexMC bundles Inter already; no new font |
| Icons | Lucide-style outline, 1.6-2 stroke (V; the source draws them inline) | VortexMC's Lucide set (`assets/icons.svg`); a few Crit glyphs (the crosshair brand mark, the "scroll" instance icon, the pixel instance icons) I draw originally |
| Rail | 80 px, `--panel`, 1 px `--border` right; item 46x46 (shot), radius 12, active = accent-soft fill + 3 px accent bar at the left edge (V); inner padding 18 px 12 px 0 (S) | `xm`-style rail built in the shared kit |
| Header | height **62 px** (S, matches shot), padding 0 28 px, 1 px `--border-soft` bottom; title 17-18 px / 650 (shot); arrows 40x40 round, `<` `>` 24 px; account chip right | header |
| Page content | `#content` padding 28 px, background `--bg-pattern` (260 px tile of faint Lucide glyphs, opacity .11) (V on Instances, Addons, Skins, Servers, Import, Create) | one CSS `background-image` token |
| Page title / sub | h1 22 px / 680, `.sub` `--dim`, margin-bottom 22 px; content column about 980 px wide, centred (V: 236-1217 px at 1373) | type tokens |
| Card | `--panel`, 1 px `--border`, radius **14**, padding 18 | radius-lg |
| Button | height ~40 (shot), radius 10, `--panel-2` + `--border`; primary `--accent`/ink, 600; hover `--accent-hover` + glow `0 6px 22px -8px accent .7` | |
| Launch pill | width `min(390px,100%)`, **height 72**, radius 14, accent glow shadow `0 10px 28px -14px`; main flex 3 + dropdown; hover lifts 2 px; launching = sheen sweep 1.2 s (S) | Launch bar |
| Segmented / toggle | pill group in `--panel`, selected = accent fill (V) | |
| Settings modal | **880 x 640** (shot), radius ~22 (shot), nav 216 px in `--panel-2`, content scrolls, X top right; backdrop blur + dark scrim (V) | dialog frame |
| Scrollbar | thumb hover `accent .55`, active accent (S) | |
| Focus | `2px solid accent`, offset 2 (S) | focus ring token |
| Motion | `rise` entry (translateY 10 px, fade), card hover lift -2 px, border to `accent .55` on hover (S) | |

Light theme: Crit has `data-mode="light"` and `oled` (S: `--bg` `#f2f4f7` seen in gradients). I will map to VortexMC's light and amoled themes through tokens; no screenshot, so approximate (see Q7).

## 3. Shell structure

Drawn by `js/layouts/critlayout/index.js` through the registry `shell` field (same seam as Prism and XMCL); VortexMC's account menu, palette, task pill and notifications are **moved** into it, not rebuilt. Falls back to `vortex` if it throws.

1. **Rail (80 px)**, top to bottom (V): brand crosshair mark (original glyph, rotates 90 deg on hover, S); Home; Instances (cube); Addons (puzzle); Skins (shirt); Servers (server); thin rule; **current instance** tile (instance icon in a green rounded ring, V) and the next instance's icon below it (a star in the shot); flexible space; rule; Accounts (user); Settings (gear, opens the **modal**, not a page). Source order differs from the screenshots (S has Imports and Screenshots hidden in default style); the screenshots win. Import has **no rail icon** (V: reached from Instances > Import); Screenshots has none either (hidden in S default).
2. **Header (62 px)**: page title, back/forward arrows (history), VortexMC's palette button, task pill, preset chip and notifications sit **left of the account chip** (they are VortexMC tools that Crit does not have; they go where free space exists, never as dead controls), account chip: "OFFLINE" overline + name, avatar tile; click opens VortexMC's account menu.
3. **Content**: pattern background for every page except Home; Home draws a full-bleed background under the header.
4. **Launch bar** (Home only): fixed bottom centre, 390 x 72. Also reused on the instance page (see 5).
5. **Settings modal**: opened by the rail's gear and by `#/settings?section=...` routes (the route redirects to the modal over the previous page, as Crit does). Four items from the shots; VortexMC's extra sections follow in the same nav (Q4).

Kit modules (all under `js/layouts/critlayout/`, exported so layouts 02-06 import them): `rail.js`, `header.js`, `accountchip.js`, `launchbar.js`, `instances.js` (list/grid + new + import), `instancepage.js`, `addons.js` (grid + pickers), `settingsmodal.js`, `skins.js`, `kit.js` (button, segmented, card, toggle, select, chip, pattern).

## 4. States

Seen (V): rail item rest / active (green tile + bar) / current-instance ring; header arrows enabled vs disabled (forward is dim); segmented (selected green), toggle off, checkbox empty, select with chevron, select open (list card, check on current, selected row has a faint fill), dropdown of instances over the Launch bar, primary / secondary / icon-only buttons, empty state (dashed card + icon + text), cards with hover-free rest border, the "current" instance row (green border), skin card with Apply + star, "No cape" current state (dim green, check), modal with scrim.

Not seen, taken from the source or VortexMC defaults, said so you can object: keyboard focus on every control (S 2 px accent ring), button hover/active (S), disabled buttons, input focus and error, launching state of the pill (S sheen), progress bar under Launch (S `#sidebar-progress`), toasts, dialogs other than the modal, light/oled modes, loading skeletons, scrolled Settings > General below "Game window", Personalization, Credits.

## 5. VortexMC pages without a screenshot, and where each goes (rule 2)

Golden test for step 2: every route in `UI_INVENTORY.md` section 1 and every settings control key stays reachable.

| VortexMC page / feature | Where it goes in the Crit frame |
|---|---|
| **Instance detail** `#/instance?id=&tab=` (overview, mods/content, worlds, screenshots, console, health, settings; Horizon tabs) | Opened by clicking an instance row/icon, **and** by the row's 6 icon buttons (V, meaning to be confirmed, Q2): display = Overview, image = Screenshots, list = Content/mods, terminal = Console, folder = open folder, trash = delete. Page frame: header title = instance name, back arrow to Instances; a Crit-style card header (icon tile, name, "26.2 · Fabric 0.20.1 · ● Ready", **Launch** button) and the tab strip as a segmented control like the Skins tabs (V pattern). Tabs: Overview, Content, Packs, Worlds, Screenshots, Servers, Console, **Health, Performance**, Settings, Modpack, and Horizon tabs only on Horizon instances. This is built from Crit's own components with no screenshot; a **UNVERIFIED** page I will flag in FIDELITY.md |
| `#/packs` (resource/shader packs) | Tab "Packs" of the instance page; page route stays and renders the same body |
| `#/horizon`, `#/horizon-project` | Servers rail item hosts the Horizon runtime and the dedicated-server list (Crit's Servers page, V); Horizon runtime = a segmented control on that page: Servers / Horizon runtime |
| `#/accounts` | Rail user icon (V, rail bottom). Page: Crit-style cards per profile (avatar, name, type chip, Set active / Sign out) + add buttons (Microsoft, Offline, Ely.by); this is not in a shot |
| `#/skin` | Skins rail item (V), described above; VortexMC extras (Ely.by skins, cape file, flat file, player model source/variant, track cursor) go in the Skins page's controls row |
| `#/security`, `#/trash`, `#/design` | Settings modal pages: Security, Trash (Storage), Theme Lab / Design gallery under Themes. Direct links open the modal on that page |
| Settings sections: Java, Downloads, Storage, Security, Updates, Motion | Extra pages in the **same modal's nav**, after Credits (Q4): General has Java/launcher fields; Personalization = Appearance, Home, Interface, Motion; Themes = layout cards + accent + saved themes/presets; Credits = About + licences + diagnostics. So: General (launcher, Java), Personalization (appearance controls, home, motion), Themes, Credits (about), then Downloads, Storage, Security, Updates as further items |
| Discover filters, Horizon projects, install dialogs | Addons page: the Discover filters panel opens as a card above the grid; Horizon projects use the Modpacks type when the instance is Horizon |
| Command palette, shortcuts, notifications bell, task pill, preset chip, downloads pill | Moved into the header (see 3) |
| First-run wizard, splash, toasts, lightbox, update prompt | Unchanged components, re-skinned through tokens only |
| Home pieces Crit has no slot for (stats, status, servers, instances, horizon, community, broken-folders notice) | Not placed over the artwork. They go into a **Home drawer**: the changelog card gets Crit's own tab strip (Changelog / Status / Servers / Horizon / Community), so nothing is hidden; the first tab is the screenshot's card |

## 6. Crit features VortexMC has no backend for (rule 3)

| Crit feature | Treatment |
|---|---|
| "Use Crit Client" toggle (Create instance) | **off**, tooltip "Not available in VortexMC" (the shot shows it) |
| Skins provider toggle **LabyMod / Critical** | **out**. VortexMC's skin library is its own; the toggle is dropped unless VortexMC has a matching provider (Q6) |
| Skin tags / sort "Most used" / uses counts / star favourite | **out** unless the skin source in VortexMC returns them (to check at build). Apply and a plain search stay |
| Crit's dedicated Paper/Fabric/Vanilla server hosting | Mapped to Horizon's dedicated server (Q5) |
| Accent "custom" rainbow picker | **ok**: VortexMC has the accent picker + hex |
| Layout "Minecraft", "Modrinth", "FastClient", "SKlauncher", "Leather" cards in Themes | Shown as the cards VortexMC's layout picker lists; only layouts that exist become selectable, others appear **after** their prompts land (never dead, never faked, Q8) |
| Leather-style loading screen on theme switch ("Switching runs a quick loading screen") | VortexMC's existing layout switch reload; no new screen |
| Imports from "Crit launcher_data" | not applicable |
| Crit-specific instance icon picker, drag-drop of icons (S) | **out** unless an instance icon field exists (U) |

## 7. Assets (rule 5)

- **Crit's own artwork is fine** (MIT, yours): the crosshair brand mark and the pixel-style instance icons (the "scroll" glyph, pixel star). I will redraw them as inline SVG rather than copy files, and list each in `docs/layouts/Crit/ASSETS.md`.
- **Not copied:** everything under `assets/mc` and `assets/panorama*`, `dark_Bg.png`, `leatherclientbg.png`, `light_bg.png` (Mojang artwork or third-party), and every other launcher's logo and wordmark. The Home background therefore cannot match the shot; I propose VortexMC's own background (Settings > Home background image) plus a soft vignette, and a CSS-drawn blocky gradient if none is set (Q1).
- Mod, skin and cape images in the screenshots come from Modrinth/CurseForge/Mojang at runtime; the app fetches them like it does now, nothing is stored.
- `THIRD_PARTY_LICENSES` gets Crit's MIT notice (file, not repo-wide change otherwise).

## 8. Code plan (step 2, nothing changed yet)

- `vortexmc/ui/js/layouts/critlayout/` (`entry.js`, `index.js`, and the kit modules from section 3), `vortexmc/ui/css/layouts/critlayout.css` + `critlayout/*.css`, all under `html[data-layout="critlayout"]`, tokens only (a test enforces).
- Same shared edits as Prism/XMCL, nothing else: entry in `js/layouts/registry.js`, id in `core/config.py` `LAYOUTS` and in the `js/preboot.js` regex, link in `index.dev.html`, `layouts.critlayout_hint` and the layout's strings in `en.json`, `tools/build_ui.py` rebuild. A saved key `ui.critlayout` only if I need saved state (Q9).
- Home: replaces the Home page module through `shell`, as XMCL does, built from VortexMC's pieces (`hero`, `account`, `changelog`, `launch`).
- Tests: `tests/test_critlayout.py` (+ `_pages.py`), plus updates to `test_layouts.py`, `test_layout_fallback.py`, the token-only check; golden test for routes and settings keys; `tests/perf_budget.py` and full suite before every commit.
- QA: `tools/critlayout_qa.py` modelled on `xmcllayout_qa.py`, side by side into `ui_qa_out/critlayout/`, then `docs/layouts/Crit/FIDELITY.md` (reference | built as | same | different), including light/lite and 900/1100/1400 widths.
- Order: shell + Home -> Instances list + Create -> Import -> Addons -> Skins/Capes -> Servers -> Settings modal (General, Personalization, Themes, Credits, then extra sections) -> Accounts -> instance page and its tabs (flagged unverified) -> QA + tests. One commit each, `dist/` rebuilt each time. No `Co-Authored-By` trailer.

## 9. Questions

1. **Home background.** The shot's panorama is Minecraft artwork I may not copy. OK to use VortexMC's own background (image setting, else a CSS blocky-gradient scene), accepting it will not match the shot's picture?
2. **Instance detail page.** No screenshot exists. Confirm: (a) the 6 icons on an instance row mean Overview / Screenshots / Content / Console / Open folder / Delete (tooltips are not visible); (b) I may design the detail page from Crit's own components (card header + segmented tab strip) and mark it unverified. If you can capture a real Crit instance page, send it and I will match it instead.
3. **Rail width.** The shots are the 80 px collapsed rail. Build only that (V), or also the 228 px labelled rail (S, no shot) behind the existing `nav_compact` setting?
4. **Settings modal list.** Four pages from the shots, then Downloads, Storage, Security, Updates as extra nav items (my reading of your note). Or fold Downloads and Storage into General, Security and Updates into Credits?
5. **Servers.** Crit's page describes Vanilla/Paper/Fabric servers; VortexMC's is Horizon dedicated servers. Keep Crit's layout and swap the text for VortexMC's own wording ("Host a Horizon server...")?
6. **Skins sources** (LabyMod / Critical toggle, tags, sort, favourites). Drop them entirely, or does VortexMC have a skin library source I should check at build?
7. **Light/amoled modes.** No screenshots. Map Crit's `data-mode` via VortexMC's light and amoled themes, accepting approximate colours?
8. **Themes cards.** Show only layouts that exist at the time (Default now, others as each prompt merges), or all six Crit cards with the missing ones disabled and "Not available in VortexMC"? I propose the former.
9. **Saved state.** Current-instance pin and the Home tab need 1-2 small fields. OK to add `ui.critlayout` (like `ui.prismlayout`), or keep them in browser storage?
10. **Header tools.** Palette, task pill, preset chip and notifications have no Crit slot. OK to put them left of the account chip as small icon buttons?
11. **Name in the picker.** Layout is named "Crit layout" and the shell shows no "Crit Launcher" wordmark (the shot's header has only the crosshair mark). Credit goes in Settings > Credits and `ASSETS.md`. OK?

## 9b. Revision 2 questions
12. **Skins in the VortexMC layout.** Where should the global skins page open in the original VortexMC layout: a new sidebar tab "Skins" (reorderable/hideable like the other tabs), or kept under Accounts (`#/skin`) with only the other layouts getting their own entry?
13. **Instance icons.** Crit's built-in icon set (box, shirt, scroll, flame, hammer, circle, triangle, star, ...) plus user-uploaded images. Port both (custom icons are stored in the data folder), or only the built-in set? Where should the chosen icon be saved (a new `icon` field on the instance's JSON)?
14. **Rename.** Rename the instance folder too, or only the display name? (Crit renames the folder; renaming a folder can break saves and shortcuts, so I need your call.)
15. **Library network access.** LabyMod and Critical catalogs fetch from the internet (the same hosts Crit uses; allow-listed in Crit's `laby.py`/`catalog.py`). OK to port those hosts as they are, with VortexMC's existing HTTP client and caching?

## 9c. Answers to Q12-Q15 and one new question
- **Q12:** Skins page stays reachable under Accounts in the VortexMC layout (`#/skin`); same shared module everywhere; Crit gets its Skins rail item.
- **Q13:** built-in icon set **plus** custom uploads (data folder), saved as a new `icon` field on the instance. You also want an extra pack of Minecraft-style icons (enchanting table, crafting table, blocks).
- **Q14:** rename changes the **display name only**; folder, saves and links untouched.
- **Q15:** same catalog hosts as Crit, VortexMC's HTTP client, cache and a host allow-list.
- **Q16 (open, I will not guess):** the block icons you describe (enchanting table, crafting table, grass, ...) are Mojang's textures, and drawing them from the game's art is the same copyright problem as before. Options: (a) I draw **original pixel-art block icons** in the same spirit (a table with a book, a workbench grid, grass/dirt/stone/ore cubes, chest, furnace, TNT-like crate...), 16x16 SVG, listed in `ASSETS.md`; (b) you give me an icon pack you have the rights to (put it in `docs/layouts/Crit/Reference/icons/` and name its licence) and I port it; (c) use a permissively licensed open pack (I would name candidates and their licence for your OK before adding anything).

- **Q16 answer:** draw them or look them up. Decision: I draw original 16x16 pixel SVG block icons; if I use a pack found online it must be a permissive licence (CC0, MIT, CC-BY) that is not Mojang's art or a copy of it, and I name it and its licence in `ASSETS.md` (and in `THIRD_PARTY_LICENSES` if it needs a notice). Mojang's own textures are not used for icons.

## 10. What I did not do or could not check

- No code, builds or tests ran. Only file changed: this document.
- I saw 13 stills: no hover, focus, launching state, light or oled mode, no scrolled General page, no Personalization or Credits page.
- Token hex values are exact from the source; sizes read from the shots (rail item, button heights, title size, modal radius) are measured by eye and will be corrected in side-by-side QA.
- The graph (`graphify-out/`) does not exist in this checkout, so I used grep and direct reads.
