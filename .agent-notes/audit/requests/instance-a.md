# Requests from instance-a (files outside instance-a's ownership)

- chrome/header.slint: on the instance pages mockups 26-30 show "Instances" active in the top nav (accent text and underline) and the account chip "Pablo" with a notification dot. The shell shows "Sign in" and no active nav item. Owner: chrome.
- Wallpaper for the instance pages: the mockup uses the Northstar wallpaper with a different crop. Owner: home/background.
- pages/mod.rs: one line changed to `instance::attach(ui, &bridge, &mut routes);` because the live wiring needs the bridge. The owner should keep this line when merging.
