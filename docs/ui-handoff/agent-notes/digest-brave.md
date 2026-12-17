# Digest: brave-chatelet-eec0fe side session (read-only scout)

## 0. Git state
Not run. This agent has no Bash tool, so pwd, branch, status and log were not captured.
Snapshot from the launch context: branch claude/brave-chatelet-eec0fe, clean, tip d777ada6.

## 1. Ordered task list (from next-session.md)
Source: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/nervous-cartwright-10f67a/.agent-notes/next-session.md
Header: branch claude/brave-chatelet-eec0fe, tip d777ada6, pushed. CI run 50143701886 died in lint-size, so nothing compiled yet.

1. CI fix A: .github/workflows/build.yml:55 (lint-size job). Note says add `libdbus-1-dev` to the apt line, because xtask pulls in vx-shell and then libdbus-sys. Build jobs at :112 and :156 already have it.
   CONFLICT: the brave-chatelet copy of build.yml:55 already reads `sudo apt-get update && sudo apt-get install -y pkg-config libfontconfig1-dev && cargo xtask lint-size` (comment on :54). fix-u0b-digest.md section 5 says this was the fix. Check which package the failing run actually needed before editing.
2. CI fix B: crates/xtask/src/main.rs lint_size totals loop. Skip the vx-shell and vx-ui-slint crate totals, with a one-line reason. Keep per-file 800 (rs) and 500 (slint) caps. vx-ui-slint holds all page .slint (7643 lines, one slint_build unit). This reverses fix-u0b #29, so tell the owner.
3. Then CI commit, push and Build run.
4. SettingsState is not exported in app.slint. vx_ui_settings::attach is never called (crates/vx-ui-slint/src/pages/mod.rs:21-29).
5. Colour sweep: about 30 files with alpha-first hex (e.g. controls/buttons.slint) to #RRGGBBAA. Slint reads CSS order.
6. Windows close hover: crates/.../caption-windows.slint:63 should be #E81123, currently #C42B1C.
7. u0b leftovers: #13 Space Grotesk beyond Home; #16 widgets/page.slint (file does not exist); #17 docs/ui/HOWTO.md (still 9 lines).
8. Discover icons: search returns https URLs, but controller.rs row() loads from a path, so cards show blank. Cache to a file first.
9. Then u3, u6-2, u5b, u2, u7, u5a, u9, win, u4, u1 (see section 3).
Rules from the note: Haiku 5.5 subagents; no local cargo build/check/test; Slint check via slint-viewer; vcommit.sh for author rotation (counter 2 of 5 owner commits since 0f11e069); feature branch pushes and Build runs only.

## 2. fix-u0b audit (fix-u0b-digest.md, read-only)
Source: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/nervous-cartwright-10f67a/.agent-notes/fix-u0b-digest.md (paths relative to crates/ in brave-chatelet)
- DONE (30 items minus the ones below): i18n dup, vx-ui-bridge dep, icons::hash, serde_json, Send bound, home_api split, set_title, V logo, header metrics, glass, tokens, tab/underline, Linux circles, nested TouchArea, drag, header width, lowercase routes, tour ms env (shell.rs:217-221), lint_size cap (xtask main.rs:182, 212-214), .gitattributes.
- PARTIAL: #13 Space Grotesk. Home uses HomeHero; accounts.slint:45, horizon.slint:62, discover/filter_panel.slint:55, instances/toolbar.slint:20 are still ad hoc.
- NOT DONE: #16 widgets/page.slint; #17 docs/ui/HOWTO.md; #19 alpha-first hex in controls/buttons.slint:18,58,66,107-109,160-161 and about 30 other files (grep `#[0-9A-F]{2}(FFFFFF|000000)`).
- Close hover: caption-linux.slint:60 #E5534B; caption-windows.slint:63 #C42B1C (spec #E81123, differs).
- Gotcha: app.slint:23 export statement has no trailing `;` before the import on line 24. Verify when compiling.
- HomeInstance: defined ui/pages/home/types.slint:1, imported by app.slint:18, pages/home.slint:5-6, host/home.slint:2, instance_picker.slint:3, recent_rail.slint:5. Rust import at vx-shell/src/pages/home.rs:5 looks valid.
- Globals used from Rust: Tokens, Chrome, Nav, HomeState, HorizonState, InstancesState, PanelsState, AccountsState, DiscoverState, SettingsState. SettingsState is the only one missing from app.slint exports.
- attach() call sites: vx-shell/src/pages/mod.rs:22-28 (frame_glue, home, accounts, horizon, instances, panels, discover). vx_ui_settings::attach (vx-ui-settings/src/controller.rs:240, re-exported lib.rs:5) is never called. Shell entry: vx-ui-slint/src/shell.rs:10-13, called from vx-shell/src/native.rs:240.
- Not checked by that audit: the 26 upgrade_in_event_loop call sites for non-Send captures; frame setup/resize detail; icon SVG contents; wallpaper-placeholder.png.

