# XMCL layout: credits and asset sources

## Credit
XMCL layout arranges VortexMC like **X Minecraft Launcher** (https://xmcl.app, MIT, © ci010 and contributors). VortexMC is not affiliated with it. Plan: `XMCL_LAYOUT_PLAN.md`.

## What comes from XMCL
- **No source code.** The XMCL source (shared by its owners) was read outside the repository for design tokens and structure only. The layout is written from scratch in VortexMC's vanilla JS and CSS.
- **Two fonts XMCL ships, both Apache 2.0** (copied from its `xmcl-keystone-ui/src/assets`): Roboto 400/500/700 and Material Icons. Licence text: `THIRD_PARTY_LICENSES/apache-2.0.txt`.
- **Not copied:** the mod-loader pictures (Forge, Fabric, Quilt, NeoForged, OptiFine, LabyMod, Iris, Oculus), the Minecraft, Prism and MultiMC marks, the Ko-fi badge, XMCL's logo and the Steve skin. They belong to other projects and XMCL's MIT licence does not cover them.
- The reference screenshots in `reference/` are the user's own captures, kept for comparison only; they are not shipped in the app.

## What the layout uses
| Asset | Source | Licence |
|---|---|---|
| Rail, system bar and section icons | Material Icons font, `vortexmc/ui/assets/fonts/material-icons.woff2` | Apache 2.0 |
| Text | Roboto, `vortexmc/ui/assets/fonts/roboto-{400,500,700}.woff2` (when the font setting is the layout's own, `native`) | Apache 2.0 |
| Menu icons, VortexMC's pieces | Lucide, already bundled | ISC |
| Instance marks in the rail | initials drawn in CSS | none |

Update this table whenever the layout gains an icon or image.
