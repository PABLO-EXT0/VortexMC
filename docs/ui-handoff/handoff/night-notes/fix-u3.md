# Fix list: u3 Instances page (screens 17-19)

Worktree: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u3 (HEAD ed42e4fc)
Read-only audit. Coordinates are panel-relative (panel top 143, left 86, canonical per mockup-audit.md). Linux 17-19 viewed; Windows twins not re-viewed (mockup-audit.md says they match except caption buttons).

Slint grammar was checked against i-slint-compiler (parser.rs): `ConditionalElement -> [Expression, SubElement]` and `DeclaredIdentifier := Element` (id goes on the left).

## (a) Compile errors

1. crates/vx-ui-slint/ui/pages/instances.slint:59, 71, 96 — `if (cond) : for item[index] in ... : Element` is invalid grammar (an `if` wraps one element, not a `for`). Fix: remove the `if` and put the condition on the element:
   - line 59: `for item[index] in root.instances : InstanceCard { visible: !root.compact; ... }`
   - line 71: `for item[index] in root.instances : InstanceCompactRow { visible: root.compact; ... }`
   - line 96: `for broken[index] in root.broken-instances : Rectangle {` (drop the `if`; an empty model renders nothing)

2. Reversed id syntax `TouchArea := name {` (must be `name := TouchArea {`). Every occurrence:
   - instances.slint:93 `TouchArea := retry-area` -> `retry-area := TouchArea`
   - toolbar.slint:36 `sort-area`, :44 `new-area`, :51 `tab-area`, :56 `grid-area`, :60 `list-area`, :70 `option-area`
   - card.slint:30 `card-area`, :58 `open-area`, :60 `launch-area`, :61 `settings-area`
   - compact-row.slint:32 `row-area`, :33 `play-area`, :34 `settings-area`
   Fix: swap to `<id> := TouchArea { ... }`. Then every `*.has-hover`, `*.pressed`, `*.has-focus` reference resolves.

3. instances.slint:67 and :77 bind `stop-requested(id)` on InstanceCard and InstanceCompactRow, but neither component declares it. Fix: add `callback stop-requested(string);` to card.slint (after line 18) and compact-row.slint (after line 16). Also make the play control call stop when running: card.slint:60 and compact-row.slint:33 currently always call `launch-requested`. Fix: `clicked => { if (root.running) { root.stop-requested(root.instance-id); } else { root.launch-requested(root.instance-id); } }` (same change in the keyboard FocusScope at card.slint:62 and compact-row.slint:35).

4. crates/vx-ui-instances/src/lib.rs:27 `slint::Image::load_from_path` exists only with slint feature `image-decoders` / `image-default-formats` (checked in i-slint-core/graphics/image.rs:132 gating). crates/vx-ui-instances/Cargo.toml:11 enables neither. Fix: add `"image-default-formats"` to the features list on that line. This also pulls in the `image` crate, so Cargo.lock changes (see 6).

5. (Possible, not verified by compiler) crates/vx-ui-instances/src/lib.rs:268 `value.split(|c| c == 'h' || c == 'm')` may fail with "type annotations needed". Harmless fix: `split(|c: char| c == 'h' || c == 'm')`.

6. Cargo.lock has no `vx-ui-instances` package entry (grep empty). A `--locked` CI build fails. Fix: let cargo update the lock (lock regeneration is needed after item 4 anyway); commit the lock change. Do NOT add the crate to root Cargo.toml: `members = ["crates/*"]` (Cargo.toml line 3) already includes it, so the brief's one-line edit is unnecessary.

7. Verify (not confirmed): card.slint:49 `"◉ " + root.world-count + " worlds ..."` concatenates an int into a string. Slint's acceptance of string + int is not confirmed. Moot if item M3 (remove the line) is applied.

## (b) Missing features and states (from the brief)

M1. No controller wiring. vx-ui-instances has only `load()` and `launch()`. There is no function that writes `Model` into the page (instances, broken-instances, loading, error-message, query, sort-key, filter-key, compact), and no handler for any callback: search-changed, filter-changed, sort-changed, view-changed, create-requested, retry-requested, launch-requested, stop-requested, settings-requested, open-requested, repair-requested, remove-requested. vx-ui-slint does not depend on vx-ui-instances (grep), and app.slint:4,20 uses InstancesPage with no data. Fix: add `pub fn apply(ui: &InstancesPage, model: &Model, view: ViewState)` and a `bind(ui, bridge)` that calls the bridge (`stop_instance`, `repair_instance`, `delete_instance`, `open_instance_folder`, `create_instance`, `get_instance`, all present in docs/rust-rewrite/ledger/api.json). Architecture decision needed: the generated `InstancesPage` type lives in vx-ui-slint, so either vx-ui-slint re-exports it and depends on vx-ui-instances, or the controller lives in vx-ui-slint. Ask the foundation owner.

