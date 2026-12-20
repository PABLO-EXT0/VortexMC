# 06 — Settings audit (B), round 2: Launcher, Java, Downloads, Storage, Security & privacy, Updates, About

Scope: shots 13–19 at 1920 and 1180 (`/home/user/shots/r3-1180`, `/home/user/shots/r3-1920`), mockups 43–49 (Linux), the code under `crates/vx-ui-slint/ui/pages/settings*`, `crates/vx-ui-settings`, `crates/vx-ui-settings_more`, `crates/vx-home/src/updater.rs`, `crates/vx-shell/src/home.rs`. Read-only: nothing edited, built or run. Line numbers are from the tree as it stands on this branch.

Headline:
- The seven sections now render (r1's "blank panel" P1 is fixed). Their settings values load and the Launcher/Downloads/Storage edits go through.
- The biggest open problems are behavioural, not pixel: (1) every Settings refresh, including every Launcher toggle, fires a live GitHub update check (answer to the brief's question: **yes**, see X2); (2) many buttons return a result that is thrown away, so "View checks", "Show log", "What changed", "Export ZIP" and "Open trash" look dead (X1).
- The error state on Updates is still styled as success and overflows the panel. This is the one visual P1 that is worth fixing first.

---

## Round-2 check of r1 findings (settings-b, sections in scope)

| r1 finding | Status now |
|---|---|
| Sections unreachable: `SettingsMorePage` not instantiated (P1) | FIXED — `settings.slint:10`, `:74-120` |
| Nothing consumes settings_more data (P1) | FIXED — `controller.rs:63`, `more.rs` push |
| Nav pill 351 px (P2) | FIXED — `settings/nav.slint:9` is 330 px; shot 13 pill 106→436 |
| Security nav icon not shield (P2) | PARTIAL — `settings/nav.slint:17` now uses `Icons.shield` (outline). Mockup 47 uses filled shield-check; no shield-check asset exists (see E2) |
| Title fonts Space Grotesk (P2) | FIXED — `settings_more.slint:113` Inter |
| Launcher toggles write unknown keys (P1) | FIXED — `vx-ui-settings_more/src/lib.rs:239-246` (`setting_patch`), used by `controller.rs:284` |
| `discord-detail` declared `in`, assigned inside (P1) | FIXED — `launcher.slint:10` is `in-out` |
| Java menu painted under Install (P1) | FIXED — menu declared after rows, `java.slint:31-33`; shot 14 closed so not re-visible |
| Java row click removes with no confirm (P1) | FIXED — remove is a button, routed to confirm via `settings_more.slint:79-85` |
| Installed text 20 px short (P2) | FIXED — `java.slint:12`; shot 14 gap to Remove is 18 px, as in mockup 44 |
| Runtime subtitle hard-coded (P2) | PARTIAL — now "21.0.13.1 · System install" (`more.rs:153-166`); mockup wants "Launcher / x86_64" (J5) |
| Runtime glyph "⬡" (P2) | FIXED — `java.slint:8` uses `Icons.cpu` |
| `selected-major` binding broken (P2) | STILL OPEN — in-out and assigned locally (J2) |
| Downloads/Storage steppers hit "Not available" (P1) | FIXED — `controller.rs:340-347` handles `step:` |
| Downloads −/+ glyphs (P2) | FIXED — no glyphs in `common.slint:51-58` |
| `resume-label` in-out (P2) | FIXED — `downloads.slint:7` is `out` |
| Storage fill `/100`, bar 9 px (P3/P2) | FIXED — `storage.slint:15` uses 0–1 and `height: 7px` |
| Security actions routed to destructive confirm (P1) | FIXED — `settings_more.slint:79-85`; only `clear_caches`, `clear_stored_tokens`, `clear_audit_log`, `remove_java:` confirm |
| Security status glyph "⬡" (P2) | PARTIAL — `security.slint:9` is an outline shield (E2) |
| `protections-active` never bound (P3) | STILL OPEN (E1) |
| Updates status drawn twice (P1) | FIXED — one Text, `updates.slint:15` |
| Updates error green (P2) | STILL OPEN — and it is now visible in shot 18 (U1) |
| Updates ✓ glyph (P2) | PARTIAL — now `Icons.circle-check` (outline); mockup 48 is filled (U4) |
| "Try again" has no TouchArea (P2) | STILL OPEN in effect — now an ActionButton (`updates.slint:16`), but it is hidden because the error state never matches (U8) |
| "Check now" bare rectangle (P3) | FIXED — `updates.slint:21` ActionButton |
| About: missing "Background tasks" row (P2) | STILL OPEN (A4) |
| Audit log P1s | Not in this round's shots; `audit.slint` not re-audited here |

---

## Cross-cutting (shared by all seven sections)

- [P1] Results of page actions are discarded, so the button looks dead. `run_page_action` runs the action and on `Ok(_)` only calls `refresh`; the returned JSON (security status, log tail, release notes, diagnostics preview, trash list) is never shown anywhere. Affects "View checks" (`security.slint:11`), "Show log" (`about.slint:11`), "What changed" (`updates.slint:24`), "Export ZIP" (`security.slint:15`), "Open trash" (`storage.slint:20`). — `crates/vx-ui-settings/src/controller.rs:214-226` (drops `Ok(_)`); `crates/vx-ui-settings_more/src/lib.rs:342-370` (`run_action` returns the value) — fix: have `run_page_action` pass the `Value` to a new `SettingsState.page-result` string or a small result sheet (`in-out property<string> page-result` shown under the row), and for `list_trash` navigate to a Trash view; at minimum show "Done" or the error for every action.
- [P1] Every Settings refresh runs a live update check. `SettingsMoreData::load` calls `check_for_updates`, which is `Updater::check(true)` = a GitHub fetch (`vx-ui-settings_more/src/lib.rs:155-156`, `vx-shell/src/home.rs:184`, `vx-home/src/updater.rs:182-184`). `refresh` runs `load` (`controller.rs:63`) and is called after every Launcher/Updates toggle and every stepper (`controller.rs:284-301`, `reload = more_key`), after every page action (`controller.rs:221`), on retry and on any failed save. Each Launcher toggle therefore hits the network and also re-runs `get_storage_usage`, `list_audit_log(200)`, `get_log_tail(200)`, `list_java` and the rest. — fix: see "Cached update check" below.
- [P2] Dropdown chevron is a text glyph "⌄", not an icon. It sits at `parent.width - 28px` and its size and baseline differ from the Launcher/Java/Downloads menus. — `pages/settings_more/common.slint:16` — fix: `Image { x: parent.width - 30px; y: (parent.height - 16px) / 2; width: 16px; height: 16px; source: Icons.chevron-down; colorize: #c8c8ccFF; visible: root.dropdown; }`.
- [P2] Steppers look like plain value boxes with no affordance (shot 15 "8", shot 16 "7 days", "2 GB"). The ±46 px hit zones are invisible, and at 1180 the box fill nearly vanishes (only "8" shows). — `pages/settings_more/common.slint:51-56` — fix: add hover/pressed fill to the two TouchAreas (`background: #303238FF` on hover) and a 1 px `#ffffff26` border on the box; keep the no-glyph look from mockup 45.
- [P2] Row pitch is set per section, not from the token. `SettingsMoreStyle.row-height: 86px` (`style.slint:6`) is unused; sections use 86 (Launcher), 91 (Storage), 94 (Downloads), 95 (About), 98 (Updates), 100 (Security). Mockups vary too, so this is a consistency call. — fix: pick one pitch per family (e.g. 86 for toggles/dropdowns, 96 for button rows) and bind every section to the token.
- [P3] Dead code: the standalone sidebar and `SettingsNavRow` (with a "◈" glyph) can never show because `embedded` is always true from `settings.slint:77`. — `pages/settings_more.slint:12-23`, `:87-107` — fix: delete, or keep behind a `if !root.embedded` that is never reached and say so in the decisions log.
- [P3] Sidebar icons are outline Lucide; mockups 43–49 use filled glyphs for house, speaker, download, bars and shield. — `pages/settings/nav.slint:14-18` — fix: add filled variants (see E2) and map them, or accept outline and note it.
- Note (1180 readability, not a canvas defect): at 1180 the 17 px button labels and 18 px captions draw at roughly 10–11 px ("Remove", "Manage folder", "Check now", "Installed", runtime subtitles). They are readable but are the first thing to fail on a phone-sized window. Nothing here needs a code change unless the owner wants larger minimum text.

---

## Launcher (shot 13, mockup 43)

Checked: row centres 307/393/479/565/651/737 (mockup 305/391/…; within 2 px); toggles right-aligned to 889; the "Show on Discord" dropdown is 279 px and its menu sits 8 px below the button. No P1/P2 found on the canvas.

- [P3] Discord dropdown menu rows have no hover fill, so the list reads as static. — `pages/settings_more/launcher.slint:30` — fix: `area := TouchArea` plus `background: area.has-hover ? #ffffff10 : …` on each choice Rectangle.

---

## Java (shot 14, mockup 44)

- [P2] Managed runtime is disabled until a version is chosen, and nothing says so. Its label and button are at 48 % opacity by default, so the primary action reads as broken. — `pages/settings_more/java.slint:19` (`selected-major: ""`), `:30` (`disabled: root.selected-major == ""`) — fix: default `selected-major` to "21" (or show a caption "Choose a Java version first" under the row at `y: 150px`, 16 px muted).
- [P2] The chosen Java version is local-only. The menu assigns `selected-major` and emits nothing, and `java-major` is never bound from `SettingsState` (no `more-java-major` property exists in `pages/settings/state.slint`, and `settings.slint` does not pass it). After any refresh the choice still shows only because the binding is broken. — `pages/settings_more/java.slint:33`; `pages/settings_more.slint:45`, `:116`; `pages/settings/state.slint` — fix: add `in-out property<string> more-java-major: "";` to state, pass `java-major: SettingsState.more-java-major` in `settings.slint`, and on click emit `root.setting-changed("java.major", major)`; handle `java.major` in `setting_patch` or store it in the launcher config.
- [P2] Runtime icon tile and title block sit ~14 px higher than the row's centre line that holds "Installed" and "Remove" (shot 14: tile 569–625, Remove 590–632). — `pages/settings_more/java.slint:7-8` (tile `y: 4px`, icon `y: 15px`), `:10-11` (title `y: 4px`, subtitle `y: 39px`), vs `:12` and `:14` (`y: 0px` full height, `y: 24px`) — fix: move the tile to `y: 18px` (icon stays `y: 15px` inside it), title to `y: 18px`, subtitle to `y: 53px` (row height 92), so the block centres on y 46 with the buttons.
- [P2] Runtime name is the vendor string: "Ubuntu 21", where mockup 44 shows "OpenJDK 21". — `crates/vx-ui-settings/src/more.rs:146-147` — fix: take the implementor/product name from `list_java` (e.g. `implementor` or `product`) and fall back to "OpenJDK {major}" when the vendor is a distro name.
- [P2] Subtitle lacks source and architecture ("21.0.13.1 · System install" vs mockup "Launcher / x86_64"). — `crates/vx-ui-settings/src/more.rs:153-166` — fix: `format!("{source} / {arch}")` with `source` = "Launcher" when managed, "System" otherwise, and `arch` from the row or `std::env::consts::ARCH`.
- [P3] "Remove" is the same neutral grey as every button, although it is destructive. — `pages/settings_more/java.slint:14` — fix: give `ActionButton` a `danger` tint (`#7d3d35FF` text/border at rest) and keep the confirm dialog.

---

## Downloads (shot 15, mockup 45)

Checked: "Network" heading, row pitch 94 px, menu at x 1131–1410, y ≈ 508–664, check mark on the selected row. Matches mockup 45.

- [P2] At 1180 the "Parallel downloads" value box has no visible fill or border, so "8" floats while the "Ask me" dropdown beside it has a box. — `pages/settings_more/common.slint:52` (stepper `background: #25272cFF` on `#14161a`), `pages/settings_more/downloads.slint:11` — fix: stepper `background: #2b2e35FF` and `border-color: #ffffff30`; see X4.
- [P3] `menu-open` defaults to `true` and is `in-out`, so the menu would open if the page were ever shown without its binding. — `pages/settings_more/downloads.slint:6` — fix: `in-out property<bool> menu-open: false;`.
- [P3] `resume` is `in-out` and assigned in the menu click, so the binding from Rust is broken after the first pick. The value shown is still the saved one, so the impact is small. — `pages/settings_more/downloads.slint:5`, `:15` — fix: `in property<string> resume`; the click emits `setting-changed` only and the reload pushes the value.

---

## Storage (shot 16, mockup 46)

Checked: rows at 135/226/317/408/499/590 (mockup 178 + 91k); "free" right edge at 1409; fill is a 0–1 fraction everywhere.

- [P2] A stray 2 px accent tick sits at the bar's midpoint (x≈963 at 1920, shot 16). The fill should be ~0 here (`1.9 MB / 46.1 GB ≈ 0.004 %`), so it is not the fill. I did not find the source statically. — `pages/settings_more/storage.slint:15` (inner Rectangle, `width: parent.width * max(0, min(1, root.fill))`); fill computed at `crates/vx-ui-settings/src/more.rs:89-94` — fix: guard the inner Rectangle with `visible: root.fill > 0.001` and verify with a screenshot at fill 0.0 and 0.2; if the tick persists, something else draws at 50 % (check the adjacent `Rectangle` on line 15 for a leftover marker).
- [P3] "1.9 MB used by VortexMC" (24 px) and "46.1 GB free on disk" (18 px) share `y: 41px`, so the smaller text sits about 6 px high on the baseline. — `pages/settings_more/storage.slint:12-13` — fix: `y: 47px` on the free text.
- [P3] For real data the bar is effectively empty, so the "share of disk" metaphor reads as broken. — `storage.slint:15`, `more.rs:88-94` — fix: either show the disk (used+free) bar as in mockup 46 (20 % fill there) or give the bar a 2 px minimum when `fill > 0`.

---

## Security & privacy (shot 17, mockup 47 and 52)

Checked: row centres 171/271/… and button widths 212 px match mockup 47 within 1 px.

- [P1] "View checks" does nothing visible. It calls `get_security_status`, the result is dropped (X1), and nothing else in the panel uses it. The banner stays "All protections active" whatever the answer. — `pages/settings_more/security.slint:11` — fix: see X1; and bind the banner (E1).
- [P2] The status banner is hard-coded. `protections-active` defaults to `true` and is never set, and `more.rs` never pushes the `security` value that `load` fetches. — `pages/settings_more/security.slint:6`, `:10`; `crates/vx-ui-settings/src/more.rs` (no push); `vx-ui-settings_more/src/lib.rs:161` — fix: add `more-protections-active: bool` to `SettingsState`, set it in `more::push` from the security JSON, bind it in `settings.slint`, and pass it to `SecuritySection`.
- [P2] The status icon is an outline shield; mockup 47 has a filled shield with check, and no shield-check asset is in `ui/icons/`. — `pages/settings_more/security.slint:9` — fix: add Lucide `shield-check.svg` (and a filled circle-check) to `ui/icons/`, register them in `icons/icons.slint` (next to `shield` at line 90), and use `Icons.shield-check`.
- [P3] "Export ZIP" calls `preview_diagnostics`, so the label promises a file that is not written. — `pages/settings_more/security.slint:15` — fix: rename to "Preview" or wire to `save_diagnostics` with a file dialog.
- [P3] The confirm dialog uses one message for every destructive action ("This action may remove stored data. Continue?"), including "Forget sign-ins". — `pages/settings_more.slint:128` — fix: map `confirm-action` to per-action text (e.g. "Forget saved sign-ins? You will need to sign in again.").

---

## Updates (shot 18 error state, mockup 48 success state)

Note: no screenshot shows the success state. Shot 18 is the error (network blocked) state, so the success render is judged from code and mockup only.

- [P1] The error state is styled as success: green check and green text. The Slint test compares the status string with the exact default message "Could not check for updates", but the backend sends its own message ("Could not reach the update server: could not connect (check your internet connection)"), so `failed` is false. — `pages/settings_more/updates.slint:12` (`property<bool> failed: root.status == "Could not check for updates";`), `:14-15`; `crates/vx-ui-settings/src/more.rs:50` and `:182` (`message("Could not check for updates")` passes the backend text through) — fix: push the state key from Rust (`d.update_status()`) into a new `in property<string> update-state` on `UpdatesSection`, bind `failed: root.update-state == "error"`, and colour `current` green and other states muted/neutral.
- [P1] The error line overflows the panel. The Text has no width or wrap, so at 1920 it runs to x≈1591 past the panel edge at 1449 (shot 18), and at 1180 it is cut at the panel edge (shot 18 @1180). — `pages/settings_more/updates.slint:15` — fix: `width: parent.width - 70px; wrap: word-wrap;`, and make the Rust message short ("Couldn't reach the update server") with the detail in a second line at 18 px muted (`more.rs:182`).
- [P2] The status text sits ~6 px below its icon centre (icon 60–94, centre 77; text `y: 68px` at 24 px, centre ≈ 84). — `pages/settings_more/updates.slint:14-15` — fix: `Text { x: 70px; y: 60px; height: 34px; vertical-alignment: center; … }`.
- [P2] The success/error glyph is outline, and mockup 48 uses a filled circle-check. — `pages/settings_more/updates.slint:14` — fix: add a filled `circle-check-filled.svg` (or the Lucide `circle-check` with fill) and use it for `current`.
- [P2] The "Last checked" value is a raw UTC timestamp ("2026-12-17 23:34 UTC") where mockup 48 shows "Today, 16:42". — `crates/vx-ui-settings/src/more.rs:51-56` and `:219-236` (`format_time`) — fix: `Today, HH:MM` when the day matches local date, otherwise `Dec 17, 23:34`.
- [P2] "Check now" runs the network check twice: `run_action` calls `check_for_updates` (`vx-ui-settings_more/src/lib.rs:359-360`), then the success handler refreshes and `load` calls it again (`lib.rs:155-156`, `controller.rs:221`). — fix: resolved by the cached approach below.
- [P2] "Try again" is unreachable. It only shows when `failed` is true, which never happens (U1). — `pages/settings_more/updates.slint:16` — fix: resolved by U1.
- [P3] "Last checked" uses an 18 px muted label, which breaks the 20 px `SettingRow` label style used by the rows above it. — `pages/settings_more/updates.slint:20` — fix: `font-size: 20px; color: #f0f0f2FF;` and keep the value muted in a separate Text.
- [P1] "What changed" (release notes) produces no visible result (X1). — `pages/settings_more/updates.slint:24`.

### Cached update check (answer to the brief)

Question: does `vx-ui-settings_more`'s `load()` trigger a network update check on every settings refresh? **Yes.** `load()` calls `check_for_updates` (`lib.rs:155-156`), which is `Updater::check(true)` (`vx-shell/src/home.rs:184`), a forced GitHub fetch (`vx-home/src/updater.rs:182-190`). `refresh` is called on attach, retry, every Launcher/Updates toggle and every stepper, and after every page action (`controller.rs:63, 221, 243-245, 284-301`).

Proposed cached approach (no new network path needed):
1. `vx-home/src/updater.rs:117` already has `status()`, which reads the last result from memory or the state file and never touches the network. Expose it as a bridge method, e.g. `reg.add("get_update_status", move |_| Ok(home.updater.status()));` next to `vx-shell/src/home.rs:184`.
2. In `vx-ui-settings_more/src/lib.rs:155-156`, replace `"check_for_updates"` with `"get_update_status"`, and add it to the registered list at `lib.rs:18-40`. `load()` then never touches the network.
3. Keep the network call only for explicit "Check now": `run_action` already does this (`lib.rs:359-360`). After a successful check the refresh is cheap, so the double call (U7) disappears.
4. The automatic check already exists and is rate-limited: `home.rs:99` calls `updater.check(false)` at startup, and `check(false)` skips when `checked_at` is less than `AUTO_INTERVAL` = 6 h (`updater.rs:23`, `:186-192`). To also refresh when the Updates page is opened, add a bridge method that calls `check(false)` and fire it once from `section-selected("Updates")`, not from `refresh`.
5. Optional, same change: split `load()` so only `get_config` runs on a setting edit. `get_storage_usage`, `list_audit_log(200)`, `get_log_tail(200)`, `get_security_status`, `list_java` and `list_downloads` need not run on every toggle; they can run on section open.
6. Minor: after an offline failure `checked_at` is written as now (`updater.rs:199-202`), so the next automatic try is 6 h away. Consider a 30-minute retry for `state == "error"`.

---

## About (shot 19, mockup 49)

- [P1] "Show log" does nothing visible: `get_log_tail` is dropped (X1). — `pages/settings_more/about.slint:11` — fix: X1; open the log in a panel or hand off to `open_folder` for the log directory.
- [P2] Platform text is lower-case and has no architecture ("linux"), where mockup 49 shows "Linux / x86_64". — `crates/vx-ui-settings/src/more.rs:58` (`non_empty(d.app_platform(), "Unknown")`) — fix: capitalise the platform and append `std::env::consts::ARCH`: `format!("{} / {}", title(platform), std::env::consts::ARCH)`.
- [P2] The Platform value is a button with hover and a pointer cursor, but it does nothing. — `pages/settings_more/about.slint:9`; `pages/settings_more/common.slint:15-18` (ActionButton TouchArea) — fix: add a `read-only` flag to `SettingRow` that drops the TouchArea and the hover fill and shows the value as a static pill.
- [P2] The "Background tasks / Run 5 s demo" row (mockup 49, row 4) is missing. The section has four rows at 197/292/387/482. `vx-core/src/tasks.rs` exists, but there is no `run_background_demo` action in the repo. — `pages/settings_more/about.slint:9-12` — fix: add a row at `y: 387px` (`action: "run_background_demo"`), move Diagnostics to 482 and Slint to 577, and add the handler; or drop the row on purpose and record the decision.
- [P2] App version is fetched (`more.rs:59` sets `more-app-version`) but no control shows it. — `pages/settings_more/about.slint` (no consumer); `pages/settings/state.slint` — fix: add `in property<string> version;` to `AboutSection` and `Text { x: 0px; y: 160px; text: "Version " + root.version; color: #b0b0b6FF; font-size: 18px; }` under the subtitle.

---

## Notes and limits

- Not verified on canvas: the Updates success state (no screenshot), the audit log sub-page (`audit.slint`), the Usage sub-page (mockup 53), and the Security "View activity" target. Nothing else in this list is judged from code alone; shots 13–19 were viewed at both sizes.
- No "Loading…" state stuck in any of these shots. The `Loading…` default in `state.slint` only shows until the first refresh completes.
- Cross-section consistency: the Storage and Updates pages still differ from mockup 46/48 in font weight and spacing; the list above covers them.
- Out of scope but noticed: the Java "21/17/8" menu is hard-coded (`java.slint:33`); it should come from supported majors reported by the backend.

## Files to change

- `crates/vx-ui-slint/ui/pages/settings_more/updates.slint` (`:12` failed key, `:14-15` icon and status layout, `:16` Try again, `:20` label style)
- `crates/vx-ui-slint/ui/pages/settings_more/common.slint` (`:15-18` ActionButton TouchArea and read-only flag, `:16` chevron icon, `:51-56` stepper affordance)
- `crates/vx-ui-slint/ui/pages/settings_more/java.slint` (`:7-14` runtime row alignment and danger remove, `:19` selected-major default, `:30` disabled hint, `:33` setting-changed)
- `crates/vx-ui-slint/ui/pages/settings_more/downloads.slint` (`:5-6`, `:15` in/in-out and menu default)
- `crates/vx-ui-slint/ui/pages/settings_more/storage.slint` (`:12-13` baseline, `:15` fill guard)
- `crates/vx-ui-slint/ui/pages/settings_more/security.slint` (`:6`, `:9`, `:10`, `:15`)
- `crates/vx-ui-slint/ui/pages/settings_more/about.slint` (`:9` read-only platform, `:9-12` background-task row, version line)
- `crates/vx-ui-slint/ui/pages/settings_more/launcher.slint` (`:30` menu hover, optional)
- `crates/vx-ui-slint/ui/pages/settings_more.slint` (`:12-23`, `:87-107` dead sidebar; `:45`, `:116` java-major; `:128` confirm copy)
- `crates/vx-ui-slint/ui/pages/settings/state.slint` (new `more-java-major`, `more-protections-active`, `more-update-state`, `more-page-result`, `more-version`)
- `crates/vx-ui-slint/ui/pages/settings.slint` (bind the new properties)
- `crates/vx-ui-slint/ui/pages/settings/style.slint` (row-height token adoption)
- `crates/vx-ui-slint/ui/icons/` and `icons/icons.slint` (add shield-check, circle-check filled, chevron already present)
- `crates/vx-ui-settings/src/more.rs` (`:50`, `:58`, `:146-166`, `:182`, `:219-236`; push security, update-state and version)
- `crates/vx-ui-settings/src/controller.rs` (`:63` load split, `:214-226` keep page results, `:221` reload after action)
- `crates/vx-ui-settings_more/src/lib.rs` (`:18-40` allowlist, `:155-156` use cached status, `:359-360` keep forced check only for Check now)
- `crates/vx-shell/src/home.rs` (`:184` register `get_update_status`; section-open `check(false)`)
- `crates/vx-home/src/updater.rs` (`:199-202` shorter retry on error, optional)
