# Requests for shared files (from the shared-area fix agent)

Shared tokens and controls now exist in my area. Page owners: adopt them in your files, since I did not edit these.

## Tokens (crates/vx-ui-slint/ui/tokens.slint), already landed
- `Tokens.panel` (#16181CFA): the one near-opaque dark page surface. Replace per-page glass tints and flat panel
  fills (horizon/glass_card.slint, instances/style.slint, skin/style.slint, settings/style.slint,
  settings_more/style.slint, discover/style.slint, home/style.slint, instance/style.slint) with it.
- `Tokens.popover` (#1A1814FF): opaque surface for every menu, picker and header popover. Use it for any popover
  background with alpha below FF (currently e.g. discover/filter_menu.slint `#131619FA`).
- `Type` global: `ui-family` ("Inter"), `display-family` ("Space Grotesk", hero greeting only), `heading-weight` (700),
  `label-weight` (500), `strong-weight` (600), `page-title` (34px), `section-heading` (22px).
  Use `font-family: Type.ui-family; font-weight: Type.heading-weight;` for page titles and section headings.

## Controls (crates/vx-ui-slint/ui/controls), already landed
- `ToggleSwitch` (controls/inputs.slint) is now the mockup geometry: 48x26, 20px knob, 3px inset, near-black knob on,
  white knob off, grey track #5A5D66. Replace `ToggleControl` in pages/settings/controls.slint (and its users in
  pages/settings/tab-order.slint, pages/settings_more/common.slint) with it so there is one toggle.
- `ControlStyle.menu` and `ControlStyle.surface` are now opaque (FF).

## Specific requests
- pages/discover/filter_menu.slint:16: background `#131619FA` -> `Tokens.popover`. The filter menus show the rows and
  Install buttons behind them (findings-a P1 x6). Also check the menu's z-order in pages/discover.slint.
- pages/discover (widgets/page.slint:6): page title "Discover" -> `Type` heading face (Inter 700), not Space Grotesk.
- pages/home/recent_rail.slint:28: "Recently played" -> Inter `Type.heading-weight`, size and y per mockup 01.
- pages/settings/* and pages/settings_more/*: section headings and page titles ("Rotation library", "Detected runtimes",
  "Network", "Tab order and visibility", "Audit log", "Disk usage", "Downloads", "Security & privacy", About wordmark)
  -> Type heading face. Dropdown values left-aligned at 20px inset, not centred. Panel surface -> Tokens.panel.
- pages/instance.slint:121: tab widths are hard-coded (`w: 75px` for Shaders, `w: 109px` for Diagnostics) and clip the
  last letter. Measure the label or widen. Keep the active underline the label's width.
- pages/instance/*: "Horizon / 1.21.4" separators: mockup uses two spaces around "/" and the middle dot spacing.
- pages/horizon.slint:125: skip empty build segment (no double "/"); step tracker must be sequential.
- Empty-state and panel-fill work on Instances/Accounts/Horizon: use Tokens.panel.
- Item artwork (mods, packs, shaders, results, downloads, notifications, rail cards): use the new
  `controls/item_icon.slint` `ItemIcon` once it lands (I will add it last; it is a fallback, do not add new glyphs).

## Done by the shared agent in its own files (for information)
- Tour: accent and match-accent reset after mockup 38, so 39-53 and 54 are amber again; mockups 09-54 use the lakeside
  wallpaper (Discover had the windmill); unread dot on every tour state; mockup 07 shows the restore glyph.
- Header: per-tab underline (as wide as its label), active tab 600, wordmark 700 at 23.5px, settings gear with its hole,
  download as a solid arrow over a bar, refresh as a single arrow, unread dot size and position, avatar radius 4px.
- Panel fill, instance picker and Dropdown/ContextMenu surfaces are fully opaque.

## From the settings fix agent (settings area)

1. [vx-ui-shell, crates/vx-ui-shell/src/lib.rs:285-288] The backdrop reads the config key `appearance.wallpaper` as a file path (`PathBuf::from`). The config stores a wallpaper id ("lakeside", "aurora", ...), so the path never exists and the live app always falls back to the windmill default. That is why live/settings.png shows the windmill backdrop while the theme preview shows Lakeside. Fix: resolve the id to its path through the list_wallpapers rows (or let the settings controller pass the path), then the preview in crates/vx-ui-settings/src/controller.rs:266 and the backdrop agree. Settings side is unchanged: the preview already uses the selected id.
2. [icons/icons.slint, shared] The mockup's filled glyphs (shield-check, circle-check, search, palette, dashboard, home, speaker, cog) are not in icons/. Settings now uses the existing check/shield/circle-x icons with shapes for the success states. A filled icon set would let nav, search and header match the mockup exactly.
3. [tour accent, vx-ui-shell tour_settings.rs] Accent stays on aurora teal for states 39–53. Settings does not touch it; this is the shared agent's item.
4. [tokens, shared] SettingsStyle.panel (#16181DF2) is now the one settings panel surface, used by both settings modules. If the shared tokens agent adds a panel token, point SettingsStyle.panel at it.

## From skin (fix area skin)
- For the Accounts agent: `vx_ui_skin::head::head_pixels(&Texture, size) -> SharedPixelBuffer<Rgba8Pixel>` (Send; the 8x8 front face with the hat layer blended on top, nearest-neighbour scaled to size x size) and `vx_ui_skin::head::head_image(&Texture, size) -> slint::Image` (UI thread only). Build the `Texture` with `vx_ui_skin::decode_png_b64(base64_png)`. The accounts face in crates/vx-ui-accounts/src/lib.rs (around line 330) is a separate copy of the same blend and can switch to `head_pixels`; the skin crate is not changed for that.
- Home hero (pages/home/hero.slint, not owned by skin): the hard-edged "pill" under the feet is not part of the figure. Replace it with a blurred ellipse that touches the feet. Also `render_player` in crates/vx-ui-home/src/lib.rs builds the figure at dpr 1.0 (165x295), so the hero is soft on HiDPI screens. Pass the window scale factor into `Figure::new` (its `dpr` argument) so the hero is drawn at device pixels.
- The figure renderer (vx-ui-skin) changed for everyone who draws it: the side faces get a brighter ambient floor, the head turns at most 0.7 rad off the torso, and the default zoom on the Skin page is 0.88. The Home hero and the tour hero call `Figure::new` with their own zoom and are not affected by the zoom change; they do get the lighting and head-turn changes.

## From instances-accounts-horizon (fix area b)
- Skin crate (crates/vx-ui-skin, `fixtures` is private): account heads. Accounts (pages/accounts/account_line.slint, pages/accounts.slint) show letter tiles in the tour (findings 23/24 P1) and offline/live (P2) because there is no head image to show. Ask: a public `pub fn` in vx-ui-skin that returns the 8x8 front face (base layer 8,8 + overlay 40,8, same as vx-ui-accounts `decode_avatar`) for a tour account name, plus a default Steve/Alex face for accounts with no skin. vx-ui-accounts `load_avatar` already accepts this shape. Until then the letter fallback stays.
- Shared panel fill: crates/vx-ui-slint/ui/tokens.slint `glass: #141A24D9` is navy-tinted; mockups sample ~#1C1D23. Accounts uses a literal #14171DD9, Instances #141517E8, Horizon #181A20D9 (pages/horizon/glass_card.slint). Ask: one neutral `Tokens.panel` for all pages, and move these three onto it.
- Icons: crates/vx-ui-slint/ui/icons/icons.slint `settings-filled` is the blob glyph. Instance cards/rows now use pages/instances/cog.svg as a stopgap. Ask: replace settings-filled.svg with a solid toothed cog with a centre hole, then drop cog.svg. Play triangles (`play-filled`) are rounded; mockup is sharp.
- Header (crates/vx-ui-slint/ui/chrome/header.slint): action icon family (settings, refresh, download, bell), square pixel-head avatar (not a dome). The bell unread dot is present in the live render now.
- Space Grotesk still used outside my pages: pages/settings/interface.slint, pages/skin/browser.slint, pages/skin/preview.slint, controls/gallery.slint, pages/home/hero.slint, pages/home/instance_card.slint, widgets/page.slint. Mockups use Inter bold for every title.
- Tour seed (crates/vx-ui-shell, crates/vx-ui-instances fixtures): wallpaper for 17–24 should be the sunset cabin/lake from the mockups, not the windmill field. Card art for Cherry Grove and Sky Factory should be the mockup art (cherry blossom waterfall, sunflower valley). Live shots without covers use the new gradient placeholder.
- Live shots: `scripts/local-shots.sh <dir> live` seeds the home; `scripts/local-shots.sh <dir> <routes>` does not, so live routes read an empty home. Worth a note in the script header.
- pages/instances/toolbar.slint (sort popup, findings-b 19): the popup is see-through over the list panel gap. Use
  `Tokens.popover` for its background.
- Any menu or popover outside the files above: background must be `Tokens.popover` (FF alpha), never a translucent fill.

## From the instance fix agent (batch c, commit 83f9bab)
1. [item artwork, shared ItemIcon] Instance rows use glyphs (◆ mods, ✧ shaders, ▧ packs), the warning row uses ▣/⚒,
   Mod information uses ✦ for the same mod that Content shows as ◆. Please give the same item the same icon once ItemIcon
   lands; instance pages call it from pages/instance/content.slint, instance/mod_information.slint and
   instance_more/diagnostics.slint, and instance_more/saves.slint for world tiles.
2. [backend, horizon] Base build shows "Not set" on the seeded home because horizon_native_view has no base_title. If the
   backend has the resolved build, map it to base_title; the UI already shows it when present.
3. [backend, list_worlds] World rows get no `icon` value, so the saves tab shows a glyph tile. If worlds have an icon.png,
   return it as `icon`.
4. Accent leak on tour states 50 and 54: state 50 renders amber after the shared fix. 54 was not re-rendered by me. No action left unless 54 still shows teal.

## From the shared fix agent (final pass)
- [vx-ui-core host.rs, vx-shell native.rs; backdrop] `NativeHost.ui` is `cfg["ui"]` only, so the shell never sees
  `appearance.wallpaper`. The live backdrop therefore always falls back to the windmill default, even when the config
  says "lakeside". Ask: pass the configured wallpaper id (cfg["appearance"]["wallpaper"]) on NativeHost. Then in
  crates/vx-ui-shell/src/lib.rs (run): bundled ids (lakeside, aurora, cherry-dusk, cherry-grove, tropical-cove,
  windmill-dusk) decode from the app's own bytes; any other value is read as a file path as today. The shell side is
  a small match on the id; it is not in this commit because the host field does not exist yet.
- [icons, for settings] Filled set added: `shield-check-filled`, `circle-check-filled`, `search-filled`,
  `palette-filled`, `home-filled`, `speaker-filled`, `dashboard-filled`, plus the existing `settings-filled`
  (now a cog with a hole), `download-filled`, `play-filled`. Use `Icons.<name>` with `colorize`.
- [header avatar] Still the person glyph when no avatar is set. Accounts agent: `vx_ui_skin::head::head_image` can feed
  `Chrome.avatar` once the signed-in account's face is available.

## Status of the open requests (final pass, this commit)
- [done] Accounts 23/24 and live: real skin heads. Tour accounts use `head::fixture_head_pixels`; live accounts load
  their skin for every account, the active one included (it was never loaded before). Accounts with no skin get
  `head::default_face_pixels` instead of the letter. Header avatar fed from the same head.
- [done] ItemIcon adopted: instance content rows (mods, packs, shaders), mod information, diagnostics rows, Discover
  result cards, Home rail cards (no cover). Downloads and notifications already used it. Empty-state glyphs and
  section/status glyphs (saves tabs, warnings, skin preview) are not item art and stay.
- [done] Discover filter menus: `Tokens.popover`. Instances sort popup: `Tokens.popover`.
- [done] Settings: `ToggleControl` removed; settings, tab order and settings_more use the shared `ToggleSwitch`
  (new `locked` and `accent` properties). Page titles and headings: Inter via `Type`; the widgets/page.slint title and
  Recently played heading use `Type`. Settings, Discover, Skin, Accounts, Horizon and Instances panel fills use
  `Tokens.panel`.
- [done] Home hero: the hard shadow pill is a blurred ellipse; the figure renders at the window scale factor
  (`load_player` takes `dpr`).
- [done] Live backdrop: `NativeHost.wallpaper` carries the configured wallpaper as a file, resolved from the id
  through `list_wallpapers` (vx-shell native.rs). The shell reads the file whole. Live routes in the tour keep it;
  mockup states keep their own wallpapers. Live Home and Settings now show lakeside.
- [done] Live Settings preview: "Hello, Pablo" (the controller already reads the active account; checked in the
  live render, no change needed beyond the rebuild).
- [left, backend] Live Discover offline: the render shows "No projects found", not "Could not reach the source".
  The controller already sets the empty/error states, but the content layer returns an empty result on a network
  failure (vx-content). Needs an error flag from the backend.
- [left, art] Accounts with no skin in live use the default 8x8 face; the backend's offline skin (live Pablo) is
  drawn as is. Real default Steve/Alex art is not in the repo.
- [left, skin] Tour hero figure: the fixture skin has no hat/jacket layers, so it reads darker than mockup 02.
