# R18-FL-MUTEX — identify and correct inherited unlock refusals

## Brief

Base `656133a5`, existing `r18-fl-draw-path` branch/worktree, First Light only.
Owner standing authority; no further agents, no push, retain evidence for review.
Goal: determine why thread 18 repeatedly unlocks object `0x848005380` while the
host records it free, then correct any demonstrated synchronization/ABI defect.
Do not make the harness pass by suppressing failures or returning invented success.

Read: docs/00, docs/04, docs/18 synchronization/progression gates, mutex/condition
implementation and lift host-call transport. The observed `EPERM` for a non-owner
matches the reference ownership rule; the preceding lock path must be traced first.

Expected files: `crates/os/src/startup_mutex*`, related synchronization tests or
host-call diagnostics only as the evidence requires. Existing `PSXRS_DIAG_MUTEX`
can first trace the watched object without changing the CPU image.

First bounded diagnostic: same sequential MoltenVK supervisor as the extent wave,
label `r18-fl-mutex-trace`, `--timeout 30`,
`--env PSXRS_DIAG_MUTEX=0x848005380`, output root `build/r18-fl-mutex`.
Normal watchdog, socket quit and owned-PID verification apply. No device-loss retry.
CPU/GPU gates remain sequential. Follow-up scope follows observed evidence.

## Built

Opt-in `PSXRS_DIAG_SYNC_THREAD` registry trace records synchronization call entry,
return, guest caller and argument handles for one thread. No synchronization
semantics changed. The initial object trace showed a successful lock, then
`EDEADLK` on a relock by thread 18, followed by one successful unlock and one
`EPERM`. Condition waits were not covered by that existing trace; the new
call-site trace includes them.

## Tests

OS tests and OS all-targets clippy passed for the diagnostic; release host rebuilt.
Any synchronization implementation change needs a meaningful regression fixture.
Workspace tests and both workspace all-targets clippy gates subsequently passed.

## Verified

The completed 49-step extent route still reports the inherited unlock refusals.
`startup_mutex.rs` rejects unlocks whose host owner differs from the caller.

## Unproven

Whether the fault is guest usage, mutex kind/initialization, host state or transport;
whether it affects progression or performance.

### Call-site trace result

`20261210-194257-r18-fl-sync-sites`, 30 s bound, clean quit; harness/player
3400/3404 exited. Thread 18 takes this path:

1. `0x1402fe17e`: lock `0x141f60d50` -> object `0x848005380`, success.
2. `0x1402fe189`: condition wait, success; it reacquires the mutex as specified.
3. `0x1402fc049`: lock the same handle again -> `0x8002000b` (EDEADLK).
4. `0x1402fc078`: unlock, success.
5. `0x1402fe21b`: unlock again -> `0x80020001` (EPERM).

The generated `chunk_00025.c` shows the outer wait followed by a call to
`f_1402fc010`, whose own lock/unlock pair uses that object's +0x40 handle.
Neither pair checks the return code. The object was initialized with null
attributes, yielding default error-checking kind 1. The checked reference
`shadPS4-main/src/core/libraries/kernel/threads/mutex.cpp:42,289-295` likewise
defaults to ErrorCheck and rejects a non-owner's unlock. No reference code copied.

This narrows the problem to nested locking in the executed guest path, rather
than demonstrating a lost host owner or a failed condition reacquisition.
It does not establish console behavior or prove the lift's original instruction
semantics. No defensible synchronization behavior change follows yet; errors and
the failing harness classification remain intact.

## Slips

None.

## Questions

None; standing authority.

Session wrap: diagnostic checkpoint `34014501` is local/unmerged. Both bounded
trace runs exited, with their watchers gone. No synchronization semantics were
changed and the harness failures remain. See `docs/19-MACOS-HANDOFF.md`.
