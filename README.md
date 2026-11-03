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

Without them the related features show a "not configured" state.

## License

MIT, see `LICENSE`.

## Microsoft sign-in

Optional until M13: sign-in works, but a missing or failed one never stops anything, Horizon included. That account then starts the game unauthenticated. Set `VORTEX_OWNER_GATE=1` in the environment to try the owner gate.

VortexMC needs your own Azure app. The client ID is not a secret, but it is never committed.

1. In [Microsoft Entra > App registrations](https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade), choose **New registration**.
   Do not use Minecraft, Mojang, Microsoft or Xbox in the name. Account type: **Personal Microsoft accounts only**. No redirect URI.
2. Under **Authentication**, set **Allow public client flows** to **Yes**, then save. No client secret and no API permissions: VortexMC asks for `XboxLive.signin offline_access` at sign-in.
3. Submit the Application (client) ID and Directory (tenant) ID at <https://aka.ms/mce-reviewappid>. Mojang reviews weekly. Until it approves the app, sign-in stops at the Minecraft step with a message saying so.
4. Put the client ID in `VORTEX_MS_CLIENT_ID` (environment or `.env`) or `microsoft_client_id` in `config.local.json`.

Sign-ins are kept in the system keychain (`keyring`), or in a private `tokens.json` in the data folder when there is none. Horizon needs one of these accounts to own Minecraft: Java Edition, as its Launch API asks.