M2. Covers never reach the UI. lib.rs:24 `Instance::cover_image()` is never called; `InstanceRow.cover` (instances.slint:38) is never set. Fix: in `apply`, `cover: i.cover_image().unwrap_or_default()`. Also remove the solid placeholder: card.slint:25 `Rectangle { ... background: #382D2925 }` and compact-row.slint:23 `background: #382D2925`. Make them transparent so the wallpaper shows (the inventory promised wallpaper fallback).

M3. world/screenshot counts are not bound (instances.slint:63-64, 73-74 never pass `world-count` / `screenshot-count`), so every card would show "0 worlds 0 screenshots". The mockup has no such line. Fix: delete card.slint:49 and the unused InstanceRow fields.

M4. Wrong state mapping. lib.rs:87-88 maps `state == "installing"`, but the backend emits `preparing` and `running` (crates/vx-game/src/launch/launcher.rs:26 `ACTIVE = ["preparing","running"]`). Fix: `running: state == "running"`, `installing: state == "preparing"`. Keep card.slint:51 showing "..." for installing.

M5. Broken entries never become rows. lib.rs:95-101 keeps only `Vec<String>` (folder names; crates/vx-game/src/instances/mod.rs:183 returns `Vec<String>`). No `BrokenRow { id, name, actionable }` is built, so Repair/Remove are always disabled. Fix: in `apply`, map each name to `BrokenRow { id: name, name, actionable: false }`, and add a comment. Structured ids need a backend change (outside the allowed files): note it in NIGHT-REPORT.md.

M6. Screenshot states 18 and 19 are not real. lib.rs:160-172 lists them, but `screenshot_fixture` (lib.rs:176-258) returns the default model for them, with no compact or sort-open state. Fix: return a `ViewState { compact, sort_open, sort_key }` with the fixture: "18-instances-compact" -> compact true; "19-instances-sort" -> compact true + sort_open true + sort_key "recent" (the mockup 19 is the compact list with the popup open).

M7. Keyboard operation missing. toolbar.slint:45 (New instance), :52 (filter tabs), :57 (grid), :61 (list) are FocusScopes with no `key-pressed`, so Enter/Space does nothing. They also have no focus ring (card.slint:59 shows the pattern). Fix: add `key-pressed(e) => { if e.text == Key.Return || e.text == " " { root.create-requested(); return accept; } reject }` (and the matching callback for each control), plus `if x.has-focus: Rectangle { border-width: 2px; border-color: Tokens.accent; ... }`.

M8. Empty-state text ignores the filter. instances.slint:86 shows "No instances yet" when a filter (e.g. Horizon) has no match and the query is empty. Fix: `root.query == "" && root.filter-key == "all" ? "No instances yet" : "No instances match your search"`.

M9. Sort popup keyboard: toolbar.slint:71 handles only Enter/Space; no arrow keys. The trigger never gets focus (focus-on-click false and no focus call), so Escape at toolbar.slint:37 is unreachable by keyboard. Low priority. Fix: call `sort-focus.focus()` when the popup opens, and add Up/Down handling.

M10. Most played sorts on display text. lib.rs:127 re-parses `playtime` ("84h 12m") to sort. Fix: store `playtime_s: i64` on Instance and sort on that. Low priority; the current parse works for the current format.

M11. Elements not in the mockup (remove; mockup is the spec): card.slint:27 dark cover band, :28-29 loader badge, :31-41 overflow menu and its popover, :64-65 menu hit areas, :49 counter line. The overflow menu also needs `overflow-requested` (card.slint:20), which is unused.

M12. NIGHT-REPORT.md (worktree root, untracked) overstates the work. Items marked DONE that are not true: "Each row supports ... play/stop" (compact row always launches; no stop wiring), "covers decoded to Slint images" (never called), "structured broken objects supported" (never parsed), "sort semantics" (not wired to the model), "Running state displays Playing and a stop action" (stop undefined). Fix: correct those lines before the report is used.

M13. Integration (outside allowed files, note for shell owner): app.slint:20 places `InstancesPage { x: 87px; y: 60px; }`. The mockup panel is at x 86, y 143 with the toolbar at y -3, so the page root needs x 86px and y 146px.

## (c) Layout mismatches (panel-relative px, from Linux 17-19)

