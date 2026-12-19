# BE-CORE review: vx-core, vx-net, vx-home, vx-ledger, vx-discord, proxy/, install.sh, install.ps1

This was a static review of the current tree (`/home/user/VortexMC`, the tip of PR 39). No cargo runs, no app runs.

Summary: CRUCIAL 2 · BROKEN 3 · NEEDS FIXING 17 · GOOD 26

## Findings

### [CRUCIAL] The NBT writer uses standard UTF-8, but Minecraft reads Modified UTF-8. One emoji in a server name makes Minecraft drop the whole server list  (BE-CORE-01)
- **Where:** `crates/vx-core/src/nbt.rs:199-206` (`fn text`, the writer: `s.as_bytes()`) and `:96-99` (reader: `String::from_utf8_lossy`). The only writer is `crates/vx-content/src/servers.rs:54-72` (`write_list`), which runs for add, edit, remove and reorder server. `clean_name` (`servers.rs:75`) lets emoji through.
- **Repro:**
  1. In the launcher's Servers page, add a server named `Friends 🎮`.
  2. The 4-byte UTF-8 sequence `F0 9F 8E AE` goes into `servers.dat`.
  3. Java's `DataInputStream.readUTF` (which `NbtIo` uses) throws `UTFDataFormatException` on any lead byte `0xF0-0xFF`. `ServerList.load()` catches it, logs "Couldn't load server list" and starts from an empty list.
  4. The next time the player changes anything in the multiplayer screen, Minecraft overwrites `servers.dat` with that empty list. Every saved server is gone; only `servers.dat_old` is left.
  - The other direction: Minecraft writes emoji as CESU surrogate pairs (`ED A0 BD ED B8 80`). `from_utf8_lossy` turns those into U+FFFD, so every launcher save of the list permanently mangles the names Minecraft wrote. The same happens to an embedded U+0000 (`C0 80`).
- **Expected:** Strings round-trip byte for byte with what Minecraft writes and reads.
- **Suggested fix:**
  - In `nbt.rs`, implement Java Modified UTF-8. Encode U+0000 as `C0 80`, and encode characters above U+FFFF as two 3-byte surrogates. Decode the same way, accepting the CESU forms.
  - Add a round-trip test with an emoji and a NUL.
  - As a stop-gap, refuse or strip characters above U+FFFF in `servers::clean_name`.
  - This is graded CRUCIAL because it is a data-loss risk for the player's server list. The code fix itself is contained.
- **Evidence:** `out.extend_from_slice(&(s.len() as u16).to_be_bytes()); out.extend_from_slice(s.as_bytes());`

### [CRUCIAL] Changing the data folder points the next start at an empty folder; nothing but config.json is carried over  (BE-CORE-02)
- **Where:** `crates/vx-home/src/data_folder.rs:62-79` (`apply`), `crates/vx-core/src/paths.rs:204-216` (`carry_config`).
- **What happens:**
  - `apply` writes `location.json` and copies only `config.json`.
  - After a restart, instances, worlds, accounts, runtimes, backups and the download queue all look gone. They are still in the old folder, so nothing is deleted, but the launcher looks wiped.
  - There is no restart button either: the native UI never calls `restart_app`.
- **Expected:** The owner should decide whether this is "use another folder" or "move my data". Players will read "Data folder" as "move".
- **Suggested fix (owner decision):**
  - Either add a "Move my data" task that copies the folder, verifies it, then switches the pointer,
  - or say clearly in the Storage dialog that existing data stays behind, and offer to open the old folder.

### [BROKEN] Every real .tar.gz is refused, so automatic Java install on Linux and macOS and the Horizon toolchain unpack both fail  (BE-CORE-03)
- **Where:** `crates/vx-core/src/tar_links.rs:52-66` (`plain` and `locate`), called from `crates/vx-core/src/security.rs:647-652`.
- **What happens:**
  - GNU tar (Adoptium, rust-lang dist, `git archive`, Python tarfile) stores directory entries with a trailing slash, for example `jdk-21.0.5+11-jre/`. I checked this with a GNU tar archive: the header names are `jdk/` and `jdk/bin/`.
  - The tar crate keeps the slash in `entry.path()`.
  - `locate("jdk/")` splits that into `["jdk", ""]`. The last name is `""`, so it returns `None`, `plain()` returns false, and `safe_extract` fails on the first directory with "The archive replaces a link with a file: jdk/". An entry `./` fails the same way.
  - This is a regression from the L3 fix. The tests build directories with `tar::Builder` under names without a slash (`tests/tar_links.rs:20-24`), so they never hit this.
