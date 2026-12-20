# Horizon + local server hosting review (BE-HORIZON)

Scope: crates/vx-horizon, crates/vx-server, crates/vx-ui-horizon, crates/vx-ui-servers, crates/vx-ui-servers-page (Rust side). I also traced callbacks into the Slint pages (pages/horizon*, pages/servers*, host/horizon.slint) and the shell's close path. This was a static code review only: I ran no cargo, and I did not run the app.

Summary: CRUCIAL 5 · BROKEN 6 · NEEDS FIXING 14 · GOOD 18

## Findings

### [CRUCIAL] The Horizon dedicated server cannot be set up from the launcher (BE-HZN-01)
- Where: `crates/vx-horizon/src/bridge.rs:495-532` (`horizon_server_setup`, `horizon_server_logs`, `horizon_server_command`). The only UI callers are in `crates/vx-ui-horizon/src/controller.rs:79-85`, and those cover start and stop only. `pages/horizon/server.slint` has no setup, console or log controls.
- What happens / repro: on a fresh home with a prepared build, the Horizon page's server card says "Not set up yet" (`view_model.rs:69-70`). `can_start` is false and nothing on the page can change that. The bridge methods for setup (EULA, world, port, offline), logs and console commands exist, but nothing calls them. `grep horizon_server_ crates --include=*.rs --include=*.slint` outside vx-horizon finds only status, start and stop.
- Expected: either a setup dialog (EULA checkbox with link, world name, port, offline toggle with warning) plus a console/log view, or remove the server card.
- Suggested fix: add a setup sheet to `pages/horizon/server.slint`. Add callbacks to `HorizonState` (`host/horizon.slint`), plus `Controller::server_setup/logs/command` and wiring in `vx-ui-horizon/src/page.rs`. This is CRUCIAL because the EULA consent wording, the offline-mode warning and whether this feature ships at all are owner calls.
- Evidence: `controller.rs:79-85` (only start/stop); `host/horizon.slint:38-45` (callbacks list has no setup).

### [CRUCIAL] A new Horizon build silently moves every unpinned Nightly instance and the server onto it, with no world backup (BE-HZN-02)
- Where: `crates/vx-horizon/src/channels.rs:355-377` (`update`). It calls `self.horizon.setup(task)`, which installs the newest build globally, but `guard_change` backs up only `instance_id`. Also the Horizon page's "Install tools" / "Install build" (`vx-ui-horizon/src/page.rs:223-249` → `horizon_install` → `Horizon::setup`), which backs up nothing. `move_base` has the same side effect on Nightly instances.
- What happens / repro: you have two Nightly instances A and B (horizon_build "" = follow the newest) and a configured dedicated server. You update A, or press Install on the Horizon page. A new build is installed, and `Horizon::build("")` now returns it for B and for the server (`server.rs:105-114`). B's next launch opens its worlds in a newer engine, and there is no backup of B. The world upgrade cannot be undone.
- Expected: every instance whose effective build changes gets the same pre-change world backup, or unpinned instances are pinned to their current build until the user updates them.
- Suggested fix: in `Horizon::install` (or after it, in `channels.update` and the `horizon_install` bridge), compute `build_uses()` before and after. Then call `before_build_change` for each instance whose effective build changed. Alternatively, pin the others (`horizon_build = <old id>`). Which of the two is a product decision, hence CRUCIAL.
- Evidence: `channels.rs:362-364` `let build = self.horizon.setup(task)?; self.guard_change(instance_id, …)`. No loop over the other instances.

### [CRUCIAL] The dedicated server runs the newest build's binary against the resources of the build it was set up with (earlier M1, still present) (BE-HZN-03)
- Where: `crates/vx-horizon/src/server.rs:105-114` (`program()` always uses `build("")`) and `server.rs:264-270` (`engine.resources` is written once at setup). Also `bridge.rs:157-165`, where the server is treated as using "newest" and `pinned: false`.
- What happens / repro: you set up the server on build N, then a newer build N+1 is installed. Start now runs N+1's `horizon-server` with `engine.resources=prepared/N`. Or you remove build N+1 while the server is stopped: this is allowed, because the server is not pinned. The server then runs N's binary, and if N was removed earlier, its resources path points at a deleted folder. Start also never checks that the build is prepared.
- Expected: the server is pinned to a recorded build. Moving it to another build is an explicit step that rewrites `engine.resources` and backs up the world first.
- Suggested fix: store `build` in `vortexmc-server.json` (the `RECORD` already exists, `server.rs:271`) and use it in `program()`. Report `pinned: true` for the server in `build_uses`. Add a "move server to build X" path. This is an architecture/product decision.
- Evidence: `server.rs:106` `let build = self.horizon.build("")?;`

