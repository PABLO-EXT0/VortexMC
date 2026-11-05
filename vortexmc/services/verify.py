""""Verify files": one read-only integrity report for an instance, kept so the page can show it again.

Game files (client, libraries, loader files, assets) are hashed against Mojang's lists (`Repair.check_files`) and the
mods VortexMC installed are compared with the hash recorded at install time (`Provenance.drift`). Nothing is changed
or downloaded; the Repair button does the fixing.
"""
from __future__ import annotations

import time

from ..core.audit import AuditLog
from ..core.fsutil import read_json, write_json
from ..core.tasks import Task
from .instances import Instances
from .provenance import Provenance
from .repair import Repair


class Verifier:
    def __init__(self, instances: Instances, repair: Repair, provenance: Provenance, audit: AuditLog | None = None):
        self.instances, self.repair, self.provenance, self.audit = instances, repair, provenance, audit

    def _file(self, instance_id: str):
        return self.instances.game_dir(instance_id).parent / "verify.json"

    def run(self, instance_id: str, task: Task) -> dict:
        instance = self.instances.get(instance_id)
        files = self.repair.check_files(instance_id, task)
        task.update(0.96, "Comparing mods with what was installed")
        mods = self.provenance.drift(instance_id, task) if instance.get("type") != "horizon" else {"checked": 0, "modified": [], "modified_count": 0, "unverified": 0}
        report = {"at": time.time(), "files": files, "mods": mods,
                  "ok": files["installed"] and not files["damaged_count"] and not mods["modified_count"]}
        try:
            write_json(self._file(instance_id), report)
        except Exception:   # the report is a convenience; the answer still reaches the task
            pass
        if self.audit:
            self.audit.record("verify", instance=instance_id, damaged=files["damaged_count"], modified=mods["modified_count"])
        task.update(1.0, "Done")
        return report

    def last(self, instance_id: str) -> dict | None:
        self.instances.get(instance_id)
        data = read_json(self._file(instance_id))
        return data if isinstance(data, dict) and "files" in data else None
