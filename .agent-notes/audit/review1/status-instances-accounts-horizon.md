# Status: instances / accounts / horizon (fix area b)

Commits: see `git log` for the vcommit lines of this area.

## Fixed
- P1 Horizon "1.21.4 / / Setup needed": empty build segment is skipped (view_model `build` + slint separator). Test added.
- P1 Horizon step tracker: a step is done only after every earlier step. Current = first pending step. Test added.
- P2 Horizon CTA: "Install build" with no installed build (runs the install action).
- P2 Horizon Play glyph: white ▶ on the Play step only; done steps show ✓ in dark ink.
- P2 Horizon connectors: muted brown (#8A6A4B) as in mockup 25, no longer lit amber.
- P2 Horizon panels: neutral fill #181A20D9 (was navy).
- P2 Accounts scrollbar: Flickable + drawn track and thumb, only when the list overflows (no stray line).
- P2 Accounts page titles and dialog titles: Inter (was Space Grotesk).
- P2 Instances view toggles: same glyph in both states (dots / bars), colour only.
- P2 Instances sort popup: opaque fill, radius 10px.
- P2 Instances card and row settings: solid cog (pages/instances/cog.svg).
- P2 Instances no-cover tiles (incl. Create Workshop): neutral gradient with loader mark.
- P2 Instances list panel: less translucent (#141517E8).
- P2 Accounts empty "Other players": card 260px tall (was 535px of dead space).
- P2 Accounts active offline profile: "Change skin" hidden (cannot upload skins).
- P2 Horizon disk rows: "—" for empty folders instead of "0 KB".
- P3 Instances NeoForge casing; card meta lines 2px higher; played text weight 500.
- P3 Accounts "Microsoft   /   Active for launch" spacing; button weight 500; names 700.
- P3 Horizon step labels 700; "Install build" copy.

## Left (reason)
- P1 Accounts 23/24 letter avatars: needs a public head API in vx-ui-skin (requests-shared.md).
- P2 Accounts live "P" avatar: same request.
- P2 Horizon live instance thumbnail flat green: no cover file in the seeded home; art, not code.
- P2 Instances Cherry Grove / Sky Factory art: mockup art not in the repo (tour seed, requests-shared.md).
- P2 Header icons, avatar dome, bell dot: crates/vx-ui-slint/ui/chrome/header.slint is not in this area (requests-shared.md).
- P2 Tour wallpaper 17–24: shell/tour seed, not in this area (requests-shared.md).
- P2 Shared glass fill token: tokens.slint is not in this area; neutral literals used here (requests-shared.md).
- P3 Play triangle shape, settings glyph in shared icon set: icons/icons.slint not in this area.
- P3 Card grid 2px offset, row divider/thumbnail radius, list row title 1px, menu item weight, popup width, check mark weight, step check size, Horizon version column, empty-state optical centring, accounts extra divider below last row, accounts divider width: not verified against mockup pixels this pass.
- P3 "Other players" range text, Delete folder colour: unchanged, match mockup at a glance.
