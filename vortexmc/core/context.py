"""AppContext: the one object services and the bridge share."""
from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

from .config import ConfigStore, set_flag_dirs
from .events import EventBus
from .logging_setup import RingBufferHandler, setup_logging
from .paths import Paths, default_data_dir, project_root
from .secrets import Secrets
from .tasks import TaskManager


@dataclass
class AppContext:
    paths: Paths
    config: ConfigStore
    secrets: Secrets
    bus: EventBus
    tasks: TaskManager
    logs: RingBufferHandler

    @classmethod
    def create(cls, home: Path | None = None) -> "AppContext":
        paths = Paths(Path(home) if home else default_data_dir())
        paths.ensure()
        logs = setup_logging(paths.logs_dir)
        set_flag_dirs([project_root(), paths.root])
        config = ConfigStore(paths.config_file)
        config.load()
        bus = EventBus()
        return cls(paths=paths, config=config, secrets=Secrets([project_root(), paths.root]),
                   bus=bus, tasks=TaskManager(bus), logs=logs)
