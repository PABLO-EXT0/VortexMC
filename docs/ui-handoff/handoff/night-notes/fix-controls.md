# Fix list: controls (worktree /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-controls, HEAD e4c504a6)

Base: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-controls/crates/vx-ui-slint/ui
Compile claims checked against Slint 1.19.1 compiler sources in ~/.cargo/registry (i-slint-compiler-1.19.1). build.rs does not enable experimental features.

## A. Compile errors (will fail CI)

1. controls/surfaces.slint:76 (Tooltip) `in property<bool> visible` redeclares the built-in `visible`, which is reserved and not shadowable (typeregister.rs RESERVED_OTHER_PROPERTIES; only ensure-visible is shadowable). Fix: rename to `in property<bool> shown: true;` and line 84 to `opacity: root.shown ? 1 : 0;`. Update README Tooltip entry.

2. controls/surfaces.slint:30 and :59 (Dropdown) `root.options.index-of(root.value)` is an experimental Slint feature (Closures, lookup.rs:1477), not enabled here. Fix: add `in-out property<int> selected-index: -1;` to Dropdown; set `root.selected-index = index;` in the item clicked handler (line 49) and in the Enter branch (line 58); on open (lines 30, 59) use `root.highlight-index = root.selected-index;` instead of index-of. Document `selected-index` in README.

3. `import { Rectangle } from "std-widgets.slint";` in buttons.slint:1, inputs.slint:1 (keep LineEdit), surfaces.slint:1, indicators.slint:1, rows.slint:1, gallery.slint:1. std-widgets exports no Rectangle ("No exported type called 'Rectangle'"). Fix: delete the Rectangle name from each import (delete the whole line in the four files that import only Rectangle; inputs.slint becomes `import { LineEdit } from "std-widgets.slint";`).

4. (low, verify) Element id `focus := FocusScope` (buttons.slint:58,85; inputs.slint:27,79; surfaces none) shares its name with the built-in focus() call used as `focus.focus()`. Rename to `kbd` in all files to be safe.

5. (low, verify) gallery.slint:77 `"Scrollable item " + (i + 1)` mixes string and int. Use `"Scrollable item " + Math.round(i + 1)` or a literal list if the build rejects it. Also indicators.slint:35 and inputs.slint:43 use `"" + Math.round(...)`, the same pattern; keep consistent.

## B. Behaviour bugs (compile, but broken at runtime)

6. controls/inputs.slint:133 (TextField) `field-area` TouchArea is declared after the LineEdit and covers the whole field, so it swallows every click; the LineEdit never gets keyboard focus and typing does not work. Fix: declare `field-area` before the LineEdit (LineEdit on top) and limit it to the padding area (for example `x: parent.width - 34px` for the clear zone is already separate), or drop it and drive `focused` from the LineEdit's focus. Same fix at inputs.slint:176 (SearchField `search-area`).

7. controls/inputs.slint:134 (TextField) Escape clear lives in `field-focus`, which never has focus while the LineEdit does, so Escape never clears. Fix: remove `field-focus` key handler, or move Escape to a FocusScope wrapping the LineEdit. Same at inputs.slint:177 (SearchField).

8. controls/surfaces.slint:184 (CardFrame) `card-area` is declared after `@children`, so it sits on top of child controls and blocks their clicks. Fix: move `card-area` above `@children`. Also CardFrame has no `clicked` callback: add `callback clicked();` and call it from card-area (the card is otherwise not usable).

9. controls/surfaces.slint:220 (ScrollArea thumb drag) `root.scroll-y + self.mouse-y * ...` adds the thumb-relative pointer position on every move event, so the thumb jumps and runs away. Fix: add `property<length> drag-origin;` to ScrollArea; on pointer down (pointer-event, kind down) set `root.drag-origin = root.scroll-y`; in moved use `root.drag-origin + (self.mouse-y - self.pressed-y) * root.content-height / max(1px, parent.height)` clamped to 0..(content-height - height). Verify pressed-y exists on TouchArea in 1.19.

10. controls/surfaces.slint:146-149 (DialogFrame) `close-focus` is never focused, so Escape never closes. Fix: add `init => { close-focus.focus(); }` to DialogFrame root, and make sure the FocusScope is inside the frame.

11. controls/surfaces.slint:125 (DialogFrame) root declares `animate opacity` but never sets opacity, so there is no fade-in. Fix: `opacity: root.visible ? 1 : 0;` (or the fade the spec calls for) at the root, or delete the animate.

## C. Missing states and features (brief requires hover, pressed, focus, disabled, 120-180 ms)

12. controls/style.slint:21 `fast: 110ms` is outside the brief's 120-180 ms. Fix: `out property<duration> fast: 120ms;`.

13. controls/buttons.slint PillTabs (lines 91-123), Segmented (125-158): no pressed state. Add `background` darker when `tab.pressed`.

14. controls/inputs.slint ToggleSwitch (4-31): no hover and no pressed. Add `hovered` via `action.has-hover` and widen the knob 16->18px on `action.pressed`.

15. controls/inputs.slint CheckBox (181-202) and RadioOption (204-225): no pressed state (box/dot shrink on pressed). Add.

16. controls/inputs.slint TextField (92-136): `down` is declared but unused. Use it for the pressed border or delete it.

17. controls/surfaces.slint Dropdown (4-72): trigger has no hover or pressed state. Add `trigger.has-hover`/`trigger.pressed` background.

