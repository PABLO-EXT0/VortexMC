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
3. Tools: `pip install pyinstaller`; Windows installer: Inno Setup 6; AppImage: `appimagetool` on PATH.

## Each release

1. Bump `__version__` in `vortexmc/__init__.py` (plain `1.2.3`; `1.2.3-rc1` counts as older than `1.2.3`).
2. `python packaging/build.py` builds `dist/VortexMC/`, the portable zip and, where the tool exists, the Windows installer
   (`VortexMC-<v>-setup.exe`) or the AppImage (`VortexMC-<v>-x86_64.AppImage`).
3. Test the build on a clean machine (see docs/STATE.md, "Not tested").
4. Code signing (optional, M19): sign `VortexMC.exe` before running Inno, and pass `/S"name=signtool ..."` to ISCC.
5. `python packaging/make_update.py manifest --key ~/secrets/vortexmc-update.key --notes notes.txt`
   writes `dist/update.json` and `update.json.sig`.
6. Create a GitHub Release tagged **`v<version>`** and upload `update.json`, `update.json.sig` and the installer/AppImage.
   Only then do running launchers see it (they read `releases/latest/download/update.json`).

## How a launcher verifies an update

`update.json` must carry a valid Ed25519 signature, a version newer than the running one (downgrades are refused), and
each file's size and sha256. The download must come from github.com or GitHub's asset hosts over HTTPS, and must match
the signed size and hash, or it is deleted. Windows runs the per-user installer (no administrator prompt); an AppImage
replaces itself atomically; any other copy keeps the verified file in `updates/` and says so.