- **Affected callers:** `crates/vx-game/src/launch/java.rs:481` (Temurin `.tar.gz` on Linux and macOS), `crates/vx-horizon/src/{runtime.rs:481,toolchain.rs:351,376,pipeline.rs:288}`.
- **Expected:** Normal JDK and toolchain tarballs unpack.
- **Suggested fix:**
  - In `LinkMap::locate`, trim trailing `/` first, and treat an empty or `.` member (the archive root) as fine.
  - Add a test that uses a real `tar czf` layout with directory entries (`dir/`, `dir/bin/`, `./`).
- **Evidence:** `let (name, dirs) = parts.split_last()?; if matches!(*name, "" | "." | "..") { return None; }`

### [BROKEN] Applying a preset fails when its wallpaper no longer exists (any imported preset that used a user wallpaper, or one saved before that wallpaper was removed)  (BE-CORE-04)
- **Where:** `crates/vx-home/src/appearance.rs:513-526` (`apply_preset`), which calls `validate_config_patch` (`:384-388`).
- **Repro:**
  1. Save a preset while a user wallpaper (`user-xxxx`) is selected.
  2. Remove that wallpaper, or import the preset on another machine.
  3. Apply the preset. It fails with "Selected wallpaper was not found." and none of its colours or blur are applied.
  - `import_preset` (`:571`) only runs the schema merge, so it accepts such files without complaint.
- **Expected:** The preset applies and falls back to the current wallpaper (or `lakeside`) when its wallpaper is missing.
- **Suggested fix:** In `apply_preset`, drop `appearance.wallpaper` from the patch when `file_for(id)` is None (or replace it with the current one). Optionally strip `user-*` ids in `import_preset`.

### [BROKEN] Phone JPEGs with large metadata are rejected as "not a complete PNG or JPEG"  (BE-CORE-05)
- **Where:** `crates/vx-core/src/imagecheck.rs:12,31-56,79-83` (only the first `HEAD` = 64 KiB is scanned for SOF). Used by `crates/vx-home/src/appearance.rs:222-224` (`add_wallpaper`).
- **What happens:**
  - Many camera and phone JPEGs carry APP1 (EXIF with an embedded thumbnail), APP2 (ICC or MPF) and XMP segments that together go past 64 KiB.
  - `jpeg_size` runs off the end of the buffer, so `parse_head` returns None and the user gets "Choose a complete PNG or JPEG image." for a perfectly good photo.
- **Expected:** Valid JPEGs are accepted.
- **Suggested fix:** In `image_facts`, when the JPEG walk reaches the end of the buffer mid-segment, keep seeking from the file segment by segment (each length is known) up to a cap such as 4 MiB, instead of giving up at 64 KiB.

### [NEEDS FIXING] One undecodable wallpaper still breaks `current_wallpaper` (the rest of earlier L2)  (BE-CORE-06)
- **Where:** `crates/vx-home/src/appearance.rs:425` (`self.cached_accent(&path, &file_key)?`) and `:257` (`add_wallpaper`: the users list is written before the accent `?`).
- **What happens:**
  - The list was fixed (`accent_or_default`), but `current_wallpaper` still returns Err when the selected file cannot be decoded, even when `wallpaper_match_accent` is false. The shell's background then has nothing.
  - In `add_wallpaper`, an accent failure reports an error although the wallpaper was already added.
- **Suggested fix:** Use `accent_or_default` in both places, and compute the accent only when `wallpaper_match_accent` is true.