### [CRUCIAL] New hosted servers default to offline mode (online-mode=false) (BE-SRV-01)
- Where: `crates/vx-ui-servers/src/form.rs` `CreateForm::default()` sets `offline: true`. `crates/vx-server/src/create.rs:276-281` then writes `online-mode=false`.
- What happens / repro: Servers → New server → leave the defaults → Create. The server accepts any username without Mojang authentication. Anyone who can reach the port can join as the host or as an op name. There is no warning in the create dialog.
- Expected: online mode on by default, or a visible warning when it is off.
- Suggested fix: default `offline: false` in `form.rs`, or keep it and add a warning line in `pages/servers/create.slint` and settings.slint. This is a security/product decision.
- Evidence: `form.rs` `offline: true,` in `impl Default for CreateForm`.

### [CRUCIAL] Deleting a hosted server is permanent: worlds are removed with no Trash or backup (BE-SRV-02)
- Where: `crates/vx-server/src/store.rs:147-159` (`remove_dir_all`). Called from `vx-ui-servers-page/src/page/detail.rs:247-279`.
- What happens: Delete → confirm → the folder, worlds and add-ons are gone at once. Other parts of the launcher route deletes through `vx_content::trash::Trash`. The dialog does say "This cannot be undone." (`pages/servers/detail.slint:150`).
- Expected: owner decision on whether server deletes should go through Trash like instances, or take a final world backup.
- Suggested fix: move the folder into Trash (`vx_content::trash`) instead of `remove_dir_all`, and keep the dialog.
- Evidence: `store.rs:153` `std::fs::remove_dir_all(&dir)`.

### [BROKEN] "Check for new build" throws away its result, so an update is never offered (BE-HZN-04)
- Where: `crates/vx-ui-horizon/src/page.rs:216-221`, and `view_model.rs:229-241`.
- What happens / repro: with one build installed, the header button reads "Check for new build". Clicking it calls `horizon_check_update` (`bridge.rs:439-447`, which returns `{id,title,installed}`). The callback ignores the reply (`move |_|`) and reloads. `update_available` is true only when there are no builds at all. The button therefore never turns into "Install update", and network errors from the check are swallowed too.
- Expected: when `installed == false`, set `update_available = true` with a label such as "Install <title>". On error, show the message.
- Suggested fix: in `page.rs` `on_check_update`, read `result`. On `Ok(v)` with `v["installed"] == false`, set `update_label`/`update_available`; on `Err`, call `set_error_text`. Keep that state through `apply()`: store the latest check in a thread_local, because `apply` overwrites it.
- Evidence: `page.rs:218` `cc.check_update(move |_| { … reload(&ui, &ctl) });`

### [BROKEN] The "Create player" setup step installs Horizon instead of opening Accounts, and "Play" does nothing (BE-HZN-05)
- Where: `crates/vx-ui-horizon/src/page.rs:233-250`, and `pages/horizon/setup.slint:115-122`.
- What happens / repro: with no account, step 1 "Create player" is current. Clicking it starts `horizon_install`, which needs `require_owner`, so it fails or installs tools without creating a player. Step 4 "Play" returns early and does nothing.
- Expected: step 0 opens the Accounts page. Step 3 launches or opens the first Horizon instance.
- Suggested fix: step 0 → `ui.global::<Nav>().invoke_go("accounts")`. Step 3 → `invoke_open_instance(first_id, "overview")`, or the launch call.
- Evidence: `page.rs:245` `if step < 2 { cc.install(done); }`

