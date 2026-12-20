# tour2: screenshot tour live entries (crates/vx-ui-shell/src/lib.rs)

Fixed
- Overview "Loading instance…" (07 / shots 24-25): the snapshot of a live entry (no `@state`) was taken in the same tick as the route change, before the async load finished. Live entries now wait one tick, like panels. `instance=horizon-7f3a21/overview` now shows the loaded Horizon overview (Time played 9h 40m, Details, Instance health).
- Discover live entry showed the 16-discover-horizon fixture: `Nav.go("discover")` on the same route does not reload, and Discover has no route hook for live data. The tour now calls `DiscoverState.invoke_search_request(search_text)` for a live `Discover` entry, so results are re-fetched live. Result: discover.png no longer matches 16 (md5 9dce6001...). It shows the live empty state ("No projects found"), because the sandbox has no network.
- `instance=<id>/<tab>` already reloads on every entry (`Nav.go` always fires `route-changed`), and `screenshot-state` is already cleared before it. No change needed there.

Not fixed (needs files outside my scope)
- Saves / Diagnostics / Settings live tabs (`instance=horizon-7f3a21/saves` etc.) still show the 50-northstar-ignored-warnings fixture. The live loader for `InstanceMorePage` does not exist (audit 07: `vx_ui_instance_more::load_into` is not wired, and there is no `host/instance.slint` global). Stale data remains until that wiring lands. Without it, the tour cannot show live data for these tabs, so the entries should be dropped from the tour or marked as mockup-only.
- Discover's instance picker and Horizon instance list still hold fixture values from the 16 state, because `apply_bootstrap` only runs at attach. A proper fix is a `pub fn reload` in vx-ui-discover (not my file).
- skin.rs: `FIXTURE` flag is set by a skin state and never reset, so a later live Skin entry would show fixture data. Fix: in `skin::attach`, reset `FIXTURE` to false when `state_for` is None (vx-shell/src/pages/skin.rs, not in my list).

Checks
- rustfmt --edition 2021 crates/vx-ui-shell/src/lib.rs: done.
- cargo +1.100.0 check -p vx-ui-shell -p vx-shell: Finished, no errors.
- cargo +1.100.0 build --release -q -p vx-shell: OK.
- Tour run (FIXTURE=1, 1600x900, 5 entries) to /tmp/tour2:
  - 16-discover-horizon.png 129f9442d5160958966fbd31d8ca5456 (unchanged, mockup)
  - 50-northstar-ignored-warnings.png cca4483cdf5a338ee64c50450ebc6b49 (unchanged, mockup)
  - discover.png 9dce6001b017939617660bb48ecbffd0 (was = 16; now live)
  - instance-horizon-7f3a21-overview.png 931662aab60ed186ce7f4acac6e3c8e9 (was "Loading"; now loaded)
  - instance-horizon-7f3a21-saves.png cca4483cdf5a338ee64c50450ebc6b49 (still = 50; see above)
- Network: the tour's live calls hit blocked hosts (403 from proxy), so live data is limited to what the fixture home provides.

Deferred (shared/other files)
- vx-ui-discover: add `pub fn reload(ui, bridge)` that runs `bootstrap` and `search`, and call it for a live entry.
- vx-shell/src/pages/skin.rs: reset FIXTURE when no state (see above).
- Instance more tabs: wiring from audit 07 (InstanceMoreState host global + loader).
