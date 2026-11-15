# U4 notes: Home, Accounts, Skins, Onboarding

Crate `crates/vx-ui`. Logic is plain Rust and tested headless (`src/pages/*`, `src/skin_viewer.rs`); the window is `ui/pages_u4.slint`
(one `U4` global holds every model and callback, one `PagesU4` component is the page outlet and the dialog layer) bound by
`src/ui_u4.rs`. `tests/u4.rs` drives the real Slint pages (software renderer, no display) against a scripted backend.

## What is in

| Module | Ports | Tested against |
|---|---|---|
| `pages::login` | login.js, login_views.js, elyby_login.js, accounttype.js | the fakemsa/fakeely behaviour of `mock_login.js` / `mock_elyby.js` (code, signing, done, 15 failure kinds, retry gate, cancel on close, two-factor, bad code, password cleared) |
| `pages::accounts` | pages/accounts.js + rows, microsoft, elyby; accountmenu.js; avatar.js | unit tests; e2e (add, use, remove, sign out, both sign-ins) |
| `pages::skin` | pages/skin.js, skinlib.js, skinhead.js, hero/skin_default.js, skin_flat.js, picture_io.js | unit tests (file rules and words, apply/reset/equip calls, library sequencing and stale answers, bounded picture cache) |
| `skin_viewer` | hero/soft_raster.js, skin_model.js, look.js, gestures.js | geometry (face counts, legacy skins), draw, determinism, look springs, drag inertia, tiers, buffers freed on `dispose` |
| `pages::home` | pages/home.js + home/*.js, hero/prefs.js, look.js, activity.js | unit tests (launch menu, status panel, servers, horizon, notes, compose for all layouts) |
| `pages::wizard` | components/wizard/*.js | unit tests; e2e walks all seven steps and a create-instance run |
| `ui_u4` + `pages_u4.slint` | the pages above as windows | `tests/u4.rs` |

`shell.slint` is touched in three places (import, export, `PagesU4` inside the content area; the U1 placeholder hides when a U4 page shows);
`shell.rs` in three (navigated, onboarding, install). `Cargo.toml`: `png` moved from dev to normal dependencies (skins are PNG bytes) and
`base64` added (the backend sends skins as base64); both are already in the lockfile, so nothing new is built.

## Rules kept

- Backend frozen: every call uses the JS method name, argument order and envelope (`kit::calls` where it exists); `tests/u4.rs` asserts them.
- Tokens are never rendered or logged: `ElyForm` redacts the password in `Debug`, clears it after every answer and on close; the Microsoft
  flow only ever holds the user code the backend returns. The Ely.by field is a password field.
- Page state is freed on leave: figure (pixel and depth buffers), library thumbnails, server list, caches are bounded (heads 64, library
  pictures 120). The figure runs only while its page is open; reduced motion draws one still frame and starts no timer.
- Unsafe things: external links go through `open_content_page` (the backend asks first); a launch blocked by the health check opens the
  "launch anyway?" confirmation; remove/sign-out/reset/remove-server all confirm with the JS copy.

## RSS

Measured in `tests/u4.rs` (debug build, headless software renderer, scripted backend, so it includes the test binary and Slint's
retained caches; numbers are not the app's RSS): process start 45 MB, after the Accounts page and the sign-in dialogs 63 MB, after the Skin
page (model 360x460 = 1.3 MB of buffers, library, capes) 75 MB, after Home (instances, servers, hero model) 82 MB. The assertion that matters
is `figure_bytes() == 0` after leaving the page: the model's buffers go back (the allocator keeps pages, so RSS does not fall by the same
amount in a debug process). 
Whole process, release build, `vortexmc --native` on Wayland with a fresh `VORTEXMC_HOME` (first run: Home with the setup wizard over it,
15 s after start, no instances, no network use by the page): **128 MB** (U3's empty shell: 115 MB; the Home budget is 120 MB, so U4's first
screen is 8 MB over it, of which the backend is about 95 MB). Not measured: Skin page, Home with instances, a 30-minute soak (U9).

Backend finding (frozen, not changed): `get_release_notes` and the `housekeeping` thread panic with "there is no reactor running" when
called on a plain std thread (`Bridge::spawn`). The Home changelog card keeps the bundled notes when the call fails, so nothing is lost on screen,
but the handler needs the same `vx_net::net::block_on` treatment as the others; this is for the backend owners.

## Gaps (ledger rows still `todo`, nothing deleted or weakened)

| Row | State |
|---|---|
| `pages/home/compose.js` | `compose()` follows the layout registry for all five layouts and is tested; the Slint `HomePage` draws the Vortex arrangement only. Prism/XMCL/Crit/Leather Home arrangements (and the `layout/*` Home rows of U3) need one Slint arrangement each |
| `components/accountmenu.js` | menu rows and chip label are done and tested; the chip is not placed in the layout top bars (the Home account card switches accounts) |
| `hero/activity.js` | `Activity` is tested; the window's hidden/unfocused events are not fed to the figure (it does stop when its page closes) |
| `hero/outside_cursor.js`, `bridge_call/hero/outside_cursor:*` | the head follows the pointer over the figure only; following the cursor outside the window needs `get_cursor_position` |
| `hero/stage.js` | account skin and the painted default start the figure; the settings `skin_source/skin_file/flat_file/cape_file/track_outside` are not honoured |
| `shortcut/key/launch/ArrowDown`, `ArrowUp` | the launch menu is a pointer list (kit `MenuView` not wired) |

Smaller things inside `done` rows (each is in the row's notes): no particles or ambient dimming in the hero; the saved instance pick is not
kept between runs; the stat tiles do not count up; avatar status dots are not drawn; the capes/skins order select and the New skin card
need a file dialog; a skin file is picked through `VORTEXMC_SKIN_FILE` until `rfd` lands (no file-drop hook yet either); the Copy code button shows
the "select the code and copy it" hint (no clipboard crate); toasts are queued in `Core::toasts` and logged, the toast host of the shell is not
drawn yet (U2 built `ToastView`; nobody places it); the sign-in dialogs sit over the content area, not the whole window (no dialog host in the shell yet).
The painted default skin and the rasteriser are not compared pixel by pixel with the JS output (no JS vectors were generated).

## Disputed

None raised by U4. `components/skinviewer.js` (CSS-3D box model fallback) and `hero/model_pool.js` (GL pool) are `n/a`: Decisions.md.

## For the next phases

- A page is a component in its own `.slint` file, shown by an `if U4.route == ...` in the outlet or by a sibling outlet; the models live in a
  global so the page needs no properties. Keep the logic in `src/pages/<page>.rs`, headless, and bind it in a `ui_<phase>.rs`.
- `ui_u4::call` shows the pattern: build the call, run it on a plain thread through the bridge, return to the UI thread through
  `invoke_from_event_loop`, mutate the state, redraw. `testing::sync_calls(true)` runs the same code inline for tests without an event loop.
- Dialogs are drawn by the page outlet (`dialog` string + `DialogFrame`); a shell-wide dialog host would replace `PagesU4`'s layer.
- `Figure` (`skin_viewer.rs`) is a plain struct: `tick(now)`, `render(now)`, `dispose()`. Use it for any model view (the skin page and Home share it).
