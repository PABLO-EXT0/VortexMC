# Fix list: u5b (instance_more page), read-only audit

Worktree: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u5b (HEAD 33204c97, the WIP commit; 7c2b5f1f is the first build of the tabs)
Mockups checked: 31, 32, 33, 34, 35, 36, 50 (Linux). Windows twins not opened. Mockup pixel positions are read by eye (about ±3 px).
Accepted answers respected: Q26 (summary card stays on Warnings and Ignored; no "Check history" tab). Mockup 50 has no summary card; that is an accepted deviation, not a bug.

## (a) Compile errors

1. crates/vx-ui-slint/ui/pages/instance_more/settings.slint:36-37 (Appearance row). `row-area` is declared only inside `if label == "Appearance preset": TouchArea { id: row-area ... }` (line 42), but line 37 reads `row-area.has-hover` from outside that conditional. Slint scopes ids inside `if`, so this fails to compile.
   Fix: on line 37 use `background: MoreStyle.control;`. Right after line 37 add
   `if label == "Appearance preset": Rectangle { x: parent.width - 218px; y: 12px; width: 212px; height: 44px; border-radius: MoreStyle.control-radius; background: row-area.has-hover ? MoreStyle.control-hover : transparent; }`
   The hover rect is then conditional and uses only its own sibling id. Keep the TouchArea where it is, after the Text.

2. (low risk, verify) settings.slint:71 and saves.slint:30-31 index an array literal: `[139px, 261px, 351px][i]`. I did not confirm this is accepted by the Slint 1.19 compiler. Safe fix if it fails: put x and width in a struct model, or write each tab as its own element.

Rust side: no compile error found. Checked: Bridge::spawn signature (vx-ui-bridge/src/lib.rs:117), upgrade_in_event_loop exists (vx-ui-core/src/lib.rs:66), Tab derives Copy, all closures are Send + 'static, the method names used all exist as registered methods. Read only lines 1-160 and 410-683 in full; lines 194-410 (parse) not read closely. Confidence medium.

## (b) Missing features and states vs mockups

