# Runtime lane — roadmap lane 2 (runtime / OS / input), CPU-only

Brief: lead, 2026-12-03. Plan: docs/11-GAMEPLAY-ROADMAP.md §3, §5.2 lane 2, §6. Base `4710b8f`,
worktree `D:\Projects\psxrs-runtime`, branch `wave-runtime`. Titles: Neptunia (PS4, CUSA29604)
and Tetris Forever (PS5, PPSA25646). No GPU, window or title run without a lead grant.

Each item's results go to the wave doc the roadmap names (§5.3): R1/R2 in X7.md, S5 in
BATCH.md (W-BATCH), A1 and C5 in X8.md. This file is the lane's plan and index.

## Plan, in order

| Item | What | Expected files | Verification |
|---|---|---|---|
| R1 | Per-title shader exposure: Neptunia's 591 PS4 programs, Tetris's 128 PS5 programs, refused ones grouped by first blocker | `crates/shader/tests/coverage_dumps.rs` (a refused-program list beside the existing module list); X7.md section | `PSXRS_SHADER_CENSUS=<root holding only Neptunia>` and `PSXRS_GFX10_TITLE=<Tetris folder>` coverage runs, CPU only |
| S5 | docs/09 P08a: resolved import handles, bound once | `os/src/registry.rs`, `build/src/cli/lift_run/lift_protocol/{serve,slot_workers}.rs`, a `PSXRS_LIFT_BENCH` opt-in bench | 0 semantic differences across both `Args` adapters; round trip before/after |
| A1 | Audio underrun, queue-depth and drift metrics | `os/src/audio_out*`, `os/src/services/platform/audio.rs`, the metrics adapter | fake-clock unit test |
| C5 | Controller input parity with nxrs; G5 by recorded reports | `crates/input/**`, the pad HLE in `os`, `PROVENANCE.tsv` rows | recorded HID/XInput reports → real parsers → scePad read results, every button and stick |
| R2 | Only if R1 shows route programs refused | `crates/shader/src/translate/*` | device op tests (GPU grant) |

Files outside the lane (`gpu/`, `front/`, `scripts/`) are named in the report when a change is
needed, never edited here.

## Status

- R1: done (X7.md §R1). Neptunia 570 of 591 compile, 21 refused (14 graphics, 7 compute);
  Tetris 67 of 128, all 61 refused are compute. No refused program on either route; R2 not
  triggered by the routes.
- S5: done (BATCH.md §S5). Bound calls allocate nothing; the bench's call step falls from
  1.0–1.3 to 0.7–0.8 µs median.
- A1: done (X8.md §A1). Per-device underruns, queue depth and drift in the progress lines;
  fake-clock tests.
- C5: done (X8.md §C5). nxrs changed only its test-run switch since the port; dead zone, PS
  button in every report form and the firmware vibration gate ported; every button and stick
  of six Sony report forms and XInput proven to `scePadRead`.
- C5 gaps (lead, "implemented like nxrs"): (a) controls ini keys, (b) motion and (c) instant
  rescan on `WM_DEVICECHANGE` done (X8.md).
- S7a, S7b, S7c-1, S8a: BATCH.md.
- G43 (runner teardown race, X9-PREPARE.md's diagnosis): once the run is ending (a failed or
  stopped host call, or main past its end, which now sets the end before DONE), a guest thread
  other than main parks (`runner_transport_c/ending.rs`) instead of unwinding through its exit
  hook, destructors, slot retirement and the C runtime's thread exit, which raced
  `stop_threads()`'s `TerminateThread`; `stop_threads()` ends the parked threads. Probe
  `round_trip::teardown` (opt-in `PSXRS_LIFT_PROBE`): main ends while six threads wait in a
  host condition wait and two call the host without pause, 100 rounds with a 10-s watchdog per
  round, alternating image- and host-answered mutexes. The runner before the fix hung at its
  end in round 16 of 300; with it, 300 of 300 ended (about 28 ms each), no host exception line.
  All lift probes (83, incl. the slot lifecycle cases) pass.
- G44: caught on bus 02 (`20261204-045521-gyA1`): `mutex unlock refused 80020001 by the image:
  thread 3 … mutex 800000000 word seen 0` — the S7a word lost a held malloc lock's owner.
  `69858ba`: the host answers every mutex call unless `PSXRS_LIFT_MUTEX_IMAGE=1`. F6 below
  replaces S7a.

## F6 — one truth per mutex and condition, in the runner (docs/12 §3 F6), plan

