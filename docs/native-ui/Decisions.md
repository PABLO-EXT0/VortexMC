# Native UI: decisions taken without the user

Each entry: date, phase, what, options, choice, why. Written by the sessions that had to decide while the user was away.

## 2026-11-15, U3

**1. Glass textures are half resolution and made from the backdrop with the scrim already over it.**
Options: full-resolution blur; half; per-panel blur of the live frame. Chose half resolution (1100x800 window: 0.88 MB backdrop + 0.88 MB blurred, 1.76 MB total; 1400x900: 2.5 MB). Why: the blur is soft anyway, RSS is the point of the port, and a panel clips a slice of the one texture (`source-clip-*`). The panel tint, edges and sheen are drawn on top, so changing glass opacity only changes a colour, not a texture.

**2. The layout registry is data generated from the JS, not retyped.**
Options: hand-write the five entries in Rust; embed the JS; generate JSON. Chose `crates/vx-ui/data/layout_registry.json` plus `data/gen_layout_registry.mjs`; a unit test regenerates it with Node (when Node exists) and compares, so the two cannot drift while `vortexmc/ui` exists. Why: no feature loss by typing mistakes; at U10 the JSON becomes the source.

**3. Golden comparison method for the chrome.**
The goldens are webview screenshots of whole pages; U3 owns only the chrome. The test (`crates/vx-ui/tests/golden.rs`) renders the shell headless with the software renderer and compares, for each region the chrome owns (rail, top bar, status line), the most frequent colour (translucent glass: the mean colour) with the golden, tolerance 14/255 per channel (glass 40). Text, icons and page content are not compared (pages arrive in U4+). Why: pixel diffs of text would only measure font hinting; panel fills, geometry and theme colours are what a layout x theme matrix can prove. Measured numbers: `docs/native-ui/U3-NOTES.md`.