### [NEEDS FIXING] Built-in wallpapers are never refreshed after an upgrade  (BE-CORE-07)
- **Where:** `crates/vx-home/src/appearance.rs:109-118` (`ensure_builtins` writes only when the file is missing).
- **What happens:** If a release ships new art for `lakeside.webp` (or a fixed file), existing installs keep the old bytes forever, along with the old blur caches (`blur-<id>-<level>.jpg`).
- **Suggested fix:** Compare length or a hash with the bundled bytes (or keep a version stamp), rewrite when they differ, and delete that id's `blur-*` files.

### [NEEDS FIXING] First start decodes every wallpaper on the main thread before the window opens  (BE-CORE-08)
- **Where:** `crates/vx-shell/src/native.rs:114-129,283` (`configured_wallpaper` builds a second `Appearance` and calls `list_wallpapers`, which computes accents by decoding six built-in WebPs up to 2560 px, plus every user wallpaper).
- **What happens:** On first run, or after `accent-cache.json` is lost, the window appears late. The two `Appearance` instances also each keep their own accent cache and both write `accent-cache.json`.
- **Suggested fix:** Add a cheap `Appearance::path_for(id)` (it is `file_for`) that does not decode anything, and use it there.

### [NEEDS FIXING] `start_new_copy` relaunches the binary inside the AppImage mount, not `$APPIMAGE`  (BE-CORE-09)
- **Where:** `crates/vx-core/src/proc.rs:128-145`.
- **What happens:**
  - `current_exe()` under an AppImage is `/tmp/.mount_XXX/usr/bin/...`. That mount goes away once this process exits, so the new copy can crash with SIGBUS or fail to start.
  - After an in-place AppImage update, it would start the old version.
  - This is latent today: `restart_app` is registered but no native UI calls it.
- **Suggested fix:** When `APPIMAGE` is set, run that file (with its arguments) instead of `current_exe()`.

### [NEEDS FIXING] install.ps1 silently skips the checksum when GitHub gives no digest (the rest of earlier L8)  (BE-CORE-10)
- **Where:** `install.ps1:31-34`.
- **What happens:** `install.sh` now fails closed when the digest is missing (`install.sh:69`). The PowerShell script just runs the unverified installer.
- **Suggested fix:** Throw when `$asset.digest` is not `sha256:*`, as install.sh does.

### [NEEDS FIXING] A config.json that is valid but briefly unreadable is treated as damaged and reset  (BE-CORE-11)
- **Where:** `crates/vx-core/src/config/mod.rs:312-326` (`load`).
- **What happens:** An I/O error from `read_to_string` takes the same path as a JSON error. A Windows sharing violation (AV or backup tool) or EACCES gets the file renamed to `config.json.bad-<t>`, with a fall back to `.bak` or the defaults. The user sees "settings reset".
- **Suggested fix:** Quarantine only on parse or shape errors. On an I/O error, retry a few times (100 ms apart), then load the defaults without renaming the file and without saving over it.

### [NEEDS FIXING] Logging can poison its own lock and stop all later logging; timestamps are UTC on Linux and macOS  (BE-CORE-12)
- **Where:** `crates/vx-core/src/logging.rs:143-166` (`eprintln!` while holding the `SINKS` mutex) and `:113-114` (`time::OffsetDateTime::now_local()`).
- **What happens:**
  - `eprintln!` panics when stderr is a broken pipe (for example `vortexmc | head`, or a terminal that was closed). That poisons `SINKS`, and every later `tracing` call then panics at `lock().unwrap()`.
  - The `time` crate refuses `now_local()` in a multi-threaded process on Unix, so every log line silently carries UTC time with no marker.
- **Suggested fix:**
  - Use `let _ = writeln!(std::io::stderr(), ...)`, and `lock().unwrap_or_else(|e| e.into_inner())`.
  - Compute the local offset once at startup, before threads are spawned, or write `Z` / UTC explicitly.

