# Requests from chrome (header, popovers)

- [open] Home/instances owner: Downloads (05) and Notifications (06) rows show each instance's icon art (44 px: grass block, lantern, cube). The panel models (PanelLiveDownload, PanelNotification) have no icon image. Needs an `icon` image per instance from the bridge; chrome will bind it to the row tile once it exists.
- [open] Bridge/account owner: the account chip (header, every mockup) shows a 34 px pixel skin face when there is no avatar. Chrome draws a person glyph until an avatar image is provided through Chrome.avatar; a default skin-head asset is needed for the mockup look.

## Status (w2, shared-file pass)
- [left] Downloads (05) and Notifications (06) per-instance icons: needs an `icon` per row from the bridge (not in any file this pass owns).
- [handled for the tour] Account chip avatar: the tour shows the Pablo skin head (from skin-pablo.png, `pages/tour.rs`). The live path still shows the person glyph until the bridge returns an avatar.
- Header glass tint (findings H9): header tint is now `#121216D9` (measured on mockup 26: 43,39,43 vs 45,45,54 before). Tokens.glass is unchanged for other glass surfaces.
- Account chevron (H3 follow-up): the chevron box is 22 px so the glyph is 11 px like the mockup.
