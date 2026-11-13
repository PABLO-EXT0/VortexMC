# Leather layout: plan (step 1, no code)

Status: **approved; built.** Answers: Q2 use Crit's own `leatherclientbg.png` as it is and list it in `credits.md`; Q3 Horizon as a tab on Servers, with its mods and the prepare/rebuild controls; Q1 and Q5 fine; the rest left to me (defaults in section 10, except Q7: text-3 uses Crit's `#848b95` because `#62636b` fails the contrast guard; Q8: both ids share critlayout's CSS through `:is()`). Rules: `docs/layouts/Crit/PROMPTS/SHARED.md`, `UI_REDESIGN_RULES.md`, `LAYOUT_GUIDE.md`. Base: `critlayout` (merged; its decisions in SHARED.md "Decisions already made" apply unchanged).
Marks: **V** seen in a screenshot, **S** from Crit's source (`index.linux.html`, `:root[data-style="leather"]`), **U** unverified (pixels).
Note: the folder is `docs/layouts/Leather/` (capital L, where you put the shots), not `leather/` as the prompt says. `docs/` is gitignored; add with `git add -f`.

## 1. Gate

7 shots in `docs/layouts/Leather/Reference/`, all viewed: `Home`, `Home1` (Launch menu open), `Instances` (list view), `Addons`, `InstanesViewAddons` (View addons modal), `AddAccount1` (Accounts modal), `AddAccount2` (Add account chooser). Window 1514 x 900 (the Accounts shots 1507 x 900). All dark, white accent.
Not shown, so everything for them is **U** and is "Crit's layout plus the Leather tokens": Instances grid view, Servers, Skins, Settings (only the Themes card in `Crit/Reference/ThemesLeather.png`), Create, Import, Console, Screenshots, light theme.

## 2. Screen map

| Shot | VortexMC page | Bridge | Mark |
|---|---|---|---|
| Home, Home1 | `#/` (critlayout `home.js`, re-dressed) | `list_instances`, launch/`launch_instance` as in Crit | V |
| Instances | `#/instances` (critlayout `instances.js`, list view) | as Crit | V |
| Addons | `#/discover` (critlayout `addons.js`) | as Crit | V |
| InstanesViewAddons | modal from the row's list icon (`addons_modal.js`) | as Crit | V |
| AddAccount1/2 | `#/accounts` modal (`accounts.js`) over Home | as Crit | V |
| Grid view, New, Import, Servers, Skins, Settings, Console, Screenshots, Rename, Change icon | critlayout pages | as Crit | U (only the Leather frame around them changes) |

No new bridge methods.

## 3. What Leather is (read off the shots and the source)

- **Frame (V, S).** A 48 px top bar across the whole window (dark `#0c0d10`, 1 px rule below) holding: brand mark + `CRIT LAUNCHER`-style wordmark on the left (15 px, weight 800, letter-spacing .09em), a pill tag "Leather Client" beside it, and the account chip on the right (36 px high, `#131418`, 1 px `#2a2b30`, radius 8, face, bold name, chevron). Under it a **208 px labelled rail** (`#0c0d10`, 1 px right rule) with Play, Instances, Addons, Servers, Skins from the top and Settings pinned at the bottom. Items 46 px high, pitch 54 px (V), 14 px side padding, icon 24 + label 15 px / 600, radius 10, active = `#1d1e22` with white text, hover `--panel-2`, no accent bar. Nothing else in the rail (S hides Screenshots, Import, Accounts and the account separator, stats, collapse button, page title and history arrows).
- **Home (V, S).** The artwork fills the whole area right of the rail and under the bar, no pattern, no card, no player, no Changelog (S hides `.home-grid`). Bottom right, 40 px from both edges: instance name (17 px, 800, white, text-shadow) and `version • loader` (13 px, 62% white), then the **Launch split**: 242 x 57, radius 8, accent fill (white preset `#e8e8ea`, dark text), "LAUNCH" 20 px / 800 / .08em, a 57 px caret cell behind a 1 px `rgba(0,0,0,.2)` rule. Caret points down closed, up open (V Home1). The menu opens **upward**, right-aligned to the button, dark panel, one row per instance: icon, name, version on the right, check on the current one, hover row lighter (V Home1).
- **Pages (V).** Content area `#0b0c0f`, padding 24 x 28, column 980 px, centred (V: x 371 to 1351). Title 22 px / 700 white, grey subtitle, view toggle + white "+ New" on the right. List rows: panel `#111216`-ish, 1 px border, radius ~10, current row has the lighter border (V). Row actions: white Launch / "Install & play", then 5 square icon buttons (desktop, screenshots, view addons, console, folder... and Delete).
- **Addons (V).** Same page as Crit's, with the picker card top left (instance icon, name, loader + version, chevron), "Mods" select and the Modrinth / CurseForge segment on the right, full-width search + white Search button, 3-column cards with a white Install and a dark "With dependencies" (S: `.aq-btn.alt` is `#17181c` / `#2a2b30`, radius 8).
- **Modals (V).** The Accounts modal and the chooser are Crit's, over a **dimmed and blurred Home** (the wallpaper shows through; the blur is strong, see Q6).
- **Tokens (S).** `--bg #0b0c0f`, `--panel #111216`, `--panel-2 #17181c`, `--panel-3 #1e1f24`, `--border #26272c`, `--border-soft #1a1b1f`, `--text #f3f3f5`, `--dim #9a9ba3`, `--faint #62636b`, `--lc-chrome #0c0d10`, `--lc-bar 48`, `--sidebar-w 208`, button radius 8, nav radius 10, font Inter (bundled, same as Crit). Picking Leather in Crit forces the White accent when the accent was green (S `applyStyle`); the shots are White.

