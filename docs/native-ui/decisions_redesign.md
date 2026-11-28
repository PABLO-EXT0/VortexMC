# Overnight decisions (2026-11-29)

Owner, before sleeping: "Approve anything that needs my approval, finish the project and the rest of the rust rewrite and do not
push to main yet. Anything that comes before pushing to main you may take the decision and log it."

One entry per decision: what, why, how to undo.

## Coordinator

1. **Nothing is pushed, and local `main` is not touched.** The work ends on a branch ready to fast-forward, so you can check
   it first. Undo: nothing to undo.
2. **Stage 5 screenshots stay approved; screenshots made overnight count as approved by me.** They are listed in the report for
   you to recheck. Undo: ask for changes.
3. **Order: stage 6 checks, then the rest of the rewrite, then one app build.** One build instead of two.
4. **VM is off, so RAM caps are** `MemoryHigh=14G MemoryMax=17G MemorySwapMax=8G`, `-j 2`. Caps stay because two uncapped runs
   crashed the app.
5. **The Python tree is not removed from the main line.** `docs/rust-rewrite/CUTOVER.md` wants every row verified first, and the
   Windows build and upgrade have never run. Removal, if it can be made to pass, goes on its own branch for you to take or leave.
6. **No release, no version change, no packaging upload.** A version bump pushed to `main` publishes to users.
7. **Left for you:** Slint registration, rewriting website commit `4012bf3` (force push), Windows 11 testing.