L1. Filter tab x positions. toolbar.slint:48 uses `x: 36px + index * 108px`, giving text at 36 / 144 / 252 / 360. The mockup has 36 / 98 / 214 / 316 (text left). Fix: `x: index == 0 ? 36px : index == 1 ? 98px : index == 2 ? 214px : 316px;` and tab widths 62 / 116 / 102 / 96 so hit boxes do not overlap.

L2. Selected-tab underline. toolbar.slint:50 uses width 24px for All and 2px for others. The mockup underline is 24px for All (x 36-60, y 152 rel). Fix: `width: 24px` for every tab.

L3. Filter tab text size: toolbar.slint:49 `font-size: 19px`; inventory says ~20px Inter 600. Low.

L4. Compact list first-row offset. Mockup row i top = 10 + 104·i (first separator at abs 457). instances.slint:72 uses `y: index * row-height` and :58 `content-height` has no top pad. Fix: `y: 10px + index * InstanceStyle.row-height` and `content-height: 20px + root.instances.length * InstanceStyle.row-height` (compact branch).

L5. Compact separator width. compact-row.slint:41 `width: parent.width - 72px` runs to abs 1442; the mockup ends at abs 1406 (rel 1320). Fix: `x: 36px; width: parent.width - 108px;`.

L6. Compact play and gear centers are 36 px too far right. Mockup centers abs 1319 / 1382 (row-relative 1232 / 1295). compact-row.slint:33-34 use `parent.width - 146px` / `- 82px` (centers 1268 / 1332). Fix: play hit `x: parent.width - 182px` (center 1232), gear hit `x: parent.width - 119px` (center 1295). Move the matching glyph Texts (lines 30-31: x `- 180px` and `- 117px`, width 40px), hover/focus rects (lines 37-40, 35-36), and shrink `row-area` (line 32) to `width: parent.width - 198px`.

L7. Card play and gear centers. Mockup card-relative play 342, gear 389. card.slint:50-53, 60-63, 66-67 use play at `W-88` (center 353) and gear at `W-40` (center 395). Fix: play hit `x: parent.width - 99px; width: 42px` (center 342); gear hit `x: parent.width - 52px; width: 42px` (center 389). Glyph Texts follow the same x and width.

L8. Card meta is plain text, not chips. card.slint:44-47 draws two chip rectangles (79x24 and 65x24) behind "Loader" and "Version". The mockup shows plain muted text "Horizon / 1.21.4" at x 20, y ~211 (card-relative). Fix: delete the chip rectangles at lines 44 and 46, and render `root.loader + "  /  " + root.version` as one Text at x 20px, y 211px, muted, ~17px.

L9. Card type sizes (verify with zoom). card.slint:43 name 21px, inventory says ~22px Inter 700. card.slint:48 meta 15px, inventory says ~17px. Low-medium.

L10. Sort popup row pitch. toolbar.slint:66-67 use `index * 51px` with 51px rows; mockup rows are 47px with centres at 30 / 76 / 124 in a 156px popup. Fix: `y: 6px + index * 47px; height: 47px;` and label Text `y: 13px`. Check glyph at toolbar.slint:69 y 14 -> 13.

L11. Glyph icons. Grid and list icons (toolbar.slint:55, 59) and the search, chevron, check, gear, play and stop glyphs use Unicode characters (▦ ☷ ⌕ ⌄ ✓ ⚙ ▶ ■ ⋮). These may not exist in Inter and render as tofu. Medium risk. Fix: use icon images or path SVGs from the shared icon set.

## (d) Size caps

None violated. .slint files: 117 / 74 / 68 / 42 / 12 lines (cap 500). lib.rs: 356 lines (cap 800). crate total under 4000.

## Summary

Items: compile 7 (C1-C7, C7 to verify), missing 13 (M1-M13), layout 11 (L1-L11), size 0.

Most serious:
1. Compile breakers: reversed `TouchArea := id` (about 17 places), `if … : for` (3 places), undefined `stop-requested`, and `load_from_path` without the decoder feature. The page does not build.
2. No controller (M1): the bridge is never called, no callbacks reach the bridge, and covers and broken rows never reach the UI, so release shows nothing real.
3. Mockup drift on the cards and compact rows (L6-L8, M11): invented chips, badge, counter line and menu; control centres off by 36-11 px.

Confidence: high on compile items (checked against the compiler grammar and feature gating in the Slint 1.18.1 source in the cargo registry; lock is 1.19.1). Medium on px values (visual reading at 1920x1080, ±4 px). Medium on the closure inference item (lib.rs:268). Windows twins not re-viewed.

Also filed nothing else. No project files were edited; no git writes; no cargo commands.
