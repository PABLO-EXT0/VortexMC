# VortexMC full launcher review — shared brief (read fully)

Repo: /home/user/VortexMC (branch at the tip of claude/project-thread-is4tkb = PR 39, all current UI work).
It is a Rust + Slint Minecraft launcher. UI in crates/vx-ui-slint/ui (*.slint), page logic in crates/vx-ui-*, backend in vx-core/net/game/content/health/import/horizon/server/home, shell in vx-shell / vx-ui-shell.
Rules: docs/PROJECT-RULES.md. Motion/glass plan + known gaps: docs/motion-glass/PLAN.md and PROGRESS.md.
Earlier backend review (2026-12-18, older branch): /mnt/project-files/reviews/00-SUMMARY.md and 01..06 area files (read-only network mount; don't write there). Many of its bugs were fixed since. For every earlier finding in your area, check the CURRENT code and say "fixed" or "still present".

## Hard rules
- READ-ONLY on the repo: never edit, commit, checkout, or run git commands that change state. Don't run cargo (another build owns the target dir).
- Never touch the owner's computer; everything is local in this container with dummy data. Network to Modrinth/CurseForge/Mojang is probably blocked: judge network features by code + how errors are surfaced.
- Write ONLY your report file (path given in your task) plus scratch screenshots in your own dir /home/user/review/shots-<id>/.
- Keep going until your area is fully covered; be concrete (file:line, repro steps).

## Interactive testing (UI reviewers)
/home/user/review-tools/vx.sh drives the real release app under Xvfb against a seeded dummy data home (scripts/seed-fixture-home.sh: account "Pablo", six instances, Northstar = horizon-7f3a21, worlds, screenshots, backups, servers.dat).
`vx.sh wait` blocks until the build is ready (could be ~30 min: do your static code reading first, then wait). Then `vx.sh start <N>` with YOUR display number, `vx.sh shot`, `click`, `move`, `scroll`, `type`, `key`, `frames` (animation bursts), `stop`. Look at screenshots with the Read tool (downscale first if needed: `convert in.png -resize 50% out.png`). Read /tmp/vx-<N>.log for errors/panics. Restart with `vx.sh start N` for a clean state.
Tour mode for fixture states: scripts/local-shots.sh <dir> 'Route@state,...' with VORTEXMC_BIN=/home/user/review-bin/vortexmc (see its header; each run needs its own VORTEXMC_HOME; motion frames via VORTEXMC_UI_MOTION_FRAMES). Prefer the live app for clicking.
Click EVERY button, tab, dropdown, menu item, toggle, slider, text field, dialog (open/confirm/cancel/Escape), hover state, empty state; check animations play (entrance, press, hover, page switch) and nothing overlaps, clips, draws blank glyphs, or freezes. Check that each click actually reaches the backend (trace callback -> bridge -> backend in code).

## Grading — every item gets exactly one grade
- GOOD — works as intended.
- NEEDS FIXING — works but wrong/ugly/inconsistent/minor bug; a contained fix.
- BROKEN — does not work (dead button, crash, wrong result, missing wiring) but the fix is contained and doesn't change product decisions.
- CRUCIAL — needs the owner's decision: data loss/security/irreversible risk, a fix that changes product behaviour or design decisions (accent #FFBC79, hero text, logo are owner calls), large architecture change, or anything where you're unsure what the owner wants.

## Report format (markdown, your report file)
# <Area> review
Summary line: counts per grade.
## Findings
One block per item, sorted CRUCIAL, BROKEN, NEEDS FIXING, then a compact GOOD list:
### [GRADE] short title  (id like UI-HOME-03 / BE-GAME-07)
- Where: file:line (and page/control)
- What happens / repro:
- Expected:
- Suggested fix (concrete, files to change):
- Evidence: screenshot path or code quote
## Earlier review status (backend reviewers / where relevant)
Final message back to me: the summary counts and the top 5 issues, max 200 words.
