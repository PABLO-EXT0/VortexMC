"""The player's saved skins: a picture, a name and the arm style, kept under skins_saved/ whatever the account type.

A saved skin is only a stored PNG (checked like any skin) the page can apply to any profile with upload_skin.
"""
from __future__ import annotations

import base64
import re
import secrets
import time
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError
from ..core.fsutil import read_json, write_bytes, write_json
from ..core.security import safe_join
from .local_skins import check_png_skin, check_variant

MAX_SAVED = 200
ID = re.compile(r"^[0-9a-f]{12}\Z")


class SavedSkins:
    def __init__(self, folder: Path):
        self.folder = folder

    def _index(self) -> list[dict]:
        rows = read_json(self.folder / "index.json")
        return [r for r in rows if isinstance(r, dict) and ID.match(str(r.get("id")))] if isinstance(rows, list) else []

    def list(self) -> list[dict]:
        out = []
        for row in self._index():
            try:
                out.append({**row, "data": base64.b64encode((self.folder / f"{row['id']}.png").read_bytes()).decode()})
            except OSError:
                continue
        return out

    def save(self, name: str, data: str, variant: str) -> dict:
        png, variant, name = check_png_skin(data), check_variant(variant), " ".join(str(name).split())[:40]
        if not name:
            raise ValidationError("Give the skin a name")
        rows = self._index()
        if len(rows) >= MAX_SAVED:
            raise ValidationError(f"You can keep {MAX_SAVED} saved skins; delete one first")
        row = {"id": secrets.token_hex(6), "name": name, "variant": variant, "saved": int(time.time())}
        write_bytes(safe_join(self.folder, f"{row['id']}.png"), png)
        write_json(self.folder / "index.json", [*rows, row])
        return row

    def delete(self, skin_id: str) -> None:
        rows = self._index()
        if not ID.match(str(skin_id)) or not any(r["id"] == skin_id for r in rows):
            raise NotFoundError("That saved skin does not exist")
        write_json(self.folder / "index.json", [r for r in rows if r["id"] != skin_id])
        safe_join(self.folder, f"{skin_id}.png").unlink(missing_ok=True)
