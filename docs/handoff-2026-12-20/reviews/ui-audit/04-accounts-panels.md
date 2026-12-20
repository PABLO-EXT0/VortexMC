# 04 Accounts + overlay panels audit (read-only, round 2)

Scope: Accounts (`r3-1180/06-accounts.png`, `r3-1920/06-accounts.png`, `r3-empty-1180/03-accounts.png`) and overlay panels (`r3-1180/20-downloads`, `21-notifications`, `22-account`, `23-refresh`; `r3-1920/20`, `21`, `23` checked too). Mockups: `Linux/23-Accounts-3-players.png`, `Linux/05-Home-Downloads.png`. Repo not edited, cargo not run.

## Why the panels never resolve (answer to the question)

There are three separate causes. Only the first explains what is in the screenshots. The other two are real code bugs that would show up for a user.

**1. The shots are taken before the data arrives (explains all four skeletons, 20–23).**
- The tour opens the panel and snapshots it in the same timer callback: `crates/vx-ui-slint/src/shell.rs:425` (`nav.invoke_open_panel`) and `:439` (`take_snapshot()`).
- Opening sets `PanelsState.loading = true` and spawns a bridge worker (`crates/vx-shell/src/pages/panels.rs:210-212`).
- The worker's result comes back through `invoke_from_event_loop` (`crates/vx-ui-core/src/lib.rs:36`). The event loop never runs between `:425` and `:439`, so the snapshot always shows the skeleton. The data path is fine: the Accounts page loads its list at startup (`crates/vx-shell/src/pages/accounts.rs`, `reload` at the end of `attach`), and its shots are fully populated.
- Fix (screenshot harness only): for the four panel targets, take the snapshot after the loads settle, not in the same tick. In `shell.rs`, around `:425-439`:
  ```rust
  let is_panel = matches!(route, "downloads" | "notifications" | "account" | "refresh");
  // ...set_screenshot_state(...) as now...
  let weak = window.as_weak(); let file = /* same path as now */;
  let shoot = move || { if let Some(w) = weak.upgrade() { if let Ok(px) = w.window().take_snapshot() { /* existing png write */ } } };
  if is_panel { slint::Timer::single_shot(std::time::Duration::from_millis(400), shoot); } else { shoot(); }
  ```
  `single_shot` is fire-and-forget, so no timer handle needs keeping. Alternatively poll `PanelsState.loading` until false, with a 3 s cap.

**2. The panel fixtures are never used (so even a correct shot shows no real content).**
- `crates/vx-ui-panels/src/fixtures.rs` (`screenshot_fixture`, `screenshot_panel`) is only called by its own tests. Nothing in `vx-ui-slint` or `vx-shell` references it. The same is true of `crates/vx-ui-accounts/src/lib.rs:160` (`screenshot_fixture`, which has `3_players`, `20_players`, `empty`, `loading`, `error`).
- Result: the Accounts shots only ever show the one seeded account, and the panel shots show whatever the sample backend holds. The mockup data (Mika, Rowan, three downloads with bars) can never be shot.

**3. Real stalls in the code (not visible in these shots, but reachable).**
- **Latent: a panel with no loader stays on its skeleton forever.** `on_panel_opened` sets `loading = true` for any name (`panels.rs:210-212`). `load_panel` only handles `downloads`, `notifications`, `account`, `instances`, `refresh` and has `_ => {}` at `panels.rs:179`, which never clears it. `settings` is such a name: `pages/panels.slint:144` renders `SettingsMenu` only when `ready`, so opening it would hang on the cover forever. Nothing calls `open-panel("settings")` today, so it is dormant.
- **Refresh: the skeleton covers the Check button for the whole check.** `refresh` also sets loading (`panels.rs:212`). The cover (`pages/panels.slint:168`) hides `RefreshMenu` (`:154`) until `check_for_updates` returns, so its `busy` state ("Checking…", `refresh_menu.slint:40-42`) is never visible. If the check is slow offline, the skeleton shows for as long as the call takes. The shared client has 15 s connect and 30 s read timeouts (`crates/vx-net/src/net.rs:11-12`), so that is up to ~15 s, or more if a read stalls.
- **Sticky error: one failed poll leaves Downloads on its error state.** `load_downloads`'s Ok arm (`panels.rs:68-103`) never clears `error_message`. The 2 s poll (`panels.rs:219-222`) calls `load_downloads` directly, so after one failure the panel stays in the error view, and Pause/Resume is disabled (`pages/panels/downloads.slint:43`), until the panel is reopened.

