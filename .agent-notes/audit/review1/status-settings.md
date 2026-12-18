# Settings fix status (findings-d, area: settings)

Fixed: all P2 in the settings area except the items listed under "Left". P3 fixed except those listed.

Left (with reason):
- P1 teal accent on 39–53 (every settings page): tour/shared accent state; owned by the shared agent.
- P2 live preview backdrop mismatch: vx-ui-shell reads the wallpaper id as a path (requests-shared.md #1).
- P2 runtime row icons (44): per-item art, owner said to leave icons.
- P2 "Welcome" instead of "Hello, Pablo" in the live preview: settings controller finds no active account (findings-d.md, last section).
- P3 sidebar/search/menu icons are outline, not filled: icons/ is shared (requests-shared.md #2).
- P3 header bell dot and gear: header chrome is shared.
- P3 security status shield is outline plus check, not the filled shield: needs asset (#2).

Shared changes needed: see requests-shared.md, section "From the settings fix agent".
