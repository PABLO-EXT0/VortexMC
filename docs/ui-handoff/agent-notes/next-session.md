# Next session (open in brave-chatelet-eec0fe, branch claude/brave-chatelet-eec0fe, tip d777ada6, pushed)

Handoff: /home/pablo/Ember-Rift-Opus-checkpoint.r49NP1/handoff.uRbemE/ (decisions.md, queue.md, night-notes/).
u0b status digest: /mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/nervous-cartwright-10f67a/.agent-notes/fix-u0b-digest.md

CI run 50143701886 died in lint-size, so nothing compiled yet. Fix both, commit, push, run Build:
1. .github/workflows/build.yml:55: lint-size builds xtask, and xtask depends on vx-shell, which pulls in libdbus-sys. Add `libdbus-1-dev` to that job's apt line (the build jobs at :112/:156 already have it).
2. crates/xtask/src/main.rs lint_size totals loop: skip the vx-shell and vx-ui-slint crate totals, with a one-line reason; keep the per-file 800/500 caps. vx-ui-slint holds all page .slint (7643 lines, one slint_build unit). This reverses fix-u0b #29; tell the owner.

Then the queue:
- SettingsState isn't exported in app.slint, and vx_ui_settings::attach is never called (crates/vx-ui-slint/src/pages/mod.rs:21-29).
- Colour sweep: about 30 files with alpha-first hex, buttons.slint among them, to #RRGGBBAA.
- Windows close hover: #C42B1C should be #E81123 (caption-windows.slint:63).
- u0b #13 Space Grotesk beyond Home; #16 widgets/page.slint; #17 docs/ui/HOWTO.md.
- Discover icons: search gives https URLs, but controller.rs row() loads from a path, so cards show blank. Cache to a file first.
- Then u3, u6-2, u5b, u2, u7, u5a, u9, win, u4 and u1 from queue.md.

Rules: Haiku 5.5 subagents; no local cargo build/check/test; Slint check via slint-viewer (see the summary command in the handoff); vcommit.sh for the author rotation (counter is now 2 of 5 owner commits since 0f11e069); feature branch pushes and Build runs only.
