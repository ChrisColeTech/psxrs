# R18-FL-LANE-ALIASES — prevent copied buffer aliases from losing writes

## Brief

First Light only, standing owner authority, same worktree/branch. Prepare source
while the compute-cache performance run executes; no concurrent GPU or heavy
build. Starting checkpoint `87ef4f2b`.

Source-confirmed risk (docs/18): a lane binding copied into scratch is copied
back whole. If another binding aliases that guest range, its writes or reads
can disagree with the separate scratch copy within the same dispatch. This
cannot be fixed merely by ordering the final copies.

Goal: eliminate silent incorrect execution. The first bounded correction is a
named lane refusal before recording any work when copied bindings overlap a
writable binding. The existing default renderer then uses the wave model,
which accesses shared guest memory by address. Read-only aliases and direct/
direct aliases keep their current path. This is a correctness fallback, not
a speedup or a claim that an observed picture fault comes from these aliases.
Canonical shared scratch binding can follow if live incidence makes fallback
costly.

Hypothesis: a tiny two-binding, one-invocation dispatch over two imported pieces
loses a direct write when a crossing copied binding is written back; the wave
model preserves both writes. Falsifier: the real lane fixture already preserves
them, or the proposed rejection happens after a write has executed.

## Expected files and verification

- Lane placement/copy planning and a small overlap predicate if needed.
- Focused CPU range-policy tests and an opt-in GPU fixture with split sections.
- This report.

Meaningful cases: copied/direct and copied/copied writable overlap, contained
and partial overlaps, adjacency, read-only aliases, empty ranges, bounded
arithmetic. Device fixture must reproduce the bad bytes before the fix, prove
refusal leaves memory untouched, then prove wave fallback writes correct bytes.
Both ICDs, sequential 120 s fixture bounds with PID/load logs and device-fault
stop rules; no tests during the running First Light workload.
Subsequent First Light run records actual fallback incidence and graphics;
no automatic claim that this fixes hair, halos or green patches.

## Built

Copy planning detects overlap when either binding is writable and either needs
scratch. It refuses by name before recording the dispatch; the default renderer
falls through to the wave model. Direct/direct, read-only and empty aliases stay
on the current path. Wrapped guest ranges refuse before placement arithmetic.

## Tests

The initial MoltenVK fixture failed before the fix: found `[11, poison, ...]`,
expected `[11, 22, ...]`. Refusal plus explicit wave fallback passed on both ICDs;
the fixture also asserts memory is untouched when the lane refuses. This tests
the binding refusal and fallback execution, not the full renderer routing.
The renderer's pre-existing route handles this refusal as any lane bind refusal.
CPU range-policy tests cover overlap direction, adjacency, emptiness, read-only/
direct aliases and overflow. Both copied/direct and copied/copied device cases
now pass on both ICDs (2 tests each). Workspace CPU gates: 5688 passed, 0 failed,
30 ignored; both workspace clippy targets passed.
Logs under `build/r18-fl-lane-aliases/`; 120 s fixture limits, all owned PIDs exited.

## Verified

Real lost-write reproduction; corrected first fixture on MoltenVK and
KosmicKrisp. Live incidence remains unknown and is counted by named fallback
lines in the next First Light run.

Live check completed in `20261210-182914-r18-fl-texels-ab`: all 49 route steps,
clean quit, no copied-alias refusal logged; the only named lane fallback was
the existing f64 program. Thus this route did not expose the alias hazard.
Do not attribute its remaining graphics faults to this fix or claim a speed
change from it. Future newly reached dispatches retain the protection.

## Unproven

Fixture reproduction, correction, live incidence and visual impact.

## Slips

None.

## Questions

None; standing authority.
