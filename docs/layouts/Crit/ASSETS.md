# Crit layout: credits and asset sources

## Credit
Crit layout arranges VortexMC like **Crit Launcher**'s default theme. Crit Launcher is the user's own project (MIT, © 2026 CRIT); the notice is in `THIRD_PARTY_LICENSES/crit-launcher-MIT.txt`. The name "Crit layout" is a style label: VortexMC is not affiliated with Crit Launcher beyond sharing its author's permission.

## What comes from Crit
- **No source code is copied.** The source (`crit-launcher-main.zip`, unzipped outside the repository to `/tmp/crit-src`) was read for design tokens and structure; the layout is written from scratch in VortexMC's vanilla JS and CSS.
- **Crit's own artwork, reused under its MIT licence:** the background pattern of faint glyphs (`vortexmc/ui/assets/critlayout/pattern.svg`, extracted from the source's `--bg-pattern`, used as a CSS mask so it takes the theme's colour).
- **Mojang artwork, used with the owner's OK:** `docs/layouts/Crit/Reference/MojangArtWork.png` (1920 x 1080) ships resized to 1600 x 900 WebP as `vortexmc/ui/assets/critlayout/home-bg.webp`, the Home background. This is the one exception to "never copy Mojang's art"; nothing else of Mojang's (panoramas, textures, logos) is used.
- **Not copied:** everything under Crit's `assets/mc` and `assets/panorama*`, `dark_Bg.png`, `leatherclientbg.png`, `light_bg.png`, and the logos and wordmarks of other launchers, Microsoft and Minecraft.
- The reference screenshots in `Reference/` are the user's own captures, kept for comparison only; they are not shipped in the app.

## What the layout uses
| Asset | Source | Licence |
|---|---|---|
| Rail, header and page icons | Lucide, bundled in `vortexmc/ui/assets/icons.svg` (this layout added shirt, star, ellipsis-vertical, arrow-up-down, sun, heart, flame, monitor, arrow-right, image-plus, crosshair) | ISC |
| Brand mark | VortexMC's own mark (Crit's crosshair is not used) | VortexMC |
| Page pattern | Crit Launcher `--bg-pattern` | MIT |
| Home background | Mojang artwork, shipped with the owner's OK (see above) | owner's permission |
| Text | Inter, `vortexmc/ui/assets/fonts/inter-*.woff2` (when the font setting is the layout's own, `native`) | SIL OFL 1.1 |

| Skin, cape and saved-skin pictures | Fetched at run time from laby.net, the Critical catalog and Mojang's texture server; nothing shipped. The 33 cape ids and texture hashes in `services/skin_catalog.py` are Crit Launcher's list (MIT) | catalogs' own terms; not stored in the repo |
| Flag icon | Lucide `flag`, added to `icons.svg` | ISC |

Update this table whenever the layout gains an icon or image.
