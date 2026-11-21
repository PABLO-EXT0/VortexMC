
## Orchestrator, 2026-11-21 14:20
- Owner saw a build running for ~4 h. Cause: two slots ran 3 vx-ui rustc (~13 GB) with ~0.7 GB RAM free and ~21 GB swap in use, so every compile thrashed. Went back to ONE cargo slot in `/tmp/claude-1000/cb.sh` (still no memory cap, still unlimited otherwise): one 10 GB compile at full speed beats three in swap.

## Orchestrator, 2026-11-21 15:20
- Owner said new builds must slow down because the VM starts in 10 min. `cb.sh`: 8 jobs, one slot, a new cargo starts only when 10 GB RAM is available (waits otherwise). Builds already running are left alone. Reverts the "unlimited" setting until the owner says otherwise.

## Orchestrator, 2026-11-21 15:50
- Owner starting the VM: `cb.sh` tightened to 4 jobs, a new cargo starts only with 12 GB RAM available. Running builds untouched. Sessions told (queued) to batch edits and build once per pass.

## Orchestrator, 2026-11-21 16:05
- VM is open (about 7 GB free). `cb.sh`: new cargo starts with 6 GB available and runs under MemoryHigh=7G, 4 jobs, one slot. Expect slower vx-ui compiles (an earlier 5 GB cap took hours, 7 GB should be milder; revisit if a build exceeds ~40 min).
