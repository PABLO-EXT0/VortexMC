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

## Safe mode
Starts an instance with every mod off and Java's default settings. `x.jar` is renamed `x.jar.disabled` (or `.safemode` if that name is taken); the rename plan is written to `safe_mode.json` **before** any rename. Mods are restored when the game ends, and at launcher start if a crash left the record behind. Custom Java path and JVM args are blanked for that run, memory is capped at 4096 MB, the health gate is skipped. A file the player re-added under the same name is never overwritten. The record is validated on read (no separators, no `..`). Horizon is refused.

## Import review
Modpacks and instance zips show source, file count, total size, JVM/launch args (risky ones marked), programs found (`.exe .bat .sh` etc. and `.jar` outside `mods/`), and the hosts contacted. Install needs explicit confirmation of skipped files and programs. For instance zips: `content.json` inside the zip is ignored (it could claim its own files are verified); JVM args are applied only if ticked; Java path and pre/post/wrapper commands are never applied; `.vortex/` is refused; traversal, links and oversize archives are rejected.

## Provenance and integrity
Each installed file is `verified` (hash equals the one checked at install), `modified` (hash/size differs or file missing: drift), `unverified` (site published no hash) or `manual` (not from Modrinth/CurseForge; shown with a warning). "Verify files" re-hashes game files (via the repair hashes) and mods, changes nothing, and offers Repair.

## Confirmations enforced by the backend
`confirm_required` (with `details`) is raised by the backend, so no page can skip it: custom Java path, replaced JVM args (red level for `-javaagent` and similar), opening a site that is not Modrinth/CurseForge (`open_content_page(url, confirmed)`; https only, no credentials, no IP or punycode hosts). Deleting instances and worlds already asks and uses the trash.

## Known limits
Redaction is a net, not a proof: unusual secret formats may pass. Horizon binaries are checked against the signed checksums at install, not again at each launch. Some Modrinth and CurseForge files have no published hash; they show as unverified. Diagnostics keep instance and mod names. Author/downloads are shown in Discover only. Real OS keychains were not exercised.
