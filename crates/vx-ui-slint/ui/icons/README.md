# Shared launcher icons

`icons.slint` exports `Icons`, with one `<image>` property for each SVG in this folder. Use Slint `Image { source: Icons.<name>; colorize: ...; }` to tint the monochrome assets. Lucide SVGs retain their upstream 24 × 24 viewBox and 2 px stroke. The custom `loader-mark.svg` uses the same dimensions, stroke width, and single-color treatment; it is a generic geometric loading mark, not a Minecraft logo.

## Mockup mapping

All numbered Windows and Linux mockups show the same glyph language. The header, primary navigation, and settings sidebar recur throughout the set; popovers and page-specific rows appear on the screen ranges noted below. The Linux title buttons use circular button backgrounds, while Windows uses plain glyph buttons; both use the same minimize, maximize/restore, and close drawings.

| Mockup use | Icon property |
| --- | --- |
| Brand mark / generic launcher loading indicator | `loader-mark` (custom, geometric) |
| Home tab and Home/startup settings | `house` |
| Discover tab, content discovery, and source browsing | `compass` |
| Instances tab and instance cards/list | `boxes`, `box` |
| Skin tab, skin catalog, and capes | `shirt`, `user-round` |
| Accounts tab, profile picker, and account badge | `users-round`, `user-round`, `chevron-down` |
| Horizon tab and setup progress | `sparkles`, `loader-circle` |
| Settings tab and instance settings | `settings` |
| Header actions on 01–08, 25–54 | `refresh-cw`, `download`, `bell`, `user-round`, `chevron-down` |
| Window controls on every screen; maximize/restore state on 07 | `minus`, `square`, `maximize`, `x` |
| Home instance picker, downloads and notifications in 04–06 | `search`, `chevron-down`, `download`, `cloud-download`, `bell`, `x`, `ellipsis` |
| Discover filters, category/source/sort selectors in 09–16 | `search`, `list-filter`, `sliders-horizontal`, `chevrons-up-down`, `arrow-up-narrow-wide`, `arrow-down-wide-narrow`, `chevron-down` |
| Discover item cards and install actions in 09–16 | `box`, `download`, `plus`, `external-link`, `loader-circle`, `loader-mark` |
| Instance card/list views and sort in 17–19 | `layout-grid`, `list`, `arrow-up-down`, `play`, `ellipsis`, `chevron-down` |
| Skin catalog, My Skins, and capes in 20–22 | `shirt`, `user-round`, `image`, `plus`, `trash`, `ellipsis`, `check` |
| Account list and add profile in 23–24 | `users-round`, `user-round`, `plus`, `check`, `x`, `chevron-down` |
| Horizon overview and setup in 25 | `sparkles`, `check`, `clock`, `hard-drive`, `loader-circle` |
| Northstar tabs in 26–36: Overview, Mods, Resource packs, Shaders, Build profile, Worlds, Screenshots, Servers, Backups, Diagnostics, Settings | `gauge`, `box`, `archive`, `sun`, `sliders-horizontal`, `globe`, `image`, `network`, `archive`, `wrench`, `settings` |
| Northstar content rows and row menus in 26–36, 50, 54 | `box`, `folder`, `folder-open`, `download`, `external-link`, `info`, `ellipsis`, `trash`, `eye`, `eye-off`, `check`, `circle-x` |
| Settings sidebar in 37–49, 51–53 | `palette`, `image`, `sparkles`, `panel-left`, `house`, `volume-2`, `sliders-horizontal`, `gamepad-2`, `cpu`, `download`, `database`, `shield`, `refresh-cw`, `info`, `keyboard`, `clipboard`, `gauge` |
| Appearance, wallpaper, and preset controls in 37–39 | `palette`, `image`, `droplet`, `sparkles`, `plus`, `check` |
| Launcher, Java, download, storage, security, update settings in 43–48 | `gamepad-2`, `cpu`, `memory-stick`, `download`, `database`, `hard-drive`, `shield`, `lock-keyhole`, `refresh-cw`, `check` |
| Success, warning, error, help, and information states in 11, 25–36, 48, 50, 52–54 | `circle-check`, `badge-exclamation-point`, `triangle-exclamation-point`, `circle-x`, `circle-question-mark`, `badge-info`, `clock`, `loader-circle`, `loader-mark` |
| Diagnostics, audit and usage rows in 35, 50, 52–53 | `clipboard`, `file-text`, `file-code`, `file-archive`, `file-image`, `file`, `clock`, `database`, `gauge`, `download`, `external-link` |
| Common controls: back, close, add, remove, more, upload, download, paging | `arrow-left`, `x`, `plus`, `minus`, `ellipsis`, `upload`, `download`, `chevron-left`, `chevron-right`, `chevron-up`, `chevron-down` |

The colorful worlds, skins, mod and pack covers in the mockups are content artwork, not monochrome interface glyphs. File-type SVGs are included for file rows and actions; the mockups do not show a dedicated badge for each extension.

## License

Lucide SVGs are from [lucide-icons/lucide](https://github.com/lucide-icons/lucide) and are distributed under the ISC license in [LICENSE](LICENSE). `loader-mark.svg` is original generic artwork for this launcher task and is supplied under the same ISC terms for this directory.