## 3. Queue (queue.md, "after wave 1")
Source: /home/pablo/Ember-Rift-Opus-checkpoint.r49NP1/handoff.uRbemE/queue.md
Each line: what "done" means, then files.
- u3 (instances): controller apply()/bind() wired to the bridge; InstancesPage placed at x 86, y 146 in app.slint; confirm vx-ui-slint depends on vx-ui-instances. Files: vx-ui-instances, vx-ui-slint app.slint, bridge.
- u6-2 (brief u6-2.md, second pass): u6 compiles with the CI errors fixed. Files: see night-notes/u6-2.md, u6-fixlist.md.
- u5b (e17d4a7a): done when thumbnails (item 6), underline text width (15), per-instance appearance preset (19, needs a back-end key) and "Open content" for a finding id (18, needs a back-end method) are closed. Frame must bind java-options, save-error, Servers row-action to join_server(server_address), launch-safe-mode, and drop the maintenance callback. field.slint (FieldBox/DropdownBox/OptionList) gets promoted to shared.
- u2 (Home, 6b91b093): Home page wired into shell; Send bound; badge shows account type with green dot.
- u7 (b3f2f286): shell sets AccountsPage.elyby-error/elyby-busy from sign_in_elyby; HorizonPage.loading while horizon_status is in flight. Open: pixel inventory 23-25, focus rings on link-style TouchAreas.
- u5a (a54cf42b): root Cargo.toml drops the explicit "crates/vx-ui-instance" member (glob covers it); app.slint imports InstancePage; ledger gets choose-runtime, choose-build, add-content for non-Horizon mods. About 19 of 64 mockup items open (NIGHT-REPORT.md in worktree).
- u9a (4148d4bf, Sonnet): app.slint exports SettingsState (pages/settings/state.slint); shell attaches vx_ui_settings::attach(ui, &bridge); Cargo.lock adds vx-ui-settings deps incl. image-default-formats; ledger gets wallpaper/preset methods; schema defaults: layout compact, density spacious, font space_grotesk, rotate weekly, skin_source microsoft/offline; settings_more sections embedded; accent default #FFBC79 (verify against mockup).
- u9b (00c5acc8): About "Run 5 s demo" uses action "background_demo". Done when api.json has it or the button is removed.
- win (829939a1): lib.rs `pub mod frame`; frame::setup(&window) after creation; on resize frame::sync_state(&window) bound to root maximized; CaptionWindows 201x86 (Windows) or CaptionLinux 181x86 (Linux) flush right in header; ResizeEdges -> frame::start_resize.
- u4 (Discover, 26d872c0, b1e651af): app.slint exports DiscoverState, DiscoverPage, DiscoverResult; shell calls vx_ui_discover::attach(&ui, &bridge); pages use visible, not `if route`, so state survives. Cargo.lock gets vx-ui-discover deps. Open page items 11, 16, 17, 21, 30, 31. create-horizon and create-instance need a navigation API.
- u1 (panels, 1e5f7cbc): app.slint import and route for PanelsPage; "panels" registered in PAGE_ROUTES (vx-shell native.rs); glue views.rs rows mapped to panels/types.slint structs; any-resumable from DownloadsView.resumable; dismiss_notification controller method. Menu metrics provisional until measured.
- Also: u0b Sonnet second pass (37e5fad5) was stopped mid-task (last note: fixing a HomeInstance import). Re-check what it finished.
- Also: add NIGHT-REPORT*.md to .git/info/exclude instead of committing it.