**Empty and offline data do not cause a stall.** Every Ok arm clears `loading` whatever the row count (`panels.rs:40, 102, 125, 146, 162`). Every Err arm goes through `fail()` (`panels.rs:13-16`), which clears loading and sets the error state with Retry. Empty states render (`pages/panels/parts.slint:146-160`, `downloads.slint` view-state, `notifications.slint:149`).

**Suggested code fix for 2 and 3** (`crates/vx-shell/src/pages/panels.rs`):
```rust
// on_panel_opened (line ~211): only list panels show a skeleton; refresh shows its own busy state.
if name != "refresh" { ui.global::<PanelsState>().set_loading(true); }
// load_panel (line ~179): never leave loading stuck for a name without a loader.
_ => { ui.global::<PanelsState>().set_loading(false); }
// Ok arms of load_downloads / load_notifications / load_accounts / load_instances: clear a stale error.
s.set_error_message("".into());
```

## Accounts

### r1 status (round 1 P1/P2/P3)
- FIXED, verified in shots: header count braces (`accounts.slint:46`, reads "1 player"); subtitle braces (`:55`, reads "Offline / Active for launch"); duplicate active row (`accounts.rs:21` active filter); stale error cleared (`accounts.rs:18` `set_message("")`); Change skin wired (`accounts.rs:163-165`); count label dropped (`accounts.rs`, no "accounts" suffix); column bottoms both at y 841 (`accounts.slint:60`, `:78`); right-edge alignment at 1190 (verified in 1920 shot: count, Change skin and divider all end at the same x); control heights 58/58 and 52/52; Remove dialog copy and `danger` (`accounts.slint:117-120`); Ely.by duplicate placeholders removed; avatar tile fill and `clip: true`; card headings 26px.
- FIXED in code, NOT verifiable in any shot: Ely.by field chrome (`accounts.slint:96-104`, now real boxes); remove confirm (no screenshot).
- NOT FIXED: "Use offline profile" disabled (see A2); empty-state call to action (see A5).

