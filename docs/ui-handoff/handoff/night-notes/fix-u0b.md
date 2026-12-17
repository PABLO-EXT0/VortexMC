# U0b fix list (night-u0 worktree, read-only audit)

Root: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u0

## Compile (6 confirmed, 2 to verify)

1. crates/vx-ui-bridge/src/lib.rs line 9: `use crate::i18n;` duplicates `pub mod i18n;` (E0255). Fix: delete line 9.
2. crates/vx-ui-core/Cargo.toml: no `vx-ui-bridge` dependency, but host.rs does `use vx_ui_bridge::Bridge;`. Fix: add `vx-ui-bridge = { workspace = true }`.
3. crates/vx-ui-core/src/single.rs line 14: `crate::icons::hash(...)`; no `icons` module or `hash` fn exists in vx-ui-core. Fix: add a local FNV hash fn in single.rs and call it.
4. crates/vx-ui-slint/Cargo.toml: no `serde_json`, but shell.rs uses `serde_json::Value::as_str`. Fix: add `serde_json` dependency (workspace).
5. crates/vx-ui-core/src/lib.rs `upgrade_in_event_loop<T, F>`: closure bound lacks `Send`; `slint::invoke_from_event_loop` requires it. Fix: `f: impl FnOnce(T) + Send + 'static`.
6. crates/vx-shell/tests/home_api_part1.rs and home_api_part2.rs sit directly in tests/, so cargo builds each as its own test target; part2 calls `t()` from part1 and fails standalone. Fix: move to tests/home_api/part1.rs and part2.rs (subdirectory, as tests/hz/ does) and include them from home_api.rs.
7. VERIFY crates/vx-ui-slint/src/shell.rs, WindowCmd::Title arm: `window.set_title(...)` may not be a generated Slint method. Fix if absent: store title in a `title` property in app.slint or drop the arm.
8. VERIFY crates/vx-ui-slint/src/shell.rs, refresh callback: `SharedString` built on worker thread then moved into `upgrade_in_event_loop`. Fix: pass `String` and convert inside the closure. (Item 5 must also land.)

## Missing (spec not met)