### [BROKEN] Task watchers subscribe after the task has started, so a fast finish or error is lost (BE-UI-06)
- Where: `vx-ui-horizon/src/page.rs:110-165` (`follow`, `follow_server`), `vx-ui-servers-page/src/page.rs:97-112` (`follow_task`), and its callers in create.rs, detail.rs and addons.rs.
- What happens / repro: `tasks.start` spawns the task thread, and only then is the reply delivered to a worker, then to the UI loop, then subscribed. Events are not replayed (`Bridge::on` is a plain bus subscribe). A task that fails within those milliseconds, such as `horizon_install` offline (latest() fails fast) or "Stopping server" when nothing runs, emits its final event before the subscription exists. Effects: the Horizon page stays on "Working…" with buttons disabled; the Create dialog stays on "Creating…"; a start error notice never shows.
- Expected: the UI always reaches the task's final state.
- Suggested fix: after subscribing, call `list_tasks` once (already a bridge method; it is used in `vx-ui-instance_more/src/lib.rs:532`) and, if the task is already finished, run the end handler. Alternatively, subscribe before calling the start method and filter by the returned id.
- Evidence: `vx-core/src/tasks.rs:167` `to_value` is a snapshot taken at start; the bus has no replay.

### [BROKEN] The builds list's "In use" badge and instance "Ready" ignore Nightly instances that follow the newest build, Native bases and the server (BE-HZN-07)
- Where: `crates/vx-ui-horizon/src/view_model.rs:148-157, 175`.
- What happens / repro: the seeded Northstar has `horizon_build: ""` (Nightly, following the newest). Its row shows "Not prepared" even when the newest build is prepared, unless the record's `state == "ready"`. The newest build is never marked in use, so its Remove chip shows. The backend only blocks a running user or a Native pin (`runtime.rs:937-953`). Removing the newest build therefore quietly drops Northstar back to an older build: worlds are backed up, but the game is downgraded.
- Expected: "in use" and "ready" use the effective build: empty means newest, Native means its base, and the server counts too.
- Suggested fix: return `used_by` per build from `horizon_status`, reusing `HorizonServices::build_uses` (`bridge.rs:118`), and read it in `from_bridge_data`. Show "Used by Northstar" and ask for confirmation before falling back.
- Evidence: `view_model.rs:156` `.filter_map(|row| row["horizon_build"].as_str()…)` treats "" as no build.

### [BROKEN] An add-on shown as "missing" can never be removed (BE-SRV-03)
- Where: `crates/vx-server/src/addons/mod.rs:168-180`.
- What happens / repro: you delete a tracked jar by hand. The list shows the row with `missing: true` (`files.rs:168`). Pressing Remove returns "No add-on file has that name" before the record is dropped, so the row stays for good.
- Expected: Remove drops the record even when the file is gone.
- Suggested fix: when neither file exists but a record with that name does, skip `remove_both` and just save the filtered records.
- Evidence: `mod.rs:173-175`.

### [BROKEN] The New server dialog silently does nothing when the server types failed to load (BE-SRV-04)
- Where: `vx-ui-servers-page/src/page.rs:318-329` (`load_kinds`, run once at attach, errors dropped), `create.rs:313-329` (`show_errors` has no "kind" field), and `vx-ui-servers/src/form.rs` (`errors.push(fail("kind", …))`).
- What happens / repro: if `server_kinds` fails at startup, the type dropdown is empty and `kind_at()` returns "". Create then fails validation with a "kind" error that no field displays, so the button appears dead. Nothing retries the load.
- Suggested fix: in `create::open`, call `load_kinds` again when `p.kinds` is empty. Map the "kind" error to `create_error` (the dialog-level message).

### [NEEDS FIXING] Starting a server whose Java is still being installed shows "Stopped" with Start enabled (BE-SRV-05)
- Where: `vx-ui-servers-page/src/page/detail.rs:75-119`, `page.rs:270-284`, and `vx-server/src/bridge.rs:120-140`.
- What happens: Start sets the row to Starting, then immediately calls `refresh_status`. The session does not exist yet (the task is still in `java.ensure`, which can take minutes on a first run), so the row flips back to Stopped. `poll_status` only polls live rows. A second click starts a second task that later fails with "already running".
- Suggested fix: keep a `pending_start` set in `Page` while the start task runs. Show Starting and disable Start until the task ends, then refresh.

