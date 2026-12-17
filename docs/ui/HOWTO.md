# Adding a launcher page

Each route has one Slint component in `crates/vx-ui-slint/ui/pages/<page>.slint` and one Rust crate named `vx-ui-<page>` for its controller and view model. Keep a page crate independent of other page crates. Register the component import and route branch in `ui/app.slint`, then add its route wiring in `crates/vx-shell`; do not put page data or bridge behavior in the shared chrome.

Use shared controls from `ui/widgets` and design values from `ui/tokens.slint`. Rust sets `Tokens.accent` from the wallpaper-derived accent. Keep UI callbacks small: send an intent to the page controller, call the backend through `vx-ui-bridge::Bridge::spawn` so blocking handlers run on a worker, then move the result onto Slint's UI thread with `vx-ui-core::upgrade_in_event_loop` (which uses `slint::invoke_from_event_loop`) before changing properties or models.

For route screenshots, run the launcher with screenshot mode configured for the route and optional named state. CI should render at 1920×1080 with the software renderer and upload PNGs. Keep screenshots deterministic: fake bridge responses, fixed wallpaper and accent, and no animation timers.