### [NEEDS FIXING] Downloads still poll every stream, hash and sqlite write on the calling thread (earlier L1 still present)  (BE-CORE-13)
- **Where:** `crates/vx-net/src/downloader.rs:686-737` (`buffer_unordered`, not spawned), `:853-863` (sync `hash_file`), `:957-962` (`q.progress` per file per second), and `crates/vx-net/src/queue.rs:110-155` (a new connection and transaction per call).
- **Impact:** Throughput is capped at fast speeds. A locked queue DB (5 s `busy_timeout`) stalls every stream.
- **Suggested fix:** As in the earlier review: spawn each fetch, hash on `spawn_blocking`, and use one queue writer that batches progress.

### [NEEDS FIXING] A permanent error on the last mirror ends the file even when the primary only failed transiently  (BE-CORE-14)
- **Where:** `crates/vx-net/src/downloader.rs:794-817`.
- **What happens:**
  1. The primary returns 5xx, so `next_url` moves to mirror 1.
  2. Mirror 1 returns 404 (`Fail::Vx`).
  3. Because `idx + 1 == urls.len()`, the file fails at once, with retries left and a primary that might recover.
- **Suggested fix:** On `Fail::Vx`, mark that URL dead and continue with the remaining live URLs (wrapping). Fail only when every URL is dead or the retries are used up.

### [NEEDS FIXING] WebApi does not wait out a long rate-limit pause, so the request it sends anyway gets a 429  (BE-CORE-15)
- **Where:** `crates/vx-net/src/webapi.rs:161-168` (`wait_turn`).
- **What happens:** When `pause_until` is more than 5 s away, nothing waits and the request is sent immediately. It then fails with "rate limiting requests" instead of serving the stale cache or failing fast.
- **Suggested fix:** If the pause is longer than `MAX_WAIT`, return a `rate_limited` error before sending. In `get`, serve the stale cache for that case too (today only `is_network()` errors fall back).

### [NEEDS FIXING] Icon cache: stale copies with other extensions are kept, and a non-200 answer discards the old copy (the rest of earlier L7)  (BE-CORE-16)
- **Where:** `crates/vx-net/src/icon_cache.rs:83-89,107-112,140-157`.
- **What happens:**
  - The torn-write race is fixed (`write_bytes`).
  - But `cached()` returns the first extension found, in `TYPES` order. A newer `.webp` copy is therefore shadowed by an older `.png` of the same URL.
  - `fetch` returns `Ok(None)` on a 404 or 5xx, so the "old copy beats none" fallback is skipped.
- **Suggested fix:** In `store`, delete the stem's other extensions. Treat a non-200 status like a network error (keep and serve the old copy).

### [NEEDS FIXING] After one queue database error, no later queue error is ever logged  (BE-CORE-17)
- **Where:** `crates/vx-net/src/queue.rs:108-160` (`*ok = false` is set and never reset).
- **Suggested fix:** Reset `*ok = true` after a successful `attempt()`, so a later outage is logged again.

### [NEEDS FIXING] Release-notes tokenizer indexes the original HTML with offsets from a lowercased copy  (BE-CORE-18)
- **Where:** `crates/vx-home/src/release_notes.rs:131-134` (`let lower = html[i..].to_lowercase(); ... lower.find(...) + i`).
- **What happens:** `to_lowercase` can change byte lengths (for example `İ` becomes `i̇`). A `<script>` or `<style>` body in the release feed with such characters produces a non-char-boundary index, and the next `&html[i..]` panics. The shell catches it, so the card falls back to the bundled text, but the bug is real.
- **Suggested fix:** Use an ASCII-only, case-insensitive search (`to_ascii_lowercase` keeps byte offsets).