3. Not wired. crates/vx-ui-slint/ui/pages/instance_more.slint is imported by no file, and no Rust code in vx-ui-slint references InstanceMorePage or the vx-ui-instance_more crate. The page compiles nowhere. This is expected under the brief (the frame is another run's job), but record it in NIGHT-REPORT.md.

4. NIGHT-REPORT.md is missing from the worktree. Only the untracked NIGHT-REPORT-1.md exists. The brief requires the element inventory (x, y, w, h, font size, done or why not) in NIGHT-REPORT.md. Write it.

5. Servers rows have no "Join" button (mockup 33: button at x 1214-1380, y 473-521, same as Back up). crates/vx-ui-slint/ui/pages/instance_more/saves.slint:92 hides the action for Servers (`if root.section != "Servers"`). Fix: show the button for Servers and bind it to `row-action`. Simplest on-spec option: render it disabled (`enabled: false`, muted style) and note "launch_instance has no server argument" in NIGHT-REPORT.md. This is an owner decision.

6. Thumbnails missing. Mockups 31-34 show a 193x108 picture per row (rounded 8px) and 35/50 show a 55x55 mod or resource-pack icon. The code shows a glyph on a tinted box (saves.slint:80-85; diagnostics.slint:74-77). Fix: add `image: string` (or `icon: image`) to `MoreRow` in saves.slint:4 and to `Row` in crates/vx-ui-instance_more/src/lib.rs:6; bind `Image { source: row.icon; }` with the glyph as fallback. Mark "NEEDS-BACKEND" if the backend has no icon field.

7. Settings Java path is a dropdown in mockup 36 ("Automatic" with chevron, box x 1221-1432, y 620-663). The code uses a plain TextInput (settings.slint:57-58). Fix: copy the Appearance dropdown pattern, options from `list_java` (add `in property<[string]> java-options` and bind it in the page). Use "Automatic" as the first option.

8. JVM arguments empty value: mockup shows "Version defaults" centered in the box. Code shows an empty TextInput (settings.slint:59-60). Fix: add a centered muted Text "Version defaults" visible when `root.jvm-args == ""`.

9. Window size: mockup 36 has one centered box (x 1221-1432, y 788-831) reading "1280 × 720". Code uses two inputs (85 px and 91 px wide) and a "×" (settings.slint:61-66). Fix: one 212 px box showing `window-width + " × " + window-height` (or the two inputs laid out inside one box with the × centered). Keep `format_dimensions` for the default text.

10. Memory: mockup shows "6144 MB" centered in one box (x 1221-1432). Code has a 153 px input plus a separate "MB" at the right (settings.slint:54-56). Fix: widen to 212 px and center, or keep the "MB" suffix but center the pair. Low priority.

11. Settings "Maintenance" row (Change icon, Repair, Verify files at y 526-560, settings.slint:69-75) is NOT in mockup 36. The empty area between the last divider (abs y 852) and "Delete instance" is blank in the mockup. The brief says nothing off-theme and every mockup element. Decide: move these actions to another place or remove them, and log the decision in NIGHT-REPORT.md.

12. Settings row pitch is 80 in the code (settings.slint:32-33, 34). Mockup 36 measures 84 (controls at abs y 368, 452, 536, 620, 704, 788; dividers at abs 432, 516, 600, 684, 768, 852). The audit's canonical "instance settings pitch 84" agrees. Fix: row i top = 16 + 84*i, height 84, control at row y 20 (height 44), divider at row y 84 (1px). Change `y: 24px + i * 80px` to `y: 16px + i * 84px` and `height: 80px` to `84px`, control `y: 12px` to `y: 20px`, divider `y: 79px` to `y: 83px` (0-based inside row so that line sits at the row bottom), and the label/TextInputs' `y: 12px` to `y: 20px`. Re-check: "Delete instance" and the footer stay at 573-576.

13. Save changes button is 198 px wide, right edge abs 1439 (settings.slint:84-85). Mockup: x 1240-1432, width 192. Fix: `x: parent.width - 238px; width: 192px;`. Same for the Cancel button if needed (it already matches 1080-1224).

14. Worlds/Screenshots/Servers/Backups row titles sit too low. saves.slint:86 puts the text container at y 43 and the title at its top. Mockup title centre is abs y 479 and detail centre 516 (row top abs 428). Fix: container `y: 36px`, title `y: 0`, detail `y: 40px` (currently 32px inside the container).

15. In-panel tab underline is a fixed 84 px wide (saves.slint:31, 35). Mockup 31: the Worlds underline spans only the text (about 68 px, x 125-193). Fix: give the underline `width: txt.preferred-width` (name the Text `txt`) instead of the box width. Low priority.

16. Settings save failure has no UI. `saving` shows "Saving…" but there is no error state after a failed `update_instance`. Add an `in property<string> save-error` and show it in `MoreStyle.danger` above the footer (y about 540, x 39). Also show a red message for a non-numeric memory or window size before save (or the Rust side clamps silently, see 19).

17. Focus states missing. No TextInput or TouchArea shows a focus ring. Fix: on each TextInput add `border-color: has-focus ? Tokens.accent : MoreStyle.control-border` via a wrapper Rectangle (TextInput has `has-focus`; TouchArea does not, so use keyboard focus via FocusScope if needed). Hover on the tab labels and the Delete instance link is also missing (saves.slint:33-36, settings.slint:76-77).

18. "Launch safe mode" and "Open content" buttons (diagnostics.slint:33, 91) have no Rust driver in crates/vx-ui-instance_more. The backend method `launch_safe_mode` exists (docs/rust-rewrite/ledger/api.json, crates/vx-health/src/services.rs). Add `pub fn launch_safe_mode(bridge, id, done)` calling `bridge.spawn("launch_safe_mode", ...)`. Open content has no method in the ledger reviewed; use the existing content-open path or record NEEDS-BACKEND.

19. Settings Appearance preset is not saved. `save_settings` / `settings_patch` (crates/vx-ui-instance_more/src/lib.rs:453-480) takes no appearance argument and `save(...)` discards `appearance`. Also `dirty` (settings.slint:27) leaves out `appearance-preset`, so changing only that dropdown keeps "Save changes" disabled. Fix: add `appearance-preset` to `dirty` (with `original-appearance`), and either add it to the patch or drop the row (the owner decision says the row is kept, so wire it).

20. Dead properties: `in property<[string]> ignored` (instance_more.slint:12), `callback confirm-java(string)` (settings.slint:25), `in property<string> instance-id` in settings.slint:5 is set but unused. Remove or use. Low priority.

## (c) Layout mismatches (exact px, abs = panel left 86, top 332 unless noted)

21. Worlds/Screenshots/Servers/Backups in-panel tab x: code 125/229/382/490 vs mockup 125/231/385/492 (31) and 228/386/493 (32-34). Within about 3 px; leave unless the text-width fix (item 15) is done.

22. Diagnostics summary card (diagnostics.slint:23-41): buttons at abs x 1005-1221 (Launch safe mode) and 1241-1438 (Run check), y 391-439. Code matches within 1-2 px. No fix needed.

23. Diagnostics row 1 (Warnings) and the Ignored row (diagnostics.slint:73-99): code matches mockup 35 (icon 125-180, title centre 662, buttons at 125 and 337). Mockup 50 restore button x 1129-1436, y 486-534. Code restore at row-x 1004 (abs 1129) and width 308. Matches. Accepted deviation for 50: the summary card is kept (Q26).

24. Saves row action button and kebab match mockup 31 (Back up x 1214-1380, kebab centre x 1418). No fix needed.

## (d) Size caps

25. All caps pass: lib.rs 683 lines (limit 800); .slint files 86, 117, 103, 92, 12 lines (limit 500); crate total about 700 lines (limit 4000). No fix.

## Three most serious

- Item 1: Compile error in settings.slint (row-area used outside its `if`). The page fails to build as soon as it is included.
- Item 3 and item 4: the page is not wired anywhere, and the required NIGHT-REPORT.md inventory is missing.
- Item 19: Appearance preset is shown in the UI but never saved and does not mark the form dirty.

## Confidence

High for items 1, 3, 4, 5, 7, 9, 11, 12, 13, 19 (checked by reading the code against the mockup pixels). Medium for item 2 (Slint array-literal index not confirmed) and for the Rust side outside lines 1-160 and 410-683. Mockup positions are by eye (about ±3 px). Windows twins not checked.