9. crates/vx-ui-slint/ui/chrome/header.slint: V logo is a 30px Text, spec is a gold gradient mark at x38-82. Fix: Image or Rectangle-based mark matching the spec.
10. crates/vx-ui-slint/ui/chrome/header.slint: "VortexMC" at 20px, spec ~22px Inter 600 at x95-214. Fix: font-size 22px, weight 600.
11. crates/vx-ui-slint/ui/chrome/header.slint: notifications icon is ⇩/♧ glyph; spec is a bell with a 12px unread dot at (1513,32). Fix: bell icon plus dot element.
12. crates/vx-ui-slint/ui/chrome/header.slint: account switcher is text "Pablo ⌄" at 15px, no avatar. Fix: 34px avatar at x1560-1594, name Inter SemiBold ~19px at x1607, chevron at x1677.
13. crates/vx-ui-slint/ui/pages/home.slint (and all pages): heading not in Space Grotesk Bold ~54px; Space Grotesk is imported in app.slint but never used. Fix: apply font to Home title.
14. crates/vx-ui-slint/ui/widgets/glass.slint: no light border; blurred Image not clipped to radius. Fix: add 1px border `#FFFFFF18` and `clip: true` on the radius container.
15. crates/vx-ui-slint/ui/tokens.slint: only accent, ink, muted, glass, header-height, radius-panel. Missing spacing and type-scale tokens (brief item 2). Fix: add spacing scale and type scale.
16. crates/vx-ui-slint/ui/pages/*.slint: no shared Page component. Fix: add ui/widgets/page.slint and use it in the 9 stub pages.
17. docs/ui/HOWTO.md: 9 lines, no widget catalogue. Fix: add widget list (Glass, Header, Page) and the tokens.
18. crates/vx-ui-slint/ui/chrome/header.slint, Linux close: hover colour `#E5534B` is also used for Windows (spec Windows close ~#E81123). Fix: split by OS.

## Layout / colour (wrong values)

19. crates/vx-ui-slint/ui/chrome/header.slint and ui/app.slint: 8-digit hex is read as #RRGGBBAA by Slint (i-slint-common color_parsing, 8-digit branch). Current values are therefore wrong: `#D9141A24` gives alpha 0x24, `#18FFFFFF` gives cyan, `#40FFFFFF` and `#1AFFFFFF` give cyan, `#EA1A1814` gives alpha 0x14. Fix: header tint `#141A24D9`, hairline `#FFFFFF18`, dividers `#FFFFFF40`, hover `#FFFFFF1A`, dropdown tint `#1A1814EA`. Same in glass.slint default tint `#141A24D9`.
20. crates/vx-ui-slint/ui/chrome/header.slint: tab text 16px, spec ~20px Inter Medium. Fix: font-size 20px, weight 500.
21. crates/vx-ui-slint/ui/chrome/header.slint: tabs fixed width 94px; spec text lefts Home 277, Discover 383, Instances 517, Skin 665, Accounts 754, Horizon 893. Fix: position each tab by its left x (or measure text width) instead of a fixed cell.
22. crates/vx-ui-slint/ui/chrome/header.slint: active underline should be 3px accent at y84-86. Check and fix.
23. crates/vx-ui-slint/ui/chrome/header.slint: Linux circle buttons are 52px cells with centres spaced 52; spec is 40px circles, centres 1759/1817/1874 (58 apart). Fix: 40px circles at those centres, fill `#2A303B`.
24. crates/vx-ui-slint/ui/chrome/header.slint: nested `ta := TouchArea` inside the outer TouchArea with no explicit size. Fix: give it width/height: parent.width/height or remove the nesting.
25. crates/vx-ui-slint/ui/chrome/header.slint: drag `moved => { if self.pressed { root.drag-window(); } }` fires on every move. Fix: start drag once on pressed, not on each moved event.
26. crates/vx-ui-slint/ui/chrome/header.slint: `Header` has no width. Fix: `width: parent.width`.
27. crates/vx-ui-slint/ui/app.slint: route names are "Home", "Discover"... but Router default in vx-ui-core is lowercase "home", and PAGE_ROUTES in vx-shell uses lowercase IDs. Fix: pick one casing (lowercase IDs in Rust, map to Slint names in one place) and make it consistent.
28. crates/vx-ui-slint/src/shell.rs tour timer: fixed 1800 ms, but CI sets VORTEXMC_UI_TOUR_MS=2000 (build.yml line ~365). Fix: read VORTEXMC_UI_TOUR_MS (default 1800) or remove the CI var.

## Size / lint

29. crates/xtask/src/main.rs `lint_size` (lines ~160-230): no 4000-line per-crate cap from page-common.md. Fix: add a per-crate sum check for vx-ui-* and vx-shell.
30. .gitattributes line 1: mentions removed `crates/vx-ui/tests`. Fix: update the comment to the current test path, or remove it.

## Counts

- Compile: 6 confirmed (1-6), 2 to verify (7-8)
- Missing: 10 (9-18)
- Layout/colour: 10 (19-28)
- Size/lint: 2 (29-30)

## Three most serious

1. Compile errors 1-5 (duplicate module, missing dependencies, missing icons::hash, non-Send closure). The crates will not build.
2. Colour values 19 (8-digit hex misread). Every header and dropdown colour is wrong, which the screenshots would show at once.
3. Header layout 20-23 (tab size and positions, icon group, Linux circle spacing). Header does not match the mockup.

## Confidence

High for 1-6, 19, 27 (checked against the source and the Slint parser). Medium for 7-8 (not confirmed in generated code). Medium for layout numbers (taken from the .agent-notes spec and mockup-audit.md, not measured in a render). No cargo commands were run, per the brief.