### [NEEDS FIXING] Any player can spoof the player list through chat (BE-SRV-06)
- Where: `crates/vx-server/src/lifecycle/logs.rs:434-437`.
- What happens: the regexes `\]: (\S+) joined the game\s*$` are not anchored at the start of the line. If a player types `]: Steve joined the game` in chat, the log line is `[..INFO]: <Bob> ]: Steve joined the game`, and "Steve" is added. "Bob left the game" hides Bob.
- Suggested fix: anchor the pattern to the log prefix, for example `^\[[^\]]+\] \[[^\]]+/INFO\]: ([A-Za-z0-9_]{1,16}) (joined|left) the game\s*$`, and reject lines containing `<`.

### [NEEDS FIXING] The Horizon page's 2 s server tick piles up heavy refreshes and misses crashes (BE-HZN-08)
- Where: `crates/vx-ui-horizon/src/page.rs:191-208` and `controller.rs:8-20`.
- What happens: while the server is starting or stopping, each tick spawns a new thread running all of `horizon_status`, `horizon_setup_status`, `list_instances`, `get_storage_usage` (a disk walk) and `horizon_server_status` (a subprocess with a timeout of up to 30 s). Nothing guards against a refresh already in flight, so slow calls pile up threads. Polling stops once the state is Running, so a crash is shown only after a manual reload.
- Suggested fix: add an `AtomicBool` in-flight flag. Make the tick call only `horizon_server_status` and update the server fields. Poll slowly (for example every 10 s) while Running.

### [NEEDS FIXING] Horizon page task subscriptions are never dropped (BE-HZN-09)
- Where: `vx-ui-horizon/src/page.rs:12, 135, 164`.
- What happens: every install, prepare, start or stop pushes a `Subscription` into `TASKS`, and nothing ever removes it. The comment says "until the task reports its end". Memory grows, and every bus `task` event runs every old closure.
- Suggested fix: key subscriptions by task id and remove the entry in the end-state branch, like `vx-ui-servers-page/src/page.rs:108`.

### [NEEDS FIXING] Closing the window runs `horizon-server status` on the UI thread (up to 30 s) (BE-SHELL-10)
- Where: `crates/vx-shell/src/native.rs:217-229` → `app.rs:427-435` → `vx-horizon/src/server.rs:184-235` (`run(&["status","--json"], QUICK)`).
- What happens: with a Horizon build installed and the server configured, every window close spawns the helper synchronously, so the window freezes until it answers or times out.
- Suggested fix: keep the last `running` flag in `HorizonServer` (it already has `state`), read that in `running_servers()`, and never spawn the helper from the close path.

### [NEEDS FIXING] Horizon console commands are split into words with no `--` (earlier L1, still present) (BE-HZN-11)
- Where: `crates/vx-horizon/src/server.rs:292-305`.
- What happens: `split_whitespace()` collapses spacing in `say` and `tellraw` JSON, and words such as `-5` or `--help` reach the `horizon-server` option parser.
- Suggested fix: `args = ["cmd", "--", text.trim()]`, as one argument.

### [NEEDS FIXING] Horizon server setup re-runs `init --yes` on an already configured server and never checks the port (earlier M3/L2 residue) (BE-HZN-12)
- Where: `crates/vx-horizon/src/server.rs:237-275`.
- What happens: the operation lock and the "Stop the server first" check are now there (good). But setting up again still passes `init --eula --yes --world … --port …`, which may overwrite `server.toml` or create a new world. The port is not checked for being free; vx-server does this with `port_free`.
- Suggested fix: when `configured()`, use `config set` for the port and offline setting. Call `vx_server::lifecycle::port_free(port)` (or a local copy) before `init`.

### [NEEDS FIXING] `horizon_native_toggle` skips the instance busy lock and the game-running check (BE-HZN-13)
- Where: `crates/vx-horizon/src/bridge.rs:725-738` (compare `horizon_native_remove` at `:739-745`, which uses `guard_op(&iid, true, …)`).
- What happens: a native mod can be turned on while the game runs or while a native build or modpack install task holds the instance.
- Suggested fix: wrap the call in `s.guard_op(&iid, on, || store.toggle(...))`; turning off may stay allowed.