### [NEEDS FIXING] Zips with backslash directory entries (`config\`) are refused as unsafe  (BE-CORE-19)
- **Where:** `crates/vx-core/src/security.rs:409-413`.
- **What happens:** Only names ending in `/` are treated as directories. `safe_relative("config\\")` normalises to `config/`, which has an empty last part, so it is refused as "unsafe path" and the whole modpack or import is refused. Some older Windows tools write zips this way.
- **Suggested fix:** Treat names ending in `/` or `\` as directories.

### [NEEDS FIXING] Updater: small robustness gaps  (BE-CORE-20)
- **Where:** `crates/vx-home/src/updater.rs:166-178` (`remember` uses a fixed `state.tmp` name, not `fsutil::write_bytes`), `:184-230` (two concurrent `check()` calls both hit the network), `:254-259` (`busy()`, the game-running check, runs only once, before a download that can take minutes).
- **Suggested fix:**
  - Use `fsutil::write_json` for the state file.
  - Hold a `Mutex` around `check`.
  - Check `busy()` again just before `apply::apply`.

### [NEEDS FIXING] CurseForge proxy rate limit counts cached hits, and the launcher shows the 429 as an error  (BE-CORE-21)
- **Where:** `proxy/worker.js:34-41` (limit before the cache lookup; 60 per minute per IP; `retry-after: 60`), `crates/vx-net/src/webapi.rs:222-228` (it retries only when Retry-After is 5 s or less).
- **Impact:** Players behind one shared IP (school, CGNAT) share 60 requests a minute, cached answers included. Fast paging in Discover hits "CurseForge is rate limiting requests".
- **Suggested fix:** Check the cache first and rate-limit only upstream calls, or raise the limit for GETs. Whether to raise it is an owner/ops call.

### [NEEDS FIXING] vx-ledger: a row with an unknown or misspelled phase silently drops out of the `--upto` gate (dev tooling only)  (BE-CORE-22)
- **Where:** `crates/vx-ledger/src/lib.rs:38-43,92-94`.
- **Suggested fix:** Report an unknown phase as a gate problem in `check`.

### [NEEDS FIXING] Appearance edge cases  (BE-CORE-23)
- **Where:** `crates/vx-home/src/appearance.rs:440-445` (a failed blur is retried by spawning a new thread on every `current_wallpaper` call), `:534-539` (deleting the active preset leaves `theme`/`theme_name` pointing at it), `:770-777` (16384² images pass `add_wallpaper`'s check but exceed `max_alloc` 512 MiB, giving the raw "limits exceeded" message).
- **Suggested fix:**
  - Remember failed blur keys for the session.
  - Reset the theme to `custom` when the active preset is deleted.
  - Line up the dimension cap with `max_alloc` (for example 8192) and give a friendly message.

## GOOD
- Zip safety (`check_zip` and `extract_member`): the real bytes are capped at the declared size, at the per-member limit and at an archive-wide budget. There is a raw central-directory walk (duplicates, case collisions, links, encryption) and a ratio check on every member. Earlier M1 is fixed.
- `safe_relative`, `safe_join`, `fsutil::inside`: traversal, drive letters, reserved names, trailing dots, NUL, length.
- Tar link-escape logic (`LinkMap`): chained links and later links that change an earlier `..` are both caught (apart from BE-CORE-03).
- `parse_retry_after` and `reset_delay` clamp and filter non-finite values (earlier M2 fixed). The 429 sleep in WebApi is safe against NaN, inf and negative values.
- Config: schema sanitising, newer-version keys kept through `overlay` (earlier L9 fixed), `.bak` restore, atomic `write_json` with file fsync and directory fsync.
- Atomic writes (`commit`): `create_new` temp files with the mode set at creation, a Windows AV rename retry, and a directory sync.
- Paths and the data-folder pointer: absolute-only, length-capped, refuses nested or parent folders, write probe, Flatpak portal paths refused.
- Updater signature chain: size cap, Ed25519 checked before parsing, strict asset validation, no downgrades. Pre-release ordering follows semver (earlier L5 fixed). Failed checks retry after 15 min (earlier L4 fixed).
- Update fetch: host allowlist on every hop, size limits, the partial file removed on error. The AppImage swap does fsync, rename and a directory fsync (earlier L10 fixed).
- Redaction: patterns, registered secrets, the login-name regex cached (earlier L11 fixed).
- Host allowlist plus manual redirects with `trusted_url` on every hop, http upgraded to https, the bearer token sent only to GitHub hosts, strict auth host checks.
- Download queue: rows re-validated (host, path, digest), upper-case digests normalised in both `tracked()` and `validate` (earlier L6 fixed), corruption is set aside, mirrors stored and filtered.
- Downloader: disk-space preflight, mirrors, per-file failure reporting (`BatchReport`, `failed` details), an urgent lane with per-file claims (the earlier play-while-downloading overlap is fixed), pause vs. cancel cleanup, `If-Range` resume, 416 handling, hash and size verification.
- DownloadCenter: resume, retry failed, pause, dismiss, the auto-resume timer with a stop flag, the view's failed list.
- ApiCache: corruption recovery, ETag revalidation, stale-while-offline.
- Prefetcher: input cleaning, 2 workers, a budget of 40 per minute, back-off and lite/off honoured, cancel flags.
- TaskManager: the admission lock makes the busy check and insert atomic, panics are caught and turned into errors, progress emits are throttled, finished tasks are pruned, shutdown pauses downloads.
- EventBus: handlers run outside the lock and are panic-isolated.
- AuditLog: field cleaning, trimming, tail and clear.
- NBT reader: bounds, depth and length checks before any allocation (encoding issue aside, BE-CORE-01).
- Secrets and child environment: `VORTEX_*` keys stripped from children, redirect URI and scope checks, AppImage `LD_LIBRARY_PATH` restored for desktop openers.
- vx-discord: framed IPC with a size cap, an overall deadline plus a frame cap in `set_activity`, a timeout on the Windows non-blocking pipe, the connection dropped on error.
- Onboarding, startup_log, home_stats, changelog `section`, the `release_notes` feed parser (DOCTYPE/ENTITY refused, size capped).
- `proxy/worker.js`: anchored path allowlist, query-key allowlist, `Content-Length` checked before reading, body bytes counted with a TextEncoder, the key never returned, cache key without the key (earlier L12 fixed).
- install.sh: checksum required, using GitHub's `digest` (fails closed). Per-distro packages, uninstall keeps data.
- `vx_net::net::RUNTIME` usage: no nested `block_on` (nothing spawns onto the runtime and then calls blocking code).
- Appearance presets: slug collisions refused, the file must be regular, imported values go through the config validator.

## Earlier review status (01-net-core-home.md)
| Earlier | Status now |
|---|---|
| M1 zip bomb through declared size | **Fixed**: `extract_member` caps at `entry.size`, at the limit and at the archive budget (`security.rs:487-501`). |
| M2 Retry-After / ratelimit-reset panic | **Fixed**: `parse_retry_after` (`downloader.rs:1001-1007`), `reset_delay` (`webapi.rs:36-39`). |
| L1 single-thread downloads plus per-call sqlite | **Still present** (BE-CORE-13). |
| L2 one bad wallpaper breaks the list | **Fixed for the list**; still present in `current_wallpaper` and `add_wallpaper` (BE-CORE-06). |
| L3 tar symlink chains | **Fixed** (`tar_links.rs`), but the fix **introduced BE-CORE-03** (directory entries refused). |
| L4 failed update check cached 6 h | **Fixed** (`ERROR_RETRY_INTERVAL` 15 min). |
| L5 lexicographic pre-release ordering | **Fixed** (`PreId`). |
| L6 upper-case digests dropped | **Fixed**. |
| L7 icon cache torn temp file | **Fixed** (atomic write). The stale other-extension copy is still present (BE-CORE-16). |
| L8 installer integrity | **Fixed in install.sh**; **still present in install.ps1** (BE-CORE-10). |
| L9 newer config trimmed on save | **Fixed** (`newer` plus `overlay`). |
| L10 AppImage swap / atomic write fsync | **Fixed**. |
| L11 login regex compiled per line | **Fixed** (`login_pattern` cache). |
| L12 worker hardening | **Fixed** (Content-Length, TextEncoder, query allowlist). The per-colo limiter is inherent; see BE-CORE-21. |
| Note: play-while-downloading serialised | **Fixed** (`run_urgent` plus claims). |
| Note: updater `busy()` checked once | **Still present** (BE-CORE-20). |
| Note: ledger unknown phase | **Still present** (BE-CORE-22, dev-only). |
| Ideas: mirrors, per-file retry, disk preflight | **Done**. The bandwidth limit and the stray `.tmp`/`.bad-*` sweep are not done. |
