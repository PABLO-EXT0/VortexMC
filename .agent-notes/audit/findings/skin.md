# Skin page audit (mockups 20, 21, 22)

Renders: before in `.agent-notes/audit/before/`, after in `.agent-notes/audit/after/` (20-skin-catalog.png, 21-skin-my-skins.png, 22-skin-capes.png).
Measurements are pixel bounding boxes against the Linux mockups.

## Fixed
1. Cape page showed the wrong capes (Migrator, Vanilla...). Fixture now uses the mockup's six: Ember, Ocean, Amethyst, Ash, Sage, Rust.
2. Skin cards showed a diamond placeholder. Fixture skins now load, and the card shows the head (source-clip of the front face), 96x108 at (49,22), matching the mockup head box.
3. Figure preview was a placeholder in 21 and 22. The tour now applies a Pablo profile, and the figure is drawn at once (`push_figure`), not on the next tick.
4. Category tabs: label text was centred inside its tab box (+9 px on Catalog, +14 on LabyMod). Now left-aligned at the tab x. Underline for the view tabs (Catalog/My Skins) at y 54, for the source tabs (LabyMod/Critical) at y 50, as in the mockup.
5. Card rows: card top -1 px, height 258; title y 151 (was 154), heart y 145 and x 150 (was 148 / 151). Heading 'Suggested skins' size 23.5 px.
6. Heart is shown on cape cards (mockup has it). It is disabled on capes, and the save path ignores capes.
7. Cape art: box y 20, height 104; colours and fills from the mockup for all six; glyph size 40 px.
8. Top panel: name 36 px, x 331; labels 'Skin file' and 'Arm model' moved to match; Arm label y 186; 'Drag to rotate 360°' 16 px at x 23, y 345; arrows at (52,157) and (240,157); button labels 17 px.
9. Panel fill and control colours sampled from the mockup (`SkinStyle.panel` #0D0F13F0, `control` #282B30FF).
10. Logic: cape cards were sent to the skin upload path (skin_texture + upload_skin). Cape Apply now calls set_cape, or set_offline_cape for offline accounts, through `Model::cape_card_call`. The "No cape" card maps to a null cape id.
11. Logic: the start-up account and catalog replies could overwrite the tour fixture. Fixture mode now drops them (FIXTURE flag, generation bump).

## Left, with reason
- Figure pose and size. The renderer draws the figure smaller than the mockup, in a side-ish pose (the mockup is a front 3/4 view at about 300 px tall). Fix is in the renderer (`renderer_figure.inc.rs`, idle camera and scale), which is a larger change. Not touched in this pass.
- Head art: the mockup shows a shoulder band under each head. The skin crop is head only.
- Ember mark: the mockup uses a flame outline; the font has no flame glyph, so the card shows the steam mark.
- Eyes on fixture heads are plain white blocks, not the mockup's blue-grey eyes. Fixture art only.
- "Drag to rotate  360°": the mockup has a wider gap before "360°". Copy kept as is.
- Header shows "Sign in" in mockup 20 and "Pablo" in 21/22. Header is chrome, not this page.
- Choose PNG and custom Apply are still no-ops. `rfd` is not in Cargo.lock. Request filed.
- Cape hearts are shown but do nothing. The backend has no save-cape call. Request filed.
