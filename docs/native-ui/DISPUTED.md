# Disputed ledger rows: for the owner to decide

Each row is a visual or behaviour the native UI does not match exactly. The owner accepts it (the row becomes `done` with the note kept as
an accepted deviation) or asks for the missing piece. Nothing here was decided by a session. Generated from `docs/native-ui/ledger/*.json`.
There are 29 rows.

## U3

- `motion/js/animate` (motion): DISPUTED (design): animate()/sharedTransition()/reveal() drive the Web Animations API on DOM nodes; Slint animates declaratively. The keyframes are parsed from the CSS as data (Keyframes::at) and tokens() gives durations and easings, so a widget samples the same curve; there is no element-level driver to port.
- `theme/glass-dark` (theme): DISPUTED (ADR D1, glass): panels draw a pre-blurred copy of the backdrop (src/glass.rs), the webview blurs live. Chrome regions measured against the golden: glass-dark rail diff 3, bar diff 12 (max channel, 0-255; tolerance 40). Content moving under a panel is not blurred. Palette, tint and glass numbers equal the JS.
- `theme/glass-light` (theme): DISPUTED (ADR D1, glass): panels draw a pre-blurred copy of the backdrop (src/glass.rs), the webview blurs live. Chrome regions measured against the golden: glass-light rail diff 2, bar diff 7 (max channel, 0-255; tolerance 40). Content moving under a panel is not blurred. Palette, tint and glass numbers equal the JS.

## U4

- `bridge_call/hero/outside_cursor:get_cursor_position` (bridge_call): see hero/outside_cursor.js
- `bridge_call/hero/outside_cursor:get_cursor_support` (bridge_call): see hero/outside_cursor.js
- `component/pages/home/compose.js` (component): MISSING: one Slint arrangement per layout (Prism, XMCL, Crit, Leather) for the pieces compose() already orders; needs the layouts' page chrome decisions of U3 Decisions.md 8 [window: ui/pages_u4.slint, src/ui_u4.rs]
- `component/components/accountmenu.js` (component): MISSING: a slot in the layout top bars (U3 `Bar` in layouts.slint) to host the chip; the menu rows and chip label are done and tested [window: ui/pages_u4.slint, src/ui_u4.rs]
- `component/hero/activity.js` (component): MISSING: window hidden/unfocused events fed from shell.rs to ui_u4 (the figure stops when its page closes; Activity is tested) [window: ui/pages_u4.slint, src/ui_u4.rs]
- `component/hero/outside_cursor.js` (component): MISSING: a timer polling the backend cursor position while settings.track_outside is on, and mapping it to the figure's look target
- `component/hero/stage.js` (component): MISSING: honouring settings skin_source/skin_file/flat_file/cape_file/track_outside when choosing the Home figure's skin [window: ui/pages_u4.slint, src/ui_u4.rs]

## U5

- `bridge_call/pages/instance/appearance:import_preset` (bridge_call): DISPUTED: Importing a look file and choosing a wallpaper need a native file dialog (ADR 0001 item, not built in any phase so far). The rest of the tab is done and tested. The call is built and tested.
- `bridge_call/pages/instance/appearance:set_look_background` (bridge_call): DISPUTED: Importing a look file and choosing a wallpaper need a native file dialog (ADR 0001 item, not built in any phase so far). The rest of the tab is done and tested. The call is built and tested.
- `bridge_call/pages/instance/mods:switch_mod_version` (bridge_call): DISPUTED: Change version opens discover/versions.js (U6), which does not exist yet; every other action of the mod manager is done and tested. The call is built and tested.
- `bridge_call/pages/instance/screenshots:set_background` (bridge_call): DISPUTED: Viewer zoom/pan, Copy image (no clipboard crate) and Use as background are missing; the rest is done and tested. The call is built and tested.
- `component/pages/instance/appearance.js` (component): DISPUTED (needs a human or another phase): Importing a look file and choosing a wallpaper need a native file dialog (ADR 0001 item, not built in any phase so far). The rest of the tab is done and tested.
- `component/pages/instance/mods.js` (component): DISPUTED (needs a human or another phase): Change version opens discover/versions.js (U6), which does not exist yet; every other action of the mod manager is done and tested.
- `component/pages/instance/screenshots.js` (component): DISPUTED (needs a human or another phase): Viewer zoom/pan, Copy image (no clipboard crate) and Use as background are missing; the rest is done and tested.
- `component/pages/instance/worlds.js` (component): DISPUTED (needs a human or another phase): Copy to / Move to and the drop shelf need the Transfer sheet (components/transfer_sheet.js, U6) and OS drag events; neither exists in the native tree (U6 has not merged). Everything else of the card is done and tested.
- `component/pages/instance/worlds_tools.js` (component): DISPUTED (needs a human or another phase): Same: the menu, selection bar and shelf targets are done and tested; the actions they lead to are U6's Transfer sheet.

## U6

- `page/discover` (page): Logic done and tested; look differs from the golden: Discover filters are option buttons with a picker (no side column, no select popovers), the card menu is two icon buttons, plain card grid; the per-layout page bodies (Crit Addons, Prism browse...) are layout modules still todo. Needs a human to accept.
- `page/packs` (page): Logic done and tested; look differs from the golden: one list with section headers instead of the two-column on/available split and drag handles (reorder is by arrows and Alt+Up/Down; drag and drop is not wired).
- `page/trash` (page): Logic done and tested; drawn from the generic row list (golden Trash: card with mono path line, grouped chips, search at the right of the chips); close but not pixel-compared.

## U7

- `component/pages/settings/layout.js` (component): DISPUTED (needs a human or the U9 input pass): layout choice, navigation, compact rail, title bar, density, corner radius, font and the tab order and visibility (Move up/down, Hide/Show) are done and tested; drag-to-reorder of the tab rows is not (buttons do the same)
- `component/pages/settings/presets.js` (component): DISPUTED (needs a human or the U9 input pass): the six built-in looks and the player's own, use, rename, duplicate, export, delete, import, save and Move up/down are done and tested; drag-to-reorder and Alt+Up/Down on a row are not (the sheet rows take no drag or row key events yet)
- `component/pages/settings/preview.js` (component): DISPUTED (needs a human or the U9 input pass): the live miniature (lookPreview) is drawn with the live tokens and follows every change; hoverLook (pointing at a preset or theme repaints the whole app until the pointer leaves) is not: the sheet rows have no hover events
- `shortcut/key/presets/ArrowUp` (shortcut): DISPUTED (needs a human or the U9 input pass): Alt+Up / Alt+Down on a user preset moves it: the Move up / Move down buttons of the same row do it; the key needs a focused row with key events in the sheet (U9 keyboard pass)

## U8

- `component/pages/horizon/gate.js` (component): the five gate cases, their words and the one action each are done and tested; the action opens the Accounts page (#/accounts) instead of the sign-in dialog itself, because that dialog (U4's login flow) is not reachable from the U6 page host
- `component/pages/instance/horizon_mods.js` (component): the tab (sections, rows, on/off, details, delete with Undo, Add file, Add folder, export, java banner, nightly note) and the dropped-file flow (add_dropped: refused files never reach the backend) are done and tested; dropping files onto the card needs OS file-drop events in the native window (ADR 'not tried'); Add file does the same
- `component/pages/instance/horizon_prepare.js` (component): state, profile, estimate, every build button with its exact options, the trust gate, progress, cancel, log, base check, keep-this-group and the prerequisites banner are done and tested; 'Copy command' shows the command in a message (the native window has no clipboard call)
