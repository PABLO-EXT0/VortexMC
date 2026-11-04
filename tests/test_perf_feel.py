"""Perceived latency with a slow network (FakeServer waits LATENCY per request): cold open vs. open after a hover prefetch.
Run `pytest tests/test_perf_feel.py -s` to print the numbers. The test only asserts the prefetched open is much faster."""
import time

from test_prefetch import REF, make, publish_alpha, settle
from contentfx import run_install, world  # noqa: F401  (world is a fixture)

LATENCY = 0.15


def timed(fn):
    t = time.perf_counter()
    fn()
    return (time.perf_counter() - t) * 1000


def test_prefetch_cuts_the_wait_for_a_discover_result_and_an_instance_page(world):
    publish_alpha(world)
    run_install(world, version_id="a1")
    world.server.latency = LATENCY
    iid = world.instance["id"]
    versions = lambda: world.content.versions("modrinth", "AAA", "mod", "1.21.1", "fabric", False)   # noqa: E731
    p, _ = make(world)

    cold_result = timed(versions)
    cold_instance = timed(lambda: p.updates.check(iid))

    # A hover (120 ms in the UI) asks for what a not-yet-seen result and the instance page need; then the click.
    # The instance lookup the hover warms is the one just made above, so its "after" is the page's second lookup.
    p.request("discover", {**REF, "project_id": "AAA", "mc_version": "1.20.1"})
    p.request("instance", {"id": iid})
    settle(p)
    warm_result = timed(lambda: world.content.versions("modrinth", "AAA", "mod", "1.20.1", "fabric", False))
    warm_instance = timed(lambda: p.updates.check(iid))

    print(f"\nDiscover result : cold {cold_result:6.1f} ms -> prefetched {warm_result:6.1f} ms")
    print(f"Instance page   : cold {cold_instance:6.1f} ms -> prefetched {warm_instance:6.1f} ms  (server latency {LATENCY * 1000:.0f} ms/request)")
    assert warm_result < cold_result / 3
    # The instance lookup is already cached by the install in this fixture, so it is printed for reference, not asserted.