## 4. Diff against `critlayout` (Step 2 changes only this)

| Part | critlayout | leatherlayout |
|---|---|---|
| Rail | 80 px icons only, brand on top, instances list, Accounts + Settings at bottom, accent bar on active | 208 px labelled; Play/Instances/Addons/Servers/Skins + Settings at bottom; no brand, no instance tiles, no Accounts item, no accent bar; active `#1d1e22` |
| Header | 62 px inside the content column: page title, back/forward arrows, tools, chip | 48 px full width above the rail: brand + wordmark + tag left; tools + chip right; **no page title, no arrows** |
| Account chip | face, small type label + name | face, bold name, chevron; 36 px, boxed |
| Home | pattern off, artwork + player + Changelog card, 390 x 72 bar centred at bottom | artwork only, no player, no card; meta + 242 x 57 split bottom right |
| Launch caret | rotated icon, picker face | plain chevron, down/up; menu opens up, right-aligned |
| Page bg | faint glyph pattern | flat `#0b0c0f`, no pattern |
| Content | padding 28, column 980, left | padding 24 x 28, column 980, centred (V) |
| Buttons | radius 10 | radius 8 |
| Colours | Crit default tokens, green accent | Leather tokens above, white accent preset |
| Window controls | VortexMC's | S: outlined icon glyphs, 36 px, Close goes `#e81123` (the shots show none; U) |

Everything else (instances page and modals, addons grid, Settings, skins, accounts, servers, rename, icons) is reused from `critlayout` untouched, as you said.

## 5. VortexMC features and where they go (rule 2)

