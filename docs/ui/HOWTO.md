# Adding a launcher page

Each route has a Slint component in `crates/vx-ui-slint/ui/pages/<page>.slint` and a Rust crate named `vx-ui-<page>` for its controller and view model. Keep page crates independent. To register a page, add its component import and route branch in `ui/app.slint`, add its route ID/title to `PAGE_ROUTES` in `crates/vx-shell/src/native.rs`, and add its workspace and optional shell dependency entries. The router uses string IDs so a page does not require edits to shared navigation code.

Use shared controls from `ui/widgets` and design values from `ui/tokens.slint`. `Glass` accepts a pre-blurred wallpaper image, clip rectangle, and tint. The shell decodes the chosen wallpaper and its blurred copy on a worker thread; it derives the accent from the wallpaper and sets `Tokens.accent` on the UI thread.

Keep UI callbacks small. Capture the page handle's `Weak` reference, call `Bridge::spawn(method, args, done)` so the backend method runs on a worker, then pass the result to `vx-ui-core::upgrade_in_event_loop(weak, callback)` before changing Slint properties or models. Never capture Slint components in the worker callback; capture only owned data and the weak handle.

For screenshots, launch the packaged app with `VORTEXMC_UI_TOUR` containing comma-separated route names and optional state names (`Home@dropdown-open`), and set `VORTEXMC_UI_TOUR_DIR` to the output directory. The tour fixes the window to 1920×1080, waits for each view to settle, and writes numbered PNG files. The CI workflow captures all routes and the dropdown-open state on Windows and Linux with the software renderer, then uploads separate artifacts.
