"""First-run setup state: which step the player is on, and whether the setup is finished.

States: `new` (never touched), `running` (started, maybe resumed after a restart), `done` (finished or skipped; never
shown again until the player runs it again from Settings). The state lives in config.json under `onboarding`, so it
travels with the settings when the data folder moves. A copy of VortexMC that already has instances or accounts from
before this feature existed counts as done, so existing players never see a welcome screen.
"""
from __future__ import annotations

from typing import Callable

from ..core.config import ONBOARDING_STEPS as STEPS, ConfigStore
from ..core.errors import ValidationError


class Onboarding:
    def __init__(self, config: ConfigStore, has_data: Callable[[], bool]):
        self.config, self.has_data = config, has_data

    def _write(self, **patch) -> dict:
        return self.config.update({"onboarding": patch})["onboarding"]

    def view(self) -> dict:
        cur = self.config.get()["onboarding"]
        if cur["state"] == "new":
            try:
                existing = self.has_data()
            except Exception:    # unreadable data must not trap someone in a wizard
                existing = True
            if existing:
                cur = self._write(state="done", skipped=True)
        return {"state": cur["state"], "step": cur["step"], "steps": list(STEPS), "skipped": cur["skipped"],
                "show": cur["state"] != "done"}

    def set_step(self, step: str) -> dict:
        if step not in STEPS:
            raise ValidationError("Unknown setup step")
        self._write(state="running", step=step, skipped=False)
        return self.view()

    def finish(self, skipped: bool = False) -> dict:
        self._write(state="done", step="welcome", skipped=bool(skipped))
        return self.view()

    def restart(self) -> dict:
        self._write(state="running", step="welcome", skipped=False)
        return self.view()
