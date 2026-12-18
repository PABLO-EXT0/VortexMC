# VortexMC new UI — cloud session brief

Branch: claude/brave-chatelet-eec0fe. Pushed HEAD: 4bea7158.

Mockups (1920×1080, Windows/ and Linux/): `git fetch origin ui-mockups && git worktree add ../mockups ui-mockups`.

## Rules (from the owner; local memory does not exist here, so these are all of them)

- The main model (Opus) only plans and reviews. All hands-on work (reading code, edits, commands, commits) goes to fresh Haiku 5.5 subagents, one task each, short reports. Sonnet only after Haiku fails the same task twice.
- Allowed: push this feature branch, run `gh workflow run build.yml --ref claude/brave-chatelet-eec0fe`. Never push main, merge, tag, release, publish, or turn on paid usage credits. The owner decides go-live.
- Commits go through `scripts/vcommit.sh "<msg>" <paths>`: authorship rotation, 5 commits as the owner then 1 as `Claude <noreply@anthropic.com>`. Current counter: 0 owner commits since the last Claude commit. Set it with `echo 0 > <git-dir>/vcommit-owner-count` first (inside a worktree, the counter lives in the git dir; the script prints the path). Never add Co-Authored-By trailers or "Generated with Claude Code" lines.
- cargo builds ARE allowed in the cloud (they were banned only on the owner's PC). slint-viewer may be missing: `cargo install slint-viewer --version 1.19.*`, or rely on CI. Slint check: `cd crates/vx-ui-slint && slint-viewer ui/app.slint` must report 0 errors.
- Keep crates small (one-line changes must not rebuild a giant crate; 4000-line crate cap, 800-line .rs, 500-line .slint per file).
- Keep pages alive with `visible`, not `if`, so page switching stays fast.
- Every Slint colour is #RRGGBBAA.
- Polish (unslop) each finished page stage: consistent spacing, no AI-looking tells, match the mockups.
- Watch CI with one background `until` loop, not repeated polling. Batch fixes into one push.

## Owner answers (2026-12-17)

1. **Crate line cap.** vx-shell and vx-ui-slint are exempt from the 4000-line crate total only until Build is green (commit eaa781c2). Per-file caps (800 .rs / 500 .slint) still apply. After Build is green, vx-shell is split into smaller crates or its glue moves into page crates so it fits under 4000, and the exemption is dropped. Reason: small crates keep one-line changes from rebuilding a giant crate and keep RAM down. Also measure whether vx-ui-slint markup can be split per page, given that Slint globals must stay shared. Report feasibility with a recommendation; don't force it.
2. **Colours.** Every Slint colour literal is #RRGGBBAA. 12 ambiguous literals are kept as written: #FFFFFFE8, #FFFFFFD8, #FFFFFFD0, #FFFFFFC0, #FFFFFF9E, #FFFFFF99, #FF777766, #d9874b28, #5B2626E8, #281C1012, #18212630, #22181AC0. Revisit only if the screenshot audit shows a problem.
3. **Close-button hover.** Windows #E81123. Linux keeps #E5534B.
4. **Back end.** Gets a per-instance appearance preset key and an "open content for finding id" method. u5b items 18 and 19 are unblocked.
5. **Discover navigation.** create-horizon and create-instance navigate via Nav.go(route) on the existing Nav global.
6. **About demo removed.** The "Run 5 s demo" button and the background_demo hook are removed entirely.
7. **Accent default.** Stays amber #FFBC79.
8. **widgets/page.slint.** Stays a minimal title + content scaffold. The screenshot audit decides any changes.

## Current state

- Last dispatched Build: run 50147371620 (on 0af42798). Read its result first (`gh run view 50147371620`), then dispatch a new Build on the pushed HEAD 4bea7158 which adds pre-flight fixes (cee98257, 7bfeb211, 4bea7158, 63a7a0e0) and a dependency-free lint-size (4315f877). Fix compile errors in rounds until linux and windows pass.
- Held cleanup items: orphan i18n key `settings.run_5s_demo_task` in crates/vx-ui-bridge/assets/i18n/en.json; `settings_more_unsupported` fallback in crates/vx-ui-settings_more/src/lib.rs:270,298 has no handler (decide: handler or remove); dead `on_drag_window` handler in crates/vx-ui-slint/src/shell.rs ~124 (overwritten by frame_glue.rs:12) — remove it.

## Remaining queue (after Build is green)

See docs/ui-handoff/handoff/queue.md and docs/ui-handoff/agent-notes/queue-audit.md. Open: u3 (verify InstancesPage y offset vs mockup), u6-2 (skin figure module + SkinPage attach), u5b (join_server, launch_safe_mode, java-options, save-error, promote field.slint; add back-end per-instance appearance preset key and "open content for finding id" method), u2 (verify), u7 (pixel inventory 23-25, focus rings), u5a (vx-ui-instance attach; ledger choose-runtime/choose-build/add-content), u4 (bind create-horizon/create-instance via Nav.go(route)), u1 (verify panels row-struct mapping).

## After green: crate split

Split vx-shell (≈5.2k lines src) under 4000 lines into smaller crates or move glue into page crates, then drop its lint_size exemption in crates/xtask/src/main.rs. Study whether vx-ui-slint markup can split per page (Slint globals must stay shared); report feasibility + recommendation, don't force it.

## Screenshot audit (before go-live; no release)

a. A Haiku agent lists every reachable page/state (routes, instance tabs, Settings subpages, panels/overlays, dialogs, menus, empty/loading/error, first-run/tour, Windows and Linux frames, look/layout variants) and checks it against what `uishot` and build.yml's `screenshots` input (~line 362) reach; extend uishot / VORTEXMC_UI_CLICKS_MS routes to cover all.
b. Run Build with `screenshots: true`; download the artifact into `.agent-notes/audit/<run-id>/`.
c. Haiku agents review screenshots in small batches against the mockups: misalignment, clipped text, wrong copy/typos, spacing, colours, missing icons (Discover), focus/hover, overlapping layers. Each finding: file + what's wrong.
d. Fix via Haiku agents, re-shoot to confirm.
e. Write `.agent-notes/audit/REPORT.md`: page list, before/after paths, fixed, left.
