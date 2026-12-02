# 08 — Lead handoff (2026-12-02)

The outgoing lead's handoff to the next one. The ledger (`05-LEDGER.md`) stays the record of what is
done; this file says where the work stands, what went wrong in how it was led, and the plan. Read
AGENTS.md, `00`, `01`, `04` and the ledger before acting on it.

## 1. Where things stand

| Plan milestone | State |
|---|---|
| X1 to X8, X10 | done (X10, the launcher, done ahead at the owner's direction) |
| **X9 gameplay at the FPS goal** | in progress: two titles reach gameplay, neither at its goal |
| **R3 run-in-place parity in the harness** | not started |
| **L4 web lane** | not started ("on request") |
| PS5 libraries (W-PSML, W-AUDIO5, W-NP5, W-DIALOG5) | proposed only; sized from GTA VI's import diff, untouched since the PS5 test title became Tetris |

**Titles:**

- **Hyperdimension Neptunia (PS4, C-lift):** reaches its first battle. **About 6 fps on a quiet
  machine** (6.09 on main `0edcebd`). It was about 0.6 at the start of 2026-12-01.
- **Tetris Forever (PS5, C-lift):** reaches Time Warp's Score Attack. **About 21 fps** (20.85 on main;
  G38). An earlier 29.4 was a single run that never reproduced.
- **Every other PS4 title:** shell only (metadata and icon). Senran Kagura Burst Re:Newal was built and
  started from the launcher (W-X10), and stops on missing imports.

**The owner can't play anything yet.** The reasons, in order: speed (above); only two titles brought
up; shader coverage (about 240 of 1,615 PS4 programs still don't translate: loops, compute,
`image_store`); and a physical pad's buttons are unproven (G5).

## 2. What went wrong under this lead

The owner's verdict (2026-12-02): the ledger and remaining work were poorly managed, and the project
is no better off than 24 hours before. The specific failures:

1. **One title, one track.** Every agent for the last day worked on X9 speed for Neptunia. R3, L4,
   the PS5 libraries and new titles had no agent at any point, though nothing blocked them.
2. **The machine was serialised.** "Quiet machine" was needed for one *measurement*, but was applied
   to whole waves: agents queued for 25-minute quiet turns while the second GPU stood idle.
   Correctness runs (bring-up of new titles, device suites, R3 traces) could have run beside them all
   along (AGENTS.md says so).
3. **Trial and error, not diagnosis.** Waves picked a cost, built a fix, and measured: W-BATCH (c)
   gave +4%, the overlap work +1.3% (and was not merged). **What actually paces Neptunia was found
   only at the end of the day:** 62 ms of a 167 ms frame is the import round trip between the lifted
   image and the host (sampler and benchmark, `wave-sampler`, BATCH.md). That profile should have
   come first.
4. **Numbers from single runs.** Tetris's 29.4 fps was reported as its speed from one run and later
   retracted (G38).
5. **No plan past FPS.** The ledger had no sequence for what follows X9.

## 3. Work in flight

- **`wave-sampler`** (worktree `D:\Projects\psxrs-sampler`). Its agent was stopped by the owner at
  handoff. `1b30c67` is the last gated commit. `19bb4b6` is a WIP commit, **ungated**, holding the
  unfinished option C exactly as the agent left it: gate it or discard it first. It was building
  **option C** from BATCH.md. Each guest thread gets a shared-memory slot and its own host
  worker, both sides spin briefly and then wait, and the pipes, the reader and the main loop go. The
  target is under 5 µs a round trip, from 34 to 42. **Expected saving: 55 to 60 ms of Neptunia's
  167 ms frame.** The approved conditions:
  - bounded spinning;
  - callbacks, thread exit, a fault mid-call and quitting with calls in flight, each tested;
  - a protocol version bump;
  - benchmark first;
  - relinked *copies* of both packages, never main's;
  - title runs only when the owner's machine is free.
  The sampler (`PSXRS_LIFT_SAMPLE`) and the benchmark (`PSXRS_LIFT_BENCH=1`) on that branch are
  ready to merge.
- **`wave-overlap`** (`d049ac3`): two batches in flight with deferred end-of-pipe writes. It's exact
  (device suite and 300 scenes pass), but **not merged:** Tetris ran 5 to 10% slower twice, outside
  the renderer, and the cause was never found. Re-measure it after C, since C changes the time
  outside the renderer.
