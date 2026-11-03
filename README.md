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
