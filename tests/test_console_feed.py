"""The console's memory: lines survive the page closing, and missed lines are replayed in order. Runs in node."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

FEED = Path(__file__).resolve().parent.parent / "vortexmc/ui/js/console_feed.js"
SCRIPT = r"""
import { createFeed, mergeLines, KEEP } from %s;
const l = (a, b = a) => Array.from({ length: b - a + 1 }, (_, i) => ({ seq: a + i, level: 'INFO', text: `line ${a + i}` }));
const seqs = (lines) => lines.map((x) => x.seq);
const out = {};
const start = { lines: [], last: 0 };
let s = mergeLines(start, l(1, 3)); s = mergeLines(s, l(3, 5));
out.dedupe = seqs(s.lines);
s = mergeLines(s, l(1, 2));
out.restart = seqs(s.lines);
out.gap = mergeLines({ lines: l(1, 3), last: 3 }, l(6, 7)).gap;
out.no_gap = mergeLines({ lines: l(1, 3), last: 3 }, l(4)).gap;
out.late_history = seqs(mergeLines(mergeLines(start, l(501, 502)), l(1, 502), { replay: true }).lines).length;
out.cap = mergeLines(start, l(1, KEEP + 10)).lines.length;

let backend = l(1, 10);
const asked = [];
const tick = [];
const feed = createFeed({ fetch: async (id, after) => { asked.push(after); return backend.filter((x) => x.seq > after); }, isLive: () => true,
  every: (fn) => { tick.push(fn); return 1; }, stopEvery: () => { tick.length = 0; } });
let seen = [];
const off = await feed.attach('a', (lines) => { seen = lines; });
out.first = seen.length;
off();
feed.push('a', l(11, 12));                  // the page is closed: lines still land
backend = l(1, 20);
out.closed_kept = feed.lines('a').length;
const off2 = await feed.attach('a', (lines) => { seen = lines; });
out.back = seqs(seen).at(-1);
out.back_no_dupes = new Set(seqs(seen)).size === seen.length;
backend = l(1, 25);                          // an event was dropped: the timer repairs it
await tick[0]();
await new Promise((r) => setTimeout(r, 5));
out.resynced = seqs(seen).at(-1);
backend = l(1, 30);
feed.push('a', l(29, 30));                   // a hole in live lines: replayed from the start of what is known
await new Promise((r) => setTimeout(r, 5));
out.hole_filled = seqs(seen).length;
backend = l(1, 2);
feed.reset('a');                              // a new run counts from 1
await new Promise((r) => setTimeout(r, 5));
out.reset = seqs(seen);
off2();
out.timer_stopped = tick.length;
console.log(JSON.stringify(out));
"""


@pytest.fixture(scope="module")
def result(tmp_path_factory):
    if not shutil.which("node"):
        pytest.skip("node not installed")
    script = tmp_path_factory.mktemp("feed") / "t.mjs"
    script.write_text(SCRIPT % json.dumps(FEED.as_uri()), encoding="utf-8")
    return json.loads(subprocess.run(["node", str(script)], capture_output=True, text=True, timeout=30, check=True).stdout)


def test_merge_rules(result):
    assert result["dedupe"] == [1, 2, 3, 4, 5]
    assert result["restart"] == [1, 2]
    assert result["gap"] is True and result["no_gap"] is False
    assert result["late_history"] == 502      # history arriving after newer live lines is kept
    assert result["cap"] == 5000


def test_lines_survive_the_page_closing(result):
    assert result["first"] == 10
    assert result["closed_kept"] == 12        # kept while nothing was showing them
    assert result["back"] == 20 and result["back_no_dupes"]


def test_missed_lines_are_replayed(result):
    assert result["resynced"] == 25           # a dropped event cannot stall the console
    assert result["hole_filled"] == 30


def test_a_new_run_replaces_the_old_lines(result):
    assert result["reset"] == [1, 2]
    assert result["timer_stopped"] == 0
