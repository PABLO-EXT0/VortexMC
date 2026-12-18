# Fix list u5a (instance detail page), audit of worktree /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u5a at HEAD bcbe3200

Coordinates: "rel" = inside the page root (InstancePage origin = abs x 86, abs y 139). Mockup measures are abs 1920x1080 and approximate (about +/-4 px, larger for icons). Inside ContentPanel and ModInformationPanel the origin is abs (86, 331), so rel = abs - (86, 331). Inside a list row, rel = abs - (125, row top).

## A. Compile errors (Slint)

1. crates/vx-ui-slint/ui/pages/instance/action_button.slint:41: `changed has-focus => { root.focused = self.has-focus; }` on a TouchArea. TouchArea has no has-focus and no has-focus changed callback (Slint 1.19). Fix: replace the `area := TouchArea` focus tracking with a FocusScope that wraps the button: `fs := FocusScope { key-pressed(e) => { if (e.text == " " || e.text == "\n") { root.clicked(); return accept; } reject } }` and set `focused` from `fs.has-focus` (make `focused` an out property bound to `fs.has-focus`, or a plain `property<bool> focused: fs.has-focus;`). Keep the TouchArea for mouse. Add `accessible-role` on the FocusScope if needed.
2. crates/vx-ui-slint/ui/pages/instance/item_toggle.slint:52-53: `area.has-focus` on a TouchArea (two uses, border-color and border-width). Fix: same FocusScope pattern as item 1, bind border to `fs.has-focus`.
3. crates/vx-ui-slint/ui/pages/instance/content.slint:58: `runtime-area.has-focus` (TouchArea). Fix: wrap the Runtime dropdown in a FocusScope and use its has-focus; keep runtime-area for the click.
4. content.slint:63: `build-area.has-focus`. Same fix as item 3.
5. content.slint:68: `profile-area.has-focus`. Same fix as item 3.
6. content.slint:70: the profile dropdown calls `root.select-profile("__open-menu")`, a magic string passed through a data callback. Not a compile error, but it is a hack; add a proper `callback open-profile-menu();` to ContentPanel and InstancePage (instance.slint:60 area) and call it instead. Low.

## B. Compile errors (Rust)

7. crates/vx-ui-instance/src/model.rs:126-127: `str_at(row, "path").if_empty_else(|| str_at(row, "file"))`. The trait at model.rs:140 takes `other: String`, not a closure: E0308. Fix both lines to `.if_empty_else(str_at(row, "file"))` and `.if_empty_else(str_at(row, "title"))`... precisely: line 126 `file: str_at(row, "path").if_empty_else(str_at(row, "file")),` and line 127 `name: str_at(row, "title").if_empty_else(str_at(row, "name")),`.
8. crates/vx-ui-instance/src/lib.rs:32-33: `let bridge = self.bridge.clone(); bridge.spawn("get_instance", ..., move |instance| { ... &bridge ... })`. The receiver `&bridge` is borrowed for the spawn call while the `move` closure moves `bridge`: E0505. Fix: before the spawn, add `let reader = bridge.clone();` and inside the closure use `&reader` (lines 40, 42, 44, 48) instead of `&bridge`. Keep `bridge.spawn(...)` as the receiver.
9. crates/vx-ui-core/src/lib.rs:66-74 (NOT an owned file for u5a, foundation owner must apply): `upgrade_in_event_loop<T>(weak, f: impl FnOnce(T) + 'static)` moves `f` into `slint::invoke_from_event_loop(move || ...)`, which requires `Send + 'static`: E0277. Fix: change the bound to `f: impl FnOnce(T) + Send + 'static`. Every instance-crate caller already passes a Send closure (done is Send, result is Send). Without this the crate chain does not compile, so report it to the foundation run; do not fix it in the page's files.
10. crates/vx-ui-instance/src/lib.rs:10: `use std::sync::Arc;` is unused (warning; fails if CI uses -D warnings). Fix: delete the line.
11. Cargo.toml (workspace root) line 3: `members = ["crates/*", "crates/vx-ui-instance"]`. The glob already matches the new crate, so the explicit entry is redundant and may trigger a duplicate-member warning. Fix: keep the single line, or drop the explicit entry. Low.

## C. Missing features and states (brief and mockups)

