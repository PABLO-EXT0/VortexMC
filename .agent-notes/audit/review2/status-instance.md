# Status — area instance (findings-c.md, round 2)

Renders: /tmp/fix-instance (mockup states 26, 27, 30, 31, 35, 36, 50, 54) and /tmp/fix-instance-live (seeded home).

## P2
- [fixed] Item tiles blank in Content lists (27–30): content.slint thumbnail guard now checks the image width; an empty image gets the ItemIcon letter tile. Same ItemIcon on 35/50/54.
- [fixed] Live instance thumbnail: header shows the cover when there is one, else ItemIcon with the instance name (instance.slint).
  [left: the seeded live home writes a flat teal cover file (scripts/seed-fixture-home.sh, not in my area), so the header still shows that flat image.]
- [fixed] Live world thumbnails hatched glyph: saves.slint shows the cover when present, else the ItemIcon letter tile of the world name.
- [fixed] Details values 16/600 → 18/700; labels 17 → 18 (overview.slint).
- [fixed] Primary button labels 600 → 700 (action_button, Launch, Open health, Run check, Open content, Save changes).
- [fixed] Secondary labels 400 → 500 (saves header and action buttons, Try again, Launch safe mode, Ignore warning, Restore warning, settings field values).
- [fixed] "/" separators widened to three spaces per side (Rust subtitles/details/saves/diagnostics; Slint strings).
- [fixed] Dropdown chevrons raised 5 px (dropdown.slint); settings chevron raised 3 px.
- [fixed] Diagnostics sub-tab underline moved down 6 px (diagnostics.slint).
- [fixed] Mod name / world name / title weight 600 → 700 (content rows, mod information, saves rows).
- [fixed] Popup checkmark moved (x −7, y −3) and bolder; popup labels 500 (content.slint).
- [fixed] Field labels 2 px higher (content.slint).
- [fixed] Mod information header divider no longer overruns (1305 px).
- [fixed] Instance header title 700 at y 33.
- [fixed] Header thumbnail corners 6 px; world thumbnails and images 8 px.

## P3
- [fixed] Remove mod 18/700 (mod_information.slint).
- [fixed] Settings row labels 19 px; chevron 3 px higher.
- [fixed] Dropdown value text 17/500 (dropdown.slint).
- [fixed] "Last check" fallback reads "Never" when no check timestamp exists (vx-ui-instance_more/src/lib.rs).
- [fixed] Capture copy spacing (fixture).
- [left: data/mock art gap] Per-item art on 27/28/29/50/54 is the letter tile, not the mockup's pack art (accepted gap).
- [left: copy decision] Empty-state "Add mods" CTA duplicates the header button on the live Content empty state; not in any mockup, so the choice is left to the owner.
- [left: out of area] Relative-time wording differs ("1 day ago" here, "Yesterday" in the tour fixtures and vx-ui-settings_more). One formatter needs a shared change; not in my crates.
- [left: out of area] Shared field component (controls/field.slint) and shared ItemIcon not touched.
- [left: not in my area] Stat values "84h 12m" width, "1 warning" 1px, row 2px drifts on 26: minor, not changed.
- [left: not in my area] Disabled buttons have no reason or tooltip (copy/logic, shared action states).
- [left: P3 not done] Trash/info glyph colour and stroke (27), 35 "1 warning" title y, 54 "Open folder" x (2 px), content dead space under empty state.
