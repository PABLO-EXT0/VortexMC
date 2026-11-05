# VortexMC

A modern, fast, secure Minecraft launcher for Windows and Linux (macOS runs from source). Python backend, plain HTML/CSS/JS interface, no telemetry.

> VortexMC is an independent project. It is **not affiliated with, endorsed by or connected to Mojang AB, Microsoft or Minecraft**. "Minecraft" is a trademark of Mojang. VortexMC never bundles Minecraft files: game files are downloaded from Mojang's official servers, and you must own Minecraft and accept the [Minecraft EULA](https://www.minecraft.net/eula) to play.

<!-- Replace these placeholders before the first public release -->
| Home | Instance | Discover |
|---|---|---|
| ![Home](docs/screenshots/home.png) | ![Instance](docs/screenshots/instance.png) | ![Discover](docs/screenshots/discover.png) |

## Features

- **Instances**: any Minecraft version with Vanilla, Fabric, Quilt, Forge or NeoForge, per-instance Java, memory and arguments, playtime, clone, backups.
- **Horizon**: first-class support for the Rust rewrite of Minecraft: Java Edition, with signed builds and resource preparation.
- **Discover**: Modrinth and CurseForge search, one-click install with dependencies.
- **Mod manager**: toggle, update all, version switch, undo, provenance badges.
- **Modpacks**: `.mrpack` and CurseForge zips, with a review screen before anything is installed; update and export.
- **Reliability**: pre-launch compatibility check, repair, crash analyzer, Safe mode, health badges.
- **Fast mode**: curated performance mods, JVM presets, memory recommendation.
- **Worlds and more**: backups, screenshots, servers, quick play, Discord Rich Presence (off by default), tray, verified self-update.
- **Design**: dark, light, AMOLED, glass and high-contrast themes, immersive home, command palette (`Ctrl+K`), keyboard and screen-reader support, Lite mode.

## Install

Download the latest release from the project's GitHub Releases page.

- **Windows**: `VortexMC-<version>-setup.exe`. It installs for your user only, with no administrator prompt.
- **Linux**: `VortexMC-<version>-x86_64.AppImage`. Make it executable and run it. It needs WebKitGTK from your distribution (`gir1.2-webkit2-4.1` on Debian and Ubuntu).
- **macOS**: run from source for now.

Data lives in `%APPDATA%\VortexMC` (Windows), `~/Library/Application Support/VortexMC` (macOS) or `$XDG_DATA_HOME/vortexmc` (Linux). Change it in the first-run setup or Settings, or use `--home PATH` or `VORTEXMC_HOME`.

## Run from source

Requires Python 3.11.4 or newer.

```bash
python -m venv .venv
# Windows: .venv\Scripts\activate    Linux/macOS: source .venv/bin/activate
pip install -r requirements.txt
python -m vortexmc            # add --debug for the web inspector
```

Linux needs a pywebview backend: GTK/WebKit (`python3-gi`, `gir1.2-webkit2-4.1`, and a venv made with `--system-site-packages`) or Qt (`pip install "pywebview[qt]"`).

## Build

```bash
pip install -r requirements-build.txt
python packaging/build.py
```

This produces `dist/VortexMC/`, a portable zip and, when Inno Setup 6 or `appimagetool` is installed, the installer or AppImage. The PyInstaller spec is `packaging/VortexMC.spec`. Releasing and signing: [packaging/README.md](packaging/README.md).

## Develop

```bash
pip install -r requirements-dev.txt
pytest
ruff check vortexmc
pip-audit -r requirements.txt
```

UI preview without the backend: `python -m http.server -d vortexmc/ui 8000`, then open `http://localhost:8000/?mock=1`. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credentials (optional, never committed)

Copy `.env.example` to `.env` (or `config.example.json` to `config.local.json`) and fill in what you need. Without a key the related feature shows a "not configured" state.

| Key | Env var | Needed for |
|---|---|---|
| `curseforge_api_key` | `VORTEX_CF_API_KEY` | CurseForge results in Discover. Modrinth needs none |
| `discord_client_id` | `VORTEX_DISCORD_CLIENT_ID` | Discord Rich Presence |
| `microsoft_client_id` | `VORTEX_MS_CLIENT_ID` | Microsoft sign-in |

**CurseForge**: keys are issued to third-party apps after a review. Apply at https://support.curseforge.com/support/solutions/articles/9000208346, then set `VORTEX_CF_API_KEY="<key>"` (keep the quotes: keys contain `$`). VortexMC only downloads files CurseForge lets third-party apps download; others open on the CurseForge page.

**Microsoft sign-in** is off by default: nothing asks for an account. To try it, set `VORTEX_MS_LOGIN=1` and register your own Azure app:

1. In [Microsoft Entra > App registrations](https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade), choose **New registration**. Do not use Minecraft, Mojang, Microsoft or Xbox in the name. Account type: **Personal Microsoft accounts only**. No redirect URI.
2. Under **Authentication**, set **Allow public client flows** to **Yes**. No client secret, no API permissions.
3. Submit the client and tenant IDs at <https://aka.ms/mce-reviewappid>. Until Mojang approves the app, sign-in stops at the Minecraft step with a message saying so.
4. Put the client ID in `VORTEX_MS_CLIENT_ID`.

Sign-ins are kept in the system keychain, or in a private `tokens.json` in the data folder when there is none.

## Security

Everything that arrives from outside is treated as untrusted: downloads are HTTPS-only from a short list of sites and hash-checked before use, archives are checked before unpacking, updates must carry the maintainer's Ed25519 signature, and logs and exports are redacted. There is no telemetry. Details: [docs/SECURITY.md](docs/SECURITY.md). To report a vulnerability: [SECURITY.md](SECURITY.md).

## License

MIT, see [LICENSE](LICENSE). Third-party notices: [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES/README.md).
