# 08 — Settings audit (B): Home & startup, Motion & sound, plus the seven settings_more sections

Scope: shots 11 and 12 at 1920 and 1180, mockups 41, 42, 43, 44, 45, 46, 47, 48, 49, 52 (Linux set), the code in `crates/vx-ui-slint/ui/pages/settings*`, and the Rust settings controller. Nothing was edited, built or run. Line numbers are from the files as they stand on this branch.

Headline: the seven sections Launcher, Java, Downloads, Storage, Security & privacy, Updates and About (plus the Usage and Audit log sub-pages) are not reachable at all. `SettingsPage` only has `if` branches for the five older sections, so the nav items open an empty panel. Wiring `SettingsMorePage` in fixes that, but it also exposes its own bugs (listed below). Home & startup and Motion & sound are close to mockup 41/42 at 1920 (rows within 1–2 px); their findings are small.

---

## Settings wiring (cross-cutting, `settings.slint` / `settings/nav.slint`)

- [P1] Launcher, Java, Downloads, Storage, Security & privacy, Updates and About nav items open a blank right-hand panel: the sidebar sets `SettingsState.section` to those labels, but the only views are the five `if` branches. `SettingsMorePage` is never instantiated (no file imports `settings_more.slint`). — `crates/vx-ui-slint/ui/pages/settings.slint:52-56` — fix: wire it as in "Wiring SettingsMorePage" below.
- [P1] Nothing on the Rust side consumes the settings_more data. `vx-ui-settings_more` is listed in the root `Cargo.toml:43` but no crate depends on it, so `SettingsMoreData::load`, `apply_setting` and `filter_audit_events` never run. `on_action` (`controller.rs:274`) only handles reset/wallpaper/preset/`navigate`; everything else hits the default arm at `controller.rs:311` and shows "Not available in this build yet." — fix: add the settings_more controller to `vx-shell`/`vx-ui-settings` and handle each action key (`clear_caches`, `get_security_status`, `install_java:*`, `remove_java:*`, `check_for_updates`, `open_folder:*`, `get_log_tail`, `about_slint`, etc.).
- [P2] The active nav pill is 351 px wide from x=20, so it runs flush into the panel's inner right edge. In shot 11 (1920) it spans x≈106→456; mockup 41 spans 107→437 (20 px inset each side). — `crates/vx-ui-slint/ui/pages/settings/nav.slint:9` — fix: `width: 330px;`.
- [P2] Security & privacy nav icon is `Icons.lock-keyhole`; mockups 47/52 show a shield-with-check. The nav icons are also outline Lucide while the mockup uses filled glyphs for house, speaker, download, bars and shield. — `pages/settings/nav.slint:17` — fix: `Icons.shield` (shield.svg exists); filled variants are P3 polish.
- [P2] Title fonts are inconsistent. `PageTitle` (controls.slint) uses Inter; `SettingsMorePage` titles and sub-heads use Space Grotesk (`settings_more.slint:93`, `downloads.slint:10`, `java.slint:17`, `audit.slint:16`, `about.slint:6`). The sidebar "Settings" header is Space Grotesk in both shot and mockup and should stay. — fix: `font-family: "Inter"` on the content titles and sub-heads listed.
- [P3] Row origins are fractional (`122.6px + n × 86.4px`), so 1 px rules land on half pixels and look soft. — `pages/settings/startup.slint:12-19`, `motion.slint:12-17`, `settings/style.slint:3` — fix: snap each row y, e.g. `y: round((122.6px + n * 86.4px) / 1px) * 1px`, or use an integer pitch of 86px.
- [P3] Toggle right edge is at x 842 + 48 = 890, one pixel past the 889 px content width and its divider. — `pages/settings/controls.slint:166` / `settings/style.slint:10` — fix: `toggle-left: 841px`.

## Home & startup (shot 11, mockup 41)

- [P2] "Edit link" (Community link) posts action `edit_community_link`, which the controller does not handle, so clicking shows the "Not available in this build yet." error banner. — `pages/settings/startup.slint:19` — fix: implement the action or hide the row until it exists.

Checked, no defect: row centres match mockup 41 within 1 px (305/392/479/565/652/738/825/911 vs 305/392/479/565/652/738/825/911); "Start on" and "Skin source" dropdowns are at x 1196–1407 as in the mockup; toggles at 1361–1409.

## Motion & sound (shot 12, mockup 42)

