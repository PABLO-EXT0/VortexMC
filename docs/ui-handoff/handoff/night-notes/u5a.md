TASK u5a: build the instance page of the new launcher. Mockups: 26 Overview, 27 Mods, 28 Resource-packs, 29 Shaders, 30 Build-profile, 54 Mod-information (Northstar is the sample instance name). Build the instance-detail page frame (header, sub-tabs) plus these tabs. Another run builds the other tabs in pages/instance_more/. Expose a slot for those tabs by name.

CONTEXT: The new launcher UI is being built page by page from mockups. This worktree starts at commit 439d6cf0, the first pass of the UI foundation (crates vx-ui-bridge, vx-ui-core, vx-ui-skin, vx-ui-slint, with placeholder pages in crates/vx-ui-slint/ui/pages/*.slint). Read docs/ui/HOWTO.md first. In parallel, a separate run is finishing the foundation: the shell, header/tabs, window buttons, tokens, shared widgets, Glass, fonts and the deletion of the old crates. DO NOT edit those. Other runs are building the other pages in parallel.

FILES YOU MAY TOUCH (only these):
- crates/vx-ui-slint/ui/pages/instance.slint (your page's root component; keep its exported component name)
- crates/vx-ui-slint/ui/pages/instance/** (your page-local components, a style.slint for page-local sizes)
- crates/vx-ui-instance/** (new crate: controller and view model for your page; add it to the root Cargo.toml [workspace] members: the ONE shared-file edit you may make, a single added line)
- NIGHT-REPORT.md
Do not edit tokens.slint, widgets/, chrome/, app.slint, vx-shell or other pages. If you need a shared widget or token that does not exist, write a page-local version in your folder, and list it under "Promote to shared" in NIGHT-REPORT.md.

HOW TO BUILD:
- Open and study the listed mockup PNGs closely (both Windows/ and Linux/ versions), plus References/ and START-HERE.md. Match layout, spacing, sizes, typography (Inter; Space Grotesk Bold for display), colours and glass panels at 1920x1080. The accent comes from Tokens.accent. Use translucent glass panels (rounded, light border) as the mockups show.
- Fix the mockup's own mistakes rather than copying them: inconsistent widths between panels, uneven row pitch, controls not right-aligned, and so on.
- Any state the mockups do not show (empty, loading, error, long text, many items) you design on-theme. Nothing missing, nothing off-theme.
- Data comes from the real back-end bridge methods. Find them in docs/rust-rewrite/ledger/api.json and in the crates' bridge.rs files. The view model calls them through vx-ui-bridge and moves results onto the UI thread as HOWTO.md says. If a method you need is missing, note it in NIGHT-REPORT.md and drive the UI from an empty or placeholder model, never fake data in release.
- Expose named screenshot states (e.g. "default", "empty", "loading", plus one per mockup PNG) as a function in your crate: `pub fn screenshot_states() -> &'static [&'static str]` and a way to load fake fixture data for each state. Fixture data is for screenshots only.
- The size caps apply: .rs ≤800 lines, crate ≤4000 lines, .slint ≤500 lines. Split by component.
- Write unit tests for view-model logic (sorting, filtering, formatting).
- Check every import, property name and dependency by reading the code, because nobody compiles before CI.

SPECS: .agent-notes/ui-spec/ (read 04-instance-detail.md fully, plus QUESTIONS.md for the accepted answers). Mockups: /mnt/storage/VortexMC/VortexMC-UI-Final/{Windows,Linux}/.
