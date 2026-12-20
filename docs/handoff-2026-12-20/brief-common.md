# Common rules for every VortexMC worker

Repo: /home/user/VortexMC (Rust + Slint 1.19 launcher), branch claude/project-thread-o9fvma. Slint UI lives in crates/vx-ui-slint/ui/. Rust view models in crates/vx-ui-*/src.

- Other workers edit other files in this same checkout at the same time. Touch ONLY the files your task needs. Never run git commit, git stash, git checkout, git reset, or cargo fmt --all (format only your own files: `rustfmt +1.100.0 --edition 2021 <file>`).
- Every Slint colour literal is #RRGGBBAA (8 hex digits). Max 500 lines per .slint file and 800 per .rs file: split into a new file if you would go over.
- Keep pages alive with `visible`, not `if`.
- Slint gotcha: `a.mix(b, f)` keeps f of `a` (f=0.12 means 12% a, 88% b).
- Motion durations come from ControlStyle (fast/normal/page/slow) which are 0 under reduced motion; use them, don't hard-code ms.
- Match the existing look: dark frosted glass, accent colour from the theme (never hard-code the amber accent; use the theme/accent token already used nearby).
- Slint check after edits: `cd /home/user/VortexMC/crates/vx-ui-slint && slint-compiler ui/app.slint -o /dev/null` (or find the right entry .slint if that path differs) must report 0 errors. If slint-compiler is not on PATH yet, wait: it is being installed (check `ls ~/.cargo/bin`).
- Rust check: `cd /home/user/VortexMC && CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 cargo +1.100.0 clippy -p <crate> --all-targets -- -D warnings` for each Rust crate you changed. Run the crate's tests with `cargo +1.100.0 test -p <crate>` if it has any and it is not vx-ui-slint/vx-shell (those OOM). Another worker may hold the cargo lock; just wait.
- Do not add i18n keys without adding them to crates/vx-ui-bridge/assets/i18n/en.json if the code uses that system.
- Report back in under 150 words: files changed, what you did, check results, anything you could not do.
