# Leather layout: fidelity (reference | built as | same | different)

Side-by-sides: `python tools/leatherlayout_qa.py` writes `ui_qa_out/leatherlayout/<screen>-vs-reference.png` (reference left, built right, at the shot's own size) plus 900/1100/1400, light and Lite sweeps. The mock backend supplies different instances, so names and rows differ in every shot; only the frame is compared.

| Reference | Same | Different |
|---|---|---|
| Home.png | 48 px bar, 208 px rail (items 46 px, pitch 54 px, active pill), the picture, instance name and `version • loader` bottom right, Launch split 242 x 57 at 40 px from the edges (tested) | "VORTEXMC" and VortexMC's mark instead of "CRIT LAUNCHER" (your decision); VortexMC's header tools (search, look, bell, downloads) sit beside the chip; the chip shows the mock's account; the update notice floats over the picture when there is one |
| Home1.png | Menu opens above the button, caret turns up, right-aligned (tested) | The menu is VortexMC's own: instances with name and version, then launch profile and "start straight into" worlds/servers (features Crit lacks); no per-row icon tile, check on the current one |
| Instances.png | Title, subtitle, view switch, list rows, current row outlined, row actions | Extra Import button (VortexMC; Crit has it inside New); no "Add to desktop" icon (not built anywhere); mock rows |
| Addons.png | Same page as Crit's Addons (critlayout) | Inherited from critlayout: source switch and kind tabs are VortexMC's, no "With dependencies" button (no bridge method); mock results have no icons |
| InstanesViewAddons.png | Modal: icon tile, title, version line, Mods/Resource packs/Shaders, Filter, list | Mock mods; icon tiles of mods are pictures only when the mod has one |
| AddAccount1.png, AddAccount2.png | Accounts list modal and the chooser (Ely.by, Microsoft, Offline) | The backdrop is VortexMC's standard scrim over the picture, not the strongly posterised blur of the shot |
| (none) Servers, Horizon tab, Skins, Settings, New, Import, grid | Crit's pages inside the Leather frame | **Unverified (pixels)**: no Leather shots exist; Horizon is a tab on Servers (your decision) with the full Horizon page and a mods card |

## Not verified
Hover, focus and pressed states; light theme and Lite (screens inspected only for breakage); Linux/WebKit rendering and Windows/macOS; the real launch progress, Stop and crash states on the Launch split (VortexMC's own control is used, restyled); window controls (VortexMC's own, not restyled).
