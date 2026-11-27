# Paste this into a new chat

Resume the VortexMC Rust rewrite. Work in
`/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/vortexmc-native-ui-port-af066c`
(branch `claude/vortexmc-native-ui-port-af066c`, the final tree).

Read `docs/native-ui/NEXT.md` first, then `docs/native-ui/UI-POLISH-PLAN.md`. Open `Decisions.md` only when you need history.

Check the real state before acting: `git status`, `git log`, `git log HEAD..main`, `git fetch` and the latest release.
Things may have changed since the notes were written (2026-11-27).

Goal: Stage A in NEXT.md (ship 1.2.0), then, once I confirm it is released, Stage B (UI polish).
Before changing anything, tell me in a few lines what state you found and what you will do first.

Rules: never push (I push). Ask before touching `main`. No Claude co-author or "Generated with" lines. No force deletes.
Never test against my real data folder, use a temp copy. Builds are slow: batch fixes, check UI in the live preview first,
and build gently if my VM is running. Do not start other sessions unless I ask. Put the % of overall Rust rewrite and
UI port in every update.
