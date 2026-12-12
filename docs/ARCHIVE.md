# The Python version

VortexMC was first written in Python (a pywebview window with a JavaScript interface). That code is no longer in this
tree. It lives on the branch `python-archive` of this repository, at the last commit that still had it.

All rights reserved, as for the rest of VortexMC (see `LICENSE`). The branch is kept as a record. It is not maintained, is
not built by CI and is not licensed for reuse.

What still points at it:

- Comments such as `(updater.py)` or `test_horizon.py` in the Rust sources name the Python module a piece of code was
  ported from. Look them up on the branch.
- `tests/golden_bridge/` and `tests/golden/` hold replies recorded from the Python original. Rust tests compare against
  them; re-recording needs the branch.
- Tests that ran the Python code at run time (the "oracle" tests and the Python fake servers) were removed with the tree.
- `docs/rust-rewrite/` and `docs/native-ui/` ledgers still list Python files as the source of each row.
