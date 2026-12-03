# W-X9 / 60FPS-PLAN — owner-requested planning audit

## Brief

Produce `docs/09-60FPS-PLAN.md`: an implementable, source-backed sequence toward sustained
1080p60 active gameplay in PS4 Neptunia x Senran Kagura and PS5 Tetris Forever. Base: `58a412c`;
branch: `wave-60fps-plan`; worktree: `D:\Projects\psxrs-60fps-plan`. This fresh audit owns only
this document and the plan. No source, tests, configuration, ledger, or other worktree edits.
No subagents, builds, benchmarks, GPU/window/title runs, or background processes.

## Questions to settle

1. Which repeated allocation, read, preparation, recording and synchronization costs have concrete
   removable causes, and which first two patches can be delegated immediately?
2. Which existing caches and import fixes already solve proposed work? Which timing samples actually
   represent active play, and which are tutorial or game-over evidence?
3. How should descriptor/resource lifetimes and completion tracking support safe submission overlap?
   What explains the prior overlap candidate's regression sufficiently to choose a bounded next step?
4. Which PS5 clears require a flush, and which can retain command order in one recording?
5. What lifted dispatch improvements remain valid after tail-call and exception corrections? What
   must native graphics establish before it can compete with C-lift?
6. What dependency graph, ownership, numeric correctness/performance gates and rollback rules turn
   this into implementation work rather than an open-ended profiling assignment?

## Expected documents and evidence sources

- This wave document first; then `docs/09-60FPS-PLAN.md`, including a patch table and ready briefs.
- Read first: AGENTS, docs/00, docs/04, docs/01 X9/R3/L4, docs/05, docs/08 and relevant docs/02.
- Read BATCH, READS, TETRIS, X7, PLAYER, STREAMS, LIFT5/6/7 and R3 wave evidence and current source.
- Inspect overlap `d049ac3` at `D:\Projects\psxrs-overlap` and native graphics `0ba5ae5` at
  `D:\Projects\psxrs-native-graphics`, read-only. References under `D:\Projects` supply design
  facts only, never transcribed code.
- Verify preserved title results under `D:\Projects\psxrs\target\accepted-sampler\build\play`;
  accepted R3 output is under `D:\Projects\psxrs\target\accepted-r3\target`.

## Review checks

- Exact cited source paths/functions exist at the named revision; distinguish current, historical,
  unmerged and proposed behavior. Every numeric claim points to existing evidence.
- No nested-timer double counting, summed speculative savings, tutorial-as-combat or game-over-as-play.
- Shared semantics remain single-source; no skipped work, reduced resolution or title-specific bypass.
- At least two patches have precise ownership, algorithms, tests, acceptance and stop conditions.
- Resource plan: lead grants one GPU workload across both cards and one heavy CPU slot; no idle-GPU
  self-allocation and no whole-machine quiet wait. Planning itself performs no GPU runs.
- Inspect document diff and path references. No Rust/Python gate for these doc-only changes.
- Before committing only these documents: inspect git status, diff and log -10; use configured identity,
  own branch, no push. Final report: Built, Tests, Verified, Unproven, Slips, Questions.

## Outcome

Completed `docs/09-60FPS-PLAN.md`: executive decision, verified baseline distinctions, both console
path maps, prioritized patch tables, two ready delegation briefs, dependency/ownership/resource plan,
bounded decision measurements and sustained active-play acceptance criteria.

### Built

- P01 restores the existing shared watch helper at the PS5 resource call site. Fresh source/history
  review found `Sources::in_memory` still does full reads and sets `stamp: None` at `58a412c` and
  at `54c74f7`, contrary to the merged-PS5-watch description in READS/ledger. `ffe4a31` disabled
  that call site. The accepted active Tetris output shows 4,361 ms of texture reads in a 251-frame
  progress row, consistent with current code. No ledger correction was made by this audit.
- P02 gives descriptor pools completion-owned arenas; P03 reuses immutable samplers/views. The
  remaining sequence covers preparation, bounded overlap, counted clears, present ownership,
  generated dispatch and a conditional native candidate, with rollback and correctness contracts.
- C-lift stays primary; shared HLE/GPU semantics remain single-source. No promised sum of savings.

### Tests

Document-only review: source-path/function checks, historical revision inspection, artifact reads,
capture inspection and git diff/whitespace review. No Rust/Python full gate, builds, benchmarks,
GPU/window/title runs or background processes. Implementation acceptance tests are future briefs,
not tests executed by this audit.

### Verified

- Planning worktree started clean on `wave-60fps-plan`, HEAD `58a412c`.
- Overlap worktree clean at `d049ac3`; native graphics worktree clean at `0ba5ae5`, both read-only.
- Read accepted Neptunia/Tetris run metadata, results and representative timing rows. Opened
  Neptunia `130-watch.png` (Basic Controls 1, page 1/5), Tetris `080-watch.png` (falling piece)
  and `100-watch.png` (GAME OVER). The plan excludes tutorial/game-over from active acceptance.
- Read native probe beginning and final imports: device bus04, changing allocation-like arguments
  at the repeated lock/unlock callers; no established diagnosis or native speed inference.
- Reference files read at pinned shadPS4Plus/AnyPS5 commits had no local changes. No transcription.

### Unproven

All prospective patch gains, sustained active 1080p60, free-combat controls, native first flip and
performance parity, physical-pad acceptance and broader game coverage. The plan specifies the
implementation and bounded gates needed to settle these, rather than claiming closure.

### Slips

None. Only the two assigned documents were edited. No delegation or resource allocation occurred.

### Questions

None blocking the plan. Lead action: accept and delegate P01/P02, reconcile the PS5-watch history,
and assign subsequent ownership/resource grants under docs/04. No owner choice is needed to begin.