**Principle.** A run picks its mutex implementation once, at start, and never mixes them: a
continuing, untraced lift run uses the runner's (F6); a traced or compared lift run, and the
native backend, use os's `MutexObject`s as today. Within an F6 run the guest word is the only
truth: there is no adoption, no RETRY and no hand-back, so there is no second record to lose.
The host keeps only what needs it: making objects (a zeroed, sealed slot in guest memory),
attributes, destroying (freeing the slot) and the static initializers' first use.

**Mutex word** (the existing slot, +0x60): bits 0–31 owner thread id (0 free), bit 32
CONTENDED (a thread may sleep on it). Depth at +0x74 (u32, written only by the owner). Type at
+0x70 as now.

| Call | F6 (runner) |
|---|---|
| lock | CAS 0→id. Owner relocks: recursive depth+1; errorcheck EDEADLK; normal blocks forever (as today). Else set CONTENDED (CAS) and `WaitOnAddress(word, seen)`; on waking, CAS 0→id\|CONTENDED (a sleeper may remain) |
| trylock | CAS 0→id or recursive depth+1; else BUSY (owner and others), as today |
| timed lock | as lock with a deadline from the microseconds; `WaitOnAddress` timeouts in ms rounded up, rechecked against a QPC deadline; ETIMEDOUT. An owner's timed relock waits out its time unless recursive (as today) |
| unlock | owner ≠ id or 0 → EPERM. depth > 1 → depth−1. Else swap → 0; if the old word had CONTENDED, `WakeByAddressSingle` |
| destroy | owner ≠ 0 → BUSY; else the host destroys (slot freed, seal cleared), as today |
| static initializer (handle 0/1) | the first call asks the host to make it (one protocol call returning the address), then continues here |
| thread exit holding a mutex | stays held, as today and on the console (no robust mutexes); waiters stay asleep |

