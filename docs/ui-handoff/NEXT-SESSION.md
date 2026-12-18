# VortexMC: next session handoff (2026-12-18)

Start here. Everything is on GitHub; nothing lives only in an old container.

## Rules (owner's, non-negotiable)

- Opus plans and reviews only. All hands-on work goes to fresh Haiku 5.5 subagents, one task each, short reports. Sonnet only if Haiku fails the same task twice.
- Never push `main`, merge, tag, release, publish, or turn on paid usage credits. Feature branches may be pushed and the Build workflow run on them.
- Before any push that triggers CI, run the same checks locally (fmt, clippy with CI flags, tests, lint-size, `cargo +1.100.0 check --target x86_64-pc-windows-gnu -p vx-shell`). On this branch `scripts/ci-gate.sh` is the full pre-flight. Opus reviews the diff first. A Build round costs 20-30 minutes, so never push code expected to fail, and batch fixes into one push per round.
- Follow `docs/ui-handoff/CLOUD.md` for the UI rework (colours #RRGGBBAA, file/crate size caps, pages kept alive with `visible`).
- Commit only via `scripts/vcommit.sh "<msg>" <paths>`. No Co-Authored-By trailers, no "Generated with Claude Code" lines.
- Sakura glass (PR 12, `review/sakura-glass`) is discontinued. Never work on it.

## Current state

- **main** (551c7c1): PRs 20 (Horizon/download fixes), 21 (Build caching) and 24 (parallel layout tests) are merged. The repo uses merge commits.
- **UI rework branch** `claude/brave-chatelet-eec0fe`: holds the whole new UI (about 290 commits ahead of main, 20 behind it because of those merges). Not merged to main; the owner decides go-live.
- **Open PRs:** 28 (draft, `claude/project-thread-oi4yt0` → brave-chatelet: drop sccache in Build, matches PR 21). 12 is Sakura, ignore it.
- **Screenshot gallery:** 37 good, 43 close, 2 need work (82 pages). Full audit: `.agent-notes/audit/REPORT.md`, leftovers with reasons in `.agent-notes/audit/report-data.md` §3, owner decisions in `docs/ui-handoff/handoff/decisions.md`.
- Newest test AppImages are in the project files folder (`appimage/`), not in git.

## What's left

1. **Letter-tile icons.** Mods, packs, shaders, Discover results and downloads all show the shared `ItemIcon` letter tile because the back end supplies no project icons offline. Wire real icons (Discover search returns https URLs; cache to a file before `row()` loads it).
2. **About 70 P3 nits** from audit round 2 (`report-data.md` §3): 1 px row widths, a thin "+" glyph, check-mark stroke, warm vs cool panel tint. None breaks layout.
3. **Windows not checked on screen.** The Windows Build job is green and the caption matches the mockups in code, but nobody has looked at a Windows render.
4. Smaller: Servers "Add server" and the screenshot "View" button are not wired; the rfd file picker is untested on a real desktop; live network pages (Modrinth, CurseForge, Mojang) were only seen in their offline/error states.
5. After that: bring main into brave-chatelet, Build green, then the owner decides on merging to main.

## Open decisions (owner's call; don't change without asking)

- **Header logo:** app vortex swirl (current, 6dbb92f) or the gold V tile (one commit back, see 4812a2b).
- **Accent:** amber #FFBC79 (current default, owner answer 7) or the mockups' gold #FFD277.
- **Home hero status:** account type (Microsoft/Offline, current) or the mockup's "Online".

## Useful pointers

- `docs/ui-handoff/handoff/queue.md`: the original work queue.
- `scripts/local-shots.sh <dir> all|live` renders the screenshot tour at 1920x1080 (`scripts/seed-fixture-home.sh` seeds fake data).
- `.agent-notes/ci/`: notes on past Build runs.
