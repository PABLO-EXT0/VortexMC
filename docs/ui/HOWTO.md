# UI how-to

Short reference for the Slint UI in `crates/vx-ui-slint`.

## Where things live

- `crates/vx-ui-slint/ui/app.slint`: the window, the page router, and the exports Rust reads (`Tokens`, `Nav`, `Chrome`, and the `*State` globals).
- `crates/vx-ui-slint/ui/pages/<page>.slint`: one component per route (for example `pages/horizon.slint`). Sub-parts go in `pages/<page>/`.
- `crates/vx-ui-slint/ui/host/`: thin hosts that wire a page to its state global.
- `crates/vx-ui-slint/ui/chrome/`: the header. `frame/`: window caption and resize edges.
- `crates/vx-ui-slint/ui/controls/`: shared controls. `crates/vx-ui-slint/ui/widgets/`: shared widgets (`glass.slint`, `page.slint`).
- `crates/vx-ui-slint/ui/tokens.slint`: spacing, type scale, and colour tokens (global `Tokens`).
- `crates/vx-ui-slint/ui/icons/`: SVG icons. `crates/vx-ui-slint/ui/assets/`: fonts and the placeholder wallpaper.
- Rust side: one crate per page, `vx-ui-<page>` (controller and view model). Keep page crates independent.

## Adding a page

1. Create `ui/pages/<page>.slint` with an exported component. Build on `Page` from `widgets/page.slint` when the page has a title row.
2. Import it in `ui/app.slint` and add a route branch to the window body.
3. Add the route ID and title to `PAGE_ROUTES` in `crates/vx-shell/src/native.rs`.
4. Add the workspace and optional shell dependency entries for the `vx-ui-<page>` crate.

### Page switching: `visible`, never `if`

Every route stays alive and is shown or hidden with `visible`:

```slint
HomeHost { visible: Nav.route == "home"; ... }
```

Do not write `if Nav.route == "home": HomeHost { ... }`. An `if` destroys the page on each navigation, which loses its state (scroll, text input, loaded data). `visible` keeps it.

Overlays that should exist only while open may use `if` (for example the instance picker and dropdowns).

## Colours

- Every colour literal is `#RRGGBBAA`: eight hex digits with alpha last.
- Slint reads the digits in CSS order. Alpha-first values such as `#FFFFFF18` written as `#18FFFFFF` come out wrong, so never write alpha first.
- Use `#FFFFFFFF` for opaque white and `#00000000` for transparent.
- Prefer a token from `Tokens` (`accent`, `ink`, `muted`, `glass`, and so on) over a literal when one exists.

Examples: hairline `#FFFFFF18`, header tint `#141A24D9`.

## Fonts

- `app.slint` imports the bundled fonts once: `Inter.ttf` and `SpaceGrotesk.ttf`. Do not import them again in a page.
- Body text: `font-family: "Inter";`
- Headings (page titles and section headings): `font-family: "Space Grotesk";` with `font-weight: 700`. This is the rule `pages/home/hero.slint` uses.
- Set the family on each `Text` element. The family name is a string, so a page only needs the font to be loaded by `app.slint`.

## Spacing and sizes

Use the spacing and type-scale values in `tokens.slint` where they exist. The UI scales with `ui-scale`, so page-level sizes are usually multiplied by `root.ui-scale`.

## Checking a change

Run the viewer on the window from the crate directory:

```sh
cd crates/vx-ui-slint && env -u WAYLAND_DISPLAY -u DISPLAY timeout 60 slint-viewer ui/app.slint
```

Count compile errors by piping the output through:

```sh
... | sed 's/\x1b\[[0-9;]*m//g' | grep -c '^error'
```

The count must be `0`. Do not run `cargo build`, `check`, `test`, or `clippy` for UI-only checks. CI builds the Rust side.

## Line caps

`cargo xtask lint-size` fails when a single file is too long:

- `.rs` files: at most 800 lines.
- `.slint` files: at most 500 lines.

When a page grows past 500 lines, split it into a `pages/<page>/` folder with parts imported by the page file.

## Screenshots

Set `VORTEXMC_UI_TOUR` to a comma-separated list of route names (optionally `Route@state`, for example `Home@dropdown-open`) and `VORTEXMC_UI_TOUR_DIR` to an output directory. The tour fixes the window at 1920×1080 and writes numbered PNG files.