18. controls/surfaces.slint ContextMenu (89-117): no pressed state; no focus ring on items (only the selected highlight). Add a 2px accent ring on `root.selected-index` when focused.

19. controls/surfaces.slint Toast (152-170): no entering animation (inventory says "entering"). Add `y` offset animation from 8px on show, and disabled state handling.

20. controls/indicators.slint Chip (4-13): no hover, pressed, focus ring, or focused input. Add `hovered`, `focused`, `down`; the remove "x" zone needs its own hover.

21. controls/indicators.slint Badge (15-20): no states at all (inventory: hover, pressed, focus, disabled, tone variants). Add `hovered`, `focused`, `disabled` inputs and the matching background change.

22. controls/indicators.slint ProgressBar (22-27): indeterminate has no motion (fixed 28% width). Add a sliding x driven by `animation-tick()` inside the indeterminate branch.

23. controls/indicators.slint ProgressRing (29-36): the "arc" is a full ring with `opacity: value`, which is not an arc. Replace with a `Path` using `ArcTo` (1.19 supports it: builtin_elements.rs ArcTo) with stroke width 4px and stroke ControlStyle.accent; keep the track ring.

24. controls/indicators.slint Skeleton (45-49): no shimmer. Add a moving highlight (x driven by `animation-tick()`) clipped to the box.

25. controls/indicators.slint Avatar (38-43): `image-source` is declared but never drawn. Add `Image { width: parent.width; height: parent.height; source: root.image-source; image-fit: cover; visible: root.image-source != ""; }` above the initials.

26. controls/rows.slint ListRow (67-85): no pressed state, no disabled-dimmed trailing action. Add pressed background and a focus ring on the row (border exists but only when focused input is set).

27. controls/rows.slint SettingsRow (87-96): `focused` is declared but unused; no pressed state. Add focus ring and pressed background.

28. controls/surfaces.slint CardFrame and controls/indicators.slint EmptyState action (line 59-62): action has no hover/pressed/focus/disabled. Add `has-hover` background and `pressed`.

29. Keyboard traversal: controls only get focus from clicks or host calls to focus(); there is no Tab chain. Verify whether Slint 1.19 gives Tab focus to FocusScope; if not, document in README that the host must route focus.

## D. Layout vs mockup (canonical values from mockup-audit.md; medium confidence, PNGs not reopened for this pass)

30. controls/rows.slint:90 SettingsRow height 76px; the settings pitch is 80 (manager note, audit row 37). Fix: `height: 80px;`.

31. controls/rows.slint:72 ListRow height 66px; the inventory gives 44-56 px high with content pitch 68-112. 66 matches neither. Fix: `height: 56px;` with a 12 px row gap in pages, or document the 68 pitch and set height 56px.

32. gallery.slint:65 SettingsRow child ToggleSwitch `x: 110px` leaves it about 36 px short of the row's right control edge (wrapper rectangle is 182 px wide, control right edge should sit at wrapper width minus 0). Fix: `x: parent.width - 36px;`.

33. surfaces.slint:Dropdown `width` in gallery: pages must right-align Settings controls to x 1410 and instance controls to x 1432 (audit). The control itself is fine; document in README.

## E. Gallery (must show every control in every state, as a grid, for CI screenshots)

34. controls/gallery.slint (79 lines, manual absolute coordinates). Not a grid and far from every state. Rebuild as a grid of labelled cells, one control per row, with Normal, Hover, Pressed, Focus, Disabled, plus extra states (Error, Empty, Checked/Unchecked, Min/Max, Open/Closed, Tones). Split into gallery.slint + gallery-states.slint so each file stays under 500 lines.

35. controls/gallery.slint:57-76 overlap: the open Dropdown at (350,504) with menu about 104 px tall covers the "Tags and status" chips and badges at y 632-650 (x 350-650). Fix: move it to x 880px, y 504px, or move the Tags block below y 680.

36. Missing from gallery (not shown at all): IconButton disabled, PillTabs/Segmented hover/pressed/disabled, ToggleSwitch hover/pressed, ValueSlider min/max/hover/focus/disabled, TextField error and clear, SearchField disabled/clear, CheckBox and RadioOption hover/pressed/disabled, Dropdown closed/focused/disabled, Tooltip hidden, ContextMenu disabled item, DialogFrame, Toast warning/error tones, CardFrame pressed/focus/disabled, ScrollArea thumb hover, EmptyState with and without action, Skeleton shimmer, Avatar image fallback, ListRow pressed/selected/disabled, Badge tones (only 4 shown; no hover/focus).

## F. README (controls/README.md)

37. Tooltip entry must say `shown` (after fix 1). Dropdown entry must list `selected-index` (fix 2). Toast entry must list `dismissed()`. CardFrame must list `clicked()` (fix 8). DialogFrame must list the Escape key behaviour (fix 10). Chip must list `hovered`, `focused` once added.

## G. Size caps

- All controls/*.slint are under 500 lines (max 225). Pass.
- crate vx-ui-slint .rs total 77 lines, no file over 800. Pass.
- Gallery rebuild (item 34) must be split to stay under 500 per file.

## Summary
- Compile: 3 confirmed (items 1, 2, 3), 2 low-risk to verify (4, 5)
- Behaviour bugs: 6 (items 6-11)
- Missing states/features: 18 (items 12-29)
- Layout: 4 (items 30-33)
- Gallery: 3 (items 34-36)
- Docs: 1 (item 37)
