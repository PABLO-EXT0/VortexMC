# VortexMC

A modern, clean, fast Minecraft launcher. Python backend, plain HTML/CSS/JS interface (no build step, no heavy frameworks). First-class support planned for Horizon (Rust rewrite of Minecraft: Java Edition) alongside vanilla, Fabric, Quilt, Forge and NeoForge.

Status: early development. Vanilla instances launch with an offline profile; see `docs/STATE.md` for what exists today.

VortexMC is not affiliated with Mojang or Microsoft. It never bundles Minecraft files; everything is downloaded from Mojang's official manifests. You must own Minecraft and accept the Minecraft EULA to play.

## Run

Requires Python 3.11+.

```bash
python -m venv .venv
# Windows: .venv\Scripts\activate    Linux/macOS: source .venv/bin/activate
pip install -r requirements.txt
python -m vortexmc            # add --debug for the web inspector
```

Linux needs a pywebview backend (GTK/WebKit or Qt, e.g. `pip install "pywebview[qt]"`); see the pywebview install docs.

Data lives in `%APPDATA%\VortexMC` (Windows), `~/Library/Application Support/VortexMC` (macOS) or `$XDG_DATA_HOME/vortexmc` (Linux). Override with `VORTEXMC_HOME` or `--home PATH`.

## Develop

```bash
pip install -r requirements-dev.txt
pytest
```

UI-only preview without the backend (mock data): serve `vortexmc/ui` (`python -m http.server -d vortexmc/ui 8000`) and open `http://localhost:8000/?mock=1`.

## Credentials (optional, never committed)

Some features need keys you register yourself. Copy `config.example.json` to `config.local.json` (or `.env.example` to `.env`) and fill in:

| Key | Env var | Needed for |
| --- | --- | --- |
| `microsoft_client_id` | `VORTEX_MS_CLIENT_ID` | Microsoft sign-in (M4) |
| `curseforge_api_key` | `VORTEX_CF_API_KEY` | CurseForge search/install (M6) |
| `discord_client_id` | `VORTEX_DISCORD_CLIENT_ID` | Discord Rich Presence (M12, optional) |

Without them the related features show a "not configured" state.

**CurseForge key** (needed for CurseForge results in Discover; Modrinth needs none): CurseForge issues keys to third-party apps after a short review. Apply at https://support.curseforge.com/support/solutions/articles/9000208346 (it links the application form and the 3rd Party API terms), then put the key in `.env` as `VORTEX_CF_API_KEY="<key>"` (keep the quotes: keys contain `$`) or in `config.local.json` as `curseforge_api_key`. Never commit it. VortexMC only downloads files CurseForge lets third-party apps download; others open on the CurseForge page.

## Everyday features

- **Command palette**: `Ctrl+K` (or the search button in the top bar) finds pages, instances and actions. `?` lists the shortcuts.
- **Window**: Settings > Launcher can minimize while the game runs, add a tray icon (Windows) and keep running in it when closed.
- **Discord Rich Presence**: off by default; shows "Playing Minecraft" (or the instance and version) only while a game runs, and only talks to the Discord app on your computer.
- **Updates**: the launcher checks its GitHub release page about every 6 hours (switch off in Settings > Updates) and installs only updates signed by the maintainer's key. Building and releasing: `packaging/README.md`.

## License

MIT, see `LICENSE`.

## Microsoft sign-in

Off until M13: nothing asks for an account, and Horizon works without one. To try it early, set `VORTEX_MS_LOGIN=1` (environment or `.env`) or `"microsoft_login_enabled": true` in `config.local.json`.

VortexMC needs your own Azure app. The client ID is not a secret, but it is never committed.

1. In [Microsoft Entra > App registrations](https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade), choose **New registration**.
   Do not use Minecraft, Mojang, Microsoft or Xbox in the name. Account type: **Personal Microsoft accounts only**. No redirect URI.
2. Under **Authentication**, set **Allow public client flows** to **Yes**, then save. No client secret and no API permissions: VortexMC asks for `XboxLive.signin offline_access` at sign-in.
3. Submit the Application (client) ID and Directory (tenant) ID at <https://aka.ms/mce-reviewappid>. Mojang reviews weekly. Until it approves the app, sign-in stops at the Minecraft step with a message saying so.
4. Put the client ID in `VORTEX_MS_CLIENT_ID` (environment or `.env`) or `microsoft_client_id` in `config.local.json`.

Sign-ins are kept in the system keychain (`keyring`), or in a private `tokens.json` in the data folder when there is none. Horizon needs one of these accounts to own Minecraft: Java Edition, as its Launch API asks.

## Third-party assets
Inter (SIL OFL 1.1) and Lucide icons (ISC) are bundled in `vortexmc/ui/assets/`; their licenses are in `THIRD_PARTY_LICENSES/`.
