# Prism Layout: credits and asset sources

## Credit
Prism Layout arranges VortexMC like **Prism Launcher** (https://prismlauncher.org, GPL-3.0), and is named after it with the consent of Prism Launcher's developers, given on the condition that the layout carries this name. Prism Launcher is the work of its contributors; VortexMC is not affiliated with it.

## What comes from Prism Launcher
Nothing that is copyrightable code or art.
- **No source code.** The Prism source (`PrismLauncher-develop.zip`, develop branch, 12.0.0) was read to learn window structure, the order and names of actions, keyboard shortcuts and behaviour. The layout is written from scratch in VortexMC's own vanilla JS and CSS.
- **No images or icons.** None of Prism's icon themes, cat packs, logos or instance icons are used.
- **Facts used:** action names and their order, shortcut keys, sizes and colours measured from the reference screenshots (`reference/`, listed in `SPEC.md` 2), and the palette numbers of Prism's Dark and Bright themes.
- The reference screenshots are the user's own captures of Prism Launcher, kept for comparison only. They are not shipped in the app.

## What the layout uses
| Asset | Source | Licence |
|---|---|---|
| Toolbar, menu and action icons | Lucide (native build: our own per-icon colour and soft fill, `icons::prism_svg`), already bundled as `vortexmc/ui/assets/icons.svg` (`tools/icons.txt`) | ISC |
| Instance art | VortexMC's own generated skyline (`components/skyline.js`) | This project (all rights reserved) |
| Fonts | the system UI font stack (`font: native`) | none shipped |
| Project pictures in the resource browser | loaded at run time from Modrinth's and CurseForge's own image servers, as VortexMC's Discover page does; not shipped | the projects' authors |

Update this table whenever the layout gains an icon or image.
