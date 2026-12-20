# vx-game review (launch, Java, loaders, accounts and vault, skins, process, logs) and how the UI calls it

Reviewer: BE-GAME. This was a static code review only, of the tip of `claude/project-thread-is4tkb`. No cargo runs and no clicking in the UI.

Summary: CRUCIAL 3 · BROKEN 5 · NEEDS FIXING 9 · GOOD 22

## Findings

### [CRUCIAL] Closing the launcher kills every running Minecraft game without asking  (BE-GAME-01)
- **Where:**
  - `crates/vx-shell/src/app.rs:443`: `self.launch.launcher.shutdown(); // games stop ...`
  - `crates/vx-game/src/launch/launcher.rs:628-646`: `shutdown()` stops every active session, then waits up to 9 s.
  - `crates/vx-shell/src/native.rs:217-231`: the close request asks first only when *servers* are running (`running_servers()`).
- **What happens / repro:**
  1. Start a game.
  2. Close the launcher window. Close-to-tray must be off, which is the default unless tray and `close_to_tray` are both on.
  3. `on_exit` runs `app.stop()`. That SIGTERMs the game's process group, then SIGKILLs it 6 s later. On Windows it runs `taskkill /T`, then `/F`.

  The player loses everything since the last autosave, and there is no warning. Hosted servers get an "ask first" dialog; games do not.
- **Expected:** this is an owner decision. Option 1: ask "A game is running: stop it and close, or keep the launcher open?", reusing `ask_close`. Option 2: let games outlive the launcher. That needs the game spawned detached, without the pipe reader dying.
- **Suggested fix:** in `native.rs` `on_close_request`, also check `app.launch.launcher.any_active()` and extend `ask_close` with a "game running" flag. If games should outlive the launcher instead, `Launcher::shutdown` should skip `running` sessions and only cancel `preparing` ones.
- **Evidence:** `pub fn stop(&self) { ... self.launch.launcher.shutdown(); // games stop and their exit hooks (play time) run`

### [CRUCIAL] No game console or log viewer exists anywhere in the UI  (BE-GAME-02)
- **Where:**
  - Backend:
    - `crates/vx-game/src/launch/bridge.rs:64-72`: `get_console`, `export_console`.
    - `gameproc.rs:144-153`: the `"console"` event.
  - UI: `grep -rn 'get_console\|export_console\|"console"' crates/vx-ui-* crates/vx-shell` finds only the Servers page's own console. The instance pages have no log tab or button at all.
- **What happens:** none of these ever reach the user:
  - preparation messages ("Preparing Minecraft…", "Installing Java 21");
  - the custom Java major mismatch WARN;
  - "Could not renew the sign-in, starting without it";
  - skin notes;
  - game stdout and stack traces;
  - the exact launch failure.

  "Export log" also has no caller.
- **Expected:** a Console/Logs surface for each instance, for example a tab on the Instance page with live tail, Copy, Export and Open logs folder. This is a design decision for the owner: placement, glass style, motion.
- **Suggested fix:**
  - Add a `logs` section in `vx-ui-instance_more`: subscribe to `"console"` filtered by `instance_id`, backfill with `get_console(id, last_seq)`, and add an Export button that calls `export_console`.
  - Until that exists, BE-GAME-05 is the minimum contained fix.

### [CRUCIAL] Without a working keychain, refresh tokens stay in plaintext in tokens.json, and new sign-ins are memory-only  (BE-GAME-03)
- **Where:**
  - `crates/vx-game/src/accounts/vault.rs:7-9`: module docs.
  - `vault.rs:315-328`: the `put` path for legacy entries.
  - `vault.rs:365-394`: `adopt_file`.