### [NEEDS FIXING] Pack overrides size sum can overflow (earlier L4 pattern, in a second place) (BE-HZN-14)
- Where: `crates/vx-horizon/src/bundle.rs:770` `total += e.size;`. Line 200 was fixed with `saturating_add`.
- Suggested fix: `total = total.saturating_add(e.size)`, or check `e.size > MAX_FILE` first.

### [NEEDS FIXING] Add-on Remove is one click, permanent and unconfirmed, and a failed toggle leaves the switch wrong (BE-SRV-07)
- Where: `pages/servers/addons.slint:29-33`, and `vx-ui-servers-page/src/page/addons.rs:240-255`.
- What happens: Remove deletes the jar immediately. When a toggle fails (for example because the server is running), only a message is shown. The ToggleSwitch keeps its flipped state, because the list is not reloaded on error.
- Suggested fix: add an inline "Remove? Yes / Cancel" like the Horizon builds rows. In `change()`, call `load_installed` on `Err` too.

### [NEEDS FIXING] Stop errors say "The server did not start.", and there is no force stop (BE-SRV-08)
- Where: `vx-ui-servers-page/src/page/detail.rs:103`. `server_kill` (`vx-server/src/bridge.rs:158`) has no UI caller.
- Suggested fix: choose the fallback text by `start`. Optionally show "Force stop" while the state is Stopping (stop already kills after 30 s, so this is minor).

### [NEEDS FIXING] Horizon server routes are not gated on the owner account, unlike install, prepare and remove (BE-HZN-15)
- Where: `crates/vx-horizon/src/bridge.rs:495-532`.
- Suggested fix: add `s.sessions.require_owner()?` to setup, start, stop and command, for parity, or document why the server is open to anyone.

### [NEEDS FIXING] Two creates of the same name can race, and the failing one deletes the other's folder (BE-SRV-09)
- Where: `crates/vx-server/src/create.rs:284-316`, `store.rs:119-133`.
- What happens: `next_id` checks existence before the task starts, and the task then creates the folder. Two near-simultaneous creates both pass. If one fails, `remove_dir_all(&dir)` removes the folder both share. The UI's `create_busy` hides this in normal use, so the bug only shows through the bridge.
- Suggested fix: create the folder atomically in `prepare` (`create_dir`, not `create_dir_all`, and treat `AlreadyExists` as a refusal). Then the task owns it.

### [NEEDS FIXING] The Horizon server line still never shows the bind address, port or LAN address (BE-HZN-16)
- Where: `vx-ui-horizon/src/view_model.rs:63-88`.
- What happens: the panel shows only the state label and the offline flag. The record already holds the port and world (`server.rs:189`), but they are not shown. vx-server has `join_address` for hosted servers, and Horizon has nothing like it.
- Suggested fix: add port and world to `ServerPanel`, and reuse `vx_server::lifecycle::join_address(port)`.

