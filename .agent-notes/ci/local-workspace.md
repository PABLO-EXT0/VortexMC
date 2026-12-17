# Local workspace check: clippy, test, lint-size

Branch: claude/brave-chatelet-eec0fe. Read-only run: no source edits, no commits.

## 1. Clippy (`cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings`)

Exit 101. 16 distinct errors (log: /tmp/clippy-ws.log).

| file:line | code | message |
|---|---|---|
| crates/vx-home/src/appearance.rs:716 | items_after_test_module | items after a test module |
| crates/vx-home/src/appearance/accent.rs:15:33 | manual_range_contains | manual `!RangeInclusive::contains` implementation |
| crates/vx-home/src/appearance/accent.rs:48:26 | manual_range_contains | manual `!RangeInclusive::contains` implementation |
| crates/vx-horizon/src/bundle.rs:29:23 | type_complexity | very complex type used (LISTING_CACHE) |
| crates/vx-horizon/src/bundle.rs:617:8 | unnecessary_map_or | this `map_or` can be simplified |
| crates/vx-horizon/src/mods.rs:118:27 | needless_borrow | reference immediately dereferenced by the compiler |
| crates/vx-horizon/src/registry.rs:125:25 | type_complexity | very complex type used (SIGNATURE_CACHE) |
| crates/vx-horizon/src/registry.rs:216:24 | explicit_auto_deref | deref which would be done by auto-deref |
| crates/vx-ui-accounts/src/lib.rs:319:16 | manual_checked_division | manual checked division |
| crates/vx-ui-discover/src/bridge.rs:98:1 | E0255 | the name `advance_page` is defined multiple times |
| crates/vx-ui-discover/src/bridge.rs:2:5 | unused_imports | unused import: `advance_page` |
| crates/vx-ui-discover/src/lib.rs:97:27 | E0063 | missing field `categories` in initializer of `model::SearchResults` |
| crates/vx-ui-discover/src/lib.rs:107:13 | E0063 | missing field `categories` in initializer of `model::SearchResults` |
| crates/vx-ui-horizon/src/view_model.rs:343:47 | overflowing_literals | literal out of range for `i32` (2147483648) |
| crates/vx-ui-skin/src/page.rs:605:13 | unused_mut | variable does not need to be mutable |
| crates/vx-game/tests/accounts.rs:268:10 | E0061 | this method takes 4 arguments but 3 were supplied (`.save(...)`, missing `Option<String>`) |

Note: the vx-ui-discover, vx-ui-horizon and vx-game errors are compile errors, not only lints.

## 2. Tests (`cargo test --workspace --locked --no-fail-fast`)

The plain run stops at the first compile failure, so it was re-run excluding the blocked crates. Log: /tmp/test-ws.log.

Compile-blocked, so NOT tested:
- vx-game (test `accounts`): E0061, see above.
- vx-ui-discover (lib, and so its dependents incl. vx-shell): E0255 and E0063 errors, see above.
- vx-ui-horizon (lib test): overflowing literal, see above.
- vx-shell: excluded because it depends on vx-ui-discover.

Result for the rest: 491 passed, 3 failed.

Failing tests:
- vx-horizon: `runtime::tests::a_build_is_listed_only_with_its_record_written_last` (crates/vx-horizon/src/runtime.rs:1021). Assertion `place_build(&dir.path().join("missing"), ...).is_err()` failed.
- vx-ui-bridge: `i18n::tests::every_key_written_in_the_source_exists` (crates/vx-ui-bridge/src/i18n.rs:314). Panic: "the scan is broken: 2".
- vx-ui-home: `tests::relative_time_formats_minutes_days_and_weeks` (crates/vx-ui-home/src/lib.rs:434). Left "Just now", right "Yesterday".

## 3. lint-size (`cargo run -p xtask -- lint-size`)

Subcommand confirmed in crates/xtask/src/main.rs:26. Exit 0. Output: "source size caps passed".
