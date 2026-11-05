# M19 report: final hardening + release pass

Applied to the M18 full tree. File:line refers to M18, so you can look at the old code.

## 1. Findings

| Sev | File:line | Issue | Fix |
|---|---|---|---|
| High | core/security.py:338 | The CSP (since M17) blocked `eval` and `new Function`, which pywebview's bridge uses, so in a real window the page could not reach the backend. The test suite ran mock mode only and missed it; so did my M19 CSP check | `'unsafe-eval'` in script-src; real WebKitGTK test added (`test_webview_smoke.py`) |
| High | services/net.py:29, downloader.py:285 | Live downloads followed redirects to any host; no HTTPS or host check, so SPEC item 3 was only enforced per feature | `trusted_url` on every Item and every hop; redirects followed by hand |
| High | services/net.py:64 | `fetch_bytes` followed redirects unchecked and read any size into memory (version JSON, Horizon checksums) | Same check per hop, 64 MiB cap, backoff |
| High | services/health_cache.py:31, main.py:95 | A damaged `health.db` raised in `__init__`: the launcher could not start (reproduced on M18) | Damaged db set aside and rebuilt; `Api()` failure logged and reported |
| High | services/java.py:45 | Java and Horizon archives used `extractall` with no size or count caps, tar links unchecked before Python 3.11.4, outside core/security.py | `security.safe_extract`: caps, escaping links, device files |
| High | services/loader_install.py:79 | Forge/NeoForge installer ran with no hash if the `.sha1` fetch failed for any reason | Never run without its published sha1 (both sites publish one, checked) |
| High | services/app_services.py:66 | Quit left games, installers and tasks running; playtime, crash record and safe-mode restore were lost | `Launcher.shutdown`, `TaskManager.shutdown` (pause mode, so downloads resume) |
| Med | gameproc.py:160, horizon_prepare.py:35, loader_install.py:115 | Stop reached only the direct process; horizon-prepare had no forced kill | `core/proc.py`: tree stop with escalation |
| Med | gameproc.py:96 and all spawns | Children inherited `VORTEX_*`, so a mod could read an environment API key | `child_env()` on every spawn |
| Med | launch.py:318 | Console export was not redacted (names, paths, tokens) | `redact_text` with player names |
| Med | mojang.py:242 | Native jars read whole with `z.read`, no cap | `extract_member`, 256 MiB limit |
| Med | core/fsutil.py:13 | Fixed `.tmp` name (two writers collide), no fsync, temp left on failure | Unique temp, fsync, cleanup, Windows replace retry |
| Med | core/config.py:272, instances.py:88, accounts.py:28, content_store.py:36 | A damaged file meant lost settings, a vanished instance, lost accounts or lost provenance | `.bak` last-good copy, restored on read; a damaged file never overwrites it |
| Med | apicache.py:44, download_queue.py:62 | A damaged db stayed broken forever | Rebuilt through `core/sqlitefix.py` |
| Med | game.py:116, app_services.py:87 | A trash error skipped safe-mode recovery, leaving mods disabled | Steps isolated, recovery first |
| Med | modpack_export.py:95 | CurseForge files could be bundled into a `.mrpack`, against its distribution terms | Blocked, listed as left out with the reason |
| Med | webapi.py:96 | No retry on a dropped connection; a 3xx read as an empty answer | One GET retry; 3xx is an error |
| Med | core/fsutil.py:47 | `inside` ignored links, so docs/SECURITY.md overstated it | Resolves and refuses links that leave root |
| Med | core/uiserver.py:43 | No Host check (DNS rebinding could read the local UI files) | 403 unless 127.0.0.1 or localhost |
| Med | services/net.py:13 | User-Agent had no project URL (Modrinth terms) | Built from `release_info.project_url()` |
| Med | requirements*.txt | Unpinned; dev list missed Pillow, so 2 browser tests failed on a clean setup | Pinned, `requirements.lock`, dev list completed |
| Med | .gitignore:14 | `*.spec` hid the spec file; no rules for keys or caches | Rewritten |
| Med | backups.py:112, modpack_export.py:137, config_backup.py:27 | Files dated before 1980 crash zip writing | `strict_timestamps=False` |
| Med | instances.py:104 | Odd `last_played` or `name` in a file broke the whole list | Tolerant sort key |
| Med | docs/SECURITY.md:10 | Stated 50,000/6 GiB caps as universal | Corrected per use |
| Low | 23 files | `$` in id regexes accepts a final newline | `\Z` |
| Low | update_fetch.py:50 | Bad Content-Length raised ValueError | Parsed safely |
| Low | updater.py:104 | Non-number `checked_at` in state.json crashed the check | Type checked |
| Low | update_apply.py:24, :30 | Silent installer could stall on the running app; `$APPIMAGE` took any file | `/SUPPRESSMSGBOXES /CLOSEAPPLICATIONS`; must end in `.AppImage` |
| Low | loader_meta.py:72 | XML parsed with entities allowed | DOCTYPE and ENTITY refused |
| Low | downloader.py:57 | Uppercase published hash failed | Lowercased |
| Low | api.py:114 | `stack` length uncapped | 8000 chars |
| Low | trash.py:306, modpack_export.py:98 | `stat` race raised | Guarded |
| Low | main.py:109 | No GUI backend gave a raw traceback | Logged, readable message, exit 1 |
| Low | core/context.py:32 | CurseForge key never registered for redaction | Registered |
| Low | tmp/ | Crash leftovers stayed for good | `sweep_tmp`, older than a day |
| Low | 7 files | Unused imports | Removed |
| Low | README.md, .env.example | Stale "until M13" text and "planned" status | Rewritten |