Leather's rail has exactly six slots, so VortexMC items without one move into existing places:
- **Home pieces** (Changelog, status, stats, servers, Horizon, community, instances list): Leather's Home draws none of them. Proposal: Changelog opens from a small "What's new" link under the version meta? Not in the shot, so no. See Q4.
- **Horizon:** Crit has its own rail item; Leather has no slot. Proposal: a Horizon tab on the Servers page (rule 2 allows "under Servers"). Q3.
- **Accounts:** reachable from the chip menu and its Accounts entry (V: chip opens the same menu; the modal over Home is the shot).
- **Rail instance tiles (critlayout):** not in Leather. The current instance is picked from the Launch caret menu (V) and on Instances.
- **Palette, notifications, task pill, preset chip:** stay as header tools, to the left of the chip (U for their placement; the shots show none).
- **Security, Updates, Trash, Design, Theme lab:** inside Settings as in Crit (settings_groups).
- Golden test: every route in `UI_INVENTORY.md` section 1 and every settings control key reachable (reuse critlayout's test with the new id).

## 6. Crit features VortexMC lacks (rule 3)

Same as Crit (Add to desktop not built). The Themes card for Leather: Crit's Settings > Themes lists Leather as a style; VortexMC picks a layout in Settings > Layout instead, so no card is built.

## 7. Assets (rule 5)

- **The sky.** Crit's `assets/leatherclientbg.png` and the Home shot are a Minecraft shader render with Mojang scenery; Leather Client's own artwork is theirs. **Not copied.** Proposal: an original sky drawn in code (gradient + soft cloud blobs, no raster), or any picture you give me that you own. Q2.
- Icons: VortexMC's own Lucide set (play, layers, sliders, users, shirt, settings: same names Crit uses). Wordmark text is plain text, the tag is plain text "Leather Client" used only as a style label.
- `docs/layouts/Leather/ASSETS.md` with "VortexMC is not affiliated with Leather Client", like Prism; Crit's MIT notice stays in `THIRD_PARTY_LICENSES`.

## 8. Code plan

- `vortexmc/ui/js/layouts/leatherlayout/`: `entry.js` (id `leatherlayout`, name "Leather layout", icon, `look` with the tokens and White accent, `home` with only the launch region), `index.js` (shell: mounts a new `bar.js` + `rail.js`, then calls critlayout's page swaps), `bar.js`, `rail.js`, `home.js` (artwork + meta + split, wraps critlayout's `dress` idea). It **imports** `../critlayout/{kit,instances,addons,addons_modal,accounts,servers,skins,settings_groups,modalroutes,modals,create,import}.js`; nothing duplicated. If critlayout's `index.js` has page swaps that are not exported, I export them (small change there) rather than copy.
- `vortexmc/ui/css/layouts/leatherlayout.css`: every rule scoped to `html[data-layout="leatherlayout"]`, tokens only (`--lc-*` for Leather's own measures like critlayout's `--cr-*`). Where critlayout's rules apply to shared pieces (instances rows, addons cards, modals), leather sets `data-layout` to its own id, so I extend the selectors to `:is([data-layout="critlayout"], [data-layout="leatherlayout"])` in `critlayout.css` for the shared parts and put only the diff in the new file. (Alternative, less risky: Leather sets both attributes. Q8.)
- Register: `registry.js`, `core/config.py` `LAYOUTS`, `preboot.js` regex, `en.json` hint + key usage check, `tools/build_ui.py`.
- Tests: `tests/test_leatherlayout.py` (entry vs config/preboot, golden route test, shell fallback), updates to layout/registry tests; QA tool `tools/leatherlayout_qa.py` modelled on `critlayout_qa.py` writing to `ui_qa_out/leatherlayout/` with side-by-sides for the 7 shots at 1514 x 900 plus 900/1100/1400, dark/light/Lite; `docs/layouts/Leather/FIDELITY.md`.
- Commits, in order: shell (bar + rail), Home (+ Launch menu), Instances, Addons + modal, Accounts, registration + tests, QA + FIDELITY. `graphify update .` after.

## 9. States seen / not seen

Seen: rail active (Play, Instances, Addons), Launch idle and menu open, instances list with a current row, Install & play vs Launch, addons grid, modals over Home.
Not seen: hover, focus, pressed, launching/progress/stop, error states on the Launch split (reuse VortexMC's launch control; its states take the Leather look **U**), empty instance list, grid view, light theme, narrow widths, window controls.

## 10. Questions

1. **Name.** "Leather layout" with the visible tag "Leather Client" as a style label and the non-affiliation note in ASSETS.md (like Prism)? Or drop the tag text from the bar?
2. **Sky.** Draw an original sky in code, or will you give me an image you own? (I will not ship Crit's `leatherclientbg.png` or the shot.) 
3. **Horizon** has no rail slot: a tab on Servers, or an extra rail item under Skins (breaks the six-item look)?
4. **Home pieces** (Changelog, status, stats, servers, community): Leather's Home shows none. Put Changelog on its own place (an item in Settings > About / Updates, plus the card in the Launch caret menu?) or accept it only in Settings?
5. **Wordmark.** The shots say "CRIT LAUNCHER". Under VortexMC: "VORTEXMC" with VortexMC's mark? (Crit's crosshair mark is MIT and allowed, but this is VortexMC.)
6. **Modal backdrop.** The shots blur the wallpaper heavily (looks posterised, probably a low-res blur). Use the standard VortexMC scrim + a ~20 px backdrop blur, not a copy of the artefact. OK?
7. **Themes.** Leather is dark by source (`color-scheme: dark`); for light theme and Lite I follow VortexMC's tokens with the same layout (marked U). Or lock the layout to dark?
8. **Shared CSS.** Extend critlayout's selectors to cover both ids (touches `critlayout.css`), or set both `data-layout` values for Leather (no change to critlayout CSS, but `data-layout` checks elsewhere would see one id only)?
9. **Window controls.** VortexMC has its own; style them like Leather's outlined glyphs (S) or leave as they are?
