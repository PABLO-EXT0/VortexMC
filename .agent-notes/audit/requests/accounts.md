# Requests for accounts page (files outside my ownership)

1. crates/vx-ui-slint/ui/host/accounts.slint: add `in-out property<int> first-visible: 1;` to `AccountsState`, and bind `first-visible: AccountsState.first-visible;` in `AccountsHost`. The page already accepts `first-visible` and scrolls the list to it. Then in crates/vx-shell/src/pages/accounts.rs set `state.set_first_visible(f.first_visible as i32)` in `tour_show` (I will do the Rust side once this lands). Needed for mockup 24 scrolled state.
2. host/accounts.slint: `range-label` on AccountsState/AccountsHost is no longer read by the page (the label is computed on the page). Can be removed from both the page and the host together.
3. app.slint / shell: the page uses fixed 1920x1080 coordinates and ignores `ui-scale`, while app.slint places AccountsHost at 86*ui-scale. At scale != 1 the page and its offset disagree. Needs a page-wide scale strategy (owner of app.slint).
4. Background: the latest tour render of Accounts shows no wallpaper behind the page (plain grey). Not the accounts page; check the background layer.
5. Build hygiene: release build of vx-ui-slint failed at times on other pages (horizon.slint "border-radius in Image", wallpapers.slint viewport deprecations). Owners of those pages should use content-width/content-height/content-y and drop border-radius on Image.