- **Leftover worktrees:** `psxrs-overlap-main` and `psxrs-overlap-rel` (detached release hosts) can
  be removed. Remove their junctions first (`dir /AL /S`), then the worktree. `psxrs-x6` is the gate
  worktree.
- **Old branches with unmerged work, kept:** `wave-g12`, `wave-shaders-buffers-wip`,
  `wave-buffers-step3-wip`.

## 4. The plan: parallel tracks

Run these at the same time, one agent per track. Use both GPUs for correctness work, and keep a
single quiet slot only for the final speed measurement of a change. **Never start on a GPU where the
owner's game runs.**

### A. X9 speed (Neptunia, Tetris): diagnose first, then build
1. Finish C (in flight). Measure it with the benchmark, then quiet title runs.
2. **Profile before choosing the next fix:** run the sampler on the *host* side of
   `sceGnmSubmitCommandBuffers`, the other 56 ms, so the next target comes from a profile, not a
   guess.
3. Prefer deterministic measures (the benchmark, per-frame counters, replays) to 25-minute title
   runs. A title run confirms a change; it isn't how one is chosen.
4. **Each title's FPS goal must be written in the ledger** (the title's own frame rate on console,
   from a reference capture, not invented), so X9 has a finish line.

### B. R3 run-in-place, the second backend
- Run-in-place executes the title's own x86 in the host process (R1, R2 and X4: inFAMOUS ran to
  `main` with 663 calls, the same on both backends, and no differences).
- **Hypothesis, unverified:** it doesn't pay C-lift's cross-process import round trip, so for
  import-heavy titles it may be the faster backend. Test this with the round-trip benchmark's title
  on both backends before building on it.
- **Steps:**
  1. Neptunia through run-in-place to its first flip.
  2. `play.py` scenarios naming the backend.
  3. The same route on both backends (X9's line).
- It can run on the second GPU beside track A.

### C. Title coverage (PS4)
- **A census run of every title under `P:\Games\PS4\DUMPS`:** build it, run it to its first stop,
  and record the stop (import, shader or fault) in one table. This is cheap, parallel, and it ranks
  the missing imports and shader features by how many titles they block.
- **Shader coverage:** a structurizer for loops (135 programs were refused at X7), compute and
  `image_store`, judged against the census.
- Bring up the next title with the fewest blockers to gameplay, the same loop as W-BRINGUP.

### D. PS5 libraries (W-AUDIO5, W-DIALOG5, W-NP5, W-PSML)
- Build them from GTA VI's static import diff (BRINGUP5.md §456 to §459), with unit tests per
  function. No title build is needed to write them.
- Verify through Tetris where it calls them, and through GTA VI only when the owner allows its long
  build (the PS5 test title is Tetris; no multi-hour builds of one game).
- W-NP5 answers offline; no online services.

### E. L4 web lane
- The ledger says "on request", and **the owner has now raised it.** Confirm the scope with the
  owner, then start.
- The wasm lowering exists (L2) but has never executed (G4). Its first slice: run L2's output in
  Chrome on the synthetic corpus, then a title's headless boot.
- Web runs keep nxrs's GPU safety rules (one Chrome game at a time, on the second GPU).

### F. Gap rows
- Triage G3 to G39 into the tracks above. Most belong to A or C (G28 to G31 are vertex-stream
  features, G35 sRGB display, G5 the physical pad).
- **G5 decides whether the owner can actually play,** so it goes early.

## 5. Rules that bit this lead (full text in AGENTS.md, `00`, `04`)

- Edit repository files only with Edit and Write; no sed or scripts. End processes by PID, never by
  image name.
- Roll follow-on work into existing ledger rows; don't add new wave rows. The owner measures progress
  by rows closing.
- Scripts live in `scripts/` with tests; delete raw logs once their numbers are written; no evidence
  folders.
- Test runs block the owner's input and close their own windows. Never run beside the owner's game.
- Gate every merge in `psxrs-x6`: fmt, clippy `-D warnings`, `cargo test --workspace`, and the script
  tests with `PYTHONDONTWRITEBYTECODE=1`. Then `git merge --no-ff` on main and push.
- Commits use the configured identity with the session's `Co-Authored-By` trailer.
- The ledger `docs/32` in nxrs is shared with another session: diff it, and stage only your own hunks.
