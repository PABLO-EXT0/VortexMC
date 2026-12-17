# Accounts (mockups 23, 24) findings

Renders: before = .agent-notes/audit/before/, after = .agent-notes/audit/after/ (tour state Accounts@23 / @24, 1920x1080).

## Fixed
1. Header count showed literal "{root.total-count} players" -> now `root.total-count + " players"` (renders "3 players" / "20 players").
2. Active card provider line showed "{root.active-provider} / Active for launch" -> string concatenation.
3. Active account (Pablo) was listed again under Other players, and the count said "3 accounts" -> list now uses `others()`; the stray count label removed.
4. Other players card fixed at 535 px tall (mockup), not 287/536 by row count.
5. Range label "8–11 of 19" / "1–4 of 19" now computed from the list scroll position, shown only when more than 4 other players; empty for 2 players (mockup 23).
6. ListView widened to 1086 px so the scrollbar sits where the mockup puts it; list is kept alive with `visible`, not `if`.
7. Add a profile card moved to x 1167 / w 501 (mockup 1253 abs), title 30 -> 28 px.
8. "Use offline profile" is always the orange primary button as in both mockups; click is ignored while the name is empty.
9. Section titles ("Other players", "Offline profile") switched from Space Grotesk to the Inter UI face, weight 600, to match the mockup.
10. Tour fixture 20-players: rows 8-11 named Kian, Ash, Sage, Frost as in mockup 24.

## Left (reason)
- Scrolled state of 24 (rows 8-11 visible) does not render: the page needs `first-visible` from the host (request filed). Until then 24 shows rows 1-4 and the label "1–4 of 19".
- Avatars: mockups show Minecraft skin heads; the page shows initials when no skin texture loads. The tour has no real skins (get_account_skin fails for fixture ids). Real skins come from the bridge at runtime.
- Active line "Microsoft / Active for launch": mockup colours "Microsoft" and "Active for launch" green and the slash grey. Slint Text cannot mix colours in one line; single green used.
- Header and button label weights, and the active avatar box, differ by ~1-2 px; within tolerance.
- The user-reported "header card runs under the right panel": not reproducible at 1920x1080. Both cards use fixed canvas px (header 86..1230, panel 1253). The page ignores ui-scale; app-level scaling is outside this page (see request).
- Background in the latest tour render is plain grey (wallpaper not drawn). Not from this page; likely the shell/background layer.