12. crates/vx-ui-slint/ui/pages/instance.slint:13 declares `in property<string> cover` and nothing reads it. The header (instance.slint:83-85) draws a "✦" glyph in a dark square where the mockup (26, 27, 54) shows the instance cover picture at abs (175,170) 56x56 (rel x 89, y 31). Fix: change to `in property<image> cover;`, render `Image { x: 89px; y: 31px; width: 56px; height: 56px; source: root.cover; }` (keep the glyph only when the image is empty), and have the Rust side load it on the UI thread with `slint::Image::load_from_path` (empty path gives the fallback). Same for the mod icon (item 25).
13. instance.slint:92-97 and 96: the tab labels are not in the mockup position (see layout item 27). Not a feature gap.
14. Shaders tab (mockup 29) shows the Runtime, Base build, Build profile, Check base, Prepare game and Build mods row. content.slint:54-56, 58, 63, 68, 72-74 hide these for everything but mods (`root.is-horizon && root.selected-content == "mods"`). Fix: make the row visible for `root.selected-content == "shaders"` as well (check 28 Resource-packs first; the mockup for 28 was not inspected by scout). Use `root.is-horizon && root.selected-content != "resource-packs"` if 28 hides it.
15. content.slint:100: shaders rows use a radio-style "● Active / ○ Select" control. Mockup 29 shows the same on/off toggle as Mods. Fix: remove the `if root.selected-content == "shaders"` branch and use InstanceItemToggle for all three tabs (the set_active_shader intent is then unused; keep it or drop it, and note in NIGHT-REPORT).
16. instance.slint:44-47 and content.slint:21: item icons are not loaded. `item-icons` is declared and never used; ContentItem.icon is never converted to an image. Mockup 27-29 and 54 show real item icons; the code shows "◆ ✧ ▧" glyphs (content.slint:96). Fix: convert icon strings to images in the view model (or the done callback) and bind `item-thumbnails`; keep the glyph only as the fallback when empty.
17. instance.slint:121 and mod_information.slint:76: the mod-information panel uses the "✦" glyph (mockup 54 shows the mod's thumbnail). Fix as item 16.
18. crates/vx-ui-instance/src/lib.rs:70-119: InstanceIntent covers 11 of the callbacks. No variant for: export-content, add-content, check-base, prepare-game, build-mods (and its "Building…" state), open-folder (instance and mod), choose-runtime, choose-build, select-profile (menu), retry-load, back, launch confirmation is wired (Launch). Method names must be checked against docs/rust-rewrite/ledger/api.json (the methods used so far all exist there: get_instance, list_mods, packs_view, horizon_native_view, check_health, set_mod_enabled, horizon_native_toggle, set_pack_enabled, set_active_shader, horizon_native_set_profile, horizon_check_updates, check_mod_updates, horizon_update_mods, update_mods, remove_mod, horizon_native_remove, horizon_reveal_mod, launch_instance). Fix: add one InstanceIntent variant + call() arm per missing action, with the ledger method name confirmed, and list any without a ledger method in NIGHT-REPORT.md as "method missing".
19. crates/vx-ui-instance/src/screenshot.rs:21 `load_fixture` returns only the model. It cannot express the UI state the named states need: "27-mods" (Mods tab), "28-resource-packs", "29-shaders" (content-tab "shaders"), "30-build-profile" (profile menu open), "54-mod-information" (detail-mode mod-information). Currently all of them render the same Mods view. Fix: return a small struct `Fixture { model, selected_tab, content_tab, detail_mode, profile_menu_open }` from `load_fixture` (or a sibling fn) and set those fields per state; the UI side applies them.
20. instance.slint:9-71 declares the callbacks but nothing instantiates InstancePage: app.slint and the shell do not import pages/instance.slint, and vx-ui-slint/Cargo.toml has no dependency on vx-ui-instance (grep finds no use). This is an integration gap, not a page fix. app.slint is off-limits for u5a. Report as "needs integration" in NIGHT-REPORT.md, and add the vx-ui-instance dependency only when the integration run asks for it.
21. Health panel (overview.slint:112): no warning icon. Mockup 26 shows a warning triangle at abs (130..155, 646..668), i.e. rel to the health panel x 44, y 124, about 26x22, in Tokens.accent (orange). The title text must move to x 91 (abs 177) to follow it. Fix: add a triangle (Path or "⚠" glyph in Tokens.accent, font 22px) and move the title text to x 91.
22. Focus rings: instance.slint:92-97 (tabs), content.slint:43-49 (content tabs), and the header back/launch touch areas have no focus state. Brief requires focus. Fix: FocusScope per interactive element with a 2px accent border when has-focus (same pattern as item 1).
23. Disabled state: action_button.slint:28 sets opacity 0.48 when disabled (good). Toggles (item_toggle.slint:48) have `disabled` but no opacity dimming. Fix: add `opacity: root.disabled ? 0.48 : 1;` to InstanceItemToggle.
24. Empty, loading, error: present for overview/content/list (instance.slint:100-110, content.slint:111-113). Missing for the mod-information panel (instance.slint:119-125 has no loading or error branch when mod data is missing) and for the Saves/Diagnostics/Settings frame (instance.slint:151-155 is an empty box). Low.
25. Mod-information (54): mockup shows the item icon at abs (125,378) 56x56 (rel 39, 47), which is the same missing icon as item 16/17.

## D. Layout mismatches (mockup px)

26. Tabs under the header, instance.slint:92-97. Mockup text left edges abs 125 / 250 / 364 / 457 / 604 (rel 39 / 164 / 278 / 371 / 518); the code uses a uniform 112 px pitch with centered text (box x 39+i*112, w 104), so visible text starts about 8-10 px right of the mockup and Diagnostics and Settings are off by 4 and 31 px. Fix: left-align each label, set x per tab to 39, 164, 278, 371, 518 (rel). Underline (instance.slint:96) should span the text width at abs y 297-299, i.e. rel y 158, height 2 (code uses y 156 at 113+43, 2-3 px high). Set underline x = the tab's text x, width = text width (Overview 89, Content 76, Saves 54, Diagnostics 86, Settings 76 approx).
27. Header back button, instance.slint:80-81: code draws a thin "‹" at x 36+12. Mockup shows a left arrow "←" about 17 px wide at abs (127..143, 184..200), i.e. rel x 41..57, y 45..61. Fix: use "←" at x 38 y 36 size 26 (or a drawn arrow). Low.
28. Launch button, instance.slint:88: code y 32 h 50 (abs 171-221). Mockup abs 173-222. Fix: y 34, h 49 (x 1176, w 176 already right).
29. Header subtitle, instance.slint:87: mockup text center abs y 213 (rel 74); code y 59 font 16 (center about 69). Fix: y 64. Name (line 86): mockup center abs 183 (rel 44), code center about 41. Fix: y 34.
30. Overview stat values, overview.slint:107: value y 31 (rel to the stat rect at y 38) puts the numerals about 17 px above the mockup (abs center 441). Fix: value text y 48 instead of 31.
31. Overview stat x, overview.slint:105: x 40+i*343 gives 40/383/726/1069; mockup abs 127/471/814/1157 minus 86 = 41/385/728/1071. Fix: x 41+i*343.5 (or literal 41, 385, 728, 1071).
32. Overview panel titles, overview.slint:111 and 120: "Instance health" and "Details" centers are abs 577 (rel 56 inside the panels at abs y 521). Code y 32 gives about 47. Fix: y 41.
33. Overview health title, overview.slint:112: "1 warning" center abs 660 (rel 139 inside panel); code y 112 (center about 124). Fix: y 127. Health detail, line 113: mockup center abs 718 (rel 197); code y 172 (center about 184). Fix: y 185.
34. Mods tab labels, content.slint:43-49: code boxes at x 24/132/246, centered text. Mockup text left edges abs 125 / 216 / 401, rel to the content panel 39 / 130 / 315. Visible error: "Shaders" is about 53 px left of its mockup spot (code text starts near abs 348). Fix: left-align, x = 39, 130, 315 (rel).
35. Mods tab text and underline, content.slint:46-47 and 48: mockup text center abs y 380 (rel 49); code box y 22 h 45 (center about 44). Fix: text box y 26 h 46. Underline mockup abs y 405-408 (rel 74, height 3), code y 45 inside the tab (rel 67). Fix: underline y 74 - tab y, height 3, x = text left, width = text width.
36. Export pack, content.slint:50: code y 25 h 48. Mockup abs 358-405 (rel 27, h 47). Fix: y 27, h 47. Add mods (line 51): same y fix, x 1151 w 202 is correct.
37. Mods controls row labels, content.slint:54-56: code y 109 (font 14). Mockup "Runtime" center abs y 451 (rel 120). Fix: y 112.
38. Dropdowns, content.slint:58, 63, 68: code y 138 h 48. Mockup abs 471-518 (rel 140, h 47). Fix: y 140, h 47 (all three; Check base, Prepare game and Build mods on lines 72-74 likewise y 140 h 47).
39. Dropdown chevron and text, content.slint:59, 64, 69: code appends "   ▾" to the text, so the chevron sits after the text. Mockup puts the chevron at the right edge of each dropdown, about 25 px in (Runtime chevron abs 339, Base build 547, Build profile 783), and the text starts at abs 144 (rel 58, dropdown x + 20, code uses + 15). Fix: separate Text for the value at x 20, and a right-aligned chevron Text at (width - 25 px) (or a small Path).
40. Dropdown widths: mockup Runtime 125-364 (w 240), Base build 381-573 (w 192), Build profile 589-808 (w 219). Code: 241, 194, 220 at x 38, 294, 503. Fix: x 38/294/503 (rel), w 240/192/219 (rel x = abs - 86 - 0: Runtime 38, Base build 295, Build profile 503).
41. Check base / Prepare game / Build mods, content.slint:72-74: mockup Build mods abs 1218-1437 (rel x 1132, w 219). Code w 221 (right edge 1353, mockup 1351). Fix: w 219.
42. Profile menu, content.slint:77-84: mockup menu top abs 527 (rel 196 inside the content panel at abs 331), x 589-808 (rel 503, w 219), rows at 47 px pitch. Code y 190 (6 px high) and w 220. Fix: y 196, w 219. Options: text x 19 (abs 608) instead of 15. Check mark: mockup draws a check icon right-aligned at abs ~782 (rel 279 in menu... menu-rel x 176-189). Code appends "   ✓" text. Fix: separate right-aligned check.
43. Installed title, content.slint:86: mockup center abs y 604 (rel 273). Code y 252 (font 24), center about 267. Fix: y 258.
44. Check for updates, content.slint:87: mockup abs y 582-630 (rel 251, h 48). Code y 245. Fix: y 251 h 48. Open folder (line 88): same y fix.
45. Divider, content.slint:85: mockup abs y 555 (rel 224). Code 223. Fix: y 224. Width ok.
46. Item rows, content.slint:90-91: first row top at abs 645 (rel 314). Code row base 306 (8 px high). Row pitch 111.5 in the mockup (separators 645, 757, 868): keep 112. Fix: `y: 314px + (i - root.item-scroll-offset) * 112px`, and move the separator (line 108) and row height to match (111).
47. Row icon, content.slint:94: code icon y 17. Mockup icon top abs 668 (row top 645, so +23). Fix: y 23.
48. Row name, content.slint:98: code y 20 (font 21, center about +34). Mockup center +36. Fix: y 22. Row detail, line 99: code y 49 (center about +58). Mockup center +66. Fix: y 55.
49. Row toggle, content.slint:101: code toggle x 1056 (row-rel) gives abs 1181+; mockup track abs x 1146-1194, y 683-709 (row-rel x 1021, y 38-64). Fix: toggle x 1017 y 33 so the 4 px track inset lands at x 1021, y 38. InstanceItemToggle track is 40x22 (item_toggle.slint:60) but mockup is 48x26, knob 20: fix the toggle to track 48x26 radius 13, knob 20x20 at x 3 (off) / 25 (on), y 3.
50. Row icons reveal/info/trash, content.slint:102-107. Code: reveal text x 1185 (center 1199), info x 1255 (center 1269), trash x 1326 (center 1336, past the row's right edge 1307). Mockup row-rel centers: folder 1145, info 1216, trash 1287 (abs 1270, 1341, 1412, all about +/-4 px). Fix: reveal box x 1131 w 28; info box x 1202 w 28; trash box x 1277 w 20; touch areas centred on those boxes (reveal-area x 1117, info-area x 1188, remove-area x 1263, each w 56). This is a large error (about 50 px).
51. Row divider, content.slint:108: row width 1307 (ends abs 1432); mockup ends abs 1437. Fix: width 1312 (divider line 85 too: x 39 w 1312).
52. Installed count and the list above rely on row-area width 980 (content.slint:109). Keep, but it must stop before the toggle at 1021 (set width 960).
53. Mod-information rows: see items 59-61.
54. Mod-information header, mod_information.slint:76-78: name y 43 (mockup center abs 391 = rel 60): fix y 47. Subtitle y 73 (mockup center abs 421 = rel 90): fix y 80. Icon y 46: ok (mockup 47).
55. Mod-information toggle, mod_information.slint:79: x 1297, y 58. Mockup abs 1386-1434, y 392-418 -> rel x 1300, y 61. Fix: x 1300, y 61.
56. Mod-information divider, line 83: y 145, mockup rel 146 (ok, leave).
57. Mod-information panel height, instance.slint:120 (height 495) and mod_information.slint:75: mockup bottom abs 828 -> height 497. Fix: 497.
58. Mod-information rows, mod_information.slint:85: code first row y 179, pitch 58. Mockup centers abs 541, 598, 656 (rel 210, 267, 325) -> row box y 187 h 46 pitch 58. Fix: y 187 + i*58 (i.e. `y: 187px + i * 58px`).
59. Mod-information Open folder, mod_information.slint:89: code y 423. Mockup abs 734-782 (rel 403, h 48). Fix: y 403, h 48. x 39 w 184 (mockup 125-309).
60. Mod-information Remove mod, mod_information.slint:90-91: code text x 1200 w 153 right edge rel 1353 (abs 1439); mockup right edge abs 1424 (audit canonical 1432). Mockup center abs 758 -> rel 427. Fix: text box x 1193 w 153 (right edge rel 1346 = abs 1432), y 418 (text center 427); TouchArea x 1193 y 403 w 153 h 48.
61. Mod-information values, mod_information.slint:84-88: value text x 650 w 657 right edge rel 1307 + row x 39 = 1346 (abs 1432): ok. Labels at x 39: ok.

## E. Tests and deliverables

62. Brief: unit tests for sorting, filtering, formatting. Present: duration and relative time (model.rs:249-253), content row sort (model.rs:256-265). Missing: filtering (there is no filter in the model; add one or drop the requirement), health_title/health_tone cases, and an if_empty_else test (it would have caught item 7).
63. NIGHT-REPORT.md does not exist in the worktree (only NIGHT-REPORT-1.md). The brief requires an inventory and a per-element done/not-done list. Missing deliverable.
64. Promote-to-shared list: none written. Needed: a Tokens-level focus ring and a dropdown widget (both currently page-local).

## F. Size caps

No breach. Largest .slint is instance.slint (156 lines) and the largest .rs is model.rs (266). crate vx-ui-instance is 606 lines. Caps pass.

## Not checked by scout

- mockup 28-Northstar-Resource-packs.png (not opened: item 14 depends on it).
- Windows twins (26, 27, 30, 54 Windows PNGs exist; only Linux was compared). Per mockup-audit.md, the Windows twins match Linux except window buttons.
- Overview.slint line 121 uses a conditional between two array literals inside `for`. Probably valid Slint, not confirmed (no compiler).
- Slint compile of instance.slint is not verified, because nothing imports it (item 20).

## Top 3 most serious

1. Six `has-focus` reads on TouchArea (items 1-5; action_button.slint:41, item_toggle.slint:52-53, content.slint:58, 63, 68). Slint compile failure as soon as the page is imported.
2. Rust does not compile: model.rs:126-127 (closure where String is expected), lib.rs:32-50 (borrow of bridge moved into its own spawn closure), and vx-ui-core/src/lib.rs:66 (missing Send, not owned by u5a; report to foundation).
3. Mods/Shaders row geometry: reveal, info and trash icons sit about 50 px right of the mockup and the trash icon falls outside the row (content.slint:101-107), the tab labels are mis-positioned (item 34), and the Shaders tab hides the Horizon controls row that mockup 29 shows (item 14).

CONFIDENCE: high on compile errors (1-11, read against the Slint 1.19 and serde/slint APIs; the only uncompiled claim is 8, a borrow error I am confident of). Medium-high on layout (measured from 26, 27, 29, 30, 54 Linux at 1920x1080, about +/-4 px; icon x positions in items 49-50 are the largest and most certain). Medium on feature gaps (read from code and mockup; did not open 28).
