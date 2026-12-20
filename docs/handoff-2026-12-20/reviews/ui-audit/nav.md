# nav report (FIXER3)

Fixed:
- Instance detail pages (route "instance") now highlight and underline the "Instances" tab. Added `tab-route` in chrome/header.slint (`"instance"` maps to `"instances"`) and used it for the underline position (`tab-x`), the `active` flag and the label colour. Off-tab routes (settings, etc.) still fade the underline out, since `tab-x` stays -1.

Skipped: none.

Deferred: none. app.slint was not changed (the Header still receives `route: Nav.route`; the mapping lives in header.slint).

Checks: `slint-compiler ui/app.slint` exit 0. Grep for "error" in the output shows no errors in header.slint. The only matches are info lines in other files. Rust was not touched, so no cargo check was run.
Mockup /home/user/mockups/Linux/26-Northstar-Overview.png confirms Instances is highlighted and underlined on the instance page.