### Findings
## Accounts
- [P2] Coverage gap: the Other players list never shows a row in any shot (1180, 1920, empty), so the row layout, Use / Sign out / Delete folder, avatars and dividers are unjudged. The Ely.by dialog and the remove confirm are never captured. — `crates/vx-shell/src/shell.rs:425` (tour has no accounts variants); `crates/vx-ui-accounts/src/lib.rs:160` (fixtures unused) — fix: add tour steps `accounts@3_players`, `accounts@20_players`, `accounts@empty`, and a dialog state, wired to the existing fixtures.
- [P2] "Use offline profile" is dimmed and inert while the field is empty, so the primary action looks dead. The disabled colours (`#E5A75F59` fill, `#1A120899` label) read as muddy brown against the card, while mockup 23 shows a solid accent button with dark text. — `pages/accounts.slint:88` (`disabled: root.offline-name == ""`); `pages/accounts/profile_button.slint:11` and `:15` — fix: delete `disabled: root.offline-name == "";` on line 88, and let `add-offline` return a message ("Enter a username") through `AccountsState.message` (the message field exists, `accounts.rs:15`).
- [P2] Add a profile panel has 369 px of dead space: its content ends at y 472 (button bottom) but the card runs to y 841 to match the left column (`accounts.slint:78`). In both 1180 and 1920 the bottom third is empty. — `pages/accounts.slint:78` — fix: keep the 841 height, and add a muted helper line at `x: 39px; y: 500px; width: 426px` in `Tokens.muted`, 17px, e.g. "Offline profiles are for local play. Microsoft and Ely.by accounts sign in online." (or move the Offline block down, centred in the card).
- [P2] Too small at the default 1180 size. The canvas is scaled to 0.615, so text below 17px canvas is about 10px on screen. Affected: button labels 16px (`profile_button.slint:15`), "Offline username" placeholder 16px (`accounts.slint:85`), Ely.by labels 15px (`:95`, `:99`, `:103`), error and busy text 15px (`:75`, `:108`), range label 15px (`:62`), "Delete folder" 16px (`account_line.slint:61`). — fix: `font-size: 17px` for labels/helper/error text, `18px` for `ProfileButton` labels and "Delete folder"; keep 20px+ for names and titles.
- [P2] Empty Other players card: one 18px grey sentence (`accounts.slint:64`) inside a 536 px card. About 80% of the left column is void in the 1180 and 1920 empty shots. Still open from r1 (P3 there, P2 here because it is the main empty state). — `pages/accounts.slint:63-64` — fix: add a `ProfileButton` "Add a profile" at `x: 39px; y: 110px; width: 220px; height: 48px` that scrolls the right card into view (or focuses the Offline input), shown only when `accounts.length == 0 && message == ""`.
- [P2] Change skin is missing from other-player rows. Mockup 23 shows Use / Change skin / Sign out / Delete folder on each row; the code drops it (`account_line.slint:41-42`, comment: Skin only edits the active account). That is a product decision, not a bug. Log it in decisions.md; the owner should confirm. Alternative: make "Change skin" on a row switch the account active, then open Skin. — `pages/accounts/account_line.slint:41-42`, `:58-59` (Sign out now sits where Change skin was, at `x: 535px`).
- [P2] Confirm dialogs (Ely.by and remove) cannot be dismissed by Esc or by clicking the scrim. Only Cancel works. — `pages/accounts.slint:90-91` and `:113-114` (scrim is the 1920×1080 rectangle with no TouchArea or FocusScope) — fix: add a `FocusScope { key-pressed(e) => { if e.text == Key.Escape { root.cancel-elyby(); return accept; } reject } }` and a full-size `TouchArea { clicked => { cancel } }` behind the dialog card.
- [P3] Gutters differ: horizontal gap between the left column (ends x 1144) and the right card (starts x 1166) is 22 px (`accounts.slint:78`), vertical gap between cards is 19 px (`:49`, `:59`). Mockup 23 shows the same 22 px. — fix: `x: 1163px` on line 78 for a 19 px gutter, or keep 22 and set the vertical gaps to 22px (`y: 134px` → `137px`, `y: 305px` → `308px`, and the card heights shift to match).
- [P3] Content block is off-centre: left margin 86 px, right margin 166 px (right card ends at canvas x 1754). Mockup 23 has the same geometry, so confirm intent before changing it. — `pages/accounts.slint:78` — fix if wanted: widen the left column to `1224px` and move the right card to `x: 1246px`.
- [P3] Hero empty state "No active profile selected" is 22px grey with no call to action, while the other empty lines are 18px. — `pages/accounts.slint:57` — fix: `font-size: 18px;` to match, and add the same "Add a profile" CTA as the Other players card.
- [P3] Row list uses `ListView` with manually placed rows (`y: index * 110px`, `accounts.slint:65-68`). It is unverified because no shot has rows. Downloads uses an explicit `Flickable` for the same job (`pages/panels/downloads.slint:56-63`). — fix: once a 3-player shot exists, check the list clips and scrolls; if not, switch to the Flickable pattern.
- [P3] Active avatar shows an "P" tile for the offline account, while mockup 23 shows a skin head for Pablo. This is provenance (offline account, no skin fetched), not a layout bug. — `pages/accounts.slint:52` — note only.
- [P3] Dead node: the range label is always empty but still laid out (`accounts.slint:62`, bound to `range-label`, which `accounts.rs` sets to ""). — fix: delete line 62 and the `range-label` binding, or implement mockup 24's `8–11 of 19` range when paging exists.

## Overlay panels (shots 20–23)

All four shots are skeletons because of cause 1 above. Judgement below is from the code and the mockup, not the shots.

## Overlay panels (shared)
- [P1] Downloads, Notifications, Account and Refresh are all captured as skeletons ("Loading…" plus three grey bars), so none of the four can be judged or signed off from these shots. Cause: the snapshot runs before the worker result is delivered. — `crates/vx-ui-slint/src/shell.rs:425` (open) and `:439` (snapshot) — fix: defer the snapshot for panel targets (see cause 1 above).
- [P1] Panel content is never shot: `screenshot_fixture` in the panels crate is unused outside its tests, so the tour can only show whatever the sample backend returns. The mockup rows (three transfers with bars, two notifications, account list) cannot appear. — `crates/vx-ui-panels/src/fixtures.rs:51` — fix: route `VORTEXMC_UI_TOUR` states `05-downloads`, `06-notifications`, `account`, `refresh` through `screenshot_fixture` (via a screenshot-only controller), or add a tour-only fixture bridge.

## Downloads (20)
- [P2] Pause/Resume and rows are unreachable while the error is sticky (see the sticky-error cause). — `pages/panels/downloads.slint:43`; `vx-shell/src/pages/panels.rs:68-103` — fix: clear `error_message` in the Ok arm (above).
- [P2] Button labels are 14px (`pages/panels/parts.slint:29`), about 8.6 px on a 1180 screen. "Resume all" and "Pause all" are the only header actions and are hard to read. — fix: `font-size: 16px;` in `parts.slint:29` (width auto, so no other change; the header button still stays right-aligned at `x: parent.width - 32px - self.width`).
- [P2] Loading and empty text is 16px (`parts.slint:134`, `:161`), about 9.8 px at 1180. — fix: 17px.

