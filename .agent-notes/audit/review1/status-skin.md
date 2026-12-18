# Status: skin (fix area skin), against findings-b.md (20–22, live skin) and findings-a.md (hero, live home)

## Independent check of the 3D figure (P1)
- The geometry is correct. Renders from the real `Figure` pipeline (240x292 page box and the pose cases) show the head centred on the body, arms on both sides, legs below, correct z-order. Offsets match the model: head 8x8x8 on top of body 8x12x4, arms 4x12x4 (slim 3x12x4) at x=±6 (±5.5), legs below. Overlay layers are drawn. Nothing is cropped at fit 0.83.
- What was visibly wrong, and fixed: (1) the head turned up to 1.2 rad off the torso, so it looked detached: now at most 0.7 rad (`HEAD_TURN`). (2) side faces fell to a 0.6 light floor and read as a black slab on dark skins: floor raised to 0.74. (3) the figure was small in its box: Skin page zoom 0.78 to 0.88.
- The fixture skins have no hat, jacket or sleeve layers (second layer 0% opaque for hat, most arms and legs). That is the art, so it is left. The mockup skin has them.

## Findings
- 20/21/22 [P1] 3D preview: [fixed] head detachment (turn clamp), black side faces (lighting), size (zoom). Verified in /tmp/fix-skin and /tmp/skin-render.
- 20/21/22 [P2] Apply disabled grey vs mockup amber: [left: behaviour, needs a decision] Apply is enabled only with a pending PNG. Enabling it in the tour needs a seeded pending file, or Apply always enabled.
- 20/21 [P2] Catalog head art (flat eyes, no pupils, symmetric hair): [left: skin art from fixtures and the catalog] not changed here.
- 22 [P2] Cape emblems are text glyphs: [fixed] Ember flame, Ocean sun, Amethyst star, Ash dotted ring, Sage petals, Rust bolt are now shapes (skin-card.slint), in the upper third.
- 22 [P2] Rust frame dull brown: [fixed] tone #E58A4FFF (bright copper, like Ember's #F99061 family). Judgement call, the owner can change it.
- 20/21/22 [P3] name weight, tab offsets, "rotate  360°" spacing: [left: not measured to 2 px in this pass].
- 23/24 [P1] letter avatars on Accounts: [left: accounts area]. `vx_ui_skin::head` is ready for it (see requests-shared.md).
- live skin [P2] empty preview: [fixed] arrows and the drag hint are hidden when there is no figure. The diamond glyph stays; a default Steve/Alex model is not added: [left].
- live skin [P2] error copy twice: [fixed] "Couldn't reach laby.net" with "Check your connection and try again." (page.rs `tidy_error`, with a test).
- live skin [P2] Retry as a bare link: [fixed] secondary SkinButton.
- live skin [P2] error text in pink: [left: design choice; pink kept for errors].
- live skin [P3] header avatar vs "no skin" text: [left: shell/header area].

## Hero (findings-a: 01–03 and live home), pages/home is not in this area
- [P1] hero flat, low-res: [partly] the figure's lighting and head turn are fixed for it too. Low-res: left, the home code passes dpr 1.0. Requested in requests-shared.md.
- [P2] detached shadow pill: [left: pages/home/hero.slint]. Requested in requests-shared.md.

## New helper
- `crates/vx-ui-skin/src/head.rs`: `head_pixels(&Texture, size)` (Send) and `head_image(&Texture, size)` (UI thread). Front face with the hat blended on top, nearest-neighbour. Tests included.

## Tests
- `cargo +1.100.0 test -p vx-ui-skin`: 38 passed, 4 ignored (the ignored ones write PNGs to /tmp/skin-render; run with `-- --ignored`).
- `cargo +1.100.0 clippy -p vx-ui-skin --all-targets -- -D warnings`: clean. `cargo build -p vx-ui-slint`: compiles.
- Renders: /tmp/fix-skin/20-skin-catalog.png, 21, 22; /tmp/fix-skin-live/skin.png.
