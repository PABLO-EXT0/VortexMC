# M20: real-service test plan

Nothing here was run with a real account: I have none. Run on Linux first, then Windows. Sign-in is on by default now; the lock wall is off unless you set `VORTEX_OWNER_GATE=1`.

## Before you start
1. Azure app registered (a personal account needs an Entra directory first: sign up for a free Azure account if the portal refuses), public client flows on, Mojang approval received (README > Microsoft sign-in). Without approval step 6 stops at "This build is not approved yet", which is itself the expected result to record.
2. Accounts needed: **A** owns Java Edition. **B** a Microsoft account with an Xbox profile and no Java Edition. **C** optional: a second owner, or Game Pass only.
3. In a gitignored `.env` at the repo root: `VORTEX_MS_CLIENT_ID=<GUID>`, `VORTEX_MS_REDIRECT_URI=<registered URI>`, `VORTEX_MS_SCOPE=XboxLive.signin offline_access`, plus `VORTEX_OWNER_GATE=1` for the Horizon owner gate section and any step that expects a block (22, 23, the Java refusal in 28).
4. Start with a scratch data folder: `python -m vortexmc --debug --home /tmp/vx-m20`. Have one Horizon instance, one vanilla instance, one offline profile.
5. Confirm the switch: `VORTEX_MS_LOGIN=0`, restart, Accounts shows no Microsoft sign-in. Take it out again.

## Sign in
6. Accounts > Sign in with Microsoft. Code appears, Open sign-in page goes to microsoft.com/link, sign in as **A**. Expect: account row, Active badge, real name and skin.
7. Inspect: `accounts.json` has no token. `grep -r "eyJ\|M\.C" /tmp/vx-m20` finds nothing (logs included). `secret-tool search service VortexMC` lists items.
8. Sign in, then press Cancel in the dialog with the code open. Expect: nothing added. Sign in and press Deny on Microsoft's page. Expect: "Sign-in was declined", Try again.
9. Let a code run out (15 minutes). Expect: "The code expired", Try again gives a new code.
10. Unplug the network while the code shows. Expect: "Connection lost. Still trying". Reconnect and finish. Expect: signed in.
11. Network off, press Sign in. Expect: "You seem to be offline".
12. Sign in as **B**. Expect: "No Minecraft licence on this account", nothing saved (or, if B has a lapsed profile, saved with the no-licence badge).

## Launch
13. **A** active, launch vanilla. Expect: starts, joins an online-mode server. Console shows no token. `ps` shows `--accessToken`: expected for Java.
14. Offline profile active, launch vanilla. Expect: works with no Microsoft call (`--debug` log).
15. Come back 23 hours or more after signing in, when the Minecraft token has under an hour left. Start the launcher and launch. Expect: silent renewal, no prompt.
16. Restart the launcher. Expect: still signed in, no prompt. With a keychain unlock prompt on, dismiss it. Expect: not signed out; launch starts offline with a warning.
17. Network off, **A** active, launch vanilla. Expect: starts, note that online-mode servers will refuse.

## Switch accounts
18. Sign in as **C** too. Switch from the top-bar menu to each, launch, check the in-game name. Expect: right name each time, tokens not mixed.
19. Change **A**'s skin on the Skin page. Expect: applies; the row and hero update.

## Horizon owner gate
20. **A** active, Horizon instance, Play. Expect: starts online, `--session-stdin` in the log line, joins an online-mode server, nothing about a session on disk.
21. Offline profile active with **A** signed in, Play. Expect: plays offline under that name, online-mode servers refuse.
22. Sign out **A** and **C** so only an offline profile is left, Play. Expect: blocked, "Sign in with a Microsoft account that owns...", routed to Accounts. Install and Prepare on the Horizon page are off too.
23. Sign in with **B** if saved in step 12, as the only account. Expect: blocked the same way. With **A** beside it and **B** selected: plays offline as B, with a note, and never with A's session.
24. **A** signed in, network off, Play. Expect: starts offline on the last answer.
25. Without `VORTEX_OWNER_GATE`, no account or an expired one: nothing is locked, Horizon and Java play offline.

## Sign out and revoke
26. Sign out **A**. Expect: row stays with Sign in again; `secret-tool search service VortexMC` no longer lists its items. Sign in again as a different account from that row. Expect: "different account" refusal, nothing changed. As **A**: restored, active account unchanged.
27. Remove **C**. Expect: row and keychain items gone.
28. Revoke: at account.live.com/consent/Manage remove the app for **A**. Wait until the Minecraft token has under an hour left (up to 23 hours), then launch. Expect: row shows Sign in again, Java launch asks you to sign in, Horizon plays offline on the last answer until you sign out. **Record how long revocation takes to show:** a live Minecraft token keeps working until it expires (up to 24 hours).
29. Change **A**'s Microsoft password instead of step 28, if you want the second revocation path. Same expected result.
30. Settings > Security & privacy > Clear stored tokens. Expect: every Microsoft row asks to sign in, keychain items gone, audit log shows it with no token.
31. Export diagnostics and read it: no token, no e-mail, names masked.

## Windows only
32. Repeat 6, 7 (Credential Manager, entries named `VortexMC`), 16, 26.
33. If Credential Manager is full: expect the note saying so, and that sign-in lasts until the launcher closes.

## Send me
The step number of any failure, the `kind` shown, and the matching lines of `launcher.log`. Logs are redacted, so they are safe to paste; check them anyway.
