# Horizon (mockup 25) findings

Render: `Horizon@25-horizon`. Before: `before/25-horizon.png`. After: `after/25-horizon.png`. Mockup: `/home/user/mockups/Linux/25-Horizon.png`.

| # | Finding | Status |
|---|---|---|
| 1 | Setup stepper pitch 344px, mockup 343px: labels and circles drifted up to 3px right | fixed |
| 2 | Connector width 78px, mockup 77px | fixed |
| 3 | Disk rows: labels/values had no row-height box, so they sat 7px high | fixed |
| 4 | Card titles in Space Grotesk 24px, mockup is Inter 600 23px (titles 5px too wide) | fixed |
| 5 | Instance name 22px, mockup 20px | fixed |
| 6 | Instance meta separators narrower than mockup (about 10px short per line) | fixed (3 spaces before each slash) |
| 7 | Instance thumbnail showed the sparkle placeholder; mockup shows a cover. Screenshot fixture now uses the lakeside still from the settings assets | fixed (tour fixture only) |
| 8 | Cover thumbnail corners: mockup has 8px rounding. Slint 1.19 Image has no border-radius | left: needs a rounded mask, not available in Image |
| 9 | Build rows showed a visible remove "×" at rest; mockup has none | fixed: × shows on row hover or keyboard focus. Hover could not be screenshotted, so unverified visually |
| 10 | "In use" and build size text 17px, mockup 18px | fixed |
| 11 | "Check for new build" label 16px, mockup 17px | fixed (ActionButton gets label-size) |
| 12 | "Horizon instances" title, "Instances ›" link and the title row offsets 1-2px | fixed |
| 13 | Header title, step labels, Open button, build names, disk values, card sizes | match within 1px (measured by ink bbox) |
| 14 | Wallpaper (mockup cottage, render windmill), header profile ("Pablo" vs "Sign in"), card translucency | not this page: shell and wallpaper, see requests/horizon.md |
