# instance-b requests

- Row images (Worlds, Screenshots, Servers, Backups): the mockups show world icons, screenshot previews, server icons and backup previews at 193x108. MoreRow carries only id/title/detail, so the page still shows placeholder tiles. Needs an image or path field on MoreRow, filled by the bridge (owner: instance-a / vx-ui-instance_more).
- Diagnostics row icons: mockup shows mod and resource-pack icons at 55x55. Same need as above, from the health bridge.
- Check history: the tab exists but has no data. Needs a history list from vx-health with the same row shape (owner: health bridge).
- Fixture copy: crates/vx-ui-instance_more/src/lib.rs lines 122-128 should match mockup 35/50 ("Northstar runs 1.21.4. Keep this mod disabled until a compatible update is available."). The tour Ignored state should show Warnings 1 as in mockup 50.
- ui/controls/field.slint: FieldBox placeholder colour is muted, mockup 36 shows it at full text colour; DropdownBox text is centred, mockup is left at 20 px. Instance-b no longer uses these for the Settings page, so the owner can change them without affecting this page.
- Instance state: .agent-notes/audit/requests/instance-state.md did not exist when I checked, so no bindings were made beyond the existing properties in instance_more.slint.

## Status (w2, shared-file pass)
- Fixture copy (`vx-ui-instance_more/src/lib.rs`): the warning detail now reads "Northstar runs 1.21.4. Keep this mod disabled until a compatible update is available."; the Ignored state keeps "Warnings 1" (mockup 50). Handled.
- ui/controls/field.slint (FieldBox placeholder, DropdownBox alignment): left. No page uses either control now.
- Row thumbnails, diagnostics icons, check history data: left (bridge data).