**Condition** (new: a sealed guest slot from the same arena, made by `scePthreadCondInit` and
on the static initializer's first use; today a condition is a host heap object): a sequence word
at +0x60.

| Call | F6 (runner) |
|---|---|
| wait / timed wait | caller must own the mutex, else EPERM. Read seq; release the mutex fully (keep its depth); `WaitOnAddress(seq, seen, timeout)`; retake the mutex blocking (CONTENDED), restore depth. Timed: ETIMEDOUT after the deadline, the mutex still retaken. Spurious wakeups are allowed (POSIX) |
| signal / broadcast | seq+1, then `WakeByAddressSingle` / `WakeByAddressAll` |
| destroy | the host frees the slot (a condition with sleepers: BUSY, as today) |

**Files.** New `crates/build/src/lift/runner_transport_c/sync.rs` (the runner's mutex and
condition code, its gate, its progress counts) with one call site in `lx_host_import` and one in
`start_protocol`; S7a's `mutexes.rs` and os `startup_mutex/image.rs` are deleted when F6 becomes
the default. os: condition slots in `startup_cond.rs` and `startup_sync.rs`, a protocol call to
make a static mutex or condition. `PSXRS_LIFT_SYNC_HOST=1` keeps the host's implementation for
an A/B.

**Verification.**
1. Existing probes (`round_trip::mutexes`, `::teardown`, `::condition` rules) pass in both
   implementations: every error code (EPERM, BUSY, EDEADLK, ETIMEDOUT, EINVAL) the same.
2. New CPU stress probe `round_trip::sync_stress`: 8 guest threads × thousands of rounds —
   contended increments under normal, recursive and errorcheck mutexes; trylock and timed-lock
   loops; a producer/consumer queue on two conditions with signal and broadcast; a malloc-like
   free list under one global lock checked for double allocation; a watchdog per round. Both
   implementations, counts and invariants exact.
3. GPU (grant): one long Neptunia combat run with zero refusals and no `int 0x44` before F6
   becomes the default.

**Built (opt-in `PSXRS_LIFT_SYNC=1`).** `runner_transport_c/sync.rs` (call sites: `answers_sync`
in `lx_host_import`, `start_sync` in `start_protocol`); `WaitOnAddress`/`WakeByAddress*` loaded
from `api-ms-win-core-synch-l1-2-0.dll` at start (no link change). os: conditions are sealed
guest slots (`startup_cond.rs`, seal "PSXRCND!"), freed on destroy; `startup_mutex/make.rs`
makes static mutexes and conditions for the image (`LX_SYNC_MAKE` = the protocol index after
S7a's seven, pinned by `runner_self`). CPU results: `round_trip::mutexes` passes every rule in
all three modes (host 28,049 host calls, S7a 368–3,515, F6 15); `round_trip::sync_stress` 200
rounds alternating F6 and host, every count exact (F6 ≈ 0.1 s and 40 host calls a round, host
≈ 2.6 s and 510,000); `round_trip::teardown` now rotates S7a, host and F6: 6 × 150 rounds pass
alone (one host-mode round 25 exceeded its 10-s watchdog once while the machine was loaded by
the stress run and an A/B; not reproduced in 900 rounds since).

**First Neptunia run** (`20261204-053520-f6-neptunia`, bus 02): route passed, 557.8 s, no refusal,
halt or `int 0x44`; but from about 535 s thread 1 sat in an F6 condition wait (libc
`scePthreadCondWait` from `0x1406f5d6c`) to the end, frames 0, while my builds held the machine at
98–100%. Not passed. `b7dea2a` adds a line for any F6 wait over 5 s (object, sequence or word now
and seen, mutex word) for the rerun.

**Condition-wait review** (lead's four classes): a signal between the sequence read and
`WaitOnAddress` (the compare value catches it; `seen` is read before the mutex is released);
broadcast (no requeue: every waiter wakes and retakes the mutex itself); a timeout racing a
signal (the sequence is re-read before the deadline, so a woken waiter answers 0 and a late
signal wakes another); the retake of a contended mutex (CONTENDED set before sleeping, every
unlock with it wakes one). No defect found, and every condition NID Neptunia imports is mapped
(no signal can reach os's own conditions). `round_trip::cond_races` tests each class: 20,000
ping-pong turns, 2,000 broadcast generations to six waiters while two threads hammer the mutex,
2,000 timed waits racing signals with the mutex held after each; 100 rounds pass, F6 ≈ 0.13 s and
33 host calls a round, host ≈ 2.6 s and 400,000. Found on the way: with timeouts under ~50 µs the
**host** implementation lets a timed waiter starve a locker of the mutex (it retakes the moment
its time is out); F6 does not. The probe uses 100–499 µs so that both pass.

**Rerun** (`20261204-061411-f6-neptunia-2`, bus 04, host `6ecbefeb`, package `cc3b94b6`, nothing
else on the CPU): route passed, 560.8 s to the time limit, ~20 fps to the end, no refusal, halt
or `int 0x44`. 387 over-5-s lines, all idle pool workers (373 on one job condition); none for
thread 1. Those whose sequence moved had slept through signals that woke one other waiter each
(POSIX signal semantics) and returned at their next 5-s look: no lost wakeup. (The harness's
"failed" is its playable acceptance: the 60 fps gate, audio drift, unreviewed input; not F6.)

**F6 is the default** (lead, after the rerun). `PSXRS_LIFT_SYNC_HOST=1` keeps os's
implementation for a whole run. S7a is deleted: the runner's `mutexes.rs`, and os's adoption,
hand-back, RETRY, protocol calls and `ImageState`; the make calls are now the slow-call indexes
from `0xfffffff0` (`SYNC_MAKE_INDEX`). G44's watch moved into F6 (a refused unlock prints once,
up to 32). The round-trip probes hold one lock for the process variables their images inherit,
so the 88 lift probes pass in parallel (60 s) as well as one at a time (148 s).

## Neptunia's multi-second frames outside submit (lead, 2026-12-04): machine contention

Runs: lane 3's `20261204-061409-f9-cold` (no progress) and `20261204-065006-f3-reads` (main
`572715f`, PROGRESS, WHERE=10, SAMPLE=1; read only). Stalls at 30–44, 220–236 (the tutorial load
after the route) and 287–303 s, frames up to 6.6 s, submit and flip ≈ 0 ms in them.

- Thread 1 is not busy: the sampler has it in `sceKernelWaitEqueue` (from `0x1407498d1`, the
  flip/vblank wait) for most of each stall row; lifted code 3–6 %; no long host call, no F6 wait
  over 5 s on thread 1. No file open or read during the stalls (only at their edges).
- The whole player stalls with it: imports fall from ≈ 80,000 to 16,000–22,000 per 10 s, rows
  stretch to 14 s, the host sampler gets ≈ 10 % of its samples, the harness's status goes
  unanswered for 2–6 s, the host process uses 0–5 % CPU, and the thread dumps show every guest
  thread waiting (77 of ≈ 89 in condition waits), none in game code.
- Machine load explains it: every sample under 5 fps came at 53–92 % machine load (median 89),
  those at 20 fps or more at a median of 19 % (1 of 46 above 70 %). The image was not the load (no
  thread in game code, no spin). The cold run's stalls began two seconds apart from
  `f6-neptunia-2`'s: two Neptunia instances loading the tutorial together.
- So the player, at normal priority and unfocused in the harness (no foreground boost), is
  starved by our parallel lanes' work, and thread 1 waits on host threads that do not run.

Decision (lead): no priority change, which would alter the owner's normal play for a test-only
artifact. Final play runs are made with nothing heavy alongside.
