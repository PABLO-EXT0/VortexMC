# Golden bridge recordings

Recorded from the Python `Api` by a script kept on branch `python-archive` (`tools/rust_ledger/record_golden.py` there) (fresh temp data dir, fake user home, login name
`vxtester`, no network, `VORTEX_MS_LOGIN=0`, in-memory token store).

Each `<method>.json` is a list of `{case, args, response, ms}`:

- `validation:<arg>=<value>`: that required argument given as `null` or a wrong type, the others as `"x"`.
- `happy:<n>` / `happy:no_args`: curated inputs (`CASES` in the recorder) or a no-argument call.

Normalisation applied before writing, which a Rust comparison must apply too: the data dir path becomes `<HOME>`, the
fake user home `<USER_HOME>`, and numeric values under `started, finished, created, updated, time, at, ts, mtime`
become `"<time>"`. Compare with key order ignored and types strict (PLAN.md section 7). Random ids (task ids, account
ids) are left as recorded; compare them by shape, not value.

The Python original that made them is on branch `python-archive`; run its recorder there to re-record.
