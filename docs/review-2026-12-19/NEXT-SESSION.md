# Handoff: launcher review fixes (stopped 2026-12-19 09:22 UTC at owner's request)

## State
- Review DONE: `SUMMARY.md` here + 10 area reports (BE-CORE, BE-GAME, BE-CONTENT, BE-HEALTH, BE-HORIZON, BE-SHELL, UI-HOME, UI-INST, UI-DSA, UI-HSS). 20 crucial / 75 broken / 123 needs fixing. Each finding has file:line, repro, suggested fix. Summary page: https://claude.ai/artifact/Qr797HaVtADjqmDBBrU1FT
- Reviewed commit: 21dde7f on `claude/project-thread-is4tkb` (PR 39 -> main). This branch `claude/project-thread-4p5zzy` = that + these docs. Fix PR goes from here INTO `claude/project-thread-is4tkb`, not main. No merge to main, no release/tag.
- Fixes: NOT applied yet. Four Haiku workers were stopped mid-work; their UNVERIFIED, uncompiled diffs are saved in `partial-fixes/` (apply with `git apply`, then cargo check, finish, test):
  - w1.patch: Pressable first-click bug (UI-HSS-03, UI-DSA-06/07, UI-INST-04, UI-HOME-12): motion.slint focus-on-click, saves_cards, skin button, wallpaper card.
  - w2.patch: confirm dialogs without buttons (UI-DSA-14, UI-INST-02/03), settings overlay not blocking clicks (UI-HSS-14), Escape on popovers/dialogs (UI-HOME-14, UI-INST-12, UI-DSA-13/21, UI-HSS-21).
  - w3.patch: Settings dropdowns not saving (UI-HSS-06), Tab order arrows (09), Java key (10/11), Storage overflow (12), View checks/Export ZIP (13, BE-SHELL-07/08), stepper wrap (BE-SHELL-06), About/Updates/Screenshots row (16/17/24).
  - w4.patch: Home selection save (UI-HOME-01), picker issues (02-04), Next wallpaper (05, BE-SHELL-02), launch error display (06/07), title width (10).

## What's left, in order
1. Finish/verify w1-w4 patches (one worktree each), cargo check, merge into this branch.
2. Wave 2 (planned workers): W5 instance page (UI-INST-05..11,15,19; BE-SHELL-11/25/26; BE-HEALTH-05/06; BE-CONTENT-05/10). W6 Discover/Skin/Accounts (UI-DSA-01..05,08,09,15..20; BE-SHELL-15). W7 Horizon/Servers (UI-HSS-01,02,04,05,19,20; BE-HZN-04,05,07; BE-UI-06; BE-SRV-03,04,05). W8 shell + backend (BE-SHELL-01,03,14,19; BE-CORE-01,03,04,05; BE-CONTENT-04,07,08,09; BE-GAME-04..08; BE-HEALTH-04).
3. Then NEEDS FIXING items area by area.
4. scripts/ci-gate.sh + Windows cargo check, push, dispatch cached Build (screenshots=true), re-test fixed items live with tools/vx.sh, mark them in the reports, open the PR into claude/project-thread-is4tkb.

## Crucial items waiting for the owner (don't fix without a decision)
See SUMMARY.md "Crucial: owner decides" (19 items). Three are planned as clear bug fixes once the owner confirms: BE-SHELL-06 stepper wrap, UI-HSS-14 overlay clicks, BE-CORE-01 servers.dat Modified UTF-8.

## Cloud tools (container is not kept: recreate)
- `tools/cloud-setup.sh`: apt deps + toolchain 1.100.0 + release build (~6 min warm).
- `tools/vx.sh`: drive the release app under Xvfb + xdotool against a seeded dummy home (copy to /home/user/review-tools/, binary to /home/user/review-bin/vortexmc).
- `tools/BRIEF.md` (reviewer brief, grading scheme), `tools/WORKER.md` (fix worker rules: worktree, shared CARGO_BUILD_BUILD_DIR, lint-size caps, vcommit).