- **What happens:** on a machine with no keychain (Linux without Secret Service, or `VORTEXMC_TOKEN_STORE=memory`), the behaviour splits:
  - Sign-ins that came from an old `tokens.json` are kept in that file and *refreshed in it* on every token rotation. They survive restarts, in plaintext. The file is written with `write_private`, so it is 0600.
  - Sign-ins made in this build are never written to disk. They are lost on every restart: `renew_due` marks them `needs_login`.

  The earlier bug M1 (signed-out accounts coming back) is fixed. What remains is this split behaviour, plus the plaintext-on-disk trade-off. The module's first line still says tokens live "in the system keychain and nowhere else on disk".
- **Expected:** the owner should pick one policy:
  - (a) memory-only everywhere: migrate and delete the file;
  - (b) an encrypted or private file fallback for everyone, including new sign-ins;
  - (c) keep it as it is, but say so on the Accounts page.
- **Suggested fix:**
  - Once chosen, put it in `TokenVault::put`: for (b), write any memory-only id into the legacy file.
  - Fix the doc line at `vault.rs:1`.
  - Surface `token_store == "memory"` on the Accounts page.

### [BROKEN] Play errors are invisible on the Instance and Instances pages, and mislabelled on Home  (BE-GAME-04)
- **Where:**
  - `crates/vx-ui-pages/src/instance.rs:42-44`: `page_notice` calls `InstanceState.set_save_error`. `InstanceState.save-error` (`crates/vx-ui-slint/ui/host/instance.slint:53`) is declared but never bound or rendered. A grep finds no other use.
  - `crates/vx-ui-pages/src/instances.rs:47-50`: `list_notice` calls `InstancesState.error-message`. `pages/instances.slint:103-115` renders that only when `instances.length == 0`, as "Could not load instances".
  - `crates/vx-ui-pages/src/home.rs:11-13`: `play_notice` calls `HomeState.error-text`. `pages/home/recent_rail.slint:67-77` replaces the whole Recent rail with "Could not load recently played" plus the message and a Retry button.
- **What happens / repro:**
  1. Remove all accounts.
  2. Press Play on an instance. The backend returns `no_account`: "Add a player profile on the Accounts page first".
  3. The same happens with `instance_busy`, "X is already running", `not_found`, `sign_in_expired` (owner gate) and Horizon `owner_required`.

  On the Instance page the button flips back to Play and nothing is shown. On Instances (with at least one card), nothing is shown. On Home, the recent-played rail disappears behind a wrong "Could not load recently played" error.
- **Expected:** a toast or an inline line next to the Play button that says the backend message.
- **Suggested fix:** route all three notices to the global toast system (`vx-ui-shell` toasts). Or add a dedicated `play-error` property on each host, render it next to the action button, and bind `InstanceState.save-error` into `InstanceHost`. Do not reuse the list and rail load-error properties.

### [BROKEN] A failed launch preparation shows only "The game stopped with an error."  (BE-GAME-05)
- **Where:**
  - `crates/vx-game/src/launch/gameproc.rs:345-348`: `fail()` notes the message to the console only and sets `crashed` with `reason: None`.
  - `crates/vx-ui-core/src/play.rs:133-135` and `:249-259`: a crash without a reason falls back to `CRASH_DEFAULT`.
- **What happens:** every in-task failure ends up as the same generic line with "Try again". This covers:
  - no network for game files or Java;
  - "Temurin has no Java N build";
  - a loader installer that failed;
  - "The Java set for this instance does not run";
  - `sign_in_expired` from `game_auth` when the owner gate is on;
  - quick play on versions before 1.20;
  - "loader is missing files".

  The real message is only in the console, and the console has no UI (BE-GAME-02).
- **Expected:** the crash line says what went wrong, for example "Temurin has no Java 8 build for this system…".
- **Suggested fix:** in `GameSession::fail`, set `st.reason = Some(json!({"line": message, "kind": "launch"}))` before `set_state("crashed")`. Optionally map `sign_in_expired` to a fix such as `{type: "open_accounts"}`.

