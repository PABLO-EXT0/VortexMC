# Open items (2026-12-20)

Branch claude/project-thread-o9fvma (off claude/project-thread-is4tkb). Owner's picks per page: see PICKS below.

## Owner asks not done yet
- Skin: keep the A2 dressing room (built), but bring back a Catalog that is the online skin catalogue switched into the launcher ("make it smarter"). Make two more Skin mockups with cool-looking skins/capes that match what the launcher really offers.
- Discover: the owner rejected every direction through C3; round 3 (discover-v3.html) was not reviewed. The C3 build is in the code for now.
- The owner called the whole reworked UI garbage on 2026-12-20; the next agent owns the UI rework.

## PICKS (mockups/ in this folder; open index.html)
- Home: home.html A Cinematic shelf, with a Settings toggle for the skin + greeting (built; key appearance.home_greeting).
- Instances: instances.html A + filter chips (built).
- Accounts: accounts.html C Character select (built).
- Horizon: horizon-v2.html B2 (built). Owner liked it.
- Skin: skin-v2.html A2 (built; see asks above).
- My servers: servers-v2.html C2 (built). Owner said perfect.
- Discover: built from discover-v2.html C3, owner rejected; redo.

## Left out in the page builds (no data or no back end yet)
- Home: playtime and mod count stats; cover picking has no UI trigger; tests/golden_bridge recordings not updated for the new config key.
- Instances: mods and disk-size stats (3rd tile shows worlds/screenshots); weekly playtime strip.
- Accounts: no wrap-around in the carousel.
- Horizon: no Stable/Nightly or profile controls (no data); no conflict count on Build mods; tour "scrolled-bottom" state is a no-op now.
- Skin: no Sneak pose; drop zone is click-only (Slint has no file drop).
- My servers: no Restart action; ping ring scale is arbitrary; Join calls launch_instance directly and skips the play flow's account/Java checks (should go through play flow); no server edit.
- Discover: no counts, no detail view, header not wrapped in PageEnter (page stayed blank when wrapped).
- Round-5 fixes not verified on screen with real mods: mod conflict badges, shaders filtered out of Mods, Horizon content dropdown layering, launch-blocked dialog.
- The page builds were screenshotted once with offline fixture data only (screenshots/current/).
