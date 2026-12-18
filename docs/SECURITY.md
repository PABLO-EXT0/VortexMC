# VortexMC security: what is protected and how

VortexMC is a Rust program with a native Slint window: no web page and no embedded browser. Each area below names the crate that implements it. Everything that arrives from outside (API answers, modpacks, instance zips, mod jars, registry data, other launchers' folders) is treated as untrusted. The Python version this replaced is described in `ARCHIVE.md`.

| Area | Crate |
|---|---|
| Paths, archives, redaction, audit log, child environments | `vx-core` (`security.rs`, `fsutil.rs`, `imagecheck.rs`, `proc.rs`, `audit.rs`) |
| Download hosts, downloads, web API cache | `vx-net` (`hosts.rs`, `net.rs`, `downloader.rs`) |
| Accounts, tokens, launch, Java, loaders | `vx-game` (`accounts/`, `launch/`) |
| Mods, packs, modpacks, screenshots, worlds | `vx-content` |
| Health checks, Safe mode, the Security page, diagnostics | `vx-health` |
| Imports from other launchers | `vx-import` |
| Updates and release notes | `vx-home` |
| Horizon: registry, native mods, trust gate | `vx-horizon` |

## What the Security & privacy page shows (Settings > Security & privacy)
| Protection | How it works |
|---|---|
| Downloads are hash-checked | Files go to a staging folder, are compared with the hash the site published, then moved into place. A mismatch deletes the file (`vx-net/src/downloader.rs`). |
| Trusted sites only | HTTPS only, and the host (or a subdomain of it) must be on the allowlist in `vx-net/src/hosts.rs`. The HTTP client never follows redirects by itself: every hop (at most 5) is followed by hand and checked the same way, in the downloader, in small fetches (`net.rs`) and in the updater (`vx-home/src/fetch.rs`). Look-alike hosts (`cdn.modrinth.com.evil.io`) do not match. |
| Archives and paths | `security::check_zip` in `vx-core`: no `..`, absolute or drive paths, no links, no encrypted or duplicate entries, caps on file count, total size, member size and compression ratio. Defaults: 20,000 files, 2 GiB, 512 MiB per member, ratio 1000. Instance zips (`vx-import/src/zipimport.rs`) allow 50,000 files, 6 GiB and 1 GiB per member. `safe_extract` applies the same kind of checks to Java and Horizon archives (zip and tar, including tar links and device files; 50,000 files, 6 GiB, 2 GiB per member). `safe_join` and `is_inside` guard every write; both refuse links that leave the folder. |
| No page code | The window is drawn natively: there is no HTML, no script and no webview, so nothing can be injected into a page. Text from the web is only ever drawn as text. The one remote image source is the Horizon registry's own site (`horizon-rust.github.io`), fetched and cached by `vx-net/src/icon_cache.rs`. |
| Log redaction | Tokens, keys, Bearer/JWT strings, e-mail addresses, the OS user name in paths, registered secrets and player names are masked in the launcher log and every export (`security::redact_text` in `vx-core`). Hashes are left alone. |
| Sign-in tokens | Microsoft sign-in is on by default. Tokens go to the OS keychain and nowhere else on disk; with no keychain they stay in memory until the launcher closes (`vx-game/src/accounts/vault.rs`). |

Privacy: no telemetry, no analytics. Network use is limited to the sites the launcher needs. Diagnostics are written locally and never uploaded.

## Processes
Games, loader installers and Horizon helpers get argument lists, never a shell, and `child_env` in `vx-core/src/proc.rs` builds their environment without the launcher's own `VORTEX*` variables. A loader installer runs only if its published sha1 matches (`vx-game/src/loaders`). Closing the launcher stops running games, which is what records playtime and restores Safe mode.

## Tools
`vx-health` (`security_center.rs`, `diagnostics.rs`):
- **Clear caches**: web answers, compatibility checks, old temp files. Instances, worlds, settings and downloads in progress are untouched.
- **Clear stored tokens**: accounts stay listed and ask to sign in again.
- **Export diagnostics**: built in memory, shown as a file list with per-file redaction counts, saved only on confirm to `exports/`. Contains system info, launcher log, audit log, startup info.
- **Audit log** (`vx-core/src/audit.rs`): installs, deletions, launches, imports, Java path and JVM arg changes, external URL opens, cache and token clears, diagnostics exports, verify runs. Viewable and clearable; clearing is itself the first new entry.

## Screenshots
`vx-content/src/screenshots.rs`: the UI holds screenshot ids (a hash of the file name), which only match files found by listing the folder. A file is listed or served only if its bytes are a PNG or JPEG of sane size and dimensions matching its extension (`vx-core/src/imagecheck.rs` reads the header; it does not decode the picture). Zip exports clean every name.

## Horizon's registry
`vx-horizon/src/registry.rs`: registry text is cut to size and stripped of control characters; registry files must have the documented GitHub URL shape, size and SHA-256 and match their own manifest. A file signed with another key than the project's is refused (`minisign.rs`). Taken-down files are refused. Installing or updating never compiles; a changed mod set voids any earlier yes. Installs, updates, removals, set switches and builds are in the audit log.

## Horizon native mods
A `.hnmod` is Rust source that gets compiled and run as you. Everything below limits accidents and casual attacks. **None of it is a sandbox**: build scripts, proc macros and the finished game all run with your account's full access. Only build mods you trust.
- **Reading never runs.** `vx-horizon/src/bundle.rs` checks every path, entry type, size and manifest field on its own reading of the zip (zip-slip, links, duplicates, caps on entries and sizes, file types other than sources and data) before anything is unpacked.
- **Trust gate, every build.** `trust.rs`: a review lists names, versions, sha256, signature and source under a fingerprint that also covers the commit, tool and Rust version and the build choices. Confirm turns one review into one token; starting the build spends it after the fingerprint is worked out again from the files on disk. Tokens are single-use, last 10 minutes, are kept in memory only and are bound to one instance. Any change to a mod voids them. No setting or bridge method stores trust.
- **Limit of that gate.** It proves a review happened for exactly what is built; it is not a defence against a compromised launcher process.
- **Signatures and hosts.** Status is worked out from the file and the registry index, never from a note in the instance folder, so an imported instance cannot claim a review. Minisign signatures (`minisign.rs`, Ed25519) are required when the project has a key. "Registry-reviewed" means a project was reviewed when listed; later releases are machine-checked only. Unsigned non-registry mods get a stronger warning.
- **Sources.** Rust archives are SHA-256 pinned (`toolchain.rs`). Horizon and horizon-mixins come from GitHub's archive of the exact commit, refused unless the archive's own commit id says so; that id is not a cryptographic check of the content, so it is as strong as HTTPS to GitHub. A mod's crate may use only packages already in Horizon's `Cargo.lock` (`build.rs`). The dialog names the hosts the build contacts, crates.io included.
- **Build isolation** (`buildenv.rs`). Dedicated folder `horizon/native/`; an environment built from an allow list (no tokens, keyring, SSH or D-Bus sockets, display, or the player's Rust settings); low priority (`nice`, or below-normal on Windows); refused when running as root or administrator; 2 hours per step and a 40 GB disk cap; cancel stops the whole process tree. A build script can still read any file your account can, unless your OS stops it.
- **Launch.** A built game runs only if its `native-mods.json` (`build.rs`) lists exactly the mods turned on, by hash. A changed set refuses to start until rebuilt. Plain Horizon is never modified: a failed build leaves it playable.

## Safe mode
`vx-health/src/safe_mode.rs`. Starts an instance with every mod off and Java's default settings. `x.jar` is renamed `x.jar.disabled` (or `x.jar.safemode` if that name is taken); a record of exactly which files were renamed is written to `safe_mode.json` **before** any rename. Mods are restored when the game ends, and at launcher start if a crash left the record behind. Custom Java path and JVM args are not used for that run and memory is capped at 4096 MB. A file the player re-added under the same name is never overwritten. On Horizon nothing is renamed: the `mod.<id>` lines of `horizon-mods.txt` are noted first, taken out, and put back the same way.

## Import review
`vx-import`. Modpacks and instance zips show source, file count, total size, JVM/launch args (risky ones marked), programs found (`.exe .bat .sh` etc. and `.jar` outside `mods/`), and the hosts contacted. Install needs explicit confirmation of skipped files and programs. For instance zips: `content.json` inside the zip is ignored (it could claim its own files are verified); JVM args are applied only if ticked; Java path and pre/post/wrapper commands are never applied; traversal, links and oversize archives are rejected.

## Import from other launchers
`vx-import` (`tree.rs`, `sources.rs`, `importers.rs`). The source is read-only: nothing is written there, and only the explicit "move" option deletes anything. A folder comes from the system picker. An install needs a plan made by the review of that source plus `confirmed`.
Only named top-level entries are walked (mods, config, saves, resource and shader packs, options files, servers.dat, screenshots if chosen), so libraries, assets, versions and launcher files stay behind. Links are listed and never followed; pipes and devices are never opened; on Unix a file is opened with `O_NOFOLLOW` when copied, and a swap to a link stops the import. Caps: 100,000 files, 64 GiB, 4 GiB per file.
Account files of other launchers (`launcher_accounts*`, `accounts.json` and similar names) are skipped by name and never opened. Programs and scripts need the same confirmation as a zip. JVM arguments and a Java path each need their own tick; pre/post/wrapper commands are never applied. The Modrinth lookup is off by default and sends only sha1 hashes to api.modrinth.com.

## Release notes on Home
The Home "Latest changelog" card shows text bundled in the app (`crates/vx-ui-slint/assets/changelog.json`, made from `CHANGELOG.md` by `cargo xtask whatsnew`, with older handwritten entries retained in CHANGELOG.md) and, when "check for updates" is on, replaces it with the notes published for the running release. `vx-home/src/release_notes.rs` makes one GET of the project's `releases.atom` through the updater's fetcher (HTTPS only, the short host allowlist, every redirect hop checked, 512 KB cap), at most every 6 hours and an hour after a failure; the answer is cached in the updates folder. The feed is never executed or trusted for anything but display. Off, offline, unconfigured or unpublished all mean the bundled text.

## Updates
`vx-home` (`manifest.rs`, `updater.rs`, `apply.rs`). `update.json` is signed with an Ed25519 key; the launcher holds only the public key (`vx-core/src/release_info.rs`) and installs nothing whose manifest signature, version, size and SHA-256 do not all check out. A Flatpak copy never checks or installs. The release workflow signs with a key held in a protected CI environment.

## Microsoft sign-in and the owner gate
Two switches (`vx-core/src/config/mod.rs`). `microsoft_login_enabled`: default on; `VORTEX_MS_LOGIN=0` turns it off. `owner_gate_enabled`: default off; `VORTEX_OWNER_GATE=1` turns it on. With the gate off nothing is locked: Horizon opens for everyone, and a failed or expired sign-in plays offline.
- **Storage.** `vx-game/src/accounts/vault.rs`: the keychain only. A write goes to new items and a pointer item last, so one cut short leaves the old sign-in whole. No keychain, or one that refuses: memory until the launcher closes, and the window says so. There is no file fallback; a `tokens.json` from an older build is moved in and deleted. `accounts.json` holds public fields only.
- **Where tokens go.** `AUTH_HOSTS` in `vx-net/src/hosts.rs`, exact names: `login.microsoftonline.com`, `login.live.com`, `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `api.minecraftservices.com`. Requests pass `auth_url` before anything is sent; the HTTP client never follows redirects. The sign-in page the player is sent to must be Microsoft's (`sign_in_page`).
- **What the window sees.** Events carry the user code, the sign-in page, names and public profile fields, never a token. Failures carry a kind and text written here.
- **Redaction.** Every value the vault holds is registered with the redactor, and patterns cover real shapes with nothing registered: Microsoft access (`Ew...`) and refresh (`M.C...`) tokens, JWTs, `XBL3.0 x=...`, Bearer strings, `--accessToken` style argument lists and long opaque strings.
- **Sign-out.** Sign out and Remove delete the keychain items. Microsoft has no revoke call for a public client, so the refresh token stays valid at Microsoft until the player removes the app at account.live.com/consent/Manage or changes their password.
- **Game.** Java Edition takes `--accessToken` on its command line because the game requires it, so other processes of the same user can read it; the launcher and console mask it.
- **Owner gate (when on).** Each launch asks the services again. The last answer lives with the tokens, so `accounts.json` cannot say yes. No network or an unrenewable sign-in: the last answer stands and the game starts offline. It is a launcher rule, not a defence: a player can write keychain items by hand.

## Ely.by sign-in
`vx-game/src/accounts/elyby.rs`, `launch/authlib.rs`.
- **Password.** Sent once to `authserver.ely.by` over HTTPS (`ely_auth_url` allows that host only), with the two-factor code appended as `password:code`. It is never stored, logged or returned to the window.
- **Tokens.** Kept in the keychain-only vault shared with Microsoft and registered with the redactor. A sign-in that is no longer accepted marks the row "sign in again"; a network error does not.
- **Game.** The game gets the access token with `--accessToken` like Microsoft. `-javaagent:authlib-injector.jar=ely.by` is added to the arguments. The jar (v1.2.8, AGPL) is downloaded with a pinned size and SHA-256 and checked again before each launch; a mismatch stops the launch.
- **Skins.** `skinsystem.ely.by` is read for the skin; the PNG is checked like any untrusted image. Changing a skin is done on ely.by.
- **Horizon.** The offline skin copy is passed with `HORIZON_OFFLINE_SKIN*` environment variables, not argv (`vx-horizon/src/runtime.rs`).

## Skin and cape catalogs
`vx-game/src/accounts/skin_catalog.rs`, `skins.rs`, `launch/skinserver.rs`.
- **Hosts.** `laby.net` (LabyMod skins) is on the allowlist; the Critical catalog is read from GitHub and capes from `textures.minecraft.net`. Every address is built from a fixed base plus a hash or name.
- **Pictures.** A catalog picture is checked like any untrusted image (PNG, size cap of about 200 KB). Local skins are capped at 256 KB (`skins.rs`).
- **Offline skin for Java.** Handed to the game through a skin server bound to 127.0.0.1 only, which serves nothing but the profile and the picture.

## Provenance and integrity
Each installed file is `verified` (hash equals the one checked at install), `modified` (hash or size differs, or the file is missing), `unverified` (the site published no hash) or `manual` (not from Modrinth or CurseForge; shown with a warning). "Verify files" re-hashes game files and mods, changes nothing, and offers Repair (`vx-health`).

## Confirmations enforced by the backend
`confirm_required` (with `details`) is raised below the window, so no screen can skip it: custom Java path and replaced JVM args (`vx-game/src/instances/risky.rs`; red level for `-javaagent` and similar) and opening a site that is not Modrinth or CurseForge (`vx-content/src/content/bridge.rs`; https only, no credentials, no IP or punycode hosts, see `security::external_host`). Deleting instances and worlds already asks and uses the trash.

## Packs
A pack is data and is treated as hostile. Nothing in a pack is extracted or run. A new zip must pass `check_zip`, hold no program (`.exe`, `.jar` and the like refuse the whole file, `vx-content/src/packs/meta.rs`) and have `pack.mcmeta` or a shaders folder. Names and descriptions become plain text before they are shown. The window takes pack ids that match only what a listing of the folder finds. `options.txt`, `iris.properties`, `optionsshaders.txt` and `horizon-graphics.txt` are edited line by line with a backup and an atomic write, only while the game is stopped. Discover and registry installs keep their hash, host and signature checks; removals go to the trash. OptiFine is only ever a link, through the external-site confirm.

## Native builds: profiles and trying mismatched mods
- A build profile is a name from a short list (`clean_profile` in `vx-horizon/src/profiles.rs`), never a flag, path or commit; the Cargo arguments for a profile are fixed strings there.
- Trying mods made for another Horizon is opt-in for that one build, never saved as a default. It is part of the trust fingerprint, so a token for one choice cannot start another. Trust is explicit each time, the build is isolated, the environment scrubbed and administrators are refused.

## Known limits
Native builds are not sandboxed (see above). With Microsoft sign-in on, this matters more: the Linux Secret Service, like macOS after a consent, has no per-program lock against code running as you, and a build script or a Java mod could ask for your tokens. A running game holds a live Minecraft token. Only run mods you trust.
Redaction is a net, not a proof: unusual secret formats may pass. Horizon binaries are checked against the signed checksums at install, not again at each launch. Some Modrinth and CurseForge files have no published hash; they show as unverified. Diagnostics keep instance and mod names. GNOME Keyring was exercised through a real Secret Service; Windows Credential Manager and macOS Keychain were not.