- [P2] "Play sound" posts `sound_preview`, which `on_action` does not handle; clicking shows the "Not available" error. — `pages/settings/motion.slint:17` — fix: handle `sound_preview` in `controller.rs` `on_action` (play a test cue at `sound-volume`), or hide the row.

Checked, no defect: row centres match mockup 42; slider track 1117–1330 with knob at 1213 (mockup 1212); "45%" readout right-aligned at 1407.

## Launcher (no shot; static vs mockup 43)

- [P1] Every toggle and the "Show on Discord" choice write keys that `config_patch` does not know: `launcher.minimize_on_launch`, `launcher.prefetch`, `launcher.tray`, `launcher.close_to_tray`, `launcher.discord_rpc`, `launcher.discord_detail`, `launcher.check_updates`. These fall to the default arm and show "The current backend does not support launcher.…", and the toggle snaps back. — `crates/vx-ui-slint/ui/pages/settings_more/launcher.slint:13-18, 20-21`; `crates/vx-ui-settings/src/patch.rs:161` (default arm) — fix: add these keys to `config_patch` (bool → `nest`, discord_detail → string), or route them through `vx-ui-settings_more::apply_setting` once that crate is wired in.
- [P1] `discord-detail` is declared `in property` (`launcher.slint:9`) but assigned inside the component (`launcher.slint:25`). Slint rejects assignment to an input property, so this is probably a compile error. `settings_more.slint` is not imported by anything, so it has never compiled and this has not surfaced. — fix: `in-out property<string> discord-detail: "minimal";` at `launcher.slint:9`. The compile check must be run once it is wired.

Checked, no defect: row centres (167 + 86k) match mockup 43 (165 + 86.6k) within 2 px; the detail menu (y 517, 279 px wide) sits below the dropdown and is declared after the rows, so it draws on top.

## Java (shot none, mockup 44)

