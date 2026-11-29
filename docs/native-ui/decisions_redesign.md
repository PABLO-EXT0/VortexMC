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

## Rest of the rewrite (`claude/night-rewrite-ef0f98`)

1. **Ledger rows are `done` or `n/a`, none `verified`.** `verified` needs CI, which needs a push. Undo: nothing to undo.
2. **Web-only test cases are `n/a`, each with its reason** (CSS and script lints, DOM wiring, WebGL canvas, HTML dialog
   layer, UI server headers). Browser behaviour cases point at native unit and layout tests, which test the logic and not a
   click. Seven old feature-list lines are `n/a` (superseded or web layout fixes). Undo: reopen rows in
   `docs/rust-rewrite/ledger/` and the case maps.
3. **Python's `test_built_in_client_id_is_empty_in_the_tree` is stale** (the app id was filled in on purpose; it fails on
   Python too). The Rust test checks the built-in values equal Python's. Undo: change that test.
4. **Fixed: hover prefetch did nothing** (the runner was never connected). It now asks Modrinth or CurseForge for metadata
   on hover, as the Python app did, and stays off in Lite mode or with the setting off. Undo: remove `wire_prefetch`.
5. **Fixed: the Security page claimed a web content security policy.** The `csp` item now says there is no web page. Undo:
   restore the old strings in `security_center.rs`.
6. **Fixed: stopping a game could signal a reused pid** (and group 0). The force step now skips a game that has already
   been reaped, so child processes that outlive the game are no longer force-killed in that window. Undo: `gameproc.rs`.
7. **Fixed, small:** one log line per failed call (it was two); pack thumbnails decoded in memory instead of through a
   `/tmp` folder; mod unpack folders are mode 0700; `getpwuid` asked once; `tools/icons.txt` lists `sliders-vertical`.
8. **Horizon card empty space fixed:** a row that is only buttons has no title line (`snap.rs`, `u6.slint`), in every
   layout. Undo: revert commit `435a747`.
9. **Test seams added:** the authlib-injector pin (hash, size) can be set by tests like its address already could; the fake
   Microsoft server can drop one connection and name which tokens own the game. No setting or file reaches either.
10. **The Python tree was not removed, not even on a branch.** It cannot pass the gates: 522 Rust tests use the Python app
    as their reference and the UI crate builds assets from `vortexmc/ui`. See `docs/rust-rewrite/CUTOVER.md`.
11. **The real-window check uses a synthetic data folder** (fake accounts, memory token store, Discord presence off), not
    `tools/real_window.sh`, which copies your accounts file. Nothing of yours was opened and nothing was posted to Discord.
12. **One build only, as asked, so the binary lacks four fixes** found by the real-window check (instance creation, Prism
    list view, Accounts heading, Prism News). They are committed and tested; `NEXT.md` has the rebuild command. Undo:
    nothing to undo.
13. **Whole numbers are normalised in the UI bridge** (`4096.0` travels as `4096`), one fix for every slider, matching what
    the web page sent. Undo: remove `whole_numbers` in `vx-ui/src/bridge.rs`.
14. **The real-window run used your desktop** (workspace 5, then back to 2) with a virtual mouse that refuses to act unless
    the VortexMC window is active and the pointer is where it left it. Your windows were not touched; the app was closed.
15. **Discover was opened with live Modrinth and CurseForge requests**; nothing was installed or downloaded into your files.

## Rebuild and final checks (`claude/night-rebuild-7dc64b`)

1. **Review of the previous work:** the four-fix diff and the non-test code in `3d86555..4caa51d` showed no defect. The
   sliders' `4096.0` had one path to the backend (`Bridge::call`), so the one normalisation covers every UI call.
2. **Ledger sample:** 29 of the 91 newly closed rows (all 8 `n/a`, the rest drawn with a fixed seed). One `n/a` was wrong:
   "mod loader tiles show icons" was called a web spacing fix, and the native New instance dialog showed names only. Two
   skin-mod rows linked tests that never launched anything. One accessibility row has a thin test (noted in the row).
3. **Loader icons added** to the New instance dialog (`Segmented.labels`), the missing feature behind the wrong `n/a`.
   Undo: remove `icons`/`labels` in `instances.slint` and set the ledger row back.
4. **Two launch tests added** for "a skin mod wins" (vanilla and Horizon); ledger rows relinked. Undo: nothing needed.
5. **UI scale 150 % is not a setting** (the app allows 80 to 130 %). It was checked as a display scale with
   `SLINT_SCALE_FACTOR=1.5`, which changes only this process. Undo: nothing to undo.
6. **Fixed: a dialog text box lost the focus after one letter** (the New instance name could not be typed). Every
   keystroke rebuilt all rows; text rows are now updated in place (`put_fields`), also on the settings sheet, where the
   audit log search had the same fault. Undo: set the models as before in `dialogs.rs` and `pages_u7/mod.rs`.
7. **Fixed: Esc with a menu open over a dialog closed the dialog and left the menu on screen.** Esc now closes the menu
   first. Undo: the `pmenu-open` line in `shell.slint`.
8. **Fixed: "Continue playing" was dark brown on the dark hero picture in light themes**; it is lifted toward white
   there only. Undo: `pages_u4.slint`.
9. **Fixed: at 900 px wide the Instances view toggle ran off the window.** The filters take their own line below
   980 px (was 900). Undo: `vortex_instances.slint`.
10. **After the last fixes only the affected gates ran again** (fmt, workspace clippy, all `vx-ui` tests, ledger checks,
    licences, build); the full workspace suite ran before them, and they touch only `vx-ui`. Undo: run the full suite.
11. **The window check used workspace 5, then returned to 2**, with the same guarded virtual mouse as the earlier run.
    It sent read-only requests to Modrinth, CurseForge, Mojang and Fabric (version lists, search). Nothing was
    installed, launched, signed in to or posted. Two test instances were created in the synthetic folder only.
12. **Left open:** the "Your data" card on Security is too short for its last hint. It predates this session and shows
    only as spilled text; fixing it meant another 40 minute build and test round. To fix: the height of an actions row
    with a wrapped hint in the 336 px column.

## Coordinator, morning

1. **A second app build was approved.** The first one could not create instances. Undo: nothing to undo.
2. **Screenshots in `shots/redesign-stage6/` and `shots/final/` count as approved overnight; recheck them.**
3. **Three cosmetic faults are left open** (Security "Your data" card too short, Home "What's new" cuts its last line, Ely.by
   account without a skin shows an empty preview). Each needs another build. See `NEXT.md`.
4. **The ledger spot check is partial:** 29 of the 91 newly closed rows were sampled and 3 had problems (fixed), so some of
   the other 62 may too.
