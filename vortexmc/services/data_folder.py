"""The data folder setting behind the first-run step and Settings. See core/datadir.py for how the pointer works."""
from __future__ import annotations

import os
from pathlib import Path

from ..core import datadir
from ..core.errors import ValidationError


class DataFolder:
    def __init__(self, root: Path, base: Path | None = None):
        self.root = Path(root)
        self.base = Path(base) if base is not None else datadir.os_default_dir()

    @staticmethod
    def locked() -> bool:
        """--home and VORTEXMC_HOME decide the folder; the app cannot change it."""
        return bool(os.environ.get("VORTEXMC_HOME"))

    def view(self) -> dict:
        locked = self.locked()
        chosen = None if locked else datadir.read_pointer(self.base)
        same = chosen is not None and chosen.resolve() == self.root.resolve()
        return {"path": str(self.root), "default_path": str(self.base), "locked": locked,
                "is_default": self.root.resolve() == self.base.resolve(),
                "pending": str(chosen) if chosen is not None and not same else None}

    def apply(self, picked: str | Path) -> dict:
        """Use the picked folder from the next start. Returns the new view (pending is set)."""
        if self.locked():
            raise ValidationError("The data folder was set when VortexMC was started and cannot be changed here.")
        target = datadir.choose_target(picked, self.root)
        datadir.carry_config(self.root, target)
        datadir.write_pointer(self.base, target)
        return self.view()

    def reset(self) -> dict:
        """Go back to the default folder from the next start."""
        if self.locked():
            raise ValidationError("The data folder was set when VortexMC was started and cannot be changed here.")
        if self.root.resolve() != self.base.resolve():
            self.base.mkdir(parents=True, exist_ok=True)
            datadir.carry_config(self.root, self.base)
        datadir.clear_pointer(self.base)
        return self.view()
