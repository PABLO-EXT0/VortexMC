import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir

SCRIPT = """
import { createStore } from '%s';
const s = createStore({ a: 1, tasks: {} });
const seen = [], sel = [];
s.subscribe((n) => seen.push(n.a));
s.select((x) => x.tasks, (v) => sel.push(Object.keys(v).length));
s.set({ a: 2 });
s.set((x) => ({ a: x.a + 1 }));
s.set({ tasks: { t: 1 } });
const off = s.subscribe(() => seen.push('late')); off();
s.set({ a: 9 });
console.log(JSON.stringify({ seen, sel, a: s.get().a }));
"""


@pytest.mark.skipif(not shutil.which("node"), reason="node not installed")
def test_store_behaviour():
    url = (ui_dir() / "js" / "store.js").as_uri()
    res = subprocess.run(["node", "--input-type=module", "-e", SCRIPT % url], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr
    assert res.stdout.strip() == '{"seen":[2,3,3,9],"sel":[1],"a":9}'