**Checked, no change needed:** no `eval`/`exec`/`shell=True`/`verify=False`; no `innerHTML` or similar sink in UI code; response headers; bridge arguments (all methods scanned; those without a direct check pass to services that validate, spot-checked); updater (Ed25519 first, downgrade refused, size + sha256, hop checks); Horizon builds (signed checksums before any run); modpack and instance review; queue row re-validation; tokens stay in the keyring behind the flag; no real secrets in the tree (detect-secrets hits are test fixtures and Horizon's public key).

**Left as is (low):** Horizon binaries are not re-hashed at each launch; instance backups restore their own `java_path`/`jvm_args` without a new confirm (they are local files); mock JS ships in the build (only active with `?mock=1`); `msa.py` and sessions untouched for M20.

## 2. Patch

Delivered as the full tree in `vortexmc-m19-full.zip`, as you asked. Unzip over a clean copy.

## 3. DELETE / RENAME

None. No file was removed or renamed. `java.safe_extract` moved to `core/security.py`, and `from .java import safe_extract` still works.

## 4. New files

`core/proc.py`, `core/sqlitefix.py`, `packaging/VortexMC.spec`, `tools/collect_licenses.py`, `tests/test_hardening.py`, `tests/test_hardening_runtime.py`, `tests/test_webview_smoke.py`, `requirements.lock`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `THIRD_PARTY_LICENSES/README.md`, `THIRD_PARTY_LICENSES/python/*`, `docs/M19-REPORT.md`, `docs/screenshots/README.md`. LICENSE is unchanged.

## 5. Needs you

1. **Repo and update key**: run `python packaging/make_update.py keygen --out <offline path>`, then set `UPDATE_REPO` and `UPDATE_PUBLIC_KEY` in `vortexmc/release_info.py`. `UPDATE_REPO` also sets the User-Agent, so do this before any public build.
2. **CurseForge key**: apply for it, and do not ship yours in a public build unless their terms allow it.
3. **Code signing (optional)**: OV/EV certificate or Azure Trusted Signing. See packaging/README.md > Signing.
4. **Git history**: no `.git` was in the files I got, so run gitleaks and trufflehog (commands in packaging/README.md > Before the first public push).
5. **GitHub**: turn on private vulnerability reporting and branch protection; add screenshots to `docs/screenshots/`.
6. **Windows and Linux builds**: run `pip-audit -r requirements.txt` and `python tools/collect_licenses.py` on each; I audited the Linux set only.
7. **Discord** (optional): register the app and the `vortexmc` art asset.

**Decision to confirm:** closing the launcher now stops running games, following "clean shutdown kills child processes". It is graceful first, forced after 6 s. Before, games were left running with a dead output pipe, which could also kill a Horizon game. To keep games alive instead, drop `self.game.launcher.shutdown()` in `AppServices.stop`; playtime and safe-mode restore would then be lost for that run.

## 6. Fresh-machine QA

1. Install on a clean Windows user (no Python, no Java); confirm no admin prompt and the app opens.
2. Finish onboarding with an offline profile; create a vanilla instance; Java downloads; the game launches.
3. Create a Fabric and a Forge instance, install a mod from Discover, launch both.
4. Unplug the network: pages show stale or error states, no crash; reconnect and retry.
5. Start a large download, kill the launcher, reopen: Resume finishes it and the hash passes.
6. Import a `.mrpack`, check the review screen, install, run Verify files.
7. Launch in Safe mode, close the launcher mid-game: the game stops, mods are back, playtime is saved.
8. Corrupt `config.json`, an `instance.json` and `health.db` by hand: the app starts and recovers.
9. Publish a test release: update installs, a tampered `update.json` is refused, an older version is refused.
10. Export diagnostics and open the zip: no user name, token or e-mail; repeat 1-3 on Linux with the AppImage.
