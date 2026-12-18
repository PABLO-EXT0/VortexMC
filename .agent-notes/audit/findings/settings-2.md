# settings-2: Settings sections 43-49, 51, 52, 53 (Launcher to Usage)

Renders: before in `.agent-notes/audit/before/`, after in `.agent-notes/audit/after/`. All of 43-49, 52, 53 re-rendered and checked after the change.
Mockup 51 (Tab order) is drawn by the Settings page (pages/settings/**, settings-1), so its
findings are filed as requests, not fixed here.

## Findings (first renders, before changes)

| # | Mockup | Finding | Status |
|---|---|---|---|
| 1 | 46 Storage | Usage bar shows 0.2 % fill: storage fill was a 0-1 value but the page divides by 100 | fixed: fill is now a 0-100 percent from Rust, tour uses 20.2 |
| 2 | 46 Storage | Bar is 9 px tall with #3a3d44 track; mockup is 8 px, track #404043 | fixed |
| 3 | 46 Storage | Trash retention and size limit show −/+ steppers; mockup has one plain value button | fixed: plain buttons, click steps through a ladder (wraps) |
| 4 | 45 Downloads | Parallel downloads shows −/+ stepper; mockup has one value box | fixed (same as 3) |
| 5 | 45 Downloads | Interrupted-downloads menu is closed in the tour; mockup shows it open | fixed: tour opens it |
| 6 | 45 Downloads | Menu's selected row has an orange tint; mockup has only orange text and a check | fixed |
| 7 | 44 Java | "Java version" value shows a chevron; mockup has none | fixed |
| 8 | 44 Java | Runtime subtitle reads "Detected Java runtime"; mockup reads "Launcher / x86_64" | fixed: from bridge origin and arch |
| 9 | 44 Java | Runtime icon is a glyph; mockup is a block icon | fixed: Icons.cpu tile |
| 10 | 44 Java | "Installed" is left of the edge (x 1316, mockup right edge 1408) | fixed: right aligned |
| 11 | 44 Java | Clicking a detected runtime removed it with no confirmation | fixed: rows are read-only |
| 12 | 44 Java | Only two runtime slots; any third runtime was dropped | fixed: list models |
| 13 | 47 Security | "All protections active" is green; mockup text is white, only the shield is green | fixed |
| 14 | 47 Security | Shield icon is a hex glyph; mockup is a shield | fixed: Icons.shield |
| 15 | 47 Security | Protections always showed the tour's "active" state | fixed: from get_security_status `worst` |
| 16 | 48 Updates | Status text is green; mockup text is white bold, icon is green circle-check | fixed |
| 17 | 48 Updates | Status was a thin check glyph; mockup uses the circle-check icon | fixed |
| 18 | 48 Updates | Update check runs on every Settings visit | fixed: only when the Updates section opens |
| 19 | 49 About | Platform reads "Linux" only; mockup reads "Linux / x86_64" | fixed: from the running OS and arch (Windows shows Windows) |
| 20 | 49 About | "Background tasks / Run 5 s demo" row missing | fixed: uses start_demo_task |
| 21 | 49 About | Platform button had action "platform-info" (not a bridge method) | fixed: no-op |
| 22 | 52 Audit | Event rows were five fixed slots filtered by exact match (search could never match a substring) | fixed: Rust filters, substring, any count, scrollable |
| 23 | 52 Audit | No "Search events" placeholder | fixed |
| 24 | 52 Audit | "All events" menu did nothing | fixed: menu lists the kinds in the log |
| 25 | 52 Audit | Event times were fixed copy | fixed: relative times from the log's `t` |
| 26 | 53 Usage | Bar segments misplaced: a grey block sat where Instances starts | fixed: explicit segment positions |
| 27 | 53 Usage | Legend values bold; mockup is regular weight | fixed (500) |
| 28 | 53 Usage | "Open data folder" 1 px off right edge | fixed |
| 29 | all | Values were tour copy on normal runs (Storage, Java, Downloads, Updates, About, Audit, Usage) | fixed: bridge data in normal runs |
| 30 | all | Errors from actions were silent | fixed: notice line at the bottom of the panel |

## Left, with reason

- Usage "Screenshots" row: the bridge has no screenshots category, so it shows "—". Needs a bridge category (request filed).
- Usage "Other" folders (shared, horizon, cache, logs, tmp, other) are not in the legend. Mockup has six rows; needs a decision.
- About "Slint / About Slint" button does nothing yet: there is no bridge action for it.
- "View checks" (Protections) and "Show log" / "What changed" run the bridge call, but the result is not shown in the page yet.
- Chrome (header logo and account chip, window background) differs from mockups 43-53: not in this page's files (see requests).
- Sidebar (pages/settings_more.slint nav rows) carried over unchanged: owned by settings-1.
