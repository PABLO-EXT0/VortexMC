"""Bridge methods for the compatibility checker, repair and crash notes. Mixed into Api."""
from __future__ import annotations

import logging

from .api_util import bridge, require_int, require_str
from .core.errors import ValidationError
from .services.game import GameServices

MAX_IDS = 200
log = logging.getLogger(__name__)


def _iid(value) -> str:
    return require_str(value, "instance_id", max_len=64)


class HealthApi:
    _ctx = None
    _game: GameServices = None

    def _recheck(self, iid: str) -> None:
        """Look at the instance again after a repair, so a badge like \"Needs repair\" clears (or changes) by itself:
        check() tells the UI through the 'health' event when the answer is different. Never fails the repair."""
        try:
            self._game.health.check(iid)
        except Exception as e:
            log.info("Could not re-check %s after a repair: %s", iid, e)

    @bridge
    def check_health(self, instance_id):
        """Problems found in an instance (local files only, fast). Also starts the background scan."""
        iid = _iid(instance_id)
        report = self._game.health.check(iid)
        self._game.health.refresh_async(iid)
        return report

    @bridge
    def health_summaries(self, instance_ids):
        """{instance_id: {worst, counts, checked} | null}: the last known answer, for cards and the launch button."""
        if not isinstance(instance_ids, list) or len(instance_ids) > MAX_IDS or not all(isinstance(i, str) for i in instance_ids):
            raise ValidationError("instance_ids must be a list of ids")
        return self._game.health.summaries([i[:64] for i in instance_ids])

    @bridge
    def fix_health_issue(self, instance_id, finding_id, fix_index):
        return self._game.fixes.apply(_iid(instance_id), require_str(finding_id, "finding_id", max_len=32),
                                      require_int(fix_index, "fix_index", 0, 20))

    @bridge
    def ignore_health_issue(self, instance_id, finding_id, reason):
        return self._game.health.ignore(_iid(instance_id), require_str(finding_id, "finding_id", max_len=32),
                                        require_str(reason, "reason", max_len=200))

    @bridge
    def unignore_health_issue(self, instance_id, finding_id):
        return self._game.health.unignore(_iid(instance_id), require_str(finding_id, "finding_id", max_len=32))

    @bridge
    def repair_instance(self, instance_id):
        """Check every game file against Mojang's hashes and re-download only the bad ones. A task; cancellable."""
        iid, repair = _iid(instance_id), self._game.repair
        name = self._game.instances.get(iid)["name"]

        def work(t):
            try:
                return repair.verify(iid, t)
            finally:
                self._recheck(iid)   # also after a stop half way: whatever was fixed so far counts
        return self._ctx.tasks.start(f"Repairing {name}", work).to_dict()

    @bridge
    def reinstall_loader(self, instance_id):
        iid, repair = _iid(instance_id), self._game.repair
        name = self._game.instances.get(iid)["name"]

        def work(t):
            try:
                return repair.reinstall_loader(iid, t)
            finally:
                self._recheck(iid)
        return self._ctx.tasks.start(f"Reinstalling the loader in {name}", work).to_dict()

    @bridge
    def reset_instance_config(self, instance_id):
        """Back up config/ and empty it. Returns {backup, name}; restore_instance_config undoes it."""
        iid = _iid(instance_id)
        res = self._game.repair.reset_config(iid)
        self._recheck(iid)
        return res

    @bridge
    def restore_instance_config(self, instance_id, backup):
        iid = _iid(instance_id)
        res = self._game.repair.restore_config(iid, require_str(backup, "backup", max_len=120))
        self._recheck(iid)
        return res