### [BROKEN] "Join server" on the Instance page can never get past a health warning, and its errors are hidden  (BE-GAME-06)
- **Where:**
  - `crates/vx-ui-instance_more/src/page.rs:320-326`: the Servers row action calls `join_server`, which calls `launch_instance(id, false, null, address)`.
  - `page.rs:271-282`: `finish` puts errors into `InstanceMoreState.save-error`. That is rendered only in the Settings section (`pages/instance_more/settings.slint:233`).
  - Safe mode (`page.rs:572-579`) uses the same `run` and `finish`, so its errors are hidden too.
- **What happens / repro:**
  1. Use an instance whose health check has a red finding.
  2. Go to Instance › Servers and click a server row.
  3. The backend returns `launch_blocked`.

  No "may not start / Launch anyway" dialog opens, and the message lands in a field that is not on screen. The player cannot join a server on that instance from this page. Any other launch error (no account, busy, already running) is also invisible here.
- **Also:** `InstanceState.join-server` and `launch-safe-mode` (`host/instance.slint:122-123`) are wired in `vx-ui-pages/src/instance.rs:408-427`, but nothing in Slint invokes them. That is dead code, and it has the same flaw.
- **Expected:** this goes through `play_flow`, like the main Play button: Launching state, the blocked dialog, Launch anyway with `confirmed=true`, and a visible notice.
- **Suggested fix:**
  - Add `play_flow::play_with(ui, bridge, id, extra_args, notice)`, which sends the address as the fourth argument. Re-send it on Launch anyway.
  - Call it from `row_action`.
  - Show `finish` errors in a section-independent place.
  - Delete the dead InstanceState callbacks.

### [BROKEN] Stop pressed late in "Launching…" is ignored, and the game starts anyway  (BE-GAME-07)
- **Where:**
  - `crates/vx-game/src/launch/launcher.rs:442-562`: the last `task.check_cancelled()` is at :442. After it come `game_auth` (a network refresh that can take seconds), the authlib-injector ensure, `build_command`, and `session.attach` at :562 with no further check.
  - Horizon: `start_horizon` checks at :376, but `h.plan` before it can be slow, and nothing checks after it.
  - `Launcher::stop` (:606-619) only sets the cancel flag in the `preparing` state.
- **Repro:**
  1. Use a Microsoft account with an expired token on a slow or blocked network.
  2. Press Play, then press Stop while the task says "Checking your sign-in".
  3. The UI shows "Stopping…", then the game window opens and the button becomes Stop.
- **Expected:** a cancelled launch never spawns a process.
- **Suggested fix:**
  - Add `task.check_cancelled()?` right before `session.attach(...)`, in both `prepare_and_start` and `start_horizon`.
  - Optionally also check right after `game_auth` returns.

### [BROKEN] Two launches that need the same missing Java both download it, and the second replaces the runtime under the first game  (BE-GAME-08)
- **Where:** `crates/vx-game/src/launch/java.rs:373-396` (`ensure`: `find` without the lock), and `:448-487` (`install`: takes the per-target lock, then always downloads and swaps).
- **What happens:**
  1. Instance A and instance B both need Java 21, which is not installed yet.
  2. Both `find()` calls miss.
  3. A takes the lock, installs, and starts its game from `temurin-21-x64`.
  4. B was waiting on the lock. It then downloads about 50 MB again, renames A's live runtime to `.old-*`, and runs `remove_dir_all` on it.

  On Linux the running JVM loses files it has not mapped yet, so A can crash later on a lazy class or native load. On Windows the rename fails, so B's launch fails with "Could not install Java 21". The comment at :448 says this is intended ("installs over the first result"), but for `ensure` it is wrong.
- **Expected:** the second waiter reuses the runtime the first one just installed.
- **Suggested fix:** split `install` into `install_locked(force)`. In `ensure`, after taking `runtime_lock(&target)`, call `self.find(major, &arch)` again and return the result if it is found. Only the explicit "Install Java" button passes `force=true`.

