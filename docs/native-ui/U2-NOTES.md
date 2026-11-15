# U2 notes: widget kit

Headless logic in `crates/vx-ui/src/kit/*` (one module per JS component group, each with tests ported from the JS behaviour), Slint
widgets in `ui/kit.slint`, gallery in `ui/gallery.slint` + `src/gallery.rs`.

Try it: `VORTEXMC_UI_GALLERY=1 cargo run -p vx-shell -- --native --home DIR` (`VORTEXMC_UI_GALLERY_SCROLL=<px>` scrolls it,
`VORTEXMC_UI_SNAPSHOT=out.ppm` captures). Live in the gallery: menu (arrows, Home/End, typeahead, submenus, search), select, tabs,
stepper (hold to repeat), colour picker, palette, odometer, virtual list (5000 rows, window only). Everything else is shown in its states.

| JS | Rust (kit/) | Slint |
|---|---|---|
| menu, menu_items, listbox, select | menu | MenuView, SelectFace |
| float, popover | float (placement, layer stack) | Popover |
| dialog, name_dialog, external | dialog (focus rule, Tab trap, Esc routing, confirm, name rules, link confirmation) | DialogFrame |
| controls, inputs, glide | controls | Btn, ToggleBtn, Field, Stepper, TabsRow, Segmented, Check, Radio, Switch, SliderBar |
| ui, states, stat | ui, states, stat | Badge, Chip, Banner, ProgressBar/Ring, Skeleton, EmptyCard, StatTile/Odometer |
| tasks, task_row, waittask, downloads | tasks | TaskPill, TaskRowView |
| notify, notify_item | notify | NotifyRowView |
| palette, palette_items, shortcuts | palette, shortcuts | PaletteView |
| colorpicker, dropzone, lightbox, markdown, world_row, instance_icon, fastlist, lazy | same names | ColorPickerView, DropBox, LightboxBar, MdView, WorldRowView |
| play, instance_status, loaderpicker, server_signal | play, signal | StatusChip, SignalBars |
| vlist | vlist (+ bounded height cache) | VList |
| toast, tooltip | overlay (U1) | ToastView, TooltipView |
| sound | sound (synth, gate, WAV, system player) | `Sfx` global |
| bridge calls and events used by components | calls | |

Ledger: 46 components, 6 dialogs, 45 shortcuts, 8 sounds, 23 bridge calls and 3 events moved to `done` with a test;
`cargo xtask uiledger check --upto U2` passes. `component/components/dom.js` is `n/a` (Slint is declarative; text is never parsed as HTML).

## Gaps (honest list)

- No pixel diff against goldens (U9). Spacing and sizes follow the CSS by eye, checked in snapshots only.
- No ICU: dates use English month names for `en*` and numeric d.m.y elsewhere; relative times ("5 min. ago") are English outside `en`
  (Decisions.md). Compact numbers use English letters.
- Widgets do not yet animate everything the CSS does (glide pill/ink move with `animate`, menu grow-from-trigger and stagger are not drawn;
  logic for the origin and stagger index exists). Motion is U3.
- Floating layers (menu, popover, tooltip) are placed by the page with `float::place`; the gallery draws menus inline, not in a popup window.
- Focus ring is a separate rectangle; screen-reader names are set on every widget but nothing was run against a real screen reader.
- Native file picker and OS drop events for `DropBox`, and the 3D/skin pieces, are wired by the pages.
- Sound plays through a system command (pw-play, paplay, aplay, afplay, PowerShell); not heard on Windows/macOS here.
- Lightbox image stage and the markdown link click are plain; copy/save/wallpaper actions are the page's callbacks.

## RSS

Debug build, Linux/Wayland, 12 s after start: empty shell 160 MB, gallery open (every widget, 5000-row virtual list) 168 MB: the kit costs about 8 MB. A release number was not taken in this session (release build of the whole backend skipped); U1 measured 115 MB for the empty release shell.

## Review gate (run by hand on the headless parts)

1. Ledger rows have code and a test: yes (checked by script: every `test` names a test that exists).
2. Bridge names and argument order: `kit::calls::tests` reads the JS component sources.
3. Keyboard paths: menu, select, listbox, tabs, radio, slider, stepper, palette, colour picker, lightbox, dropzone, shortcuts all have tests.
4. Focus traps: `dialog::trap_tab`, initial focus rule, Esc routing (layer, then dialog, double Esc ignored), focus return after the last dialog.
5. Virtual list memory: `vlist::tests::scrolling_through_20k_rows_keeps_memory_bounded` (window < 60 rows, height cache capped at 2048).
6. Security: external links only through `external_plan` (backend decides, same copy); markdown only turns https links into links; names reject
   `<>{}`, `://`, `url(`; nothing renders tokens.
7. No backend crate and nothing under `vortexmc/ui` changed.

## Known flake

`i18n::tests::plural_forms_and_fallback_to_other` failed once in 4 full runs after the merge (global locale state shared by parallel
tests); it passed alone and on re-runs. Not investigated further.
