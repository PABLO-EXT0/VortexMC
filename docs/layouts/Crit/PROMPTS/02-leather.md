# Prompt 02: Leather layout (paste into a new session)

Read `docs/layouts/Crit/PROMPTS/SHARED.md` first and follow it exactly. Then:

Build the **Leather layout** (`id: leatherlayout`, name "Leather layout"), the `data-style="leather"` theme of Crit Launcher (leatherclient.net look: sky/panorama behind a dim left rail, tiny top bar with a Leather Client tag, light Launch button with a split caret). It reuses the shared kit from `vortexmc/ui/js/layouts/critlayout/` (prompt 01 must be merged first; if `critlayout` does not exist, stop and say so).

Source: every `:root[data-style="leather"]` rule and every element shown only in that style in `index.linux.html` (unzipped outside the repo). Preview card in Crit's Settings > Themes: dim rail on the left, large sky image, light Launch and caret buttons bottom right. Only `ThemesLeather.png` exists in the Crit folder and it shows the Settings modal over a dimmed Leather Home, so it is not enough.

**Gate before any plan:** look in `docs/layouts/leather/reference/`. If that folder has fewer than the shots listed, stop and tell the user exactly which are missing; do not write a plan from CSS alone and call it faithful. (If the user says to go ahead without them, mark everything "U unverified (pixels)" like the Prism audit.)

Then Step 1 (PLAN.md in `docs/layouts/leather/`) and stop for approval. In the plan, list what differs from `critlayout` as a diff (rail position, header, add-ons layout, Launch bar, backgrounds, radii, fonts, accent) so Step 2 changes only that.

**Note (after prompt 01):** read the "Decisions already made" section of SHARED.md. Crit has no per-instance page; the skins/capes page, instance Rename and Change icon are global features built in prompt 01, so reuse them, do not rebuild. The block icon set is shared too.
