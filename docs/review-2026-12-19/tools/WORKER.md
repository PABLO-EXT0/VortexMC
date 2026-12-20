# VortexMC fix worker — rules (read fully)

You fix specific review findings in a Rust + Slint launcher. Findings are described (with file:line, root cause and suggested fix) in /home/user/review/*.md — grep for each ID you were given and read its whole block.
Your worktree: /home/user/wt/<W> (branch fix/<W>). Work ONLY there. Don't touch /home/user/VortexMC or other worktrees. Don't push.

Build env (always export these in every Bash call that runs cargo):
  export CARGO_INCREMENTAL=0 CARGO_BUILD_BUILD_DIR=/home/user/target-shared CARGO_TARGET_DIR=/home/user/wt-target/<W>
Check with: cargo +1.100.0 check -p <crate> [-p <crate>...]  (the Slint UI compiles inside crate vx-ui-slint; check it after any .slint edit; Rust page crates are vx-ui-*). Run cargo +1.100.0 fmt --all before committing. Run cargo +1.100.0 clippy -p <crates you changed> -- -D warnings at the end. If a crate has tests for code you touched, run them (cargo +1.100.0 test -p <crate>). Only 4 CPU cores are shared by several workers: build only the crates you need.

Rules:
- Keep changes minimal and contained to each finding. Don't redesign, don't change the accent colour #FFBC79, hero text or logo.
- Motion: only ControlStyle durations/easings (ui/controls/style.slint). Glyphs only from bundled Inter or ui/icons SVGs (no ⌄ ⓘ ⬡ etc).
- Size caps (xtask lint-size): .slint files max 500 lines, Rust files max 800 lines, crate vx-ui-pages and vx-ui-skin max 4000 lines total. Check with: cargo +1.100.0 run --quiet -p xtask --no-default-features -- lint-size
- New native-only bridge methods must be listed in NATIVE_ONLY (crates/vx-content/src/content/bridge.rs). New config keys must be added to tests/golden_bridge golden files.
- Slint pitfalls: a TouchArea/FocusScope declared later sits on top of earlier siblings and takes their clicks. FocusScope defaults focus-on-click: true (eats the first click). Giving a Text a `y` drops its implicit full-height fill.
- Commit with: cd /home/user/wt/<W> && scripts/vcommit.sh "<short plain message naming the finding IDs>" <paths...>   (no Co-Authored-By lines). One commit per logical fix is fine.
- If a fix turns out to need a product decision or is much bigger than described, skip it and say so.
- Final message (max 200 words): list each ID as FIXED / SKIPPED (why), and the commands you ran that passed.
