# Findings — batch b (17–25 tour + live/instances, skin, accounts, horizon)

Reviewer note: all comparisons at 1920x1080 against /home/user/mockups/Linux/<NN>-*.png. Excluded per owner decisions: amber accent, vortex logo, caption buttons, data text.

## Cross-cutting (applies to every render in this batch)
- [P2] Header action icons (all pages): settings is a puffy "flower/blob" glyph with no centre hole, refresh is a two-arrow sync glyph, download is an outlined tray-arrow, bell is a thin outline → mockup uses solid gear with hole, single circular refresh arrow, solid arrow-on-bar download, solid bell. Icon set is a mismatched outline family vs the mockup's solid set (crates/vx-ui-slint/ui/chrome/header.slint + icon assets). → [left: chrome/header.slint is outside this area; requests-shared.md]
- [P2] Notification bell is missing the amber unread dot shown in every mockup (chrome/header.slint). → [left: chrome/header.slint outside this area; dot is present in the current render]
- [P2] Header avatar is cropped to a circle/dome (dark half-disc above the eyes) → should be a square pixel head with ~4px radius (chrome/header.slint). → [left: chrome/header.slint outside this area; requests-shared.md]
- [P2] Gear icon on instance cards/rows reuses the same blob glyph (no hole) → proper cog (pages/instances/card.slint, compact-row.slint). → [fixed: solid cog in pages/instances/cog.svg]
- [P2] Tour wallpaper on 17–24 is the daytime windmill/wheat field, mockups use the sunset cabin/lake (25 does use the cabin) → tour harness should set the same wallpaper as the mockups; the bright wallpaper also makes the glass panels read noticeably lighter than the mockup. → [left: shell tour seed, requests-shared.md]
- [P2] Glass panel tint/opacity inconsistent between pages: Instances/Accounts panels sample ~(39–45,38–44,40–51) vs mockup ~(23–27,26–29,31–35) (≈15 units lighter, wallpaper texture visibly bleeds through, esp. compact list rows); Horizon panels have a blue/navy cast (28,33,44) vs mockup neutral (28,29,36); Skin page panels are close to mockup. → one shared panel fill token for all pages (pages/horizon/glass_card.slint vs instances/style.slint vs skin/style.slint). → [left: partial. Instances, Horizon and Accounts use neutral literals; shared token is in tokens.slint, requests-shared.md]
- [P2] Page titles/section headings use different families per page: Accounts ("Accounts", "Other players", "Add a profile") and Settings/Horizon dialog use Space Grotesk (wide, letter-spaced look) while Instances/Skin titles render Inter; mockups use one face (Inter-like bold) everywhere (pages/accounts.slint:56,72,96). → [fixed: Accounts and Horizon titles and dialogs are Inter]
- [P3] Play triangles are rounded/fat and ~2px larger than the mockup's crisp sharp triangles (instances/card.slint, compact-row.slint). → [left: shared Icons.play-filled]

## 17-instances-cards.png
- [P2] Card art for Cherry Grove (purple lake/pagoda) and Sky Factory (wheat/windmill) differ from mockup art (cherry-blossom waterfall, sunflower valley) → use the mockup tour assets. → [left: mockup art is not in the repo; tour seed, requests-shared.md]
- [P2] View-toggle icons: active grid is fine but the inactive list icon is a thin bulleted list; mockup uses filled bars. In 18/19 the inactive grid becomes a 2x2 outlined-squares glyph instead of the 3x3 dot grid → use the same two glyphs in both states, only colour changes (pages/instances/toolbar.slint). → [fixed: same glyph in both states, colour only]
- [P3] Card grid ~2px right of mockup (first card x≈118 vs 116; same for all columns). → [left: not verified this pass]
- [P3] Card subtitle/meta lines ~2–3px lower than mockup (Horizon / 1.21.4 at y≈591 vs 589; played line 628 vs 626). → [fixed: moved up 2px]
- [P3] Loader casing: "Neoforge" → "NeoForge". → [fixed]

