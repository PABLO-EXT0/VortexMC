"""A zip of an instance's config folder, taken before its loader changes."""
from __future__ import annotations

import logging
import time
import zipfile
from pathlib import Path

from ..core.errors import FileSystemError

log = logging.getLogger(__name__)

KEEP = 10


def backup_config(instance_dir: Path, game_dir: Path, note: str) -> Path | None:
    """Zip game_dir/config into instance_dir/backups. None when there is nothing to save."""
    config = game_dir / "config"
    files = [p for p in config.rglob("*") if p.is_file()] if config.is_dir() else []
    if not files:
        return None
    folder = instance_dir / "backups"
    safe = "".join(c if c.isalnum() or c in "-._" else "_" for c in note)[:60]
    target = folder / f"config-{time.strftime('%Y%m%d-%H%M%S')}-{safe}.zip"
    try:
        folder.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:
            for f in files:
                z.write(f, f.relative_to(game_dir).as_posix())
        for old in sorted(folder.glob("config-*.zip"))[:-KEEP]:
            old.unlink(missing_ok=True)
    except OSError as e:
        raise FileSystemError(f"Could not back up the config folder: {e}") from e
    return target