- [P1] The open "Java version" menu is declared before the "Managed runtime" row (`java.slint:13-15` vs `java.slint:16`). Later siblings paint on top, so the Install button (x 677–889, y 129–173 in section space) covers the "21" and "17" items when the menu opens. — fix: move the menu Rectangle (`java.slint:13-15`) to after line 16 (declaration order is z-order).
- [P1] A click anywhere on a detected-runtime row fires `remove_java:<id>` at once, with no confirmation, and the row has no visible remove control. — `java.slint:30` — fix: delete the full-row TouchArea; add a trailing "Remove" ActionButton that sets `confirm-action = "confirm:remove_java:" + id`, and add that case to the Continue handler (`settings_more.slint:110`).
- [P2] "Installed" is placed at `parent.width - 92px`, so it ends about 20 px short of the content's right edge (mockup 44: right edge 1409). — `java.slint:29` — fix: `Text { x: parent.width - 180px; width: 180px; y: 0px; height: parent.height; horizontal-alignment: right; vertical-alignment: center; text: "Installed"; color: #7ed69aFF; font-size: 18px; }`.
- [P2] The runtime subtitle is hard-coded "Detected Java runtime"; mockup 44 shows "Launcher / x86_64" and "System / x86_64". — `java.slint:18-19, 28` — fix: add `source` and `arch` in-properties fed from `list_java`, and bind the subtitle to `source + " / " + arch`.
- [P2] The runtime icon is the "⬡" text glyph in a tinted tile (`java.slint:26`); mockup 44 shows a block-icon image. — fix: `Image { x: 15px; y: 15px; width: 26px; height: 26px; source: Icons.cpu; colorize: root.accent; }` inside the 56 px tile, or supply the real asset.
- [P2] `selected-major` is `in-out` and bound from `java-major` (`settings_more.slint:96`), but the menu assigns `root.selected-major = major` (`java.slint:14`), which breaks the binding. Later Rust updates to `java-major` will not show. — fix: make it `in property`, and emit `setting-changed("java.major", major)` from the click handler instead of assigning.
- [P3] The version selector shows a chevron (`java.slint:12`, `dropdown: true`), while mockup 44 shows a plain value box with "21" centred. — fix: `dropdown: false` (keep the menu toggle in the row's activated handler), if the mockup is the target.

## Downloads (shot none, mockup 45)

- [P1] Stepper clicks never reach a setting: the stepper posts `step:downloads.max_parallel:increment` through `action-requested`, which `settings.slint:18-21` passes to `SettingsState.action`, and the controller's default arm returns "Not available in this build yet." — `pages/settings_more/common.slint:56-57`, `downloads.slint:11`, `pages/settings.slint:18-21` — fix: compute the next value at the source and emit `setting-changed` (`downloads.max_parallel`, value clamped 1–32), or route `step:` keys in `settings.slint` to `SettingsState.setting-changed`.
- [P2] "Parallel downloads" is drawn as −/6/+ (`common.slint:51-58`). Mockup 45 shows a plain 212 px value box "6" with no glyphs. — fix: remove the `−`/`+` Text elements (`common.slint:53,55`) and keep the two hit areas (`lines 56-57`) so the row reads as the mockup.
- [P2] `resume-label` is `in-out` with a default computed from `resume` (`downloads.slint:7`) and then assigned in the menu click (`downloads.slint:15`), which breaks the binding. — fix: `out property<string> resume-label: …` computed from `resume`, and drive the change through `setting-changed` only.

Checked, no defect: menu panel at x 1131–1410, y 508–664, check-mark on the selected row, rows at 47 px pitch, matching mockup 45.

## Storage (shot none, mockup 46)

- [P2] "Trash retention" and "Trash size limit" are −/+ steppers (`storage.slint:17-18`), so they hit the same "Not available" path as Downloads. Mockup 46 shows plain values "30 days" and "5 GB". — fix: as for Downloads (plain value box; route the step through `setting-changed`).
- [P2] The usage bar uses `fill / 100` (`storage.slint:14`), but `usage.slint:10-15` uses 0–1 fractions, so the Rust contract for the same kind of value is ambiguous. — fix: use 0–1 everywhere; drop the `/ 100`.
- [P3] The progress bar is 9 px tall (`storage.slint:14`); mockup 46 is about 6–7 px. — fix: `height: 7px; y: 96px;`.

Checked, no defect: row centres (180 + 91k) match mockup 46 (178 + 91k); "72.4 GB used by VortexMC" and "286 GB free on disk" align to 519 and 1409.

## Security & privacy (shot none, mockup 47 and audit view 52)

- [P1] Every action in this section goes to the destructive confirm dialog. `action-requested(name) => { root.confirm-action = name; }` routes "View checks" (`get_security_status`) and "Export ZIP" (`preview_diagnostics`) into "This action may remove stored data. Continue?", and Continue does nothing for them. — `pages/settings_more.slint:99` — fix: `action-requested(name) => { if name.starts-with("confirm:") { root.confirm-action = name; } else { root.action-requested(name); } }`.
- [P2] The status glyph is the "⬡" text character (`pages/settings_more/security.slint:7`), not the green shield-with-check in mockup 47. — fix: `Image { x: 9px; y: 60px; width: 30px; height: 30px; source: Icons.shield; colorize: #7ed69aFF; }` (or the matching shield-check asset). Use the danger colour and `Icons.triangle-exclamation-point` when unprotected.
- [P3] `protections-active` is never bound (`security.slint:4`), so the banner always says "All protections active". — fix: bind it from the `get_security_status` result in `settings_more.slint`.

Checked, no defect: row centres (424/524/623/723/823) match mockup 47 (423/523/622/722/822) within 1 px; button widths 212 px.

## Updates (shot none, mockup 48)

- [P1] The status text is drawn twice when loading or after an error. `updates.slint:10` draws `root.status` at 24 px in green, and `updates.slint:18` draws the same string again at 20 px grey at the same position, so the glyphs overlap. — fix: remove the `status` Text at line 10 and show a single Text whose colour and size depend on state, e.g. `color: root.status == "Could not check for updates" ? #f08a7aFF : root.status == "Loading updates…" ? #b0b0b6FF : #7ed69aFF;`.
- [P2] The green check and green text also show for the error state (`updates.slint:9-10`). — fix: colour and icon follow state; hide the check while loading.
- [P2] The check is the "✓" glyph (`updates.slint:9`), not the filled circle-check in mockup 48. — fix: `Image { x: 9px; y: 60px; width: 34px; height: 34px; source: Icons.circle-check; colorize: #7ed69aFF; }`.
- [P2] "Try again" (`updates.slint:19`) is plain text with no TouchArea, so it does nothing. — fix: make it a button that calls `action-requested("check_for_updates")`.
- [P3] "Check now" (`updates.slint:14`) is a bare Rectangle with no hover or pressed state. — fix: use `ActionButton { x: parent.width - 212px; y: 27px; width: 212px; label: "Check now"; action: "check_for_updates"; accent: root.accent; activated(a) => { root.action-requested(a); } }`.

Checked, no defect: "Check automatically" toggle at y 201 (mockup 200), "Last checked" row at 299 (mockup 297), "Release notes" at 397 (mockup 395).

## About (shot none, mockup 49)

- [P2] The "Background tasks / Run 5 s demo" row (mockup 49, 4th row) is missing; the section has four rows at 197/292/387/482 (`about.slint:8-11`). — fix: add a row at y 387 (`action: "run_background_demo"`) and move Diagnostics to 482 and Slint to 577, or drop the row on purpose if the demo is dev-only (log that decision).

Checked, no defect: title and subtitle positions match mockup 49 within 3 px; row pitch 95 px matches; the 279 px platform box matches.

## Audit log (shot none, mockup 52)

- [P1] Only five events can show. The list is five hard-coded `AuditRow`s with `event-one` … `event-five` (`audit.slint:19-23`), while the controller loads up to 200 (`vx-ui-settings_more/src/lib.rs`, `list_audit_log` with 200). — fix: replace the five rows with a `for` over a `[AuditEvent]` model inside a Flickable of height ≈ 530 px (from y 184 to 714), with the clear link pinned below.
- [P1] An empty log shows five blank rows with dividers. Each row's `visible` is `root.query == "" || …`, which is true when nothing is typed (`audit.slint:19-23`), so the blank rows show, and "No audit events" (`audit.slint:26`) sits on top of the first one. — fix: `visible: root.event-one != "" && (root.query == "" || root.event-one.contains(root.query))` on each row; show "No audit events" alone when all rows are empty.
- [P2] The search field has no placeholder and uses the "⌕" glyph (`audit.slint:17`); mockup 52 shows a search icon and "Search events" placeholder. — fix: `Image { x: 16px; y: 14px; width: 20px; height: 20px; source: Icons.search; colorize: #c8c8ccFF; }` and a muted `Text { x: 43px; text: "Search events"; visible: root.query == ""; }`.
- [P2] The "All events" filter is dead: its TouchArea fires `audit-filter` (`audit.slint:18`), which nothing handles, and the "⌄" glyph is text. — fix: `Image` with `Icons.chevron-down` and wire to `filter_audit_events(events, query, kind)` (already in `vx-ui-settings_more/src/lib.rs:207`, unused).

Checked, no defect: row pitch 78 px and timestamp right edge (1403 vs mockup 1404) match mockup 52; the "Clear audit log" link is in the right red colour.

## Wiring SettingsMorePage (answer to the brief)

1. **Selection property and ids.** Selection is `SettingsState.section` (a string in `pages/settings/state.slint:6`). `SettingsMorePage` takes the same string through `section`. The ids are exactly the nav labels: `"Launcher"`, `"Java"`, `"Downloads"`, `"Storage"`, `"Security & privacy"`, `"Updates"`, `"About"`. Two internal sub-pages are reached from inside: `"Usage"` (Storage → Disk usage) and `"Audit log"` (Security → View activity). These must match the strings in `vx-ui-settings/src/lib.rs:12-24` (`NAVIGATION`).

2. **Canvas placement.** `SettingsPage` sits at app (86, 57) × scale. Its own content panel is at (391, −3), 973×850. `SettingsMorePage`'s content panel is also at x 391, so place the component at `x: 0px; y: -3px;` inside `SettingsPage`, at root level after the content Rectangle (`settings.slint:67`). Its title (y 38), rule (y 108) and sections (y 110) then land where mockups 43–52 put them, within 1–3 px (checked above).

3. **Edits in `pages/settings.slint`:**

```slint
import { SettingsMorePage } from "settings_more.slint";

// in SettingsPage, before the children:
pure function is-more(s: string) -> bool {
    s == "Launcher" || s == "Java" || s == "Downloads" || s == "Storage"
        || s == "Security & privacy" || s == "Updates" || s == "About"
        || s == "Usage" || s == "Audit log"
}

// after the content Rectangle (after line 67):
SettingsMorePage {
    x: 0px; y: -3px;
    visible: root.is-more(SettingsState.section);
    embedded: true;
    accent: Tokens.accent;
    section: SettingsState.section;
    section-selected(name) => { SettingsState.section = name; }
    setting-changed(key, value) => { root.changed(key, value); }
    action-requested(name) => { root.act(name, ""); }
}
```

   Also change the nav `active` expressions at `settings.slint:44` and `:46` so Storage stays lit on Usage and Security stays lit on Audit log: `active: item == SettingsState.section || (item == "Storage" && SettingsState.section == "Usage") || (item == "Security & privacy" && SettingsState.section == "Audit log")`.

4. **Edits in `pages/settings_more.slint`:**
   - `:13` change `in-out property<string> section` to `in property<string> section`, so the binding is never broken.
   - Add `in property<bool> embedded: false;`.
   - Wrap the sidebar Rectangle (`:70-89`) in `if !root.embedded :` so its duplicate nav is hidden.
   - Remove every `root.section = …` assignment (`:81, 83, 85, 87, 98-103`) and keep only the `section-selected(...)` call.
   - Content panel (`:90-92`): `background: root.embedded ? transparent : SettingsMoreStyle.panel; border-width: root.embedded ? 0px : 1px;` so `SettingsPage`'s panel shows through and there is no double border.
   - `:99` security routing (see the Security finding).
   - `:93` title font to `"Inter"`.

5. **Data.** The data properties (`storage-used`, `java-runtime-one`, `app-version`, `update-status`, `audit-event-one`…) are not on `SettingsState`, so nothing feeds them. Add them to `pages/settings/state.slint` and bind them in the `SettingsMorePage` block, with Rust setting them from the settings_more controller. Until then, the sections show their placeholder text ("Loading…", "No runtimes detected").

## Files to change

- `crates/vx-ui-slint/ui/pages/settings.slint` (import, `is-more`, the new block, nav `active` expressions, the `act` routing for `step:` keys)
- `crates/vx-ui-slint/ui/pages/settings_more.slint` (`section` → `in`, `embedded`, sidebar guard, remove internal section writes, content-panel background, security routing, title font, Java/Downloads/Storage action routing)
- `crates/vx-ui-slint/ui/pages/settings/nav.slint` (`:9` width 330, `:17` shield icon)
- `crates/vx-ui-slint/ui/pages/settings/startup.slint` (`:19` Edit link)
- `crates/vx-ui-slint/ui/pages/settings/motion.slint` (`:17` sound preview)
- `crates/vx-ui-slint/ui/pages/settings/controls.slint` (`:166` toggle overhang, via `settings/style.slint:10`)
- `crates/vx-ui-slint/ui/pages/settings/style.slint` (`:3` row pitch, optional snapping)
- `crates/vx-ui-slint/ui/pages/settings_more/launcher.slint` (`:9` in-out `discord-detail`)
- `crates/vx-ui-slint/ui/pages/settings_more/java.slint` (menu z-order, row remove, Installed alignment, subtitle, icon, `selected-major`)
- `crates/vx-ui-slint/ui/pages/settings_more/downloads.slint` (`resume-label`, menu default, stepper routing)
- `crates/vx-ui-slint/ui/pages/settings_more/common.slint` (`:51-58` stepper glyphs and routing)
- `crates/vx-ui-slint/ui/pages/settings_more/storage.slint` (`:14` fill units and bar height, `:17-18` steppers)
- `crates/vx-ui-slint/ui/pages/settings_more/security.slint` (`:7` icon, `:4` protections)
- `crates/vx-ui-slint/ui/pages/settings_more/updates.slint` (`:9-10` duplicate status, `:18-19` loading/error, `:14` Check now)
- `crates/vx-ui-slint/ui/pages/settings_more/about.slint` (`:8-11` missing row)
- `crates/vx-ui-slint/ui/pages/settings_more/audit.slint` (`:17-27` search, filter, rows, empty state)
- `crates/vx-ui-settings/src/patch.rs` (`:96-161` add the launcher/downloads/trash keys to `config_patch`)
- `crates/vx-ui-settings/src/controller.rs` (`:274-311` `on_action` for every settings_more action key; `sound_preview`, `edit_community_link`)
- `crates/vx-ui-settings_more/src/lib.rs` plus the root `Cargo.toml` and `vx-shell`/`vx-ui-settings` manifests (add the dependency so the data path exists)

## Notes and limits

- Nothing was compiled, per the brief. Items marked "compile error" need a `cargo` build to confirm. `settings_more.slint` has never been compiled because nothing imports it.
- Shots for sections 43–49 and 52 do not exist, so those sections are judged statically against the mockups, not on screenshots.
- The 1180 shots were read for judgment only; scaling differences were not reported.
- Mockup 53 (Usage) is outside this brief; the Usage sub-page was only read for the wiring.
- Sakura glass and the logo were left alone, as the brief and owner asked.