## Notifications (21)
- [P2] Same 14px button text (`parts.slint:29`) for "Mark all read". — fix: 16px.
- [P3] The 1920 shot shows the panel's left padding as 30 px and right padding as 46 px around the header action (`notifications.slint:36`). — fix: `x: parent.width - 30px - self.width;` if the text box is meant to match the title inset.

## Account (22)
- [P2] Layout jump on load: the cover is 205 px tall for the account panel (`pages/panels.slint:58-61`, `card-h`), but the real `AccountMenu` is `101px + n × 52px` (`pages/panels/account_menu.slint:16`), which is 153 px for one account. The panel shrinks by 52 px as soon as data arrives. — fix: compute the cover height from the account count, or show the cover at the menu height for a single row (`card-h: 101px + 52px` when `accounts.length <= 1`).
- [P3] No mockup for this panel exists in `mockups/Linux` or `mockups/Windows` (only 04–06 are panels). Its layout cannot be checked against a reference. — note only.

## Refresh (23)
- [P2] The skeleton hides the "Check for updates" button and its "Checking…" state for the whole check, and the check can be slow offline (see the refresh cause). — `pages/panels.slint:154`, `:168`; `vx-shell/src/pages/panels.rs:212` — fix: skip `set_loading(true)` for `refresh` (suggested code above). Then `RefreshMenu` shows its own busy state.
- [P3] The cover for Refresh/Account/Settings is a bare grey box with "Loading…" and no header or close affordance, so it reads as a glitch rather than a panel. — `pages/panels.slint:168-184` — fix: after the cause-1 fix this should not appear; if kept, add the panel's title row to the cover.

## Settings menu (not shot; dormant)
- [P2] Opening `settings` as a panel stalls on the skeleton forever (no loader arm). Dormant, but a trap for the next caller. — `vx-shell/src/pages/panels.rs:179` — fix: `_ => set_loading(false)` (suggested code above). Full dead-code decision is in 09-panels (r1).

## Files to change
- `crates/vx-ui-slint/src/shell.rs` — tour snapshot deferral for panel targets (`:425`, `:439`) and panel/accounts fixture states (cause 1 and P1 fixtures).
- `crates/vx-shell/src/pages/panels.rs` — `:13-16` (fail), `:68-103` (clear stale error), `:179` (no-loader arm), `:210-212` (skip loading for refresh), `:219-222` (poll path).
- `crates/vx-ui-slint/ui/pages/panels.slint` — `:58-61` (account cover height), `:154` and `:168` (refresh gating).
- `crates/vx-ui-slint/ui/pages/panels/parts.slint` — `:29` (14px → 16px), `:134` and `:161` (loading/empty text to 17px).
- `crates/vx-ui-slint/ui/pages/panels/downloads.slint` — `:43` (disabled logic, unchanged once error clears).
- `crates/vx-ui-slint/ui/pages/panels/account_menu.slint` — `:16` (height formula, reference for cover height).
- `crates/vx-ui-slint/ui/pages/accounts.slint` — `:57`, `:62`, `:63-64`, `:75`, `:78`, `:85`, `:88`, `:90-91`, `:95`, `:99`, `:103`, `:108`, `:113-114`.
- `crates/vx-ui-slint/ui/pages/accounts/profile_button.slint` — `:11`, `:15`.
- `crates/vx-ui-slint/ui/pages/accounts/account_line.slint` — `:41-42` (decision), `:58-61`.
- `crates/vx-ui-panels/src/fixtures.rs` and `crates/vx-ui-accounts/src/lib.rs` — wire the fixture states into the tour.

## Decisions for decisions.md (owner review)
- Other-player rows drop "Change skin" (`account_line.slint:41-42`), contrary to mockup 23. Current behaviour kept.
- Refresh and Settings panels no longer show a skeleton (proposed, not applied).
- Offline "Use" stays enabled on an empty field, with validation through the message line (proposed).

## Counts
Accounts: P1 0 · P2 7 · P3 6 (13 entries)
Panels: P1 2 · P2 7 · P3 3 (12 entries)
Total: P1 2 · P2 14 · P3 9 · total 25
(Entries marked "note only" are counted as P3.)
