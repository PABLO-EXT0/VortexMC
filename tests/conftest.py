import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from vortexmc.core.context import AppContext  # noqa: E402


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    for var in ("VORTEXMC_HOME", "VORTEX_MS_CLIENT_ID", "VORTEX_CF_API_KEY"):
        monkeypatch.delenv(var, raising=False)


@pytest.fixture
def ctx(tmp_path):
    return AppContext.create(tmp_path / "home")
