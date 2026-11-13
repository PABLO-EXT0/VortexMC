# Crit layout: fidelity against the reference screenshots

Compared with `tools/critlayout_qa.py` (side by side at each screenshot's own size into `ui_qa_out/critlayout/`, which is not committed). Status per screen: **same** = matches by eye and by measured sizes, **different** = known gap, **not built** = not done.

| Reference | Built as | Same | Different |
|---|---|---|---|
| `Home.png` | Home (`#/`): artwork background, player on the left, Changelog card alone (tip at the bottom), Launch bar | rail 80 px, header 62 px, bar 390 x 72, LAUNCH 30 px / 900, sub-line, instance picture and caret, pattern off on Home | VortexMC's own changelog text; the other Home pieces (stats, servers, status, Horizon, health badge, quick row) are not drawn on this layout, at the player's request; no skin figure in the QA mock (3D scene needs the real player); artwork darkening is approximate |
| `Changeinstancebutton.png` | VortexMC's Launch menu (instances, profile, quick play) | list of instances with the current one checked | rows show VortexMC's own labels, plus launch profile and quick-play groups |
| `Instancepage.png` | Instances, list view | row height 72, 10 px gaps, tile 42, icon buttons 32, Launch button; current row has the accent border | "Add to desktop" is not built (decision), so the row has five icon buttons, not six |
| `GridView.png` / `GridView2.png` | Instances, grid view and menu | card 58 px tile, 19 px name, status dot, check badge, Play / Mods / Screenshots / ⋮, dashed create card | menu adds VortexMC's items (Health, Instance settings, Worlds and servers, Resource packs and shaders, Mods and modpack, Appearance); "Add to desktop" omitted |
| `Createinstance.png` | VortexMC's New instance form drawn into Crit's card | back arrow, Name, "Use Crit Client" row (off, unavailable), version, full-width create button | VortexMC's type cards (Minecraft, Fast, Horizon) and loader row replace Crit's single loader row; Memory slider kept; "Show snapshots and old versions" is VortexMC's Releases / Snapshots / Old control |
| `Importinstance.png` | Import view | title, overline "LAUNCHER · n found", rows, Use custom folder, Rescan | rows use a cube tile instead of VortexMC's skyline; a "From a file" block holds modpack and zip import |
| `Console.png` | Console modal | 1240-wide frame, tile, title, "Not running", Clear, Copy, dark log box | VortexMC's search, level filter, follow and export stay under the log |
| `ScreenshotButton.png` | Screenshots modal | frame, title, close | VortexMC's own gallery (search, filters, sort) inside; its empty text differs |
| `ViewAddonbutton.png` | View addons modal | tile, version line, Mods / Resource packs / Shaders, Filter, count, rows with open-link and change-version buttons | VortexMC has no description line per mod |
| `ViewAddonChangeVersion.png` | Version view | back button, "installed", compatible note with "Show compatible only", chips, Switch, outlined current row | builds are capped at the newest 150 as in Crit |
| `Addons.png`, `Addons1.png` | Addons (VortexMC's Discover) | page title, instance picker top left, kind switch top right, search, three-column cards | the kind switch is a segmented control of five kinds, not a dropdown; the source toggle and the other filters are behind the Filters button; the Install action is VortexMC's (it installs with dependencies, so there is no separate "With dependencies" button); search has no Search button (it searches as you type) |
| `Settings.png`, `ThemesLeather.png` | Settings modal, 880 x 640 | frame size, radius, close, section nav | VortexMC's own eleven sections and controls fill the modal, not Crit's four pages; the Themes cards are VortexMC's Appearance page |
| `AddAccout.png`, `AddAccount2.png` | Accounts modal (VortexMC's Accounts page in the frame) | modal frame and title | Crit's two-step Add account picker (Ely.by, Microsoft, Offline) is VortexMC's own add-account flow, not redrawn |
| `Servers.png` | Servers (VortexMC's Horizon page) | title and rail item | VortexMC's Horizon content, not Crit's dashed empty card |
| `SkinsCarousel.png`, `CapesCarousel.png`, `SkinImport.png` | **not built**: the rail's Skins opens VortexMC's skin page for the active profile (offline needs no sign-in) | | the LabyMod / Critical library, capes carousel and "My skins" view, and the new bridge methods for them (plan step 5) |

Other deliberate differences: `text-3` is `#848b95` (Crit's faint grey `#5d646e` fails VortexMC's contrast guard); the brand mark follows the accent instead of Crit's separate brand green; the page pattern is a CSS mask so it takes the theme colour.
Not verified: hover and focus states against Crit, the real 3D player on Home, other operating systems.
