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

## Unverified items
See SPEC.md 7. Nothing in that list has been verified since.
