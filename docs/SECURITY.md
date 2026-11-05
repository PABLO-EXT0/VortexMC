# VortexMC security: what is protected and how

All path, archive, download, hash, redaction and argument checks live in `vortexmc/core/security.py`. Everything that arrives from outside (API answers, modpacks, instance zips, mod jars, `content.json`) is treated as untrusted.

## What the Security & privacy page shows (Settings > Security & privacy)
| Protection | How it works |
|---|---|
| Downloads are hash-checked | Files go to a staging folder, are compared with the hash the site published, then moved into place. A mismatch deletes the file. |
| Trusted sites only | HTTPS only, and the host must be on the allowlist (`services/download_hosts.py`). Every redirect hop is followed by hand and checked the same way, in the downloader, in small fetches and in the updater. Look-alike hosts (`cdn.modrinth.com.evil.io`) are refused. |
| Archives and paths | `check_zip`: no `..`, absolute or drive paths, no links, caps on file count, total size, member size and compression ratio (20,000 files, 2 GiB, 512 MiB for packs; 50,000, 6 GiB, 1 GiB for instance zips). `safe_extract` applies the same checks to Java and Horizon archives, including tar links and device files. `safe_join` or `fsutil.inside` for every write; both refuse links that leave the folder. |
| Page code | Strict CSP (no inline script, no remote script, no frames or forms; `'unsafe-eval'` is allowed only because pywebview's bridge needs it, and our own code never evals), `Referrer-Policy: no-referrer`, `X-Frame-Options: DENY`. Text from the web is never inserted as HTML. |
| Log redaction | Tokens, keys, Bearer/JWT strings, e-mail addresses, OS user name in paths, registered secrets and player names are masked in the launcher log and every export. Hashes are left alone. |
| Sign-in tokens | Microsoft sign-in is off; when on, tokens go to the OS keychain (file fallback readable only by the user). |

Privacy: no telemetry, no analytics. Network use is limited to the sites the launcher needs. Diagnostics are written locally and never uploaded.

## Processes
Games, loader installers and Horizon helpers get argument lists, never a shell, in their own process group, so stopping one stops its children. They do not inherit `VORTEX*` environment variables. A loader installer runs only if its published sha1 matches. Closing the launcher stops running games, which is what records playtime and restores Safe mode.

## Tools
- **Clear caches**: web answers, compatibility checks, old temp files. Instances, worlds, settings and downloads in progress are untouched.
- **Clear stored tokens**: accounts stay listed and ask to sign in again.
- **Export diagnostics**: built in memory, shown as a file list with per-file redaction counts, saved only on confirm to `exports/`. Contains system info, launcher log, audit log, startup info.
- **Audit log**: installs, deletions, launches (with safe flag), imports, Java path and JVM arg changes (redacted values), external URL opens, cache/token clears, diagnostics exports, verify runs. Viewable and clearable; clearing is itself the first new entry.

## Screenshots and Horizon's registry
The bridge takes screenshot ids, which only match files found by listing the folder. A file is listed or served only if its bytes are a PNG or JPEG of sane size and dimensions matching its extension; pixels are never decoded in Python. Thumbnails are drawn by the webview and checked again before they are kept. Zip exports clean every name. Registry text is cut to size, stripped of control characters and shown only as text nodes; Markdown becomes built nodes, links must be https and open through the external-link confirm. Images load only from horizon-rust.github.io. Installing or updating never compiles; a changed mod set voids any earlier yes. A registry update signed with another key is refused. Installs, updates, removals, set switches and builds are in the audit log.

## Horizon native mods
A `.hnmod` is Rust source that gets compiled and run as you. Everything below limits accidents and casual attacks. **None of it is a sandbox**: build scripts, proc macros and the finished game all run with your account's full access. Only build mods you trust.
- **Reading never runs.** `services/horizon_bundle.py` checks every path, entry type, size and manifest field on its own reading of the zip (zip-slip, links, devices, bombs, duplicates, any file type other than sources and data). Checked against all 82 live registry mods.
- **Trust gate, every build.** `horizon_trust.py`: a review lists names, versions, sha256, signature and source under a fingerprint that also covers the commit, tool and Rust version. The dialog's checkbox starts off. Confirm turns one review into one token; `horizon_native_build` spends it after re-reading the files. Tokens are single-use, 10 minutes, per instance, in memory only. Any change to a mod voids them. No setting or bridge method stores trust.
- **Limit of that gate.** The bridge cannot tell the dialog from other code running in the page, so a script running in the UI could walk the same three calls. The CSP is what keeps foreign script out of the page; the gate proves a review happened, it is not a defense against a compromised UI.
- **Signatures and hosts.** Status is worked out from the file and the registry index, never from a note in the instance folder, so an imported instance cannot claim a review. Minisign (`services/minisign.py`, on our own Ed25519) is required when the project has a key, verified on all 34 signed live mods. Registry files must have the documented GitHub URL shape, size and SHA-256 and match their own manifest. Taken-down files are refused and turned off at launch. "Registry-reviewed" means a project was reviewed when listed; later releases are machine-checked only. Unsigned non-registry mods get a stronger warning.
- **Sources.** Rust archives are SHA-256 pinned. Horizon and horizon-mixins come from GitHub's archive of the exact commit, refused unless the archive's own commit id and top folder say so; that id is not a cryptographic check of the content, so it is as strong as HTTPS to GitHub. A mod's crate may use only packages already in Horizon's `Cargo.lock`. The dialog names these hosts, crates.io included (Cargo fetches from it directly, outside our allowlist, only after your yes). Crates download first; compiles run with Cargo offline (a build script could still open a socket).
- **Build isolation.** Dedicated folder `horizon/native/`; environment built from an allow list (no tokens, keyring, SSH or D-Bus sockets, display, `HOME`, or player Rust settings; `PATH` is the toolchain and system folders; proxy settings with credentials are dropped, proxies only reach download steps); low priority; refused as root/admin; never runs sudo; 2 hours per step and 40 GB caps; cancel kills the whole process tree. A build script can still read any file your account can, unless your OS stops it.
- **Launch.** A built game runs only if its `native-mods.json` lists exactly the mods turned on, by hash. A mod you turned off stops running; a changed set refuses to start until rebuilt. Plain Horizon is never modified: a failed build leaves it playable.

## Safe mode
Starts an instance with every mod off and Java's default settings. `x.jar` is renamed `x.jar.disabled` (or `.safemode` if that name is taken); the rename plan is written to `safe_mode.json` **before** any rename. Mods are restored when the game ends, and at launcher start if a crash left the record behind. Custom Java path and JVM args are blanked for that run, memory is capped at 4096 MB, the health gate is skipped. A file the player re-added under the same name is never overwritten. The record is validated on read (no separators, no `..`). On Horizon nothing is renamed: the `mod.*` lines of `horizon-mods.txt` are noted first, removed, and put back the same way, and the plain base build runs.

## Import review
Modpacks and instance zips show source, file count, total size, JVM/launch args (risky ones marked), programs found (`.exe .bat .sh` etc. and `.jar` outside `mods/`), and the hosts contacted. Install needs explicit confirmation of skipped files and programs. For instance zips: `content.json` inside the zip is ignored (it could claim its own files are verified); JVM args are applied only if ticked; Java path and pre/post/wrapper commands are never applied; `.vortex/` is refused; traversal, links and oversize archives are rejected.

## Import from other launchers
The source is read-only: nothing is written there, and only the explicit "move" option deletes anything, as the very last step, only files that were copied and have not changed since. A folder comes from the system picker; the page holds source ids and never sends a path. An install needs a plan made by the review of that source plus `confirmed`.
Only named top-level entries are walked (mods, config, defaultconfigs, kubejs, saves, resourcepacks, shaderpacks, options files, servers.dat, screenshots if chosen), so libraries, assets, versions and launcher files stay behind. Links and junctions are listed and never followed, even inside the source; pipes and devices are never opened; a file is checked again when copied (`O_NOFOLLOW`, regular file, `safe_join`), and a swap to a link stops the import. Caps: 100,000 files, 64 GiB, 4 GiB per file.
Accounts: `launcher_accounts*`, `launcher_msa_credentials*`, `accounts.json` and sign-in-like names are skipped by name at any depth and never opened. From `launcher_profiles.json` only the profile fields are kept (`clientToken` and `authenticationDatabase` are dropped on read); from a launcher's cfg only `InstanceDir`. Programs and scripts need the same confirmation as a zip. JVM arguments and a Java path each need their own tick; a Java path must be an absolute path to a real program named java outside the source. Pre/post/wrapper commands are never applied. The Modrinth lookup is off by default and sends only sha1 hashes to api.modrinth.com; answers about hashes it was not asked for are ignored.

## Provenance and integrity
Each installed file is `verified` (hash equals the one checked at install), `modified` (hash/size differs or file missing: drift), `unverified` (site published no hash) or `manual` (not from Modrinth/CurseForge; shown with a warning). "Verify files" re-hashes game files (via the repair hashes) and mods, changes nothing, and offers Repair.

## Confirmations enforced by the backend
`confirm_required` (with `details`) is raised by the backend, so no page can skip it: custom Java path, replaced JVM args (red level for `-javaagent` and similar), opening a site that is not Modrinth/CurseForge (`open_content_page(url, confirmed)`; https only, no credentials, no IP or punycode hosts). Deleting instances and worlds already asks and uses the trash.

## Known limits
Native builds are not sandboxed (see above) and were not run on Windows or macOS.
Redaction is a net, not a proof: unusual secret formats may pass. Horizon binaries are checked against the signed checksums at install, not again at each launch. Some Modrinth and CurseForge files have no published hash; they show as unverified. Diagnostics keep instance and mod names. Author/downloads are shown in Discover only. Real OS keychains were not exercised.

## Packs
A pack is data and is treated as hostile. Nothing in a pack is extracted or run. A new zip must pass `check_zip` (paths, links, counts, sizes, ratio), hold no program (`.exe`, `.jar` and the like refuse the whole file) and have `pack.mcmeta` or a `shaders` folder. Names and descriptions become plain text before they reach the UI; `pack.png` is shown only if its bytes are a PNG, and the webview draws it. The bridge takes pack ids that match only what a listing of the folder finds. options.txt, iris.properties, optionsshaders.txt and horizon-graphics.txt are edited line by line with a timestamped backup and an atomic write, only while the game is stopped. Discover and registry installs keep their hash, host and signature checks; removals go to the trash. Iris is installed through the normal planner, never forced. OptiFine is only ever a link, through the external-site confirm.
