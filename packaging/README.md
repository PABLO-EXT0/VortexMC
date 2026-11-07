# Building and releasing VortexMC

Everything here is a script you run; nothing signs, uploads or publishes by itself.

## One-time setup

1. **Update signing key** (Ed25519). The launcher only installs updates signed by this key.
   `python packaging/make_update.py keygen --out ~/secrets/vortexmc-update.key`
   Back the file up and never commit it. Put the printed public key in `vortexmc/release_info.py` as `UPDATE_PUBLIC_KEY`,
   and your GitHub repository as `UPDATE_REPO` (`owner/name`). Until both are set the Updates card says "not set up".
   If the private key is lost or leaked, ship a new launcher with a new public key by hand: old builds cannot learn it.
2. **Discord** (optional): at <https://discord.com/developers/applications> create an application, copy its *Application ID*
   into `VORTEX_DISCORD_CLIENT_ID` (`.env` or `config.local.json` key `discord_client_id`). Under *Rich Presence > Art Assets*
   upload `vortexmc/ui/assets/vortexmc.png` with the key `vortexmc`. The ID is public, but yours to register.
3. **Identity**: `UPDATE_REPO` also names the project in the User-Agent the sites see, so set it before any public build.
4. Tools: `pip install -r requirements-build.txt`; Windows installer: Inno Setup 6; AppImage: `appimagetool` on PATH.

## Each release

Automatic, from `.github/workflows/build.yml`:

1. In **one commit** on `main`: bump `__version__` in `vortexmc/__init__.py` (plain `1.2.3`; `1.2.3-rc1` counts as older
   than `1.2.3`) and add a `## [1.2.3] - <date>` section with notes to `CHANGELOG.md`.
2. Push. The workflow sees a version newer than the latest release, builds Windows and Linux, signs `update.json` with
   `UPDATE_SIGNING_KEY`, publishes everything to `VortexMC-releases` as one release (drafted, then published, so the
   feed never points at a release without `update.json`), then tags this repository `v1.2.3`.
3. It refuses, before building, a version that is not newer than the latest release or has no CHANGELOG section. A push
   without a version bump builds nothing; "Run workflow" builds without releasing (test builds).

Repository setup, once: secrets `RELEASES_TOKEN` (write access to `VortexMC-releases`) and `CURSEFORGE_API_KEY`;
an environment named `release` (Settings > Environments) with the secret `UPDATE_SIGNING_KEY` = the contents of
`~/secrets/vortexmc-update.key`. Add yourself as a required reviewer there to approve each release with one click.
Do not push `v*` tags by hand: the workflow makes them.

By hand (no CI): `python packaging/build.py`, then `python packaging/make_update.py manifest --key ... --notes notes.md`
and upload the files from `dist/` to a release tagged `v<version>`.

## Signing

There are two separate signatures, and they protect different things.

**Update signature (required).** The Ed25519 key from step 1 signs `update.json`. Keep the private key offline, in a password manager or on an encrypted drive, and never on a CI machine without a secret store. It is the root of trust for every installed launcher.

**Windows code signing (optional, recommended).** Without it, SmartScreen warns on first run. An OV certificate builds reputation slowly; an EV certificate or Azure Trusted Signing is trusted faster. Buy from a public CA or set up Azure Trusted Signing, keep the key in its hardware token or service, then:

```powershell
signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a dist\VortexMC\VortexMC.exe
$env:VORTEX_SIGN_COMMAND = 'signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a $f'
python packaging/build.py
```

Sign the exe first (`--app-only`, sign, then the full build would rebuild it, so run ISCC by hand or sign in a PyInstaller post step). `VORTEX_SIGN_COMMAND` makes Inno sign the installer and uninstaller. Always timestamp, or signatures die with the certificate. Build `update.json` after signing: its hash must match the signed installer.

**Linux.** AppImages are verified by the update signature; a detached `gpg --detach-sign` for manual downloads is a nice extra.

## Before the first public push

Scan the whole history, not just the current tree:

```bash
gitleaks detect --source . --log-opts="--all" --redact     # github.com/gitleaks/gitleaks
trufflehog git file://. --only-verified                     # github.com/trufflesecurity/trufflehog
```

If a real key appears, revoke it first, then rewrite history with `git filter-repo`. Rewriting alone does not make a leaked key safe.

## How a launcher verifies an update

`update.json` must carry a valid Ed25519 signature, a version newer than the running one (downgrades are refused), and
each file's size and sha256. The download must come from github.com or GitHub's asset hosts over HTTPS, and must match
the signed size and hash, or it is deleted. Windows runs the per-user installer (no administrator prompt); an AppImage
replaces itself atomically; any other copy keeps the verified file in `updates/` and says so.
