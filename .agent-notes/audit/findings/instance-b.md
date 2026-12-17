# instance-b findings: Worlds, Screenshots, Servers, Backups, Diagnostics, Settings, Ignored warnings

Mockups: 31, 32, 33, 34, 35, 36, 50 (Linux). Before renders: `before/`. After renders: `after/`.
Shell/header and wallpaper differences in the renders (logo, "Sign in", background) belong to the shell, not these tabs. The tour render of 31 once showed a white background instead of the wallpaper; a rerun is needed to confirm whether that is a shell race.

## Saves (31-34)
| # | Finding | Status |
|---|---|---|
| 1 | Sub-tabs at fixed x, 20 px font, underline the full 84 px tab width (mockup: 38 px gap, underline = label width, 19 px). | Fixed: flowing layout, 19 px, underline = label width, 1 px lower. |
| 2 | Row title 24 px (mockup ~22 px). | Fixed: 22 px. |
| 3 | Row menu was a `⋮` glyph, thin and offset. | Fixed: three 4 px dots on a 6 px pitch at the mockup coordinates. |
| 4 | Thumbnails are placeholder tiles with a glyph (mockup: real world/screenshot/server/backup images). | Left: needs image data per row. See requests. |
| 5 | Detail line copy comes from fixtures ("Survival"); mockup shows "12 min ago / Survival". | Left: data, see requests. |

## Diagnostics (35, 50)
| # | Finding | Status |
|---|---|---|
| 6 | Missing "Check history" tab. | Fixed: third tab. Empty state "No checks recorded yet" (copy is mine; no history data exists). |
| 7 | Tab labels fixed-position; count not separated from the label. | Fixed: flowing tabs, 38 px gap, count 12 px after label. |
| 8 | Ignored view kept the summary card; mockup 50 drops it and moves the list card to the top. | Fixed: summary hidden on Ignored, list card at top with 336 px height; rows and tabs offset as measured. |
| 9 | "1 warning" 28 px (mockup 26 px); "Last check" 17 px (mockup 19 px) and 5 px high. | Fixed. |
| 10 | Row title 1 px low; buttons 49 px high (mockup 48). | Fixed. |
| 11 | Restore warning button was at the wrong y and width in Ignored. | Fixed: 307 x 48 at the mockup position. |
| 12 | Row icons are glyphs; mockup shows mod icons. | Left: needs icon data, see requests. |
| 13 | Row detail copy in fixture is short ("Northstar runs 1.21.4."); mockup adds "Keep this mod disabled until a compatible update is available." | Left: fixture text lives in crates/vx-ui-instance_more/src/lib.rs (not my file). |
| 14 | Tour fixture shows "Warnings 0" in the Ignored state; mockup shows "Warnings 1". | Left: tour fixture, not my file. |

## Settings (36)
| # | Finding | Status |
|---|---|---|
| 15 | Dropdown value centred; mockup left-aligned at 20 px, chevron at the right. | Fixed: inline SettingsDropdown in settings.slint. |
| 16 | Memory shown as number plus separate "MB" suffix; mockup has "6144 MB" on one centred line. | Fixed inline: MemoryInput. |
| 17 | Window size as two boxed fields with a separate ×; mockup has "1280 × 720" on one centred line. | Fixed inline: WindowSizeInput (still two editable inputs). |
| 18 | JVM placeholder "Version defaults" muted and 15 px; mockup is full-brightness 17 px. | Fixed inline: SettingsInput. |
| 19 | Delete instance 17 px in #FF8F86; mockup 19 px in #FFA798. | Fixed. |
| 20 | Save changes looked disabled when nothing changed; mockup shows it in accent. | Fixed: accent look always, click gated by dirty. See decisions. |
| 21 | Name field used shared FieldBox (placeholder muted). | Fixed by inline SettingsInput. |

## Left open / needs other owners
- Row thumbnails and diagnostics icons (findings 4, 12). Needs image fields on MoreRow.
- Check history data (6).
- Fixture copy and counts (13, 14).
- The shared controls in ui/controls/field.slint (FieldBox, DropdownBox) are no longer used by these tabs. Their owner may want to align them with the mockup anyway.

Verification: markup compiles (`cargo +1.100.0 build -p vx-ui-slint`); release renders via `scripts/local-shots.sh`; numeric ink comparison within 1–2 px for tabs, titles, buttons, dots, and the Settings delete text.