## GOOD
- BE-HZN-G1 Build ids are path-safe: `plain_build_id` rejects `.` and `..` (`runtime.rs:25-30`); earlier H1 is fixed.
- BE-HZN-G2 `remove()` takes `exclusive()`, refuses unknown ids and deletes the record first (`runtime.rs:547-573`). The bridge requires the owner, refuses running or pinned users, and backs up worlds first (`bridge.rs:458-472`). Earlier H2 is mostly fixed; the residue is in BE-HZN-07 and BE-HZN-03.
- BE-HZN-G3 `run_capture` waits at most 2 s for the readers after exit and caps output at 4 MiB (`lib.rs:217-264`); earlier M2 is fixed.
- BE-HZN-G4 The registry fetch runs without holding the state lock (`registry.rs:278-345`); earlier M4 is fixed.
- BE-HZN-G5 The backup bearer token goes only to the configured backup host and is also used for the archive (`backup_auth.rs:15-39`, `runtime.rs:452-463`); earlier L3 is fixed.
- BE-HZN-G6 The UI refresh answers even when the thread spawn fails (`controller.rs:33-56`); earlier L5 is fixed.
- BE-HZN-G7 A build is listed only after its record is written last (`place_build`, `runtime.rs:981-987`); earlier L6 is fixed.
- BE-HZN-G8 Horizon server operations are serialized (`ops` try_lock, `BUSY`). The state machine handles starting, stopping and crashed, and maps a stop nobody asked for to "crashed" (`server.rs:56-72, 158-172`), with unit tests.
- BE-HZN-G9 The offline flag is recorded and shown as a warning (`server.rs:271-272`, `view_model.rs:83`).
- BE-HZN-G10 The builds row Remove uses an inline Yes/Cancel confirm (`pages/horizon/builds.slint:87-98`); errors go to the error text with Retry.
- BE-SRV-G1 Input validation: name, slug, id regexes, port, RAM and player ranges, and MOTD control characters (`validate.rs`). `props::merge` keeps comments and unknown keys (tests included).
- BE-SRV-G2 The EULA is never accepted for the user. Create requires the checkbox, and Start refuses without `eula=true` (`lifecycle/mod.rs:172-177`).
- BE-SRV-G3 Start checks the jar, the EULA and that the port is free before any Java is installed. `start_with` re-checks under the sessions lock, so double starts are refused (`lifecycle/mod.rs:160-205`).
- BE-SRV-G4 The process session uses one pipe and its own process group, and kill checks `try_wait` under the reap lock (no stale pid). Crash versus clean stop is classified correctly (`session.rs:122-151, 213-228`).
- BE-SRV-G5 The console is a ring of 2000 lines with sequence numbers. The UI cursor drops stale replies and detects a console restart (`console.rs`, `vx-ui-servers/src/poll.rs`).
- BE-SRV-G6 Settings and delete are refused while the server runs (`store.rs:150, 165`). Add-on install, remove and toggle are refused while it runs too (`addons/mod.rs:90-97`).
- BE-SRV-G7 Add-on file names are strictly checked (`files.rs:92-107`), and download hosts are restricted to Modrinth (`addons/bridge.rs:19`).
- BE-SRV-G8 Hosted servers get "stop" with a 30 s grace, then a kill, on app exit. The close prompt offers to stop both kinds of server, off the UI thread (`vx-shell/src/app.rs:446`, `native.rs:233-249`). The join address Copy works through the TextInput's own copy (`pages/servers/join.slint:31-38`).

## Earlier review status (/mnt/project-files/reviews/05-horizon.md)
| Earlier | Status now |
|---|---|
| H1 `..` build id deletes Horizon folder | **Fixed**: `plain_build_id` in `build_dir`/`prepared_dir`; `remove` also requires a listed build. |
| H2 remove deletes builds in use | **Mostly fixed**: require_owner, `removal_blockers` (running, Native pin), `exclusive()`, record deleted first, worlds backed up. **Still present:** Nightly instances that follow the newest build and the server are not blockers, so removing the newest build silently downgrades them (BE-HZN-07, BE-HZN-03). `build_uses` is computed before `exclusive()` is taken (small TOCTOU against a launch). |
| M1 server binary/resources drift | **Still present** (BE-HZN-03). |
| M2 `run_capture` hangs on daemon pipes | **Fixed** (2 s reader grace, 4 MiB cap). |
| M3 server ops not serialized; setup `init --yes` while running | **Mostly fixed**: `ops` lock, and setup refuses while running. **Still present:** `init --yes` on a configured server (BE-HZN-12). |
| M4 registry lock held across fetch | **Fixed**. |
| L1 console words / no `--` | **Still present** (BE-HZN-11). |
| L2 offline warning / port check | **Partly fixed**: offline is recorded and shown on the page. No port probe, no bind-address info, and no setup UI at all (BE-HZN-12, BE-HZN-16, BE-HZN-01). |
| L3 backup token scope | **Fixed** (host-scoped, and used for the archive download). |
| L4 zip size overflow | **Fixed** at `bundle.rs:200`; the same pattern remains at `bundle.rs:770` (BE-HZN-14). |
| L5 UI refresh never completes on spawn failure | **Fixed**. |
| L6 build record written before move | **Fixed** (`place_build`). |
