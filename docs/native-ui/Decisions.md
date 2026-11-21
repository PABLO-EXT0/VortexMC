
## Orchestrator, 2026-11-21 14:20
- Owner saw a build running for ~4 h. Cause: two slots ran 3 vx-ui rustc (~13 GB) with ~0.7 GB RAM free and ~21 GB swap in use, so every compile thrashed. Went back to ONE cargo slot in `/tmp/claude-1000/cb.sh` (still no memory cap, still unlimited otherwise): one 10 GB compile at full speed beats three in swap.
