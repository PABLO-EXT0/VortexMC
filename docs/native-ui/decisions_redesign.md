# Overnight decisions (2026-11-29)

Owner, before sleeping: "Approve anything that needs my approval, finish the project and the rest of the rust rewrite and do not
push to main yet. Anything that comes before pushing to main you may take the decision and log it."

One entry per decision: what, why, how to undo.

## Coordinator

1. **Nothing is pushed, and local `main` is not touched.** The work ends on a branch ready to fast-forward, so you can check
   it first. Undo: nothing to undo.
2. **Stage 5 screenshots stay approved; screenshots made overnight count as approved by me.** They are listed in the report for
   you to recheck. Undo: ask for changes.
3. **Order: stage 6 checks, then the rest of the rewrite, then one app build.** One build instead of two.
4. **VM is off, so RAM caps are** `MemoryHigh=14G MemoryMax=17G MemorySwapMax=8G`, `-j 2`. Caps stay because two uncapped runs
   crashed the app.
5. **The Python tree is not removed from the main line.** `docs/rust-rewrite/CUTOVER.md` wants every row verified first, and the
   Windows build and upgrade have never run. Removal, if it can be made to pass, goes on its own branch for you to take or leave.
6. **No release, no version change, no packaging upload.** A version bump pushed to `main` publishes to users.
7. **Left for you:** Slint registration, rewriting website commit `4012bf3` (force push), Windows 11 testing.


## Stage 6 checks (`claude/night-stage6-f617c8`)

1. **The two noted fixes are in.** The preview card line is the app's (`2.4 h played`, `1:05` while running).
   `channel::Card::grouped_rows()` draws the Horizon build card in the VortexMC layout; the other four layouts keep
   `rows()`. Ids and actions are unchanged. Undo: call `rows()` in `mods_snap` and drop the function and its test.
2. **"Pinned" sits under the head on Native only.** Nightly never had that note. Undo: part of 1.
3. **List view status chip hugs its words** (`vortex_instances.slint`, one `horizontal-stretch: 0`). It was stretched to
   about 170 px in the stage 5 shots; unslop found it. Undo: remove that property.
4. **Preview mock only:** the seventh instance used a block that does not exist ("sword") and drew a grey tile; it is
   now "anvil". Its Horizon build card now uses the app's strings, mods line and buttons. Undo: revert `scenes.py`.
5. **Not changed (suggestion):** the Horizon card's button row has no title, but `RowSpec::height_at` still counts a title
   line, so there is about 28 px of empty space under the buttons. It predates this stage and affects every layout. To fix
   later: skip the title height when a row has only buttons below, then run `tests/layout.rs`.
6. **Screenshots** are in `shots/redesign-stage6/` (slint-viewer with mock data, not a real window), saved as JPEG like
   stage 5. PNG originals were removed after conversion.
7. **Third-party notices regenerated** by `cargo xtask licenses`: 85 texts removed (none of those crates is in
   `Cargo.lock` any more; they came with the removed webview shell), 2 added. Committed so the shipped notices match
   what is linked. Undo: restore `THIRD_PARTY_LICENSES/rust/` from `821bcfb`.
