# Prompt 06: Modrinth layout (paste into a new session)

Read `docs/layouts/Crit/PROMPTS/SHARED.md` first and follow it exactly. Then:

Build the **Modrinth layout** (`id: modrinthlayout`, name "Modrinth layout"), the `data-style="modrinth"` theme of Crit Launcher (modrinth.com look: top bar, slim green-accent rail, flat dark cards, tight card grid). It reuses the shared kit from `vortexmc/ui/js/layouts/critlayout/` (prompt 01 must be merged first; if `critlayout` does not exist, stop and say so).

Source: every `:root[data-style="modrinth"]` rule and every element shown only in that style in `index.linux.html` (unzipped outside the repo). Preview card in Crit's Settings > Themes: dark flat UI with a green accent and a slim left rail. Modrinth's logo is theirs: do not copy it.

**Gate before any plan:** look in `docs/layouts/modrinth/reference/`. Needed (same checklist as Crit): Home, Instances list, Instance page, Create instance, Import, Add-ons (mods and one other tab, with a selected item), Servers, Skins and capes, Accounts, Settings (every page incl. Themes), Launch dropdown open, empty states, one hover/pressed close-up. If that folder has fewer than the shots listed, stop and tell the user exactly which are missing; do not write a plan from CSS alone and call it faithful. (If the user says to go ahead without them, mark everything "U unverified (pixels)" like the Prism audit.)

Then Step 1 (PLAN.md in `docs/layouts/modrinth/`) and stop for approval. In the plan, list what differs from `critlayout` as a diff (rail position, header, add-ons layout, Launch bar, backgrounds, radii, fonts, accent) so Step 2 changes only that.

**Note (after prompt 01):** read the "Decisions already made" section of SHARED.md. Crit has no per-instance page; the skins/capes page, instance Rename and Change icon are global features built in prompt 01, so reuse them, do not rebuild. The block icon set is shared too.