## 4. decisions.md (overnight 2026-12-17/18)
Source: /home/pablo/Ember-Rift-Opus-checkpoint.r49NP1/handoff.uRbemE/decisions.md
- Owner answers: build only what mockups show; accent picked from wallpaper; Home shows account type; recently played up to 5; integrated title bar on every OS; push feature branch only; no partial builds.
- Old UI repair dropped; the new UI is built on the back-end removal. Old UI deleted.
- Built-in wallpapers = mockup References scenes (Windmill, Cherry Grove, Lakeside). Inter and Space Grotesk bundled.
- Colour convention: Slint reads #RRGGBBAA; alpha-first hex converted in one sweep.
- Settings row pitch measured from mockups: 86.4 px (37/40/41/42/51), 97 px (39), 80 px (38). The blanket "80 px" note was wrong. Instance Settings tab 84 px.
- Item 17: all work stopped by owner; pushed to claude/happy-kilby-9b9cae. Open follow-ups listed above.
- Night branches merged into brave-chatelet; a guard blocks subagent edits to night-* worktrees.

## 5. Shared notes folder and night-notes
Shared folder /home/pablo/.config/Claude/side-session-notes/local_92d61c93-318a-4f6e-a4cf-1c281118f123: no sibling notes present (Glob returned nothing before this file was written).
night-notes/ (/home/pablo/Ember-Rift-Opus-checkpoint.r49NP1/handoff.uRbemE/night-notes/) holds about 60 files, only listed, not read: per-page notes (u0..u9b, controls, icons, win, b1, b2), fix lists (fix-*.md, u6-fixlist.md, u9b-fixlist.md), mockup-audit.md, windows-checklist.md, scripts (check.sh, finish.sh, pass2.sh, run-codex.sh, wait-any.sh, wt-scan.sh), and ci1.log.
vcommit.sh copy: /home/pablo/Ember-Rift-Opus-checkpoint.r49NP1/handoff.uRbemE/night-notes/vcommit.sh (same file as the scratchpad copy below).

## 6. vcommit.sh
Exists: /tmp/claude-1000/s/306288474776/scratchpad/vcommit.sh
Usage: vcommit.sh "<message>" [paths...]. cd's into brave-chatelet-eec0fe, takes flock on $S/vcommit.lock, and stages all (excluding NIGHT-REPORT*.md) or only the given paths. If nothing is staged and no merge is in progress it exits. Otherwise it commits, using --author="Claude <noreply@anthropic.com>" when $S/owner-count >= 5, else the owner identity. It then writes the new count and prints the log line. Note: it commits with `git commit -q` and no co-author trailer.

## 7. CI facts (brave-chatelet worktree)
- build.yml:55 is the lint-size step (see section 1 conflict).
- lint_size: crates/xtask/src/main.rs:170-225. Dispatched from main.rs:21.
- Scan roots (main.rs:174-185): crates/vx-shell and every crates/vx-ui-* directory.
- Per-file caps (main.rs:187): .rs 800 lines, .slint 500 lines. Walks each root recursively.
- Crate totals (main.rs:186, 200-201, 211-218): one running total per scan root, summing lines of both .rs and .slint files, failing if total > 4000. No exemptions exist yet; the vx-shell and vx-ui-slint skip requested in the note is not in the code.
- Gotcha: the outer loop is over ext, so a root's total is summed across both extensions in the same map entry.
