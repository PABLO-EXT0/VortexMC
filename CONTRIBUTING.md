# Contributing to VortexMC

Bug reports and focused pull requests are welcome. For a security problem, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## Set up

```bash
python -m venv .venv && source .venv/bin/activate    # Windows: .venv\Scripts\activate
pip install -r requirements-dev.txt
python -m playwright install chromium                # for the browser tests; they skip if it is missing
pytest
```

JavaScript checks need Node. Launch tests need a JDK. UI work: serve `vortexmc/ui` and open `/?mock=1`, which implements every bridge method.

## Before opening a pull request

- `pytest` and `ruff check vortexmc --select F,E9,B` pass, and `python -c "import vortexmc.api"` works.
- A new bridge method is called from the UI and validates its arguments. Every method returns `{ok, data}` or `{ok: false, error}`.
- Files stay under about 400 lines (a test checks).
- UI text goes through `t()` in `ui/js/i18n/en.json`. Design rules are in [docs/DESIGN.md](docs/DESIGN.md): tokens only, existing components only, every state designed.

## Rules that are not negotiable

- All path, archive, download, hash and redaction work goes through `vortexmc/core/security.py` and `services/download_hosts.py`. Treat every API answer, pack and imported file as hostile. Read [docs/SECURITY.md](docs/SECURITY.md).
- No `eval`, no `shell=True`, no `innerHTML` with outside text, nothing remote in the page.
- Never commit keys, tokens or personal paths. Secrets come from the environment or gitignored files.
- Never bundle Minecraft files, and respect the Minecraft EULA and the Modrinth and CurseForge terms.
- No code, assets, names or icons from other launchers.
- Dependencies are pinned. A change needs `pip-audit -r requirements.txt` and an update of `THIRD_PARTY_LICENSES` (`python tools/collect_licenses.py`).

By contributing you agree that your work is released under the project's license.
