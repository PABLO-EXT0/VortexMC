# Building a picked page redesign in Slint (all page workers)

Also follow /tmp/brief-common.md.

The owner picked one HTML mockup per page; you rebuild that page in the real Slint UI to match it as closely as Slint allows, reusing the page's existing data, models, callbacks and Rust glue. Open the mockup HTML (path in your task) and read its CSS/markup for the exact layout, sizes and motion; you can also render it with Playwright (require('playwright'); chromium.launch(); viewport 1400x900; screenshot) and Read the PNG. The mockup uses cqw units on a 16:9 frame: 1cqw = 1/100 of the window width, and the real app canvas is 1920x1080 logical px, so 1cqw = 19.2px. The mockup's header bar is already the real header: do not rebuild the header.

Rules:
- Only touch your page's files: crates/vx-ui-slint/ui/pages/<page>.slint, ui/pages/<page>/*, its host file ui/host/<page>.slint if it has one, and its Rust page glue (find with grep; e.g. crates/vx-ui-pages/src/<page>.rs or crates/vx-ui-<page>/). Other workers are rebuilding the other pages at the same time. If you truly must change a shared file (app.slint, controls/*, widgets/*), make the smallest additive change and say so in your report.
- Reuse shared controls (controls/buttons.slint Button, menus, inputs SearchField, widgets/glass*.slint panels, widgets/page-enter.slint PageEnter for entrance motion, ItemIcon). Keep the theme accent token, never hard-code #FFBC79.
- Real data only: where the mockup shows data the app does not have (e.g. news, benchmark numbers, ping graphs), either wire it to an existing field, or leave that element out / show a tasteful empty state. Never ship fake sample numbers.
- Text on images always gets a readable backing (dark gradient scrim or frosted pill).
- Everything must fit inside the page area of a 1920x1080 window with no clipping, and still lay out sensibly at smaller window sizes (the app scales the canvas).
- Implement the mockup's motion with ControlStyle durations: entrance stagger, hover lifts, cross-fades. Prefer opacity and x/y (software renderer ignores scale/rotation).
- 500 lines max per .slint, 800 per .rs. Split into new files under ui/pages/<page>/ as needed.
- Checks: slint-compiler on ui/app.slint (0 errors); for Rust you changed, clippy --all-targets -D warnings and tests for that crate (not vx-ui-slint/vx-shell tests).
- Do not commit. Report in under 150 words: files changed, what matches the mockup, what you left out and why.