### [NEEDS FIXING] Install Java and Remove Java do not check whether a running game uses that runtime  (BE-GAME-09)
- **Where:** `java.rs:504-519` (`remove`), `java.rs:478-484` (the swap in `install`), called from `launch/bridge.rs:74-86`.
- **What happens:**
  - On Linux, Remove (or reinstall) runs `remove_dir_all` on the folder of a JVM that is running. The game can die later.
  - On Windows, the delete partially succeeds. If `vortexmc-runtime.json` goes first, the runtime vanishes from the list but leaves hundreds of MB on disk. The new error text "Is a game using it?" helps, but only after the damage is done.
- **Suggested fix:**
  - Give `JavaManager` an `in_use: Fn(&Path) -> bool` hook, backed by the `Launcher` sessions (store the Java path on `GameSession`).
  - Refuse remove or reinstall while it returns true.
  - In `remove`, delete the marker last: rename the folder to `.old-*` first, then delete it.
  - Sweep `.old-*` and `.unpack-*` folders at startup (see BE-GAME-12).

### [NEEDS FIXING] A panic in the launch task leaves the instance stuck in "Launching…" until restart  (BE-GAME-10)
- **Where:** `launcher.rs:299-316`. The closure handles `Err` by calling `s2.fail` or `s2.abort`. A panic unwinds past it into `TaskManager`'s `catch_unwind` (`vx-core/src/tasks.rs:326-346`), which only marks the *task* as failed.
- **What happens:**
  - The session stays `preparing`.
  - The Play button shows "Launching…".
  - Relaunching is refused with "X is already running" (`launcher.rs:266`).
  - Stop does nothing, because the task is already finished.

  Panic sources exist, for example `.expect("checked in launch")` and `unwrap()` on `horizon.get()`.
- **Suggested fix:** wrap the closure body in `std::panic::catch_unwind(AssertUnwindSafe(...))` and call `s2.fail("Unexpected error …")` on a panic. Or add a drop guard that fails the session if it is still `preparing`.

### [NEEDS FIXING] Launch progress jumps backwards for loader instances  (BE-GAME-11)
- **Where:** `launcher.rs:424` (Java uses 0.0–0.1), `:434` (loader uses 0.1–0.4), then `:437`: `mojang.install` uses fixed spans 0.0–0.3 and 0.3–0.8 (`mojang.rs` `install` and `install_assets`).
- **What happens:** the Downloads/task progress goes up to 40%, falls back to 0%, and climbs again.
- **Suggested fix:** give `Mojang::install` a `span` parameter and scale its internal spans. Pass `(0.4, 0.95)` for loader instances and `(0.0, 0.8)` for vanilla.

### [NEEDS FIXING] Leftover runtime scratch folders (`.old-*`, `.unpack-*`) are never cleaned up  (BE-GAME-12)
- **Where:** `java.rs:278-281` and `:485`. These removals are best-effort, and `managed()` hides dot folders (:304-314).
- **What happens:** if a delete fails (Windows file lock, crash in the middle of an install), hundreds of MB stay in `runtimes/` and the user never sees them.
- **Suggested fix:** add a startup housekeeping step that runs `remove_dir_all` on every `runtimes/.old-*` and `runtimes/.unpack-*` folder.

### [NEEDS FIXING] The launch log redacts with `account["token"]`, which is always empty  (BE-GAME-13)
- **Where:** `launcher.rs:559-560`: `let token = account["token"]...; redact_with(&command, &[token])`. `accounts.json` holds no secrets, so the access token is actually in `identity["token"]`.
- **Impact:** low. The flag-based masking and the globally registered secrets (`vault::hide`) still mask it, but the value-based pass is a no-op.
- **Suggested fix:** use `identity["token"]`. Move `let identity` above `plan`, or keep a clone before moving it into `LaunchPlan`.

