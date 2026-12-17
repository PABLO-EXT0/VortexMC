# Linux mockup to tour state

Covered: 53 of 54 mockups. Render command: `scripts/local-shots.sh <dir> all`. Each state is named by its mockup, so the PNG is `<NN>-<name>.png`. Fixtures are set only when the tour sets a state (VORTEXMC_UI_TOUR).

Not possible: 08-Home-Close-hover. The tour has no way to hover a control.

Notes on what the states are: "Downloads", "Notifications" and "Home" pages keep the shell's existing panel fixtures.

| Mockup | Tour state | Notes |
|---|---|---|
| 01-Home-Bookshelf | `Home@01-home-bookshelf` |  |
| 02-Home-Cherry-dusk | `Home@02-home-cherry-dusk` |  |
| 03-Home-Aurora | `Home@03-home-aurora` |  |
| 04-Home-Choose-instance | `Home@04-home-choose-instance` | Instance picker over the bookshelf Home (HomeState.picker-open). |
| 05-Home-Downloads | `Downloads@05-downloads` | Downloads panel over the bookshelf Home. |
| 06-Home-Notifications | `Notifications@06-notifications` | Notifications panel over the bookshelf Home. |
| 07-Home-Maximized | `Home@07-home-maximized` | Window maximized flag set, so the header shows the restore glyph; the window itself is not resized. |
| 08-Home-Close-hover | (none) | Not a tour state: hover on the close button cannot be set from the tour. |
| 09-Discover | `Discover@09-discover` |  |
| 10-Discover-Content | `Discover@10-discover-content` | Content menu open. |
| 11-Discover-Loader | `Discover@11-discover-loader` | Loader menu open. |
| 12-Discover-Minecraft | `Discover@12-discover-minecraft` | Minecraft version menu open. |
| 13-Discover-Category | `Discover@13-discover-category` | Category menu open. |
| 14-Discover-Source | `Discover@14-discover-source` | Source menu open. |
| 15-Discover-Sort-by | `Discover@15-discover-sort-by` | Sort menu open. |
| 16-Discover-Horizon | `Discover@16-discover-horizon` | Horizon instance: Horizon mods, Horizon source, Northstar. |
| 17-Instances-Cards | `Instances@17-instances-cards` |  |
| 18-Instances-Compact | `Instances@18-instances-compact` | List (compact) view. |
| 19-Instances-Sort | `Instances@19-instances-sort` | Sort popup open. |
| 20-Skin-Catalog | `Skin@20-skin-catalog` |  |
| 21-Skin-My-Skins | `Skin@21-skin-my-skins` |  |
| 22-Skin-Capes | `Skin@22-skin-capes` |  |
| 23-Accounts-3-players | `Accounts@23-accounts-3-players` |  |
| 24-Accounts-20-players | `Accounts@24-accounts-20-players` |  |
| 25-Horizon | `Horizon@25-horizon` | Uses the mockup-linux Horizon fixture. |
| 26-Northstar-Overview | `Instance@26-northstar-overview` |  |
| 27-Northstar-Mods | `Instance@27-northstar-mods` |  |
| 28-Northstar-Resource-packs | `Instance@28-northstar-resource-packs` |  |
| 29-Northstar-Shaders | `Instance@29-northstar-shaders` |  |
| 30-Northstar-Build-profile | `Instance@30-northstar-build-profile` | Build profile menu open. |
| 31-Northstar-Worlds | `Instance@31-northstar-worlds` |  |
| 32-Northstar-Screenshots | `Instance@32-northstar-screenshots` |  |
| 33-Northstar-Servers | `Instance@33-northstar-servers` |  |
| 34-Northstar-Backups | `Instance@34-northstar-backups` |  |
| 35-Northstar-Diagnostics | `Instance@35-northstar-diagnostics` |  |
| 36-Northstar-Settings | `Instance@36-northstar-settings` |  |
| 37-Settings-Appearance | `Settings@37-settings-appearance` |  |
| 38-Settings-Wallpapers | `Settings@38-settings-wallpapers` |  |
| 39-Settings-Presets | `Settings@39-settings-presets` |  |
| 40-Settings-Interface | `Settings@40-settings-interface` |  |
| 41-Settings-Home-startup | `Settings@41-settings-home-startup` |  |
| 42-Settings-Motion-sound | `Settings@42-settings-motion-sound` |  |
| 43-Settings-Launcher | `Settings@43-settings-launcher` | Settings page, Launcher section (SettingsMoreHost). |
| 44-Settings-Java | `Settings@44-settings-java` |  |
| 45-Settings-Downloads | `Settings@45-settings-downloads` | Settings page, Downloads section (SettingsMoreHost). |
| 46-Settings-Storage | `Settings@46-settings-storage` |  |
| 47-Settings-Security-privacy | `Settings@47-settings-security-privacy` |  |
| 48-Settings-Updates | `Settings@48-settings-updates` |  |
| 49-Settings-About | `Settings@49-settings-about` |  |
| 50-Northstar-Ignored-warnings | `Instance@50-northstar-ignored-warnings` | Diagnostics with Ignored warnings tab selected. |
| 51-Settings-Tab-order | `Settings@51-settings-tab-order` |  |
| 52-Settings-Audit-log | `Settings@52-settings-audit-log` | Audit log section, shown under Security & privacy heading. |
| 53-Settings-Usage | `Settings@53-settings-usage` | Usage section, Storage nav item highlighted. |
| 54-Northstar-Mod-information | `Instance@54-northstar-mod-information` |  |