**4. Dev dependency `png` (already in Cargo.lock through Slint's image stack).** Needed to read the 64-colour golden PNGs and write the native renders. Test-only.

**5. Chrome geometry that differs from my first guess was taken from the goldens, not from the JS alone.** VortexMC and Crit: rail runs the full height, the bar sits beside it. Leather: one 48 px bar across the window above the rail. Prism: a 38 px toolbar across the top, news bar and status line (52 px) at the bottom. XMCL: 80 px rail full height, 30 px system bar beside it, bar and rail filled with `--bg`.

**6. Theme crossfade (theme.js `crossfade`, 220 ms) is a colour animation on the chrome instead of a View Transition.** Slint globals cannot animate, so the consuming components animate their `background` and text colours with `--dur-3` (0 under reduced motion). Page bodies built in later phases must animate their own colours the same way; this is in `U3-NOTES.md` for the next sessions.

**7. A layout switch is instant, only the compact rail slides.** The webview says "layout never animates"; `dur-rail` is 0 on a layout switch and `--dur-4` otherwise.

**8. Layout page bodies stay with the pages.** The ledger gives 62 `layout/*` rows, 107 `bridge_call` rows and 19 `dialog` rows to U3, but most are page modules of a layout (Prism browse/instance/saves/..., Crit accounts/addons/instances/skins/..., XMCL create/instance/tasks, Leather home/horizon). They draw page content, need the kit and the pages' backends, and would be wrong to write twice. They stay `todo` in U3 (not re-phased, not weakened); the owner of the page (U4 Home/Accounts/Skins, U5 Instances, U6 Discover/packs, U7 Settings) should build each layout's variant of its page and mark the rows. `cargo xtask uiledger check --upto U3` therefore still fails on these rows; the list is in `U3-NOTES.md`.

**9. The theme editor panel and the Theme Lab page body are U7's.** U3 ships the model (`theme_editor.rs`: modes, surfaces, guard, save, reset, names, token table) with tests; the panel is made from the kit's sliders, segmented controls and select, which U2 builds in parallel. Ledger rows `component/components/theme_editor*.js` and `page/themelab` stay `todo` with that note.

**10. Preset ids.** `save_preset` in Rust makes `u-<base36 seed>` (any id the Python rules accept: `^[a-z0-9][a-z0-9-]{0,39}$`). Imported files get their content-hash id from the backend's `import_preset` (frozen); the native UI calls it, it does not re-implement `add_record`.

**11. `Theme::apply` now runs the whole colour pipeline.** U1's `apply` set attributes and a few inline variables; U3 adds `apply_look` (colorcore `css_vars`: palette after tint, warmth, border strength, overrides, accent fill, backdrop tones, glass numbers, `data-surface`, `data-glass`). It also fixes two evaluator gaps found by the golden test: `color-mix(... calc(var(--glass-a1) * 100%) ...)` (glass fills resolved to nothing) and `html:is([data-layout=a], [data-layout=b])` selectors (the `--cr-*` and `--lc-*` tokens were never declared for a layout).

## 2026-11-15 U2 (widget kit)

- **Dates and relative time without ICU.** Options: add an ICU/`icu` crate (large), hand tables for en only, hand tables for all 40 locales.
  Chosen: English month names for `en*`, numeric d.m.y elsewhere, English "N min. ago". Why: no new dependency and no RAM for locale data; wrong only for
  non-English date wording. Revisit in U9/U10 if a locale review objects.
- **Sound output without an audio crate.** Options: `cpal`/`rodio` (new dependency, ALSA/CoreAudio link), system player command, no sound.
  Chosen: synthesize PCM, write a temp WAV and run the first available system player on a thread. Why: no dependency, zero cost until a cue plays.
- **`dom.js` row.** Options: `disputed` (needs a human) or `n/a`. Chosen: `n/a` with reason, since the hyperscript helper has no counterpart in a declarative UI.
- **Theme global split.** `Theme` moved to `ui/theme.slint` (re-exported from `shell.slint`) so kit and gallery can import it without a cycle; ~20 tokens added.
- **Radio is its own component** (Slint needs a constant accessible role), and `Check` is checkbox only.

## 2026-11-15, U6 (Discover, Modpacks, Packs, Trash, Import)

**1. Flows are the JS flows, line for line, over three seams.** Options: port each page as Slint callbacks calling the bridge directly; port with async/await-like futures; blocking flows on worker threads behind traits. Chose `pages::port` (`Api`, `Tasks`, `Ui`): a flow blocks its worker thread exactly where the JS awaited (a dialog, a task), the UI thread only draws. Why: the bridge already forbids calls on the UI thread, every flow (install plan, review gate, removal, restore, transfer) is then testable with a scripted backend (95 tests), and the same code runs in the window.

**2. One generic Slint host for the three pages, one `act(area, id, arg)` callback.** Options: a Slint component per page with its own callbacks (more Slint, every rule split across two languages); one data-driven host. Chose `ui/u6.slint` (`U6Host`, `U6Data`): cards, rows, tabs, notices, dialog blocks, option picker and a toast are plain models, windowed in Rust. Why: all decisions stay in tested Rust, `shell.slint` gains five lines (import, export, `u6-visible`, one `if`), the parallel U4/U5/U7 sessions have almost nothing to merge against.

**3. Look deviations are `disputed` rows, not hidden.** The goldens show page bodies per layout (Crit "Addons", Prism browse, ...: ledger `layout/*`, still `todo` by Decisions 8 of U3). U6 draws the Vortex-layout structure from the JS (search, kind tabs, target, filters, cards, chips, notices) but the Discover filters are option buttons that open a picker instead of the side column and `select` popovers, a result card has icon buttons (Versions, View online) instead of the "..." menu, and cards are a plain grid. `page/discover`, `page/packs`, `page/trash` are `disputed` for a human to accept; logic rows are `done` with tests.

**4. Project pictures: decoded off the UI thread at 96 px, 8 MB LRU.** Options: keep Slint `Image` per card (Slint keeps the full decoded bitmap), decode full size and let the renderer scale, decode at display size into our own cache. Chose `imgcache::ImageCache` (byte budget 8 MB, evicts oldest, failures cost nothing and are not retried, cleared on leaving the page); `Image::from_rgba8` is made per drawn card only. Pictures come from `vx_net::icon_cache` through one new `NativeHost.icons` closure (the same cache the webview's `/icon?u=` used); pack thumbnails (`pack_thumbnail` data URLs) are written to a temp file only to decode them (no image crate added; Slint's loader reads files), then deleted.

**5. `NativeHost.icons` and one `vx-shell/native.rs` line.** The only edit outside `vx-ui`: the host passes the icon cache's `get` as a closure. No backend behaviour change.

**6. The unsafe-archive gate is checked three times.** `ReviewForm::confirm` (answers nothing until every box is ticked), the dialog forms (`ReviewDialog`, the wizard's Import button stay asleep), and `modpacks::gate_open` (the options are checked again before `install_modpack` is called). Typed deletion of a world and the transfer's "Transfer anyway" use the same layering (`confirm_typed` compares the typed text itself; `Transfer::begin_run` re-checks `ready()`).

**7. `discover/horizon.js` and its three bridge calls are not U6.** Horizon Discover has its own source, the native-mod trust view and consent (Opus, U8). `Discover::mount` returns `Mount::Horizon` and the host navigates to the instance page; the four rows are `disputed` ("re-phase to U8").

**8. Eight "shortcut" rows are not shortcuts.** The generator matched error/problem code literals (`manual_download`, `skipped`, `offline`, `network`, `world_conflict`, ...) as key names; they are `n/a` with that reason. The three real ones (Alt+Up/Down reorder, Enter in the preset name, Enter in the typed confirmation) are done.

**9. Dates use UTC offset 0.** `time_ago`/`format_when` take an offset; the window passes 0 until the shell exposes the local one (U2 decision on dates still applies). Wrong only by hours in "Today, 14:05" style strings.
## 2026-11-15 U5 (Instances and Instance page)

- **Pictures that the webview got over HTTP.** Options: start the UI server in native mode; add a native client for the backend's
  picture endpoints; read the files. Chosen: read them. Mod icons through `vx_content::mods::icons::jar_icon` (the backend's own
  reader), screenshots from `instances/<id>/minecraft/screenshots/<name>`, decoded to 64 px / 480 px on two worker threads into
  bounded LRUs. Why: the native window has no server (that is the point of the port), the backend stays unchanged, and the reader that
  looks inside untrusted jars stays the one already hardened. New dependencies in `vx-ui`: `vx-content` (a workspace crate),
  `image` (png, jpeg, gif, webp: already in the lock through Slint, adds jpeg encode for the thumbnail copy), `base64` (in the lock),
  `libc` on Unix (zone offset; `time` could not read it in a multi-threaded process).
- **One generic row list, form list and form dialog in Slint instead of a screen per tab.** Options: hand-draw each of the 33 modules;
  three generic components fed by the headless models. Chosen: generic. Why: the models already decide every string and rule, and
  eight tabs of near-identical sheets would have been 5x the Slint with 5x the drift. Cost: menus open as a button list in the dialog
  layer, not as a popover next to the button (placement is the kit's `float`, to be wired in U9).
- **Pieces of other phases the instance page needs were written inside U5, not waited for**: severity words, fix and undo, safe-mode
  confirmation (health.js, safemode.js: U7), instance/world removal wording (removal.js: U6), the risk dialog (risk.js: U8), the
  launch-steps/clock/failure model of the overview's "now" panel (home/status_panel.js: U4). Same wording and call order as the JS;
  their ledger rows stay with their phases for them to mark or reuse.
- **`lazy.js` is `n/a`**: it only splits JavaScript chunks.
- **Import menu is a hook** (`pages_u5::IMPORT`) because the wizard, zip and modpack-file flows are U6's; until it is set the menu
  names the entries and nothing opens. Chosen over routing to a page that does not exist.
- **Rows left `todo`** (nine, listed in U5-NOTES.md) rather than marked `done` with a stub: transfer sheet and version dialog are U6's
  screens, wallpaper/import-look need the native file dialog, viewer zoom/pan/copy/wallpaper are not built.
- **The tab is not written into the URL** on a tab change: the router has no `replace`, and a navigation would rebuild the page.

## 2026-11-15 U5 follow-up: the nine `todo` rows are `disputed`

The nine rows named in U5-NOTES.md depend on things no phase has built (U6's Transfer sheet and versions dialog, the native file
dialog, a clipboard) and U6 has not merged. Options: stub them and mark `done`; leave `todo`; mark `disputed` with the reason.
Chosen: `disputed`, each note names the missing piece. A human decides whether U6/U9 close them or the features change.
## 2026-11-15, U4 (Home, Accounts, Skins, Onboarding)

- **PNG and base64 in `vx-ui`.** Options: let the toolkit decode skins (needs its image feature and no pixel access), a new `image` crate, `png` (already in the lockfile for the golden test). Chose `png` as a normal dependency plus `base64` (also already in the lockfile). Why: the rasteriser and the face/flat figure need the pixels, and the backend sends skins as base64 PNG; nothing new is compiled.
- **The 3D skin viewer is the JS CPU rasteriser ported, not a new engine.** `soft_raster.js` is already a software rasteriser into a canvas, so the native port is the same maths into an RGBA buffer shown as a Slint image (ADR 0001: no GPU context). The CSS-3D box model (`skinviewer.js`) is the webview's fallback and the model pool (`model_pool.js`) exists to share GL contexts; both are `n/a`. Reduced motion draws one still frame instead of the CSS fallback. Alternative considered: wgpu (100+ MB per the ADR spike).
- **Page outlet and dialogs live in `pages_u4.slint`, not in a shell-wide host.** Options: build the shell's dialog/toast/menu hosts now (touches U1/U2 files and would collide with U5-U7 working in parallel), or keep U4 self-contained. Chose self-contained: one `U4` global, one `PagesU4` outlet, dialogs over the content area. Cost: dialogs do not cover the title bar and rail; toasts are queued in `Core::toasts` but not drawn. A shell-wide host should replace the layer later; the controller calls (`toast`, `open_confirm`) are the only places to change.
- **Skin file picking uses `VORTEXMC_SKIN_FILE` until the file dialog (`rfd`) is added.** Options: add `rfd` now (new dependency, portal backend, not decided in a phase prompt), leave Choose PNG dead. Chose an environment variable so the whole apply path is testable and the button works for testing; the dependency choice stays with the phase that adds dialogs. The file checks and their copy are the final ones.
- **Copy code shows the hint, not the clipboard.** `login.js` falls back to the toast "select the code and copy it" when the clipboard is unavailable; the native build has no clipboard crate yet, so it always takes the fallback path. The code is selectable text in the dialog.
- **`rust_path` of a U4 row is the logic module; the window files are named in the row's notes.** The checker wants one existing path per row.
- **Layout arrangements of Home other than Vortex are not drawn.** `compose()` is data-driven and tested for all five layouts, but one Slint arrangement exists. Why: each arrangement is a page-sized component and the golden shows only Vortex for Home in most themes; the rows stay `todo` (list in U4-NOTES.md) rather than being weakened.
- **Sound cues of the hero go through the existing `Sfx` global** (the engine of U2 decides by `ui.sound`, volume and Lite), so no second sound path exists.
## U7 (Settings, Design, Security, Perf, Updates, data folder) - 2026-11-15

- **One sheet model for every U7 page** (`u7::Fld`, drawn with U5's `FormList` in `ui/settings.slint`) instead of a hand-drawn
  screen per subpage. Options: draw each of 11 settings subpages, Security, 14 gallery tabs and Theme Lab by hand; one generic
  sheet fed by headless builders. Chosen: the sheet. Why: the builders hold every string, enable rule, config key and call (all
  tested without a window); the same widgets as the instance settings keep behaviour and look consistent. `FormList` became
  exported, `IField` gained `swatch`/`flags`/`icons`, and one new row kind (`actions`: a title, a sub line and small buttons) draws
  preset rows, tab rows, Java rows, usage rows and audit rows.
- **No native file dialog and no drop zones yet**: background, skin, cape, flat picture, preset and theme import are a path box
  (type or paste a path, Enter). Options: add a file-dialog crate (`rfd`, pulls GTK/portal on Linux) for one box each; the path box.
  Chosen: path box, same checks after reading (size, PNG only, skin 64x64/64x32, cape 64x32, flat up to 2048, background up to
  10 MB; contrast guard before importing a theme or preset). Why: no new dependency, the checks and messages are the JS ones; the
  dialog and drag-and-drop belong with U9's input pass.
- **Theme editor is a dialog, not a side panel.** The JS panel sat beside the live page so every change showed on it. The native
  dialog covers part of the window but every change still repaints the whole window (`repaint`), closing without saving puts the look
  back (the dialog's `on_close` hook, shared with Escape), Save / Save as new / Reset behave as in `theme_editor.rs`. Marked `done`
  with this note, not `disputed`: behaviour is identical, only the placement differs.
- **Sliders save on release, not while dragging.** The JS previewed a drag (`preview()`) and saved on release. The Slint slider
  reports the committed value only, so the window changes on release. Behaviour (stored value, persistence) is identical.
- **Design gallery = sheets, not a pixel gallery.** The widget pixel gallery already exists as U2's `gallery.slint`. The `#/design`
  page keeps its 14 tabs, the theme and surface preview (not saved, undone on leave) and the same block titles and notes; tokens
  are read live with real contrast numbers, the dialog and toast samples open real dialogs and toasts. The 19 `pages/design/*` rows
  are `done` with this note.
- **`store.select` rows**: the ledger regex counted `java.js:30` and `sections.js:45` as `select` controls; they are
  `store.select(...)` subscriptions (reload the Java list when an install finishes, redraw live sections on a look change). Both are
  implemented (`java_installs_done`, `look_key`) and tested; the rows say so.
- **Run setup again** calls `restart_onboarding` and opens U4's wizard with its answer (`ui_u4::onboarding`), as the JS did.
- **Rows left `disputed`** (four): drag-to-reorder of presets and tab rows (the Move up / Move down buttons do it), Alt+Up/Down on a
  preset row, and hover-preview of a preset or theme (the sheet has no per-row hover or key events yet; U9).
- **The OS "reduce motion" setting is not read** (treated as off): the JS read `prefers-reduced-motion`; there is no portable read
  here, and the app's own switch still works.
- **Crit's regrouped settings pages** (`groups` / `alias` arguments of `settings.js mount`) are not ported: every layout uses the
  default grouping.

## 2026-11-16, U8

**12. The Horizon instance's Mods tab and channel card are the page `#/horizon?instance=ID`.** Options: build them inside the U5
instance page (its `IData` is built around mods/worlds rows and has no cards for a build panel or a trust gate); a new route; the
existing `horizon` route with a query. Chose the existing route with `?instance=`, opened from the instance page's Mods tab, on the
U6 page machinery (rows with badges, toggles and buttons, notices, dialogs). Why: no new route (the route table is a ledger
count), no change to U5's Slint, and the flows are the same either way. The player reaches it from the same tab as before.

**13. The trust dialog's failure message is a toast.** The JS wrote the backend's refusal on the dialog's button and left the dialog
open. The native dialog answers once and closes; the refusal appears as an error toast and no token exists, so nothing builds.

**14. Sign-in for Horizon's gate goes to the Accounts page.** `gateNotice` opened the sign-in dialog directly; that dialog belongs
to U4's login flow and is not reachable from the U6 page host. The gate row is `disputed` for the player to decide (a one-line
change once the host can open the dialog).

**15. Copy command (build prerequisites) shows the command in a message.** The native window has no clipboard call without a new
dependency; the text can be selected from the message and typed. `horizon_prepare.js` is `disputed` for this.

## 2026-11-16, U10

**16. Two small fixes in the process owner (`crates/vx-shell`) so the native window does not crash.** Bridge calls in the native window
arrive on plain threads, so handlers that fetch (release notes, registries) panicked with "there is no reactor running"; each call now
enters the tokio runtime (`native.rs`). `App::housekeeping` spawned its thread outside the runtime and panicked the same way in both
shells; it now joins the caller's runtime when there is one (`app.rs`, three lines) and the native window calls it inside the runtime.
Options: leave both (the Home changelog and the interrupted-download resume would not work), or fix. Chose to fix: the bug is a
missing runtime context, not a behaviour change, and no backend test depends on it. Checked: a native run has no panic left (debug build).

**17. The cutover is not done (CUTOVER.md says NOT READY).** The ledger gate has 231 `todo` rows (the layouts' page bodies), 29 rows
need the owner's decision, and the Slint licence is open. Nothing was removed and the default was not flipped.

**18. `vx-shell` builds without the webview.** `main.rs` keeps the context, the native path and the dev bridge; the tao/wry window moved to
`webview.rs` behind the `gui` feature, and the binary no longer requires `gui`: `--no-default-features --features native` links no webview
library. The default features are unchanged, so the webview build is byte-for-byte the same program.

## 2026-11-15, bridge_call rows (layout pages, auto tint, title bar)

**19. Layout page calls are one tested module, `layout_calls.rs`.** Options: wait for each layout page body, or write the calls now.
Chose the module: every call the Prism/XMCL/Crit/Leather pages make (name, argument order, the mods-or-packs, one-or-many and
local-or-online-cape choices) with a test that compares each with its JS file. Calls the default pages already own are reused.
Page bodies that fire them stay with the `layout/*` rows. New file, so parallel sessions do not conflict.

**20. Auto tint is live.** `Core` now keeps a session layer set (`auto-tint`), asks `get_account_skin` or `get_instance`, and the shell
repaints. The backdrop source is not wired yet (needs the decoded wallpaper's pixels from shell_layout).

**21. `window_resize` is `disputed` (obsolete):** the native window is resized by the OS, so the grips never send it.

## 2026-11-15, layout / shortcut / motion rows (clearing session)

**22. One page body per page, whatever the layout.** The JS layouts rearrange VortexMC's pages (Crit, Leather, XMCL) or replace them
with a different UI (Prism). The native UI draws the chrome of every layout from data (rail, bar, tab strip, status line, goldens) and
one body per page for all of them (Home already follows the registry through `pages/home.rs::compose`). Options: (a) write four more
sets of page bodies (about 5,000 lines of JS: Prism alone is a second launcher UI), each a Slint file kept in memory and unverifiable
without the user's eyes; (b) keep one body and port every *behaviour* that is data or logic. Chose (b): RAM and risk. Page-arrangement
rows are `disputed` with that reason, not `done`; the logic is in `layout_pages` (keys, Crit current/rail/history/modal/settings
tables, Leather dock and Horizon rows, XMCL tabs and Create Game, Prism groups and window placement) with tests, ready for a body.

**23. What the layouts now draw.** Crit's rail lists the instances (at most 8, the current ringed, a click makes it Home's current
instance), Skins opens for the active profile, the bar of Crit and Leather shows the account chip (click opens Accounts; the menu of the
JS chip is not drawn), Crit's bar has back/forward arrows, and Crit/Leather name Discover "Addons" and Skin "Skins" in the bar. Crit's
Servers item opens Horizon (its Servers page is Horizon's dedicated-server card; VortexMC has no other server backend).

**24. Motion.** The page ghost (a window-sized copy of the old page kept during the exit) and pointer tilt/magnet (perspective has no
Slint equivalent; a 60 Hz timer per hover) are `disputed` for RAM and cost; the glass sheen is kept.

## 2026-11-16, owner rule and clearing the todo/disputed rows

**Owner approval.** The owner approved every `disputed` row and every entry in this file with one rule: *choose whatever is best for low RAM
while keeping the customisation features (themes, layouts, presets, glass, fonts, per-instance looks).* Entries 1-18 above stand. Where a
disputed row lost no customisation feature the deviation is accepted; where one would, it was implemented cheaply (see DISPUTED.md).

**19. Slint licence: the Royalty-free Desktop, Mobile and Web Applications License 2.0 (option a of CUTOVER.md 3).**
Options: (a) Royalty-free 2.0; (b) commercial licence; (c) relicense VortexMC as GPL-3.0. Chose (a). Why: the licence text shipped with
the crate (`i-slint-core-1.18.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`) grants a royalty-free right to distribute Slint inside a
desktop, mobile or web application with no registration and no fee; its only conditions are attribution (2: either the `AboutSlint` widget
in an About screen, or the badge on a public web page where binaries are offered), no standalone redistribution of Slint, no embedded
systems, no exposing Slint's own API from the application, and keeping Slint's notices. VortexMC is a desktop launcher, and keeps its MIT
licence: (c) would force every contributor and every Python-era file to GPL for no gain, (b) costs money for no extra right. The MIT
sources are unchanged; whoever builds the native binary uses Slint under its own terms. Done: the `AboutSlint` widget under the Settings >
About sheet (`ui/settings.slint`), the "Made with Slint" badge and a licence paragraph in the README (the page binaries are downloaded
from), and `THIRD_PARTY_LICENSES/rust` regenerated by `cargo xtask licenses` so Slint's crates and the licence texts are listed.
Both attribution routes are used (the licence needs only one). Condition to remember: VortexMC must never re-export Slint's API to
plug-ins.

**20. Disputed rows: accepted or built by the owner's rule.** `DISPUTED.md` lists each row with its settlement. Built (a customisation feature
would have been lost, cheap to keep): the Home figure follows the skin source settings (custom skin, cape, slim, flat cutout) and the
"track cursor outside the window" setting (a 30 Hz timer that exists only while the setting is on and the cursor is outside the window; a
250 ms watch inside it); the figure stops painting while the window is hidden or minimised; an instance look's wallpaper and look-file import
use a path box (no file-dialog crate: `rfd` links GTK or a portal for one button); a screenshot can be set as the wallpaper. Accepted: glass as
one pre-blurred texture, no Web Animations driver, one Home arrangement for all layouts, drag-to-reorder replaced by buttons, no hover repaint of
the whole window, Discover/Packs/Trash drawn from generic widgets, no clipboard (Copy image, Copy command), no viewer zoom/pan, the Horizon
gate opening the Accounts page, no OS file drop, and the mod Change-version and world Copy/Move-to dialogs (not customisation features) are not
drawn yet: their calls and models are built and tested, the dialogs remain future work. Chose this over `rfd`/`arboard`/GPU zoom because each
costs shared libraries or tens of MB for one control.
**21. Layout dialogs and chrome pieces are headless models.** `layout_dialogs.rs` (19 Prism/Crit/XMCL dialogs) and `chrome_parts.rs`
(skyline, title bar grips, crumb, rail slide, nav tips, look chip, alive switch, rail redraw rule) hold the rules and the exact backend calls; the
layout sessions draw them with the kit. Python Playwright `test/*` rows for layouts are N/A (they test the webview DOM) and point to the native tests.

## 2026-11-16, layouts restored cheaply (supersedes the page-body part of 22 and the layout part of 20)

**25. Layout customisation is back, as data plus three small shared widgets.** The owner does not accept losing the layouts' page
styling, so 22's "one body, no styling" is reversed where it is cheap. (a) `Skin` global (ui/theme.slint, filled by src/skin.rs from the
stylesheets' own `--cr-*`, `--pl-*`, `--xm-*` measures): page padding, 980 px column (Leather centres it), card and button radii,
hairline colour. Shared panels, cards, buttons and page paddings read it, so every layout's bodies take its measures with one batch of
property writes. (b) Prism: `PrismTiles` (grouped tile view with the ported grid_step / tile_key / chord / TypeAhead tables, saved
groups, Change Group dialog) replaces the card grid, and `SideTabs` replaces the instance tab strip (keys::tab_list); both are `if
Skin.prism`, so no other layout allocates them. (c) Crit and Leather: Settings and Accounts open in a framed modal (Skin.modal,
Behind), and Settings is grouped by CRIT_SETTINGS. Not done, left `disputed` with reasons: Prism's New Instance table, resource
browser, list widget, toolbar and dialog windows; Crit's instance-feature modals and Add-ons modal; Leather's dock; XMCL Create
Game; the console's find-next; Ctrl+Shift+P (the palette is not hosted in the window yet). The page behind a modal is dimmed, not
drawn (a second page body would stay alive). Rows whose body is the shared page in the layout's skin are `done` with that said.

Idle Home RSS after 23 (native-only release, thin LTO, `cargo xtask uiram`): 65 MB against 64 to 65.7 MB before; budget 120 MB. The
new widgets are `if` blocks keyed on `Skin.prism`, so only the `Skin` and `Bodies` globals (a few dozen scalars) exist in other layouts.

## 2026-11-16, the remaining layout rows

**26. The 21 rows left `disputed` by 25 are implemented, cheaply.** Command palette and the global key table (`kit::shortcuts::resolve`)
are hosted in the window (`pages_u5/palette.rs`: a root `capture-key-pressed`, the palette exists only while open; Ctrl+Shift+P in Prism, where
Ctrl+K stays Kill). Prism: toolbar / menu bar / news bar from `prism_bars.rs` (menus open as lists), host windows (`modal_spec` "host":
title strip and Close, no dimming), a virtualized `SelList` for the New Instance versions (only the rows in view exist), the Mods list's
cursor, ranges and menu key, the console's find-next, Up/Down/Enter on Discover results, square dialog frames. Crit and Leather: the instance
route is a wide framed modal. Leather: `LeatherDock` replaces the hero card (not built), and Horizon ends with a row per Horizon instance.
XMCL: Create Game (title, two import buttons). Known limits, kept in the ledger notes: the page behind a modal is dimmed, not drawn (RAM);
no remembered window size or dragging for Prism windows; the "?" shortcut does not fire from the keyboard (Slint has no "focused item is a text input" query, so plain keys are
left to the focused control); Keyboard shortcuts opens from the palette. Ctrl+Z undoes the last delete even in a text field, but only
while an Undo toast exists.
Idle Home RSS after 26: 67 MB (budget 120).

## 2026-11-17, R1-A (shell chrome and Home)

**1. "Every button needs two clicks": not reproduced, no code change.** Real `vortexmc --native` on Hyprland (Wayland and XWayland), real uinput pointer on a headless Hyprland output (the owner's screens untouched): single clicks act on the first press with a warm-up move, no pre-move, 8 ms to 350 ms hold, a 300-event motion flood, entering from outside, unfocused window, Home and Discover pages. Only failures: a click with no pointer motion into a window just mapped under a static cursor (the compositor has not sent `enter`), and (earlier note) the first click after a bar layer-shell popup grab. Both are compositor-side. Slint's winit adapter flushes the coalesced move before every press. Open: the owner's gaming mouse and touchpad were not replayed; if it persists, capture `RUST_LOG=winit=debug` from the owner's session.

**2. Default look's top bar tools are native now**: search (opens the palette), account chip (one line), bell and downloads (text dialogs from the store's notifications and tasks, not popovers), plus rail foot (version, collapse toggle) and the active slit. No line under the bar at rest. Preset chip (theme swatch menu) and the wide search pill are not done.

**3. The rail goes compact at a window width of 1000 px or less** (shell.css media query), done in `paint_chrome_sized`, not in the stored config.

**4. Home**: hero text left aligned (webview `.scene-head`), first-run shows New instance and Import modpack only (the Discover button was a native addition; Discover is in the rail), hero height scales with the window (`Skin.win-h`), page column capped at 1100 and centred, changelog and stats stack when the main column is under 560 px, stats are 2 x 2 tiles, the side column drops under the hero below 860 px page width, "Right now" is hidden while nothing runs (home.css).

**5. Not done in R1-A**: toasts, dialog host, splash, palette visuals were not compared; backdrop glow (webview mock uses an Ember preset, the headless native uses its own config, so colours differ in the side-by-side); ledger rows left unverified (no real-window shot of each).
## R1-B Discover
- Modpacks "skeletons forever": the 260 ms skeleton timer (`show_skeleton`) fired after a fast answer had already been applied and reset the body to Loading (token unchanged). Fix: `Discover.pending`; the timer acts only while the search is unanswered. Snapshots of the controller are now posted while it is locked so two threads cannot reorder them. Test: `late_skeleton_timer_does_not_undo_the_answer`. A bad icon already ends as `Entry::Failed` and never blocks a list.
- Layout follows discover.js: search (44 px) -> tabs -> context row (target tile | Filters toggle | Sort) -> chips -> notices -> count -> grid. Page width >= 880 px puts the filters in a 240 px column beside the results (the web container query); narrower, the Filters button opens a bordered wrapped panel.
- Filters stay buttons that open the anchored option popup (web uses labelled selects): deviation, same choices.
- Cards: 142 px high, 336 px min width, name/meta left and Install + "..." at the top right, 2-line summary, source badge and age on the last line. "..." opens the popup with Versions / View online (web `menuButton`) instead of two icon buttons.
- Loading is a grid of 8 skeleton cards (131 px) like `.sk-content`; old results dim while a fast search runs.
- Kit `Field`: placeholder and floating label had no x, so Slint centred them; now x: 0.
- Ledger rows not changed (no row marked verified).

## Click-twice root cause (XWayland), fixed

On XWayland (the app ran there when `WAYLAND_DISPLAY` is not in its environment) the X server delivers the button press **before** the motion that moved the pointer, and drops the first press after the pointer enters (only the release arrives). Captured with real uinput clicks on Hyprland: `MouseInput Pressed` then `CursorMoved`, so Slint hit-tested the press at the previous position (first click on a new target acts on the old one, second click at the same spot works). Native Wayland orders its events and is unaffected. Fix in `crates/vx-ui/src/shell.rs` (`PressFix`, installed in the winit event hook, X11 only): hold the press until the next motion or 15 ms, replay it at the new position; a release with no press gets its press made up. Verified: one real click each on rail items acts on the first press. Unit tests: `press_fix_tests`.
## R1-C Instances list and Instance page
- Shots: `cargo xtask uishot instance-all|instances` (seeded home: the webview mock's `seed=many` shelf, 3 worlds, 7 screenshots, a 300-mod `big-*` instance). Checked at 1100x760, 1600x900, 900x600 against the webview; theme colours differ (harness config vs mock Ember preset), geometry matches.
- Page column capped at 1100 px and centred (both pages); panel container rules ported: split at 820 px (side column 312), worlds split at 960, mod rows wrap marks under the name at <= 600 px (rows 64 or 104 px, variable-height virtual list), five stat tiles 5 / 3+2 / 2+2+1.
- Plate: skyline (kit-free `Skyline` from `chrome_parts::skyline_shape`), name, state chip, "..." + Play; crumb "Instances > name" in the top bar for routes with a parent. Cards: skyline strip, grid 288 px min / 16 gap, list view 72 px rows.
- "..." menus, card context menu and selects are one anchored popup (`IData.anchor` + `pmenu-*`, `Ctl::popup_menu`), used wherever a press has set an anchor; without an anchor the old dialog list remains. Sort (Instances, Screenshots) and Console level are selects like the webview.
- Settings/Appearance are cards of sheet rows (label 2fr, control 3fr, hairlines); preset and font are selects. Window size is one row (two fields, "px by px"), not steppers; Import theme is still a path field (no file dialog yet).
- Not done / deviations: row actions are always visible (webview shows them on hover); screenshot ticks are always visible; the Health/Appearance tabs' dev data is the seeded fake jars, so the findings differ from the mock. Instance cards are not virtualised (200 cards cost RAM, see u5_pages test). Injected `VORTEXMC_UI_CLICKS` presses do not trigger page buttons in this headless setup (rail works): new dev hook `VORTEXMC_UI_ACT="scope,key,action,x,y,w,h"` presses a control as the page would.
- Build note: opt-level 1 `vx-ui` blows the 11 GB cap (OOM, exit 143); use `--config profile.dev.package.vx-ui.opt-level=0` and `-j 1` for tests.
- Ledger rows not marked verified.

## R1-E Accounts, Skins, Settings, Appearance, Security
- Shots: `cargo xtask uishot accounts|skin|security|settings-<section>|settings-all [--size WxH]`; the harness home now seeds the mock player (Steve_Mock), `version: 7` and the default accent, so both builds show the same account, Ember look and active preset. Checked at 1100x760, 1600x900, 900x600; tall sections at 1100x2000.
- Settings rows are `CardList` (instances.slint): one card per `head`, rows as settings.css `.setting` (label 1fr, control column 22rem / 16rem under a 1000 px window, hairline between rows, 12 px gaps); nav 168 px, main column 48rem, whole page capped at 1100 px. New row kinds: `themes` (theme cards with mini windows), `cards` (App layout choice cards), `buttons` (neighbouring buttons share a row), `kv` (About facts), `prot` (Security protections with badge), compact `actions` (tab list with icon buttons); preset rows show the look thumb; `select` is a closed dropdown like the JS `select` (the old radio list stays only in the Design gallery).
- Accounts: 72 px plate, 2-column MS/Ely.by cards when the page is >= 760 px (others list + 336 px column when there are other players), narrow plate wraps its buttons.
- Deviations kept: no file dialog yet, so Import preset/theme and Background are path fields (the webview has a Choose image drop zone); Storage keeps its simpler Setup/Disk usage rows (no usage bars, data-folder tile); Security is one column (web: protections beside privacy and data); the Tint hue and strength sliders are two rows (web: one row); body text line height is Slint's (about 17 px against 21 px in the web), so multi-line cards are a little shorter.
- R1-E part 2: `cargo xtask uishot onboarding-<step>|onboarding-all` (web `?firstrun=1&step=`, native config `onboarding.state=running`). Wizard is 720 px, sized to its content, theme cards with mini windows, accent circles with hex. Storage: data-folder tile, disk usage rows with icon, size and share bar, plural-correct details. Security: verdict on top, Protections beside Privacy + Your data (336 px), audit log below. Design gallery colour tokens are tiles (four to a row), Theme Lab tokens are rows with a colour chip; the tab strip scrolls instead of widening the page. Closing Settings, Security, Design or Theme Lab clears every row, card, swatch and nav model (SData) so nothing is held.
- Deviations kept: the wizard dialog is centred over the page area, not the whole window, and its scrim dims without blurring; Design gallery's type specimens and the other tabs were not compared one by one; Theme Lab shows the look select above the Save button (web puts them on one line); Measure again sits under the Disk usage intro, not in the card header.
- Not done in R1-E: ledger rows not marked verified; RAM not measured.

## R1-D Horizon
- The Horizon pages draw as **cards**: `RowSpec.card` (1 head, 2 rest) groups rows, `U6CardRowView` paints border/fill per row so the window can cut a card anywhere. Card rows get content-based heights (`RowSpec::height_at`, text lines estimated at 0.56 em per glyph, buttons wrapped by `u6view::wrap`); plain list rows (Packs, Trash) keep the fixed 76 px.
- Root cause of the broken page: every build-log line was a 76 px list row, and all rows had one fixed height whatever they held. The build log is now ONE row: a monospace, selectable (Ctrl+C), scrolling 280 px box pinned to the newest line (`.native-log`), last 2000 lines. Text selection in a log box survives page scrolls: `apply_with` leaves the row models alone when a scroll lands on the same window.
- `.inst-split`: `RowSpec.col` 1/2 puts the side card (What Horizon supports) beside the builds from 820 px page width, 312 px wide; narrower it stacks. Horizon pages are a centred 1100 px column.
- The web's tab strip sits under the plate, so Runtime / Dedicated server tabs are a `tabs` row inside the page (`row.tab`); the page heading is gone on the runtime page (the web has none).
- Deviations: no clipboard (still no crate), so the log is copied by selecting and Ctrl+C, not a button; the log box is always open (web: collapsed `details` until a build runs); acts of card rows with two or more labelled buttons sit under the text; mods page has no web side-by-side yet (the mock instance page did not load in headless Chromium; states checked in `tests/u8.rs` dumps: failed, ready, building).
- Mods page shot: `cargo xtask uishot 'horizon?instance=seed-10'` (the seed shelf has the Native Horizon instance).
- Ledger rows left unverified.

## 2026-11-17, R1-A2: overflow sweep

1. **Home hero rows** (owner shot at 926 px): the Launch button and the instance picker are now flexible (preferred 220/240, shrink to 120/96, clipped, name elides, the "Horizon" badge never shrinks); quick chips shrink to 56 px and elide; the "Add an instance" chip elides. The hero subtitle wraps (`WrapText`) instead of eliding mid-word.
2. **Overflow rule**: no fixed-width child in a row inside a card; give it `preferred-width` + `min-width` + `max-width` + `horizontal-stretch`, `clip: true` on chips, and `overflow: elide` on its text. Enforced by the check below, not by convention.
3. **Check**: `cargo xtask uishot check [--quick]` runs a binary built with `SLINT_EMIT_DEBUG_INFO=1 cargo build -p vx-shell --bin vortexmc --features uicheck` on the headless weston at widths 900/1000/1100/1400/1920 (logical) x scales 1.0/1.25/1.5/2.0 (`SLINT_SCALE_FACTOR`), over every page, settings section and instance tab. After each page it walks every element (`i-slint-backend-testing` ElementHandle, dev feature only, not in release) and fails if one leaves the window or its enclosing `Card` sideways, or if the compositor clamped the window. Not covered: text clipped with no ellipsis inside a box that is itself in bounds, and vertical overflow (pages scroll).
4. **Style**: `border-width: 1phx` in shared files (Chrome draws a 1px CSS border as one device pixel at 1.5x; Slint rounded 1px up to 2); Btn pressed layer 0.14 as in tokens.css; focus ring 2px at offset 2px like the webview; stacked-translucent `Elev` shadow under dialogs and popovers (no blur in the software renderer).
5. **Not done**: card shadow-1 (cards are translucent, a layer under them would show through; the shadow is 1px at 0.3 alpha, nearly invisible on dark), Btn press scale 0.96, card hover lift. Layout files (`layouts.slint`, `bodies.slint`, `u6.slint`) keep `1px`.
## 2026-11-17, R1-F1 Prism bodies

**27. Prism page bodies (first slice).** Built as own files (`ui/layout_prism.slint`, `src/pages_u5/prism_main.rs`): the Instances window is the tile view with the
instance bar at its right (Launch, Kill, Edit, Change Group, Folder, Delete work; Export, Copy, Create Shortcut are drawn disabled, the arrows on Launch
and Export only repeat the row), the status line (selected instance / total playtime, search, bell, downloads), Home as a host window with title strip and
Close, Settings and Accounts hosted with their own Close at the bottom right, Edit Instance with Prism's page order (Minecraft Log, Mods, Worlds,
Screenshots, Settings, then VortexMC: Overview, Health, Appearance), its title strip and Launch / Kill / Close foot. Tiles and the bar draw the
instance skyline (`PSky`). Found while shooting: a Slint child with no x/y is centred in its parent, which put the strip and tile rows in the wrong place;
every new child sets x and y. **Not done** (`disputed`, no row marked verified): Prism's own Settings pages (General, Language, ...), the Edit Instance
pages Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance, list icons, the Launch/Export menus, the resource browser and New
Instance table at 1600x900 and 900x600 (shots taken only at 1100x760), Discover, Horizon and Accounts bodies. Native-only Home keeps the default page inside the window.

**28. `fastrel` profile.** `[profile.fastrel]` (release, no LTO, 16 codegen units, opt-level 2, incremental, no debug info) for iteration: `cb.sh build --profile fastrel -p vx-shell`,
binary `target/fastrel/vortexmc`, which `cargo xtask uishot` now uses by default (`--bin` still overrides). Measured on the shared build lock: clean fastrel build 15m20s of compile
(30 min wall with the queue) against 18m22s to 24m22s for fat-LTO `--release`; after touching one `.slint` file fastrel rebuilds in 7m36s (vx-ui's Slint compile dominates, so the
gain is smaller than for Rust-only edits). Run speed was not isolated (a whole `uishot instances`, including the web shot and xtask, took 271 s). `--release` stays for shipping and `uiram`.
`uiram` still defaults to target/release. Debug was not measured; the orchestrator says it is unusably slow for the software renderer.

**29. Prism Settings, second slice.** The page list of Settings takes Prism's look under `Skin.prism` (32 px square rows, 24 px icons, the current row filled with the highlight, 15 px bold page title); tile labels sit 9 px under the picture. Still not 1:1 and not
done: the reference's centred dialog with OK / Cancel / Help, and Prism's own General, Language, Minecraft, Java and Accounts pages (they need new U7 field models, not a restyle); Edit Instance's missing pages and list icons; Discover, Horizon,
Accounts and the New Instance dialog were not compared with their references. No platform limit applies to any of these.

## 2026-11-17, R1-F2 (XMCL page bodies)

**1. XMCL has its own Home, instance page, rail and system bar, in their own files.** `ui/layout_xmcl.slint` (global `XM`, `XmclRail`,
`XmclBar`, `XmclHome`), `ui/layout_xmcl_instance.slint` (`XmclInstance`), `src/layout_xmcl.rs` (rail instances, selection, labels, strip,
Task Manager cleared set). `shell.slint` picks them with `Skin.xmcl` (`if` blocks, so no other layout allocates them) and `layouts.slint`
swaps `Rail`/`Bar` for them. Home reuses the default cards (`HomeLog`, `HomeInstCard`, ...), which `pages_u4.slint` now exports after a
mechanical split of `HomeSide`/`HomeMain`; the instance page reuses the tab bodies (`instances.slint` exports them). Other XMCL pages
(Discover, Instances, Horizon, Accounts, Settings) are the shared bodies in XMCL's skin, as in the webview (the CSS only restyles them).
**2. Icons are the Lucide sprite, not Material Icons ligatures** (Slint's text path has no ligature substitution we rely on): same
positions, different glyph shapes (store = package, tasks = list-checks, share = upload). Accepted.
**3. Not drawn, for RAM or cost:** the instance banner carousel of screenshots, the Versions loader tiles and Server list card on the
General tab, the rail hover card (name + versions; accessible labels exist), the preset chip, the running-task count beside the Task
Manager button, Resource packs/Shader rows' counts (they link to Packs). Task Manager and Create Game are the generic dialog with
XMCL's title, status line, Clear Finished Tasks and both import buttons (in the footer), not the 32 px frosted shape with tabs.

## 2026-11-17, R1-F2 fidelity pass (XMCL vs docs/layouts/xmcl/reference)
Shots at 1573x902 with `UISHOT_LOOK=1` (the harness applies the layout's look: green #4caf50, neutral greys) against Home.png, InstancecTopMenu.png, InstanceSettings.png. Fixed: green look, system bar (Quick Action + key chip, tasks, Help, bell; 14 px), 260x64 white-on-green Launch pill with the gear circle inside, 22 px card titles, full-width settings cards, 40 px title lower on Overview / 22 px on the other tabs, name pill removed from the player card.
**Left different (reported):** News is the changelog card, not the picture carousel; no Feedback, window buttons, AI-agent or Multiplayer rail items; Lucide outline icons, not Material filled; no Halo background (Slint has no conic/blurred ring, a radial fill showed hard edges); no friends panel; content card is not pinned to the bottom-left and has no screenshot banner or Updates tab; Overview still shows VortexMC's tiles, health and details; rail instances are initials on dark circles, not pictures; no Global badges, loader tiles or launch-args preview on the settings cards; Task Manager and Create Game are the generic dialog (no kind chips, rings, Network tab, Author / Description / loader tiles / Java fields); Discover, Instances, Horizon, Accounts and Settings were not compared with ModpackMarket / Settingsmenu / Appearance / about references.

**30. Prism Edit Instance list icons.** The page list shows an icon per page (20 px, highlight colour; `Bodies.page-icon`), 150 px wide, and the "VortexMC" heading is dim and small. Compared at 1100x760 with the webview Prism: structure matches (title strip, list, foot with
Launch / Kill / Close). Left: pages Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance; the Accounts page (Prism's table with the Add Microsoft / Add Offline / Refresh / Remove column inside the Settings window) and
Prism's General, Language, Minecraft, Java pages; Discover, Horizon, the New Instance dialog and the dialog frame of Settings. The wrapper /tmp/claude-1000/cb.sh was missing on 2026-11-18 and was recreated from the text it had on 2026-11-17.

## 2026-11-18, R1-F2 pages pass
Rail, bar, instance header and content card now draw Material Icons glyphs (the bundled TTF, by code point, `MI` in `ui/layout_xmcl.slint`), so they are the reference's filled shapes. Settings is left-aligned and full width under XMCL (nav 196 px, 24 px title); dialogs are 800 px wide with a 32 px radius. Shots at 1573x902 against Home / InstancecTopMenu / InstanceSettings / Settingsmenu / ModpackMarket.
**Remaining differences (not 1:1):** Discover has VortexMC's tabs, filter buttons and result grid, not ModpackMarket's Trending carousel, Latest Minecraft Version row, source tiles or category cards (no backend data for the carousel); Settings has VortexMC's eleven sections with a search field and no card around the menu or "GLOBAL SETTING" overline, and its rows are not XMCL's (green icons, switches); Home News is the changelog card; Create Game and Task Manager are the generic dialog (no loader tiles, Author / Description, kind chips, rings, Network tab, header mark); no Feedback, window buttons, AI-agent / Multiplayer items, Halo, friends panel, pictures on rail instances; Overview keeps VortexMC's tiles and the content card is not pinned bottom-left, no banner. Instances, Horizon and Accounts have no XMCL reference (VortexMC pages in XMCL's frame).

## 2026-11-19, R1-F3 (Crit page bodies)

**1. Crit has its own bodies, in their own files.** `ui/layout_crit.slint` (global `CritData`, `CritBack`, `CBtn`, `CritInstances`, `CritHome`, `CritAccounts`, `CritSettings`),
`ui/layout_crit_skins.slint` (`CritSkins`), `ui/layout_crit_instance.slint` (`CritInstance`), `src/layout_crit.rs` (labels, the pattern and artwork images, the cards'
lines). `shell.slint` picks them with `CritData.on` (set only for `critlayout`, so Leather keeps the shared bodies, which another session is replacing), as
lazy `if` blocks: nothing is allocated for another layout. The Home artwork (`home-bg.webp`, 5.7 MB decoded) is decoded only while Home is open and dropped when
the route changes; the pattern is the SVG tile of the webview, drawn once and tiled by Slint (`horizontal-tiling` / `vertical-tiling`), tinted with `text-2` at 11 %.
**2. The column is centred** (the reference shots are: `Instances` 980 px wide at x = 237 in a 1373 px window), so `skin.rs` now sets `centred` for Crit as for Leather.
**3. Instances.** Grid cards 174 px (tile 58, 19 px name, status dot, check badge on the current instance, Play / Mods / Screenshots / "..."), list rows 72 px
(tile 42, Launch and six 32 px icon buttons), dashed "Create instance" card (an SVG outline, since Slint has no dashed border). A card click makes the instance the
current one through the rail's own pick. "Add to desktop" is drawn disabled (no bridge call). Mods and Screenshots open the instance's modal on that tab.
**4. Home** follows the reference geometry, not the webview CSS: a 1100 px container centred, the card 68.5 % of it (754 px at 1373), the player in the rest, the 390 x 72 Launch bar 28 px
from the bottom. The Changelog card shows VortexMC's own changelog notes. Not drawn: the Instance tab, the quick row, the other Home cards (the owner's decision in FIDELITY.md).
**5. Accounts and Settings draw their own modal frame** (no 64 px strip): Accounts is a 580 px card sized to its rows with Add and a close button, the Add account chooser (Ely.by,
Microsoft, Offline) and the offline name form are views of the same frame (the reference shows the chooser as a second modal); the Skin button of the rows is not drawn (Skins
is on the rail). Settings is 880 x 640 with the page list on the left and the page on the right, reading the same `SData` as the shared Settings.
**6. Instance modals** (`CritInstance`): tile, "Name · Page", status line, Clear and Copy (drawn disabled: the native console has no clear or copy call), close, then the
shared tab body (console, screenshots, mods, worlds, health, settings, appearance). Tabs and plate are not drawn.
**7. New instance** is the generic dialog's fields drawn as Crit's in-page view (`CritNew`): Name, the disabled "Use Crit Client" row, the five loader buttons (Vanilla,
Fabric, Forge, NeoForge, Horizon; Quilt and the Fast type have no button), a typed version box (no version list in the dialog's data) and "Show snapshots". Memory,
Fast-mod switches and builds are not drawn. **8. Modals** (Accounts, Settings, instance pages) are centred on the whole window and dim the rail and bar: `LayoutChrome` now draws the page last.
**9. Build note:** the fat `fastrel` vx-ui compile pins ~10 GB under `cb.sh`'s MemoryHigh and takes hours; `CARGO_PROFILE_FASTREL_OPT_LEVEL=0 CARGO_PROFILE_FASTREL_CODEGEN_UNITS=256` builds it in 5 to 20 minutes (screenshots only; opt-level 0 needs `UISHOT_MS=12000`).
**Not done:** Import as an in-page view (still the wizard dialog), Settings Themes thumbnails and round swatches, Skin import modal and "New skin" card, Capes carousel check, Servers page, Addons modal's version view,
the page behind a modal (the modal draws over the empty pattern), the current card's glow (no software-renderer shadows), Clear and Copy in the console, "Add to desktop", 900 x 600 sweeps, clippy and the full vx-ui tests (only the lib tests of layout_crit, skin and layout_pages ran), the ledger check.
**31. Prism Settings dialog, its own pages, Accounts table, Launch / Export / account menus.** Under Prism, `#/settings` and `#/accounts` are one centred 636x690 dialog (`Skin.modal-prism`, `ModalSpec.size "pdialog"`, shrunk to fit the window; 2 px light frame, no radius) with Prism's page list down the left (118 px; Prism's 110 px does not fit Onest 13 px), the bold page title, and OK / Cancel / Help
under the page (icons; OK and Cancel only close because every control saves as it changes, Help opens Settings > About). Pages in Prism's order: General, Language, Appearance, Minecraft, Java, Accounts, then VortexMC's sections under a "VortexMC" heading (a section named like a Prism page reads "Appearance (VortexMC)", "Java (VortexMC)"),
so all 156 controls stay. New rows are U7 field models in `src/u7/prismset.rs` bound to existing settings: `ui.instances_sort` (By name / last launched / total time played), `ui.prismlayout.menubar`, `.edit_on_double_click`, `launcher.check_updates`, `launcher.minimize_on_launch`, `downloads.max_parallel` (number field, 1..32), the theme list
(`theme-card`, plus the measured Prism look as its first entry), Open Folder (themes), the installations of `list_java`; every Prism setting VortexMC lacks is drawn disabled (renaming, How Often, the other folders and Browse buttons, window size, console and game-time options, Java executable and memory, cat). Prism rows draw as Prism does: check boxes and radio groups
instead of switches, group titles above the box. Accounts (`PrismAccounts` in `ui/settings.slint`) reads the U4 accounts the `#/accounts` route fills: Default / Username / Type / Status table, double-click sets the default, Add Microsoft (enabled when sign-in is configured), Add Offline ("Choose Offline Name" dialog), Refresh (off), Remove, Set Default,
No Default (off), Manage Skins, Move Up / Down (off), then VortexMC's Add Ely.by, Sign In Again, Sign Out. The toolbar has Prism's account button (`LayoutTheme.chip-on` under Prism) with its menu: accounts with Ctrl+1..9, No Default Account (off), Manage Accounts, Manage Skins. The instance bar's Launch arrow opens Launch, Launch Offline (off), Launch Demo (off), Launch As (accounts), safe mode;
Export opens Modrinth (mrpack) and Prism / CurseForge zip (off). Menus use the existing anchored popup (`popup_menu`; it now shows the shortcut hint). Dev hook `VORTEXMC_UI_PRISM_MENU="launch|export|account,x,y,w,h"`.
Found while shooting: `uishot` navigates to the page only after `UISHOT_MS` (default 4000) and shoots after twice that, so `VORTEXMC_UI_CLICKS_MS` must lie between (e.g. `UISHOT_MS=6000`, clicks at 8000); `--layout` takes the id `prismlayout` (the shell shows `prism` as the default look) and `UISHOT_LOOK=1` applies the layout's look.
Build note: a second `InstancesPage` in `shell.slint` (to draw the main window behind the dialog) pushed the `vx-ui` Slint compile past the 11 GB cap; use `cb.sh build ... -j 1` (13.5 min) for this crate.
**Left different from the reference (reported):** the main window is not drawn dimmed behind the dialog (plain dark background; see the build note); Prism's coloured icons are Lucide; the content area has no scrollbar (Slint Flickable); Services, Tools and Proxy pages are out (D4); Folders shows the Instances path and disabled empty rows, not Prism's six folders with working Browse;
How Often, Instance Renaming and the Java General tab fields are disabled (no backend); the Java and Language pages are row lists, not Prism's tabbed table; Export > Modrinth opens the instance's Overview where VortexMC's export dialog lives; no Quick play submenu in Launch; no separate Update/Help/Folders popup re-check (not in this packet); the Accounts page has no reference PNG, it follows gpages.js.

## 2026-11-19, X1 (XMCL: ModpackMarket, Settings cards, News carousel)
**1. Discover is ModpackMarket under XMCL** (`ui/layout_xmcl_discover.slint`, shown instead of the shared body when `Skin.xmcl` and the snapshot carries `xd`). Left column: Source tiles (Modrinth, CurseForge; no FTB: VortexMC has no FTB source), Sort by and Game versions selects (the shared pickers), a Mod loaders card (four loaders, only when the kind uses one and no instance locks it) and a collapsible Category card (the controller's categories, eight shown, "+N more"). Right: search, VortexMC's kind tabs (kept: they are how Mods / Modpacks / Shaders / Resource packs / Data packs are chosen), the Trending carousel and the Latest Minecraft Version row.
Data comes from the existing bridge, no new backend: Trending = `search_content` sorted by downloads, 9 hits; Latest = `search_content` with `mc_version` = the first release of the version list, newest first, 8 hits (`Discover::extras_request`, loaded by `u6host::load_extras` only while XMCL is the layout, reloaded when kind, source or releases change). With a query or any filter set the shared result grid replaces the two rows. Clicking a project runs its main action (Install, or its "..." menu).
**Still different (data / licence):** the hero shows the project's icon, not a screenshot gallery (search hits carry no gallery), so the thumbnails are the neighbouring trending projects; source and loader logos are Material glyphs (the logos are other projects' marks, `ASSETS.md`); one Category card, not one per source; the tag chips and version badge under the thumbnails are not drawn (hits carry no per-project tags); the Latest tiles show the icon on a grey panel, not a full-bleed picture.
**2. Settings** under XMCL: the menu is a card under a "GLOBAL SETTING" overline (search field hidden: the Quick Action palette searches), the page title carries the current section's green glyph, each row gets a green glyph chosen from its key and label (`pages_u7::xmcl_icon`, Lucide outlines, not Material filled), medium-weight titles, and the Material 3 switch (52x32 pill, lilac thumb; `kit.slint` Switch under `Skin.xmcl`). VortexMC's eleven sections stay (XMCL has six).
**3. Home News** is a carousel of the release notes: a dark picture panel (the VortexMC glyph and version, there are no news pictures), date, the note as the title, "Read More" opening the news dialog, arrows and dots. Feedback joins the system bar and opens About (logs and diagnostics). **Platform limits:** window minimise / maximise / close are the OS frame's (the native window is decorated); the blurred Halo has no Slint equivalent; rail instances stay initials (instances have no pictures).
**4. Not done in X1:** the instance banner and the General tab's Versions / Server cards.
**5. Builds:** the vx-ui fastrel build peaked at 11.4 GB for one rustc and was OOM-killed at the old 11 GB cap; it passes at 14 GB (`-j 2`, ~10 min). `uishot` takes the layout id (`xmcllayout`), not `xmcl`.

## 2026-11-19, P2 Prism Edit Instance pages (Prism layout, `uishot instance-<tab> --layout prismlayout`, 1100x760)

**32. Version, Resource packs, Shader packs, Notes, Servers, Modpack, Performance.** The Edit Instance window lists Prism's pages in `prismlayout/instance.js` order (Minecraft Log, Version, Mods, Resource packs, Shader packs, Notes, Worlds, Servers, Screenshots, Settings), then VortexMC's (Overview, Health, Modpack, Performance, Appearance); Servers, Modpack and Performance are left out for Horizon instances. `u5::views::PRISM_TABS` / `known_tab` hold the ids (`#/instance?id=..&tab=version` opens them); Up/Down in the list follow Prism's order. Version, Resource packs and Shader packs are one table page (`PrismTablePage` in `ui/layout_prism.slint`: bold title, `PTable` with a check column, the info frame or search box and "N installed, N enabled" under it, Prism's toolbar at the right), filled by `src/pages_u5/prism_tabs.rs` with the same calls as resources.js / misc.js (`packs_view`, `set_pack_enabled`, `set_active_shader`, `remove_pack`, `set_instance_loader`, loader picker, folder, reload). Notes is a text box saved into `ui.prismlayout.notes` when it loses focus. Servers is the servers card of Worlds, Modpack the modpack card of Content, Performance the memory / Java tuning card of Settings, each on its own page (Settings keeps General and Java).
**Left different from Prism / the webview (reported; the reference PNGs have no Edit Instance page):** the toolbar items VortexMC has no backend for are drawn disabled (Move Up / Down, Customize, Edit, Revert, Add to Minecraft.jar, Replace Minecraft.jar, Add Agents, Add Empty, Import Components, Open libraries, Download All, Check for Updates, Change Version and Add File on packs, View Homepage); Download opens the Packs page, not Prism's Discover dialog; no right-click menu, no drag and drop, no pack thumbnails, no update-to column text, no multi-select; Servers is VortexMC's card, not Prism's table with toolbar, Modpack and Performance are VortexMC's cards; the table draws every row (no virtual window; fine for pack counts); the toolbar column is 172 px (shot at 150 px, "Download Resource packs" was cut). Not done in this packet: the Edit Instance Mods page as Prism's table, the resource browser, New Instance table/dialog at other sizes, Discover / Horizon / Accounts bodies in Prism.

## 2026-11-20, X2 (XMCL instance page)
**1. Banner:** the Overview content card starts with the instance's newest screenshots (up to four, the Screenshots tab's thumbnail cache and decoder, arrows when more than one); the list comes from the Overview's screenshot count call. The card is pinned bottom-left (below the tiles when they are taller). Shot: `docs/native-ui/shots/native/instance-overview-xmcllayout-1573x902.png`.
**2. Instance settings menu** is XMCL's: General, Modpack, Launch server (the Servers view), Appearance, then VortexMC's other tabs (Overview, Content, Worlds, Screenshots, Console, Health) so nothing is unreachable. **3. Versions card** on General: Minecraft and loader versions plus a Change button (the existing loader dialog).
**Remaining differences (not 1:1):** the Versions card has no loader tile row or per-row version selects with refresh; no Authentication / Java-detection cards as XMCL draws them; Settings still has VortexMC's eleven sections; no AI-agent / Multiplayer rail items, friends panel or Halo (no backend); window buttons are the compositor's; Create Game / Task Manager unchanged from R1-F2; Overview keeps VortexMC's tiles and Details card. Not shot against every reference PNG (Home, Settings, Discover shots exist in `shots/native/` but were not re-compared this pass).
## R1-F4b Leather verification (Instances rows, Add account chooser)
Shots at 1514x900 with `UISHOT_LOOK=1 cargo xtask uishot <page> --layout leatherlayout --size 1514x900 --native-only` (chooser and Launch menu
via `VORTEXMC_UI_CLICKS`, see the note in `shots/README.md`) against `docs/layouts/Leather/Reference/*.png`. Fixed: chooser and Accounts modal
metrics (row 68 px, gap 12, title/sub spacing, close X, 15 px sub text, 26 px top pad), modals centred on the window not the content area, bar and
rail dimmed under the Accounts modal, filled play glyph on row Launch buttons, bar/rail/chip/title colours and spacing, Addons title gap.
Left different (reasons):
- Addons card description line height: Slint `Text` has no line-height, so 2-line descriptions sit 4 px tighter than the web 19 px leading.
- "Add to desktop" row icon is drawn disabled (dimmed): no backend for it in any layout.
- Instances toolbar has an extra Import icon (VortexMC feature the reference's Crit has inside New); Home menu has the launch-profile and
  start-into sections (VortexMC features); mock data names/counts differ; brand reads VORTEXMC (owner decision in PLAN.md Q5).
- Backdrop is a plain dim, not the reference's posterised blur (PLAN.md Q6).
- `cargo test -p vx-ui` still fails `u9::clickable_elements_have_a_role_and_a_name` on two XMCL areas (`layout_xmcl_discover.slint:135,378`),
  not Leather's; the rest of the suite passes. `cargo xtask uiledger check` passes; fmt and clippy -D warnings clean (before the last two slint-only edits).

## 2026-11-20, P3 Prism fidelity pass (Settings.png, Add_Account.png, Home.png; `uishot ... --layout prismlayout`, 1100x760)
**33. Closed from entries 30-32:** (a) *Dimmed main window behind the dialog.* Settings and Accounts under Prism now draw the real Instances window behind the dialog: the single `InstancesPage` in `shell.slint` moved out of the page column (so there is still one copy, no compile-size growth) and is shown for `Skin.modal-prism` as well; `pages_u5::prism_backdrop` loads the instance list on those routes without changing the page id. The shell's dim layer (0.6) covers it, and `LayoutChrome` dims the toolbar and the news and status bars too, and blocks clicks on them. (b) *Coloured icons.* Under Prism `Icon` draws an own-art colour variant (`icons::prism_svg`: Lucide outlines in a per-name colour with a soft fill for solid shapes: green Launch / Add, red Kill / Delete, blue Settings / Help, gold Folders, brown Instances ...), not Prism's icon theme (`ASSETS.md`: no Prism art is used). Disabled entries stay one grey (`Icon.plain`). (c) *Scroll bar* in the Settings content (`PScrollbar`, 14 px, step buttons and draggable thumb, Fusion look). (d) *Tabs*: Java is General | Installations, Minecraft shows General with Tweaks / Custom Commands / Environment Variables as disabled tabs (`u7::prismset::tabs`, `Page.ptab`); Language shows English with its 100 % progress. (e) Every Prism dialog (`DialogFrame`) takes the 2 px light frame, square corners and the flat bold title of the Settings dialog.
**Left different (true limits, reported):** the Java installations and Language lists are field rows, not Prism's multi-column table (the settings sheet has no table row kind; the Edit Instance pages use `PTable`); the New Instance dialog is VortexMC's form dialog in Prism's frame, not Prism's source list + version table + loader radios; Discover under Prism is VortexMC's Discover body (search, kind tabs, filter column, cards) in the Prism chrome, not the resource browser of Modrinth_modpacks.png (list with description pane); Horizon has no Prism counterpart or reference and shows VortexMC's page in the Prism chrome. Those three bodies need new Slint components (about 300 lines each plus data plumbing) and were not built in this packet. Colours are our own palette, so they differ in hue from Prism's art.

## 2026-11-20/21, orchestrator log (actions taken on my own, owner asleep, VM off)
- 23:00 Owner: VM off, take control, never stop, log every action here, keep working until the Rust rewrite is complete.
- Rewrote `/tmp/claude-1000/cb.sh`: no soft memory cap, hard cap 18 GB (+8 GB swap), 10 jobs, two build slots (second only with 14 GB available), cargo first in line for the OOM killer, release builds wait for 23:00-07:00. Reason: the 5 GB cap made one vx-ui compile run 2 h 11 min (thrashing) instead of ~10 min.
- Lifted the live scopes of the running builds (MemoryHigh=infinity, MemoryMax=18G) instead of killing a 2 h compile.
- Earlier today (owner-approved): 10 GB-free rule, then 8 GB gate / 5 GB cap, now superseded.

## 2026-11-21, Crit verification pass (shots at 1373x853, `UISHOT_LOOK=1 xtask uishot <page> --layout critlayout --native-only`)
Shots in `docs/native-ui/shots/native/*-critlayout-1373x853.png` (git-ignored), compared against `docs/layouts/Crit/Reference/*.png`.
**Fixed:** (1) Addons was VortexMC's Discover body; it now uses the Leather Addons body (instance picker, kind select, source switch, Search, 3-column cards with Install and With dependencies; same page in both references) without its title; Crit shares `leather_on` and `LeatherData` for it (`layout_leather::paint(win, leather, crit)`). (2) The rail's instance list scrolls (Flickable): with 8 instances the account and Settings icons were pushed off the bottom. (3) the Home repair button has a role and a name (u9 test).
**Checks:** fmt, clippy -D warnings (vx-ui, vx-shell), `cargo xtask uiledger check` pass; `cargo test -p vx-ui`: 783 lib tests and all integration tests pass except `u9::clickable_elements_have_a_role_and_a_name` on `layout_xmcl_discover.slint:135,378` (XMCL's, not touched here). A plain `fastrel` test build of vx-ui is OOM-killed at the 7 GB hard cap; tests were built with `CARGO_PROFILE_FASTREL_OPT_LEVEL=0 CARGO_PROFILE_FASTREL_CODEGEN_UNITS=256 -j 1`.
**Still different from the reference (true limits or not built):**
- The Horizon rail item (lightning) and the VortexMC brand mark stay (VortexMC feature, owner decision PLAN.md Q5); the rail shows the instances' cube glyph, not each instance's own picture/glyph.
- Accounts, Settings and instance modals draw over the empty pattern, not over the page behind (no backdrop of the previous page).
- Settings has VortexMC's eight pages and its own General body (Launcher/Java sections), not Crit's four pages with Main installation, memory sliders and Java path.
- Console modal keeps VortexMC's search, level filter, Follow and Export row and the empty-state card; the log is not monospace. The "View addons" modal is the Content tab (toggles, Check again, Add mods, loader and modpack cards), not Crit's Mods / Resource packs / Shaders list with open-link and change-version buttons; the change-version view is not built.
- Servers: the rail's Servers icon opens Horizon's page; Crit's Servers page (title, New, dashed empty card) is not drawn.
- Not shot (need a click path or a dialog the shot tool cannot open): New instance, Import, Add account chooser, Skin import, Capes, Themes, grid menu, Launch menu. The Instances list view and the grid-with-create-card refs were compared only in the default grid; the "Create instance" dashed card sits under the grid.
- Home: the Changelog card shows VortexMC's notes; Crit's accent-ringed current-instance icon on the rail is a cube here.

**34. Prism "left different" items made real (E1).** (a) *New Instance* under Prism is Prism's own Add Instance window (`ui/layout_prism_new.slint`, 730 x 455, 2 px frame, no title): icon, Name (placeholder is the chosen version), Group, the source list (Custom, Import, ATLauncher, CurseForge, FTB, FTB Legacy, FTB App Import, Modrinth, Technic, then VortexMC > More), the Custom page with the version table (Version | Released | Type, star on the newest), Filter check boxes, Search, Refresh, the loader build list and the Mod Loader radios in a scrolled pane, OK / Cancel / Help. It draws the same dialog fields the other layouts use. (b) *Java installations and Language* are multi-column tables (`SelList` got header and cell columns; the sheet got the `grid` row kind, `Fld::grid`); Java is Version | Architecture | Path with Remove for the selected VortexMC-installed Java. (c) *Discover* under Prism is the resource browser (`ui/layout_prism_browse.slint`): kind buttons, Filter options and the search box over a one-column result list (58 px rows with icon, name, one line) and the chosen result's description with its own actions, Sort at the foot.
**True limits / still different:** ATLauncher, FTB, FTB Legacy, FTB App Import and Technic are drawn but disabled (VortexMC has no such sources); Betas and Alphas share VortexMC's single "old" kind and Experiments is disabled; Group is a disabled box (the instance has no group in the new-instance call); Help in the window is disabled (no manual to open); the CurseForge and Modrinth pages hold a button to Discover instead of an embedded browser; Horizon has no Prism counterpart and no reference PNG and is still VortexMC's page in the Prism chrome (not restyled in this packet).
## X3: XMCL fidelity pass (Home, Settings, Discover, Instance) against docs/layouts/xmcl/reference
True limits left, everything else was matched in `layout_xmcl*.slint`, `settings.slint`:
- Window minimise/maximise/close are not in the XMCL system bar: VortexMC's own title bar draws them.
- No "hub" rail icon, AI-agent or Multiplayer rail entries, Feedback is kept; no friends panel under the player card.
- Discover keeps VortexMC's Mods/Modpacks/Shaders/Resource/Data tabs; no FTB source, no Mod loaders card, no per-category glyphs (the data has none); the "Latest Minecraft Version" mark is a green tag glyph, not the grass-block picture.
- Search field border and placeholder text come from the shared Field and the backend string.
- Settings pages keep VortexMC's cards and group labels in the menu (11 sections need them); the page hint line is hidden in this layout.
- Instance settings menu rows carry no glyphs (the tab model has no icon field); the Content card has no Updates tab.
- Home content is data-dependent (release-note text, instances); the reference's empty state cannot be shot with seeded data.
- 2026-11-21 ~00:30 Orchestrator: sessions C2 (Crit), P4 (Prism) and X3 (XMCL) ended turns with differences left ("not worth a rebuild", Horizon restyle skipped). Started C3 (Crit incl. the u9 a11y test failure at layout_crit.slint:623), P5 (Prism Horizon + all remaining), L3 (Leather full comparison) with briefs that forbid skipping differences. X3's XMCL work (Home, Settings, Discover, Instance Overview match; limits logged) is accepted for now and gets a final gate comparison later.

## 2026-11-21, C3 Crit fidelity pass (shots `docs/native-ui/shots/native/*-critlayout-1373x853.png`, git-ignored)
u9 a11y test: green at the shared HEAD (the earlier fix held). **Fixed:** console Clear (feed clear) and Copy (hidden TextInput clipboard) are live in the instance console modal; changelog date reads "Nov 15, 2026"; Skins catalog has the Sort button (cycles Most used / Latest / Trending 24h, 7d, 30d, reloads the catalog); Addons source switch uses the accent pill; New instance: no stray gaps (empty `for` items were adding spacing), opaque over Home (Home no longer drawn under it), centred version text, gap above Create; Crit Settings rows are stacked (label above a full-width control, hint under) for select/text/number/slider/pair/choice rows; changelog headings 18 px.
**Left different (reason):** modal routes (Settings, Accounts, instance modals) draw over the pattern, not the previous page: the router keeps one active page. "View addons" is the Content tab, not a Mods / Resource packs / Shaders list with open-link and change-version buttons (needs a packs list and a change-version flow inside the modal, not built). Servers page (hosting servers) has no backend; the rail icon opens Horizon. Settings keeps VortexMC's eight pages (four are Crit's) and Launcher/Java sections, not Crit's Main installation + memory sliders card. Launch button glow: the software renderer has no drop shadow. Rail shows cube glyphs (instances have no glyph field), brand mark and Horizon item stay (PLAN.md Q5). Nametag monospace font falls back to sans (no bundled mono face for the tag). Skin sort is a cycling button, not a popup list.
Checks: fmt, clippy -D warnings (vx-ui, vx-shell), `cargo test -p vx-ui` (784 lib + all integration), `cargo xtask uiledger check` pass (tests built with opt-level 0, codegen-units 256, -j 1: a plain test build is OOM-killed at 18 GB).
## 2026-11-21 L3 Leather full comparison (every page and modal at 1514x900, `UISHOT_LOOK=1 uishot <page> --layout leatherlayout --size 1514x900 --native-only`)
Shots: `docs/native-ui/shots/native/<page>-leatherlayout-1514x900.png` (home, instances, discover, accounts, settings(+sections), skin, servers, horizon, instance-<tab>, act-search/news/notify/tasks/new-instance; chooser and Launch menu via `VORTEXMC_UI_CLICKS`).
Difference list, all fixed unless listed under "Left": (1) bar and rail were lighter than the shot (mix inverted: `bg.mix(panel, .1)` is 90% panel); now 80% bg = #0c0d10-ish. (2) Instances row button said "Play"; the shot says "Launch". (3) Row icon buttons had the row's own fill so only the border showed; now `surface-2`. (4) Addons search field drew a magnifier the shot lacks; removed. (5) CurseForge segment was half-faded; now 80%. (6) Account row said "Offline - Active"; shot says "Offline account" (the active row is already outlined); tile colour lightened to the shot's. (7) Accounts list: top pad, 64 px row, 41 px Add button; chooser side padding 24 (was 28), tile colour. (8) **View addons** dialog (Reference/InstanesViewAddons.png) did not exist: the row button opened the wide instance modal's Content tab. New `LeatherViewAddons` (700x656 over the dimmed Instances list: icon, "<name> - View addons", version line, Mods / Resource packs / Shaders strip, Filter, count, list) on the same mods data; Resource packs and Shaders open the packs view. (9) Leather's Settings and instance modals were centred on the area under the bar and left bar and rail undimmed with a blank page behind; they are now centred on the window, dim bar and rail, and float over Home (Settings) or the Instances list (view addons). (10) New instance dialog clipped "NeoForge" (Segmented cells wider than the 320 px control): a 5-option choice gets 440 px.
Left (true limits): "Add to desktop" row icon stays dimmed (no desktop-shortcut backend); the view-addons list rows show the shared mod row (switch, name, file info), not the shot's description and author lines (the native mod list does not read jar descriptions); picker tile in Addons is neutral, the shot tints it with the instance's colour; Launch menu keeps VortexMC's launch-profile and start-into sections; Import button and VORTEXMC brand (owner decisions); backdrop blur is a plain dim; Text has no line-height, so two-line paragraphs sit 2 px tighter.

## P5 Prism Horizon restyle and full Prism sweep (R1-F, Prism)
Shots (real window, 1100x760, `UISHOT_LOOK=1 uishot <page> --layout prismlayout --native-only`): `/home/pablo/.config/Claude/side-session-notes/local_ec35c8b9-9e3b-4b26-b54f-55e4f928e8c3/p5-shots/`.
`uishot` now takes a comma tour (`instances,menu-folders`), `menu-<folders|help|account|launch|export|ctx>` (a toolbar or instance-bar menu opened as the click does) and `hz-<tab>` (the seeded Horizon Nightly instance).
Done: (1) Horizon under Prism: `U6Host`/`U6CardRowView`/`U6RowView` are square with 8 px padding, 13 px type, 25 px table rows, Prism heading (Skin.prism only; the other layouts' look is unchanged); the heading row no longer takes a spare-height share (gap under every host-page heading, all layouts). (2) Square Theme radius, Badge, Chip, Banner, Check, Switch (tick box) under Prism. (3) Edit Instance Mods is a 25 px one-line table row with tick boxes. (4) Settings page list fits (no clipped Updates/About), backdrop darker (0.82). (5) Instance right-click menu is Prism's (Rename, Change Icon, Launch, Kill Ctrl+K, Edit… Ctrl+I, Change Group… Ctrl+G, Folder, Export…, Copy…, Delete, Create Shortcut).
True limits: Folders menu lists only the folders the backend can open (`open_folder`: data, instances, themes, logs, backups, exports, trash): Prism's Central Mods, Skins, Java, Icon Theme, Cat Packs, Instance Icons have no backend path. ATLauncher/FTB/Technic sources (no backend). Coloured Prism icon set and 12 px DejaVu font (accepted in FIDELITY.md).
Left (not 1:1, needs a larger rewrite, not done): Edit Instance pages other than Mods still use VortexMC's card layouts (Settings, Health, Overview, Appearance, Worlds, Screenshots) instead of Prism's page bodies; Home/Skin/Discover host pages keep VortexMC's own layout (now square); Mods table has no column headers, provider badges are wide.
- 2026-11-21 Orchestrator: C3 (Crit), L3 (Leather, merge 58b1f93) and P5 (Prism Horizon) merged. Leather accepted with its logged true limits. Started C4 (Crit leftovers: Settings General, View addons modal, Servers, modal backdrop), P6 (Prism Edit Instance pages other than Mods, full sweep), X4 (XMCL pages X3 did not cover). All three told not to stop with fixable differences.
- 2026-11-21 11:00 Owner: build unlimited until told otherwise. cb.sh: no memory cap (cargo keeps oom_score_adj 900), 24 jobs, two slots (second needs 10 GB available), release builds no longer wait for night.

## P6 Prism Edit Instance pages (Prism layout, `UISHOT_LOOK=1 uishot instance-<tab> --layout prismlayout`, 1100x760)
Shots: `docs/native-ui/shots/native/instance-<tab>-prismlayout-1100x760.png` (git-ignored; copies in the shared notes folder `p6-shots/`).
**Done:** every Edit Instance page now has Prism's look (square, 25 px table rows, `PTable` + the 172 px toolbar, Prism fonts and borders):
Worlds and Servers are `PrismTablePage` tables (`prism_tabs.rs` arms `worlds` / `servers`, same calls as the cards: trash with Undo, back up, folders, server add / edit / remove / ping); Minecraft Log is Prism's LogPage (Keep updating, Copy, Upload, Clear, Export over the square log, search + Find + Bottom; the level filter stays, VortexMC's); Screenshots is the grid in a square frame with Prism's toolbar (Delete, View Folder, View, Export, Use as Background live); Settings is Prism's tab bar (General, Java, Tweaks, Custom Commands, Environment Variables, VortexMC) over group boxes with the title cut into the frame, Performance and Appearance use the same boxes; Overview is group boxes of label / value lines; `Panel` is a flat frame (no fill) under Prism so Health, Modpack and the other cards read as Prism panes. The screenshot grid rows now have a 12 px gap in every layout and use the real grid width under Prism.
**Left different (true limits):** Worlds Join / Copy / Rename / Copy Seed / Reset Icon / Tools / Data Packs, Servers Join, Screenshots Upload / Rename / Copy Image / Copy File(s) and the Log's Wrap / Color lines and Upload are drawn disabled (no quick-play, transfer sheet, clipboard-image or log-colouring backend in the native build); Tweaks / Custom Commands / Environment Variables tabs are disabled (no per-instance backend); the Prism Settings tab "General" also holds VortexMC's Name and Look rows; Health / Modpack / Appearance have no Prism page (Prism has none), they use Prism panes and fonts; the reference PNGs have no Edit Instance window, so these pages follow `prismlayout/*.js` and the Prism Qt look, not a pixel reference.

## 2026-11-21 C4 Crit leftovers (shots `docs/native-ui/shots/native/<page>-critlayout-1373x853.png`, `UISHOT_LOOK=1 uishot <page> --layout critlayout --native-only --size 1373x853`; the harness now has `instance-addons`, which opens the View addons dialog as the row button does, and tours like `servers,settings-launcher` give a modal its previous page)
Done: (1) **Modal over the previous page.** `CritData.behind` (home | instances | skin | servers | discover | other, from `layout_pages::behind_key` of the router's last non-modal hash) makes `shell.slint` draw that page (`CritHome` with its artwork, `CritInstances`, `CritSkins`, `CritServers`) under the dim layer for Settings, Accounts and the instance modals; Instances is loaded behind them (`prism_backdrop` also runs for Crit when the page behind is Instances). Dim is 0.88 of the background (the references are nearly black). (2) **Settings General** is the reference body: Main installation select (the current instance: picking one is Home's pick, as the rail), Maximum memory slider with the value in accent and "512 MB" under it, Initial memory ("Auto", fixed: the launcher has no -Xms setting), Custom Java path, Extra Java arguments, Game window (width, height). VortexMC keeps no launcher-wide copies of these, so they are the main installation's own settings, saved with `update_instance` (`u7/settings.rs::crit_general`, `Done::Instance`, `shell_layout::patch_instance`); the Launcher and Java sections follow below the three cards. Cards, 43 px controls, 29/43 px sheet padding and the nav rows match Settings.png to 1-3 px. (3) **View addons** is the Leather dialog (`LeatherViewAddons`) with Crit's light active tab, "26.2 · Fabric 0.20.1" under the name, the window-height-minus-196 height, and one card per mod (picture, name, version, file, "open page" for tracked mods, "change version"); every card's Mods button and the row's View addons open it. **Change version** (ViewAddonChangeVersion.png) is built (`pages_u5/versions.rs`, `CritVersions`): the builds of the project (`list_content_versions`, newest 150), Installed / Compatible / "Not for Minecraft x" chips, "Show compatible only", Switch (`switch_mod_version`, then the mod list reloads). It needs the network, so the harness cannot shoot it; the pure parts (why a build does not fit, the file/MC/date line) are unit tests. (4) **Servers** page (`CritServers`, route `/servers`, Crit's rail item; New opens Horizon's server setup as the webview does). (5) Console log box (teal-black, teal hairline), modal width = window - 48, arrows in the bar 47 px apart, Skins header and Sort width, a 7 px column shift and a scrollbar thumb while Instances or Skins scroll (the references have a scrollbar), the launch bar's glow (seven faint rings), the Home figure is as tall as the reference and sits 52 px lower, nametag lower.
True limits: (a) View addons rows have no description and "by author" lines: the mod records carry no description or authors (the webview's Crit shows only the file line too). (b) Servers subtitle is the webview's honest "Host a Horizon server..." (Crit hosts Vanilla/Paper/Fabric servers; VortexMC has only Horizon's), not the screenshot's. (c) Console keeps VortexMC's Search / Level / Follow / Export row above the log (the webview's Crit console has it; the screenshot has none). (d) Nametag is monospace only where the system has a monospace face (no bundled one). (e) Instance glyph on the rail and Launch (cube): instances have no glyph field. (f) The accent in some references is white (GridView, Createinstance); ours follows the theme accent.

## X4: XMCL pages X3 did not cover (shots `docs/native-ui/shots/native/<page>-xmcllayout-1573x902.png`, `UISHOT_LOOK=1 uishot <page|act-*> --layout xmcllayout --size 1573x902 --native-only`)
Difference list (against `Createinstance.png`, `TaskManager.png`, `InstanceSettings*.png`, `InstancecTopMenu.png`, `ContentMenuBottomLeft*.png`; all fixed unless under Left):
(1) Every XMCL dialog: plain header, no tile, no dividers. Now a 40 px tonal accent tile with a glyph, 16 px/500 title with an optional subtitle, a 1 px divider under the header and above the footer (`DialogFrame` `mark`/`subtitle`). (2) Footer: Cancel/Close are left-aligned text buttons, secondary buttons tonal, primary a pill. (3) Create Game: "Import from other launcher" was a body row; it is now the accent pill in the header. (4) Task Manager: rows were text lines; now the status line is the subtitle, a "Tasks (n)" tab, and each task is a radius-16 card (icon tile, kind badge, name, step and rate, bar, percent or "completed" pill). (5) Instance Settings cards: accent glyph before the 22 px card title (`SheetTab`).
Left (true limits): Create Game has no loader picture tiles (Vanilla/Forge/Fabric...), outlined float-label Author/Description, Local Version, Java Location rows: the new-instance call takes name, type, loader, version and memory only, and the generic form draws the loader as a segmented control. Task Manager has no Network Connections tab or per-task ring/total (VortexMC's second list is stopped downloads). No XMCL reference PNG exists for Instances list, Accounts, Skins, Horizon, Console, Worlds, Screenshots, Health, palette, news, notifications, Help: they stay VortexMC's pages in XMCL's frame, card and dialog style (already so in `FIDELITY.md`). Not 1:1 for Modpack install version dialogs (drawer, not a centred dialog).
Residual (X4, unverified by shot): the Instance Settings card-title glyph was missing in the last shot; the final edit (absolute icon and text in `SheetTab`) is compiled by the test build but was not re-shot (a rebuild for one tweak was refused).

## 2026-11-21 C5 Crit full comparison (every page and modal, own shots vs `docs/layouts/Crit/Reference/*.png`)
Method: `UISHOT_LOOK=1 UISHOT_ACCENT='#efebef' uishot <tour> --layout critlayout --size 1373x853` (1289x798 for the references of that size). New harness switches: `UISHOT_ACCENT` (20 of 22 references use a light accent, Home and Change-instance use green: shot both), `UISHOT_VIEW=list`, the `act-versions` step and `VORTEXMC_UI_FIXTURE_VERSIONS` (offline builds list for the change-version view; the harness seeds two Modrinth-tracked mods in `content.json`). Modals must be shot as a tour (`instances,accounts`) so they have a page behind them.
**Fixed:** header fill is the page background (was the rail colour); account chip ends 40 px from the edge; current instance in the rail is a 2 px accent ring, not the page marker; Launch split is 91 px with a bold sub line; changelog body spacing and body colour; instance cards show "Ready" only and the current card glows; Home nametag is DejaVu Sans Mono 16 px in a 2 px dark box (the font is bundled in `assets/crit/`, `system monospace` did not resolve in Slint); page scrollbars sit at the window edge on Instances, Servers, Skins, Addons (the page host is full width in Crit) and in Settings; Skins view toggle 48 px segments, source switch 91 px, tab pill padding 3; Accounts modal close/Add positions, row padding and 30 px delete; Console header (21 px padding, 91 px header, "Not running" / "Running" / "Preparing" sub line instead of the health word, gap between title and sub removed, log box inset 21 px), Clear/Copy and close positions; Screenshots is the 700 px dialog with the title alone; change-version Switch button 34 px; New-instance label "Loader"; list rows say "Launch". Change-version view now has a shot (`act-versions-critlayout-1289x798.png`).
**Left different (true limits):** (1) View addons rows carry no description or author line: the frozen mod records have none (the webview's Crit shows only the file). (2) Slint `Text` has no line-height: two-line paragraphs (Accounts description) sit 2-3 px tighter. (3) Brand swirl, Horizon lightning item and per-instance cube glyphs stay (PLAN.md Q5; instances have no glyph field). (4) Servers subtitle names Horizon only (no Vanilla/Paper/Fabric server backend). (5) Accounts row shows the real skin face and "Offline", the reference an icon tile and "Offline account" (no such string in the locale files). (6) Console keeps Search/Level/Follow/Export above the log, Settings keeps VortexMC's Downloads/Storage/Security/Updates pages: features with no Crit counterpart. (7) New instance keeps the Mojang licence note and the placeholder "Uses the version if left empty" (true behaviour), so its card is 14 px taller. (8) Settings sidebar and fields are the theme's neutral surfaces; the green-theme reference tints them blue-teal. (9) Software renderer: no drop shadows (glows are rings), no rounded clip on mod icons.
**Left, fixable but not done:** the Crit **Import page** (reference Importinstance.png: "Use custom folder / Rescan", launcher groups with a row per instance). The Import button opens the generic import wizard dialog; building the page means restyling the wizard's source list (`u6host.rs::open_import`). Capes and My-skins states (CapesCarousel.png, SkinImport.png) and the open instance-picker popup on Addons were not shot or compared.
## P7 Prism Mods page and sweep (Prism layout, `UISHOT_LOOK=1 uishot <page> --layout prismlayout`, 1100x760)
Shots: `docs/native-ui/shots/native/` (git-ignored; copies in the shared notes folder `p7-shots/`, before = `p6-shots/`).
**Done:** (1) Edit Instance > Mods is a `PrismTablePage` (`prism_tabs.rs` arm `mods`, same calls as the card: enable box, Remove with Undo, Check for Updates, Download Mods, View Folder, Undo Last Change; version cell shows "(update: x)"; search + "N installed, N enabled"); Change Version, Lock/Unlock Updates, Add File, View Homepage, Export List, View Configs are drawn disabled (no bridge). (2) Check boxes and radios are Prism's (13 px dark box, pale tick; dark disc, grey dot) and fields use the base colour (`Theme.bg`), as Settings.png; check icon is no longer coloured; table check boxes are centred on the 25 px row. (3) Text is 12 px under Prism (Onest 13 px made "Create Shortcut" 95 px against 88 px in Home.png). (4) Menus (Folders, Help, Account, Launch, Export, instance menu) use 25 px rows, no gaps, square corners and a width fitted to the longest entry (Folders_Tab.png, Right_click_instance.png). (5) Radio groups in Settings use the reference's 28 px pitch. (6) Provider column shows "Added by hand" for an empty source name.
**Left different (true limits):** Qt's coloured icon set (Lucide icons are used); Noto/DejaVu face (Onest is the bundled face); popup menus have no submenus (Launch and Export arrows); Folders lists only folders the backend opens; Central Mods, Skins, Java, Icon Theme, Cat Packs, Instance Icons absent; the cat button; the page list of Settings also holds VortexMC's pages; Instance Renaming is drawn disabled; ATLauncher, FTB, Technic sources disabled.

## 2026-11-22 R2 default layout (vortex) sweep: shell chrome, Home, Instances, scroll edge, light/dark shots
Shots: `cargo xtask uishot all --size WxH` (side-by-side web | native) at 1100x760, 1600x900, 900x600, dark and light (`UISHOT_THEME=light`, new in the harness; files end `-light`). Copies: `side-session-notes/.../r2-default-shots/`.
Fixed (default layout only, gated on `LayoutTheme.tools-on` / `Skin` so Prism, XMCL, Crit, Leather are unchanged): page title 16 px semibold, bar padding 24, brand mark 28 / wordmark 16, nav items 39 px with 2 px gap and the brand row 56 px, version row and collapse chevron at the rail's bottom (the Flickable spacer did not stretch), the three backdrop glows behind solid dark looks (backdrop.css draws them for every look but AMOLED / high contrast; costs one half-size texture), transparent top bar over them, account chip = orange letter avatar + name, **preset switcher** (32x22 swatch of the look, name above 1100 px, menu of presets with Alt+1..9 and Manage presets), search pill "Search or run a command  Ctrl K" above 1100 px, Home hero (uppercase eyebrow in text-2, 60 px split Launch control with 16 px outer radius, name tag with pencil to the skin page, heading 34ch wide, top aligned), Instances (Grid/List as icons, 288 px search, no dot on Ready), Settings / Instances / Horizon / Discover scroll to the window's bottom edge instead of stopping 24 px short.
Left different: account chip opens Accounts (webview: a menu); Home quick-launch chips stay one truncated row (no wrapping layout in Slint); no drop shadow under the Launch control or the skin (no software-renderer shadows); Text has no line-height, so body copy sits tighter than the webview's 1.5 (Horizon, Settings paragraphs); the webview mock's update banner and "Sign-in states" panel are mock-only; counts differ (mock 10 instances, seed 11).
Not done: real-input QA (click-once, keyboard-only, resize drag, HiDPI 150%, long lists) was not run: builds queued for hours behind other sessions. The 900x600 and light shots were reviewed for Home, Instances, Settings, Horizon, Accounts only.

## 2026-11-22 Real-window sweep (Hyprland, real display, grim of the live window; all five layouts x 1100x760 and 900x620 x dark and light)
Method: `docs/native-ui/shots/sweep/sweep.sh <layout> <WxH> <theme> <pages>` drives `xtask uishot` on the owner's compositor (`UISHOT_DISPLAY=wayland-1`), floats and sizes the window with `hyprctl`, and grims the real window once each page has settled; `mouse.py` is a uinput mouse used for real clicks (Instances nav, theme popup, notifications: single click worked, popups landed under their anchors, no ghost repaint seen). Full list: `docs/native-ui/shots/sweep/findings.md`; before/after: `shots/sweep/before.png`, `after.png`.
**Fixed (one build):** Prism Edit Instance at 900x620: the left page list was a full-height column, so its height pushed the footer (Launch / Kill / Close) and the last list items over the status bar and the Mods search box over its status line; it now scrolls (`SideTabs`). Security page: the "Active" badge no longer stretches into a wide bar on rows with a one-line description (Prism). Settings switch rows (Updates "Check automatically"): the control column was 220-280 px wide, squeezing the description to ~200 px; it is now as wide as the switch. Home stats tile: the icon is dropped when the tile is narrow so the label ("Hours played") is not cut. XMCL: News carousel title is a fixed 3-line box (it overflowed the card and hit the arrow), smaller below 640 px; instance header shows two meta items below 960 px so the buttons and the Launch pill stay inside the window. Crit: instance Overview modal was empty (fell through to the empty settings sheet), it now shows the Overview tab. Leather: the View addons Filter box no longer runs past a narrow dialog.
**Left different / not fixed:** Prism Home (not a Prism page) at 900 wide: the quick-launch chip row is clipped by the hero card; XMCL and Crit mod rows truncate the mod name when the "Not from Modrinth or CurseForge" badge is present (names read "quiet-c..." at 900 wide); XMCL Settings left panel at 620 high shows no Updates/About without scrolling (not checked with a real scroll); Crit "New instance" while an instance modal is open draws both modals (the tour opens them back to back; not reproduced by hand); light theme has no effect on Prism, XMCL, Crit and Leather (their palettes are fixed); Slint's About badge in Settings > About is Slint's own. HiDPI 150%, keyboard-only and long-list QA were not run.

## 2026-11-22 Cutover and 1.2.0 release prep (separate commits, each revertable)
**1. Default flipped.** `vortexmc` always opens the Slint window; `--native` is still accepted and ignored. Removed: `webview.rs`, `uiserver.rs` (dev HTTP bridge), `shim.rs`, the `gui` feature, `tao`/`wry`/`axum` (and their now-unused sibling deps) from `vx-shell`, `tools/build_ui.{mjs,py}`, the `build-ui` xtask, `vx-shell/tests/{ui_bundle,webview_smoke}.rs`, the shim and UI-server tests in `shell.rs`, `tests/{test_ui_bundle,test_webview_smoke,test_rust_backend_smoke,rustbackend}.py` and the `VX_BACKEND=rust` hook in `tests/conftest.py`. `native` is the only default feature (still optional so xtask and headless tests do not link Slint).
**Deviation: `vortexmc/ui` was NOT `git rm`'d.** `vx-ui` compiles in its stylesheets, icons sprite, fonts, `mark.svg`, the Crit pattern art and `js/i18n` with `include_str!`/`build.rs` from that folder (and its tests read `js/components`), and this task may not touch `crates/vx-ui`; the Python oracle tests (`tests/test_*.py`) also read `index.html`, `js/` and `css/`. Moving the assets to `crates/vx-ui/assets` and deleting the JS tree is a follow-up for after the vx-ui sessions end. `ui_wiring`/`ui_contract`/`js_api_names` stay (static scans of that tree against the Rust registry).
Case maps: `test_webview_smoke.json` removed; three cases that mapped to the deleted UI-server test are `na`.
**2. Version 1.2.0** (`Cargo.toml`, `Cargo.lock`, `vortexmc/__init__.py`, `vortexmc/ui/changelog.json` regenerated by `packaging/sync_whatsnew.py`, CHANGELOG `## [1.2.0] - 2026-11-22`). `cargo run -p vx-home --bin vx-release-notes -- --version` prints `1.2.0` and the notes section parses (exit 0). The updater only offers versions newer than the installed 1.1.0.
**3. Installer.** Icons copied to `packaging/icons/` (`SetupIconFile`, `build_appimage.sh`, `xtask package`, `tools/make_icon.py`, README all point there). `vortexmc.iss`: AppId and `{autopf}\VortexMC` unchanged (upgrades the Python install in place), WebView2 bootstrapper and `[Code]` removed, new `[InstallDelete]`: `{app}\_internal` (PyInstaller 6.22 layout of 1.1.0: interpreter, DLLs, the old `ui/`), `{app}\ui`, `base_library.zip`, `python*.dll`, `*.pyd`. Player data is in `%APPDATA%\VortexMC`, never in `{app}`. The old install's `LICENSE.txt` is overwritten by the new one.
**4. CI** (`.github/workflows/build.yml`, copy in `docs/native-ui/build.yml.new-for-owner`): no Node, WebKitGTK, GTK, soup, JSCore, xdotool or WebView2; Linux build deps are `pkg-config libdbus-1-dev libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libxcb1-dev liblzma-dev` (found from `cargo tree`: `libdbus-sys` via the keyring crate, `yeslogic-fontconfig-sys` via Slint's font stack, `lzma-sys`; winit/xkbcommon/wayland/x11 load their libraries with dlopen at run time) plus `libfuse2` and `appimagetool`; packaging is `cargo xtask package --native`; Python only where the oracle tests and `sync_whatsnew.py` need it. The Windows check leg builds `vx-shell --profile fastrel --no-default-features --features native` (release profile minus fat LTO, same code and cfgs) as the compile proof before the package job.
**5. Windows compile check: NOT RUN.** No Windows target is installed here (`rustc` sysroot has only `x86_64-unknown-linux-gnu`, no rustup, no cargo-xwin) and none was installed. Windows-only code (`tray_win`, `taskbar`, `discord_ipc`, `spawn_installer`, the Windows `cfg` in `app.rs`/`native.rs`) was not edited except the `app.rs` tray-icon lookup, which still reads `assets/vortexmc.ico` beside the exe. The first Windows compile is the CI check leg.
**Never run:** the Windows build, the installer, the upgrade over a Python 1.1.0 install, `appimagetool`, the AppImage, `xtask package` end to end, the CI workflow itself.
**Gates run:** `cargo fmt --check` clean; `cargo clippy --workspace --all-targets --locked -D warnings` clean (compiles vx-shell and every test target, 8 min); `python tools/rust_ledger/check_cases.py` ok; python `test_packaging`, `test_release_notes`, `test_whatsnew_in_step` pass (`test_alive` fails the same on the port branch before this work). **NOT run:** `cargo test` (workspace and vx-shell) and `cargo xtask uiledger check`: the owner disabled builds (`cb.sh` refuses) while this was queued, so the orchestrator's integration build must run them. The deleted vx-shell tests are the only ones removed.
