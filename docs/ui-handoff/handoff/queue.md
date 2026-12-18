QUEUE after wave 1:
- Colour sweep: Slint reads #RRGGBBAA (CSS order). Any alpha-first hex (#AARRGGBB like #28FFFFFF) in tokens and pages must be converted. One agent, after all fixers commit.
- u3 needs: controller apply()/bind() wiring (vx-ui-instances -> bridge), vx-ui-slint depends on vx-ui-instances?, InstancesPage at x 86 y 146 in app.slint. Check foundation report covers it.
- u6 second pass on brief u6-2.md with CI errors.
- Commit stray NIGHT-REPORT.md? No: add NIGHT-REPORT*.md to .git/info/exclude.
- u5b (e17d4a7a) open: thumbnails (6), underline text width (15), per-instance appearance preset needs back-end key (19), "Open content" for a finding id needs back-end method (18). Frame (u5a/foundation) must bind java-options, save-error, Servers row-action->join_server(server_address), launch-safe-mode, drop maintenance callback. field.slint (FieldBox/DropdownBox/OptionList) -> promote to shared.
- u2 Home (6b91b093): needs shell wiring for Home page; Send bound. Badge shows account type with green dot.
- u7 (b3f2f286): shell sets AccountsPage.elyby-error/elyby-busy from sign_in_elyby; HorizonPage.loading while horizon_status in flight. Open: pixel inventory 23-25, focus rings on link-style TouchAreas.
- u5a (a54cf42b): root Cargo.toml drop explicit "crates/vx-ui-instance" member (glob covers it); app.slint import InstancePage; ledger lacks choose-runtime, choose-build, add-content for non-Horizon mods. ~19 of 64 items open (see NIGHT-REPORT.md in worktree).
- CI round 1: vx-content bridge.rs:147 E0502 + lint-size fontconfig -> ci-fix agent launched.
- u0b (87c37dbf, f1e0e377): NOT DONE: shell.rs (set_title via window-title property, no slint types across threads, VORTEXMC_UI_TOUR_MS, attach seam, unstable-winit-030 feature); app.slint routes + ui-scale; vx-shell pub mod frame; pages.rs wiring of all page controllers; frame setup; audit 26 upgrade_in_event_loop callers for non-Send captures; fix-u0b items 29/30.
- u9a: Settings controller pages: place SettingsPage at (86,143); accent default token #FFBC79 (verify vs mockup).
- u9b (00c5acc8): About "Run 5 s demo" uses action "background_demo" -> check api.json; add or remove.
- win (829939a1): shell: lib.rs pub mod frame; frame::setup(&window) after creation; on resize frame::sync_state(&window) bound to root maximized; place CaptionWindows 201x86 (Windows) / CaptionLinux 181x86 (Linux) flush right in header; ResizeEdges -> frame::start_resize.
- u4 Discover (26d872c0, b1e651af): app.slint export DiscoverState (pages/discover/state.slint), DiscoverPage, DiscoverResult (pages/discover/model.slint); shell calls vx_ui_discover::attach(&ui: &AppWindow, &bridge); pages must not sit under `if route` that rebuilds them (use visible) so state survives; Cargo.lock add vx-ui-discover deps. Open page items 11,16,17,21,30,31; create-horizon/create-instance need a navigation API.
- u1 panels (1e5f7cbc): app.slint import/route PanelsPage; register "panels" in PAGE_ROUTES (vx-shell native.rs); glue views.rs rows -> panels/types.slint structs; any-resumable from DownloadsView.resumable; dismiss_notification controller method. Account/settings/refresh menu metrics provisional -> measure in audit.
- u9a Sonnet (4148d4bf): app.slint export SettingsState (pages/settings/state.slint); vx-shell pages attach vx_ui_settings::attach(ui,&bridge); Cargo.lock vx-ui-settings -> vx-ui-slint + image-default-formats; ledger wallpaper/preset methods; schema: layout compact, density spacious, font space_grotesk, rotate weekly, skin_source microsoft/offline; embed settings_more sections.
- u0b Sonnet second pass (37e5fad5) was STOPPED by owner request mid-task; last note: fixing a HomeInstance import. Re-check what it finished before continuing.

## Added 2026-12-17
- (a) Split vx-shell under 4000 lines and drop its cap exemption (after Build is green).
- (b) Feasibility study: splitting vx-ui-slint markup per page (Slint globals stay shared). Report with a recommendation.
- (c) u5b items 18 and 19 are now unblocked: back-end appearance preset key and "open content for finding id" method.
- (d) u4: create-horizon and create-instance navigate via Nav.go(route).
- (e) u9b: remove the "Run 5 s demo" button and the background_demo hook.
- (f) Screenshot audit of every reachable page and state against the mockups (after this queue and a green Build). Report in .agent-notes/audit/REPORT.md.

Done:
- Colour sweep (#RRGGBBAA).
- Windows close-button hover.
- Space Grotesk headings on every page.
- widgets/page.slint.
- HOWTO.md.
- SettingsState export and attach.
- Discover icon cache (unverified until CI).
- lint-size libdbus and cap exemption.
- NIGHT-REPORT exclude.