### [NEEDS FIXING] Keychain interop with the Python build on Windows is still unverified  (BE-GAME-14)
- **Where:** `vault.rs:31-36` (the comment now states the risk honestly).
- **What happens:** Windows users who upgrade from the Python build may have to sign in again, because keyring-rs names the target `<user>.<service>` and Python names it `<user>@<service>`.
- **Suggested fix:** on Windows, read with `Entry::new_with_target(&format!("{user}@{service}"), service, user)` as a fallback when `NoEntry` comes back. Test this on a real Windows box.

### [NEEDS FIXING] Saved skins and cape favourites read and rewrite their index without a lock  (BE-GAME-15)
- **Where:** `accounts/skins.rs:649-700` (`SavedSkins::save` and `delete`: `index()`, then `write_json`). There is no mutex, and bridge calls run on worker threads.
- **What happens:** two quick saves, or a save during a delete, can drop a row. The PNG stays as an orphan.
- **Suggested fix:** add a `Mutex<()>` to `SavedSkins` around the read, modify and write.

### [NEEDS FIXING] A stale or null "active" account gives "Add a player profile first" even though accounts exist  (BE-GAME-16)
- **Where:** `accounts/store.rs:184-192` and `launcher.rs:202-207`.
- **What happens:** if `accounts.json` has accounts but `active` is null or names a removed id (from a hand edit, an older build, or a failed write), Play refuses with a message that is misleading.
- **Suggested fix:** in `Accounts::active()`, fall back to the first account and persist that choice.

### [NEEDS FIXING] A user `-Xms` larger than the memory slider makes the JVM refuse to start  (BE-GAME-17)
- **Where:** `command.rs:213-220` (`heap_flags` only checks for `-Xmx`).
- **Repro:** set the JVM args to `-Xms8G` and the slider to 4 GB. Java exits with "Initial heap size set to a larger value than the maximum heap size". That then shows up as the generic crash line (see BE-GAME-05).
- **Suggested fix:** if the user's `-Xms` is larger than the slider value, either skip the generated `-Xmx` or warn in the console and settings. A health finding is another option.

### GOOD
- `merge_meta` now dedupes only against loader keys, so vanilla entries split by OS (LWJGL on macOS) survive. There is a regression test (`loaders/mod.rs:60-85`, `:327-365`).
- Loader installs use a lock per (loader, mc, version), check the cached profile before taking the lock, and recover from poisoned locks (`loaders/mod.rs:169-183`).
- The Forge/NeoForge installer:
  - is verified against its sha1 sidecar;
  - runs headless in a scratch folder;
  - is cancelled within 500 ms and kills its process tree;
  - has a 30-minute timeout and shows the tail of its output on failure (`loaders/install.rs`).
- Fabric and Quilt profiles: a 4xx answer maps to "not available for Minecraft X", and the profile is validated.
- `set_instance_loader` refuses while the game runs or is busy, backs up the config first, and records the change only after a successful install.
- The vault:
  - signed-out and removed accounts are deleted from tokens.json;
  - a refused sign-out changes nothing;
  - `unsaved` is tracked per account;
  - all of this has tests (`vault.rs:482-598`).