## 18-instances-compact.png
- [P2] Inactive grid icon is 2x2 outlined squares, active list icon is solid bars → mockup both glyphs filled/same family (toolbar.slint). → [fixed]
- [P2] List panel noticeably more translucent than mockup (wheat texture readable behind rows 2–6). → [fixed: panel fill #141517E8]
- [P3] "84h 12m played" column is semibold/bold; mockup is regular-medium white. → [fixed: weight 500]
- [P3] Row dividers run to x≈1408 vs 1406; thumbnails have no rounded corners matching mockup (~4px). → [left: not verified this pass]
- [P3] "Neoforge" → "NeoForge"; row title 1px high (389 vs 390). → [fixed: casing; left: row title 1px]

## 19-instances-sort.png
- [P2] Sort popup is semi-transparent: the bright gap between the header panel and list panel shows through as a light horizontal band across the popup between "Recently played" and "Most played" → popup must be opaque (pages/instances/toolbar.slint dropdown / controls). → [fixed: opaque]
- [P3] Popup ~2px narrower than the trigger (right edge 1160 vs 1162) and corner radius smaller than mockup (~8 vs ~10). → [fixed: radius 10px; left: width not changed]
- [P3] Menu item text regular weight; mockup medium. Checkmark is thinner/smaller than mockup. → [left: not verified this pass]
- [P3] Same icon issues as 18. → [fixed]

## 20-skin-catalog.png
- [P1] 3D skin preview is broken: head floats detached and offset left of the body, a solid black slab (second-layer/hat or arm) hangs at the top-right of the head, arms are missing/merged, body is washed-out and semi-transparent → mockup shows a clean 3/4 view with hat, suit, both arms (pages/skin/preview.slint + renderer).
- [P2] Primary "Apply" button is in the disabled grey state; mockup tour state shows it enabled amber (skin/state.slint tour seed or button.slint).
- [P2] Catalog head art is a generic flat placeholder: white eye bars with no pupils, symmetric hair, square corners, collar bar full-width and flush → mockup heads have 2-tone eyes (white+grey pupil), asymmetric hair pixels, ~6px rounded corners and a narrower neck/shirt strip (skin/skin-card.slint / asset generator).
- [P3] Card names ("Raven", "Scout"…) medium weight; mockup bold.
- [P3] LabyMod/Critical tab labels sit ~4px lower than mockup (603 vs 599); dropdown chevron smaller and 2px lower than mockup.
- [P3] Top panel x=88 vs 86 (2px right); "Drag to rotate 360°" lost the double space (mockup "rotate  360°") — trivial.

## 21-skin-my-skins.png
- [P1] Same broken 3D preview as 20.
- [P2] Apply disabled grey vs mockup amber; same placeholder head art as 20.
- [P3] Same weight/offset nits as 20.

## 22-skin-capes.png
- [P1] Same broken 3D preview as 20.
- [P2] Cape emblems are Unicode text glyphs centred in the cape: Ember uses "♨" (hot-springs) instead of a flame, Ocean thin "☼" instead of solid sun, Ash sparse "⁙" instead of the dotted-disc, Rust a thin "ϟ" instead of a solid bolt → use the mockup's solid SVG emblems placed in the upper third (~y 770 not 782) (skin/skin-card.slint).
- [P2] Rust cape frame is dull brown (~#A0604A) → mockup bright copper/orange frame like Ember.
- [P2] Apply disabled grey vs mockup amber.

## 23-accounts-3-players.png
- [P1] All avatars are letter tiles ("P", "M", "R") instead of skin heads, while the header shows Pablo's head → render the account's skin face (pages/accounts/account_line.slint). → [left: needs a public head API in vx-ui-skin, requests-shared.md]
- [P2] Faint vertical 1px line at x≈1207 from y≈560 to 725 (scrollbar remnant) with no track, appears even with only 2 rows → hide scrollbar when not scrollable. → [fixed: scrollbar drawn only when the list overflows]
- [P2] Title fonts (Space Grotesk) — see cross-cutting.
- [P3] "Microsoft / Active for launch" has single spaces → mockup "Microsoft   /   Active for launch". → [fixed]
- [P3] Use/Change skin/Sign out buttons are semibold with a blue-tinted fill; mockup medium weight neutral grey. → [fixed: weight 500, neutral]
- [P3] Row divider extends to ≈1207 vs 1184 in mockup. → [left: not verified this pass]
- [P3] "Other players" weight 600 in a different family; mockup bold Inter. → [fixed: Inter 700]

## 24-accounts-20-players.png
- [P1] Letter avatars instead of heads (K/A/S/F). → [left: needs a public head API in vx-ui-skin, requests-shared.md]
- [P2] Scrollbar: mockup shows a full-height track (y≈560–970, x≈1211) with a visible thumb; render shows only a faint 1px thumb line at x≈1206 (y≈675–840), no track → visible scrollbar per mockup (account_line.slint / accounts.slint list). → [fixed: track and thumb]
- [P3] An extra divider is drawn below the last row (y≈985); mockup has none. Panel bottom 1000 vs 1002. → [left: not verified this pass]
- [P3] Same button/copy nits as 23. → [fixed]

## 25-horizon.png
- [P2] Step connector lines are full-brightness amber; mockup uses a muted brown (~#8A6A4B) → dim connectors (pages/horizon.slint). → [fixed: muted #8A6A4B]
- [P2] "Play" step glyph is dark grey on grey circle (almost invisible); mockup white triangle. → [fixed: white ▶ on the Play step]
- [P2] Panels have a navy cast (see cross-cutting). → [fixed: Horizon panel #181A20D9]
- [P3] Step labels medium weight; mockup bold. Check marks thinner/smaller than mockup. → [fixed: weight 700; check mark size left]
- [P3] Build version column ("1.21.4") slightly smaller/dimmer than mockup. → [left: not verified this pass]

## live/instances.png
- [P2] Instances without art show flat colour-gradient blocks with no glyph/loader icon; looks unfinished → add a branded placeholder (loader icon/vortex mark + subtle pattern) (instances/card.slint). → [fixed: neutral gradient with loader mark]
- [P2] "Create Workshop" card has no placeholder at all — the image area is empty/transparent and merges with the card body, so the card looks broken/taller than siblings. → [fixed: same placeholder]
- [P3] "Neoforge" casing; same header icon issues.

## live/skin.png
- [P2] Empty preview: a generic diamond glyph + 13px "No skin set on this account" while arrows ‹ › and "Drag to rotate 360°" are still shown → show the default Steve/Alex model (or hide arrows + drag hint) (skin/preview.slint).
- [P2] Error copy duplicates itself: "Could not reach laby.net: could not connect (check your internet connection)" + "Check your connection, then retry" → one line, e.g. "Couldn't reach laby.net" + "Check your connection and try again."
- [P2] Retry is a bare small text link; should be a proper secondary button. Error text in pink-red reads alarming for a soft network failure.
- [P3] Header avatar shows a head while the page says no skin is set — inconsistent source of truth.

## live/accounts.png
- [P2] Empty "Other players" state is pinned to the top (icon y≈580) of a 530px tall panel leaving ~330px of dead space → vertically centre it or shrink the panel (accounts.slint). → [fixed: card 260px tall]
- [P2] Letter avatar "P" again. → [left: needs a public head API in vx-ui-skin, requests-shared.md]
- [P3] Generic diamond icon and 13px subtext "Add one to get started." look template-y; point to the actual actions on the right ("Sign in or add an offline profile →"). → [left: copy and icon not changed this pass]
- [P3] "Change skin" offered for an Offline profile, which cannot upload skins. → [fixed: hidden for offline profiles]

## live/horizon.png
- [P1] Instance subtitle renders "1.21.4  /    / Setup needed" — empty build field leaves a dangling double separator → skip empty segments (pages/horizon.slint:125). → [fixed: empty segments skipped; test added]
- [P1] Step tracker state is incoherent: "Play" shows a completed check while "Install tools" and "Prepare game" are incomplete, and all connectors are lit amber → steps must be sequential; connectors lit only between completed steps (pages/horizon.slint). → [fixed: sequential steps; test added]
- [P2] Primary CTA says "Check for new build" when zero builds are installed → should be "Install build". → [fixed: "Install build" when no build is installed]
- [P2] Instance thumbnail is a flat green square placeholder. → [left: no cover in the seeded home; art]
- [P3] Empty "No installed builds" uses a generic hexagon in a tile + 13px subtext; sits ~20px above the panel's optical centre. → [left: not changed this pass]
- [P3] Disk rows show "0 KB" for missing dirs; "—" would read cleaner. → [fixed: dash for empty folders]

## Summary
1. Skin 3D preview is visibly broken on all skin pages (detached head, black slab, missing arms) and live accounts/skin pages fall back to letter tiles / diamond glyphs instead of skin heads.
2. Live Horizon shows real logic/format bugs: "1.21.4 / / Setup needed" and a step tracker that marks Play done while earlier steps are pending.
3. Global polish drift: wrong header icon family + missing unread dot, mismatched page-title fonts (Space Grotesk on Accounts), inconsistent glass panel tint/opacity across pages, translucent sort popup, placeholder art (heads, cape glyphs, instance tiles).