- Java probe: a 10 s timeout with a tree kill, both pipes drained, and a 2 s cap on pipes that stay open (`java.rs:47-120`).
- Java install: unique archive and scratch names, a per-target lock, a rename-swap with rollback, and an Adoptium file name check.
- Building the command: no shell, a user `-Xmx` wins, the Windows splitter keeps backslashes literal and supports `\"`, and the positional pre-1.6 session token is redacted.
- The log4j parser recovers when an event is never closed: it flushes on a new event, at 1 MiB pending, and at end of stream (`logparse.rs`).
- Process stop: `killpg` runs under the reaping lock, so pid reuse is safe. SIGTERM is followed by SIGKILL after 6 s. Windows `taskkill` runs with `CREATE_NO_WINDOW` (`gameproc.rs:355-418`).
- Horizon launch: the command is redacted, and a failed stdin write shows a WARN note (`gameproc.rs:232-240`).
- The exit path: a 2 s cap on readers, exit hooks guarded with `catch_unwind`, safe-mode restore through `on_end` however the run ends, and the crash recorder and auto-backup hooked up in `vx-shell/src/app.rs:126-131`.
- Concurrency guard: a launch is refused while an instance task holds the instance (`instance_busy`). An install cannot start while the game is preparing or running, because of the shared admission lock (`launcher.rs:264-274`, `loaders/bridge.rs:74-81`).
- Play-while-downloading: the UI shows "Downloading…" (disabled) while a task holds the instance. Downloads made during a launch use `run_urgent`, so they jump ahead of background downloads.
- The launch-blocked flow from the main Play buttons on Home, Instances and Instance: the blocked dialog, Fix it then retry, and Launch anyway with `confirmed=true` (`vx-ui-pages/src/play_flow.rs`).
- Microsoft sign-in:
  - the device flow honours `slow_down`;
  - a network drop does not end the wait;
  - a rotated refresh token is saved before the next step;
  - refresh runs under a single lock;
  - XSTS errors are mapped to clear text;
  - every request goes through `auth_url`, an allow-list of hosts.
- Ely.by: when refresh fails the game starts offline with a WARN. A different uuid is rejected.
- Offline accounts:
  - the uuid is the game's own `OfflinePlayer:` MD5 v3;
  - names are validated (3–16 characters, `[A-Za-z0-9_]`);
  - duplicates are refused, case-insensitively.
- The offline skin server listens on 127.0.0.1 only and serves only registered profiles, with tokens that change when the content does. authlib-injector is pinned by SHA-256, and a failure is a WARN, never a blocked launch.
- Skin uploads check base64, the PNG header and size (64x64 or 64x32), and the cape size. Paths go through `safe_join`.
- Config backups skip symlinks, write `.part` then rename, and add a random suffix so names never collide (`config_backup.rs`).
- Natives are extracted through `inside()` with a size cap per entry. Library paths are confined to the libraries folder.

## Earlier review status (/mnt/project-files/reviews/02-game-launch-auth.md)
| Earlier finding | Status now |
|---|---|
| H1: `merge_meta` drops OS-split LWJGL | **Fixed**: loader-only dedupe, with a test |
| M1: a refused keychain keeps tokens.json, so signed-out accounts come back | **Fixed**: `delete` and `put` keep the file in sync. The no-keychain policy question remains (BE-GAME-03) |
| M2: Java install deletes the runtime in place, with races | **Partly fixed**: unique names, a lock, and a rename-swap. Still present: reinstall over a runtime in use, the second waiter reinstalling (BE-GAME-08), and remove while in use (BE-GAME-09) |
| M3: a global loader mutex held across the Forge installer | **Fixed**: locks per key, a cached check before the lock, poison-safe |
| L1: `-Xmx` from the user is overridden | **Fixed** (`heap_flags`). The related `-Xms` case is BE-GAME-17 |
| L2: the Windows `split_args` doubles backslashes | **Fixed**: a Windows mode where backslashes are literal, with tests |
| L3: any successful write clears "unsaved" | **Fixed**: tracked per id |
| L4: `taskkill` flashes a console | **Fixed**: `CREATE_NO_WINDOW` |
| L5: the log4j parser buffers forever | **Fixed**: `MAX_PENDING`, a flush on a new event, a flush at end of stream |
| L6: `probe()` has no timeout | **Fixed**: 10 s with a tree kill |
| L7: Windows keychain interop with Python | **Still present** (documented, unverified): BE-GAME-14 |
| L8: `redact` misses the pre-1.6 positional token | **Fixed**: masked by shape. The value pass passes the wrong source (BE-GAME-13) |
| L9: the Horizon command is not redacted, and the stdin error is ignored | **Fixed** |
| L10: config backups collide, follow symlinks, and keep partial zips | **Fixed** |
