# FAULT-FL: First Light's walk ends without a runtime fault

Worktree `/Users/chris/Projects/psxrs-fault`, branch `fault`, from `macos` at `8f471196`.
Title CUSA00575, `lift` backend, single-process lift image, MoltenVK, macOS (M2 Ultra).

Goal: a `scripts/play.py firstlight-walk` run ends `"success": true`. Before this wave every
walk failed on `runtime faults in final logs`, from three kinds of line in `player.out.txt`.
Each is found, fixed in source with a test, and shown gone by a run. No message is silenced and
the harness's fault scan (`scripts/play_progress.py`, `play_result.py`) is not touched.

## Plan

| Fault | Line | Where it is printed |
|---|---|---|
| 1 | `os: mutex unlock refused 0x80020001: mutex 0x848005380 thread 18 held Some((0, 0))`, 32 at start-up | `crates/os/src/startup_mutex/image.rs` |
| 2 | `lift thread halted thread=1 address=0 class=0 rip=7fff000000000048 source=140a6a6a0 kind=3` at quit, in some runs | `crates/build/src/lift/runner_macos_c/entry.rs` |
| 3 | `[mvk-error] VK_ERROR_OUT_OF_DEVICE_MEMORY: Could not create MTLCounterSampleBuffer of size 16, for 2 queries, in query pool of type VK_QUERY_TYPE_TIMESTAMP`, 8 a run | MoltenVK, for `crates/gpu/src/services/platform/resources/timestamps.rs` |

Expected files: `crates/os/src/startup_mutex*`, `startup_cond*` and their tests (fault 1);
`crates/build/src/lift/runner_macos_c/{entry,transport}.rs` and a test under `lift/tests`
(fault 2); `crates/gpu/src/services/platform/resources/{timestamps,commands}.rs`, a new
`timestamp_pools.rs` and its test, `context.rs` (fault 3).

## Fault 1: the refused unlock

Hypothesis (brief): the lock was taken by a path that records owner 0, so the unlock is refused.

Evidence so far, from source:

- The line is os's, not the image's. On macOS the run is one process and its runner
  (`runner_macos_c/transport.rs`, `host_import_call`) sends every import to the host: F6's
  in-image mutexes (`runner_transport_c/sync.rs`) are the Windows runner's alone. So on the Mac
  os's `MutexObject`s are the one truth, and `held Some((0, 0))` is os saying the mutex exists
  and nobody holds it.
- The EDEADLK case FLWIN added to F6's relock is already in os's `lock` (error-check and
  adaptive); os's unlock has the EPERM case the line reports. Nothing to match there.

Next: one boot with `PSXRS_DIAG_MUTEX=848005380` (the existing opt-in trace in
`startup_mutex/image.rs`) to list every call on that mutex with its thread and answer, then the
guest code at the unlock's call site.

### What the trace shows (run `build/play/20261211-170946-fault-diag1`)

`firstlight-smoke` with `--env PSXRS_DIAG_MUTEX=848005380 --env PSXRS_DIAG_SYNC_THREAD=18`
(both existing switches). The hypothesis is **disproved**: no lock records owner 0. Thread 18
does this, 364 times in the 60 s, and every other call on the mutex (main's 1730 lock/unlock
pairs, threads 10, 11, 13) is paired and answered 0:

```
scePthreadMutexInit(0x141f60d50, attr 0, name 0)   thread 1   -> mutex 0x848005380, kind 1
scePthreadMutexLock    caller 0x1402fe17e  thread 18  -> 0            (outer)
scePthreadCondWait     caller 0x1402fe189  thread 18  -> 0            (holds it again)
scePthreadMutexLock    caller 0x1402fc049  thread 18  -> 0x8002000b   (inner: EDEADLK)
scePthreadMutexUnlock  caller 0x1402fc078  thread 18  -> 0            (inner: frees it)
scePthreadMutexUnlock  caller 0x1402fe21b  thread 18  -> 0x80020001   (outer: EPERM, the line)
```

The guest code (eboot.bin, disassembled from `games/FirstLight/FirstLight_data/modules/
0000.image`): the function at `0x1402fc010` makes the mutex and condition of its object on
first use (`scePthreadMutexInit(obj+0x40, 0, 0)`), then `call scePthreadMutexLock(obj+0x40)`
at `0x1402fc044`, reads `[obj+0x2c0]`, computes a pointer, `call scePthreadMutexUnlock` at
`0x1402fc073`, and returns the pointer. `eax` is never tested after either call. Its caller
takes the same mutex at `0x1402fe179`, waits on the condition at `0x1402fe184`, calls
`0x1402fc010` at `0x1402fe18c` with the mutex held, fills what it returned, flips
`[obj+0x2c0]` and unlocks at `0x1402fe216`, again without reading the answer. The title's
code expects a mutex it may take twice and made one that it may not.

### The console's answers

libkernel's threads are FreeBSD's libthr. There `PTHREAD_MUTEX_DEFAULT` is
`PTHREAD_MUTEX_ERRORCHECK`, which a null attribute gives (`mutex_init` takes
`_pthread_mutexattr_default`); the owner's relock of an error-checking mutex is EDEADLK
(`mutex_self_lock`); an unlock by a thread that is not the owner is EPERM
(`mutex_unlock_common`). reference-matched: shadPS4 `src/core/libraries/kernel/threads/
mutex.cpp:41-42` (the default attribute is `ErrorCheck`), `:48-52` (a null attribute takes
it), `:155-179` (`SelfLock`: EDEADLK for `ErrorCheck` and `AdaptiveNp`), `:289-296` (`Unlock`:
EPERM when the caller is not the owner). So the console answers these calls 0, 0, EDEADLK, 0,
EPERM, exactly as os does, and the title ignores both errors there as here: from the inner
unlock to the outer one its "critical section" runs with the mutex free on the console too.
os's answers are right and are not changed.

### Cause and fix

The line is G44's watch (`RUNTIME-LANE.md`): it was added to catch a mutex whose owner the
*host* lost, and it reported every EPERM as one. This EPERM is the title's own, and the host
can tell: the same thread's relock of the same mutex was answered EDEADLK and it has unlocked
once since. `crates/os/src/startup_mutex/object.rs` (the mutex's host object, moved out of
`startup_sync.rs`) remembers each relock answered EDEADLK by its thread; an unlock by a
thread that does not hold the mutex and has such a relock outstanding consumes it and is
answered EPERM without being counted as a refusal. It is said once a process, as what it is
(`os: mutex ...: thread ... unlocks it once more than it holds it, after its relock was
answered EDEADLK; each is answered EPERM, as the console answers (said once)`), and
`PSXRS_DIAG_MUTEX` still lists every call. Any other refused unlock (no relock before it,
another thread's, one more than the relock left over, after a trylock's EBUSY) is reported
as before, `os: mutex unlock refused ...`: the watch for a lost owner is kept. The count of
reported refusals moved from a process-wide static into the run's `SyncState`, so a test can
read it.

Not changed: the harness's scan, the answers, and the Windows runner's own copy of the watch
(`runner_transport_c/sync.rs`, `sync_refused`: F6 answers this title's calls in the image on
Windows and prints `lift image: mutex unlock refused ... (F6)` for the same sequence). That
file is compiled and tested on Windows only; it is a row for the Windows wave, with this
section as its evidence.

Tests: `startup_sync::tests::image::the_unlock_a_refused_relock_leaves_over_is_the_titles_own`
(the registry's calls in the title's order, another thread taking the mutex in between as the
console allows; 0 reported refusals, then three unexplained ones reported; it fails on the
base, where the first outer unlock is counted) and `startup_mutex::object::tests` (the
bookkeeping).

## Fault 2: main "halted" at quit

Hypothesis (brief): a guest thread returns into a host sentinel or is torn down while running.

Evidence, from source:

- `rip=7fff000000000048` is `LX_HOST_BASE + 0x48`: main was inside host import number 0x48,
  not at a guest address. In this image that import is `bX5IbRvECXk`, `sceGnmDingDong`
  (`runner.c`'s import table; `os/src/gnm_submit_extra.rs`), which the closing command thread
  answers with `LIFECYCLE_STOP` (`gpu/src/services/command_thread/queue.rs`). `class=0
  address=0` says no unsupported instruction, transfer or access was met. `kind=3
  source=140a6a6a0` is the last dispatch: the import's stub in the title's PLT, whose
  caller's return address is the `+0:14018dd13` on the stack.
- At a quit the window's close asks the registry for its lifecycle stop
  (`cli/lift_run/graphics/close_stop.rs`): blocked waits break with `LIFECYCLE_STOP`, `serve`
  (`cli/lift_run/single_process.rs`) answers `None`, `host_import` returns 1 and the runner's
  `lx_ending` sets `lifecycle_fault` and `halted` on the calling `Cpu`. Any other thread parks
  there; main returns through `run_at` to `lx_runner_run`, which is the intended end ("the
  guest's main thread ends, and the run says DONE").
- `lx_runner_run` then prints `report_thread("halted",1,&c)` for any halt. A spawned thread's
  report is guarded by `!lifecycle_fault` (`guest_start`); main's is not. The Windows runner
  never prints this line for main (`runner_c/halt.rs`: "Main's halt ends the run and is reported
  there (`DONE`)"). So the line reports a halt by itself that did not happen: the host ended the
  run. It shows only in the runs where main reaches an import before the process is gone (runs
  with the line also have `DONE 1 0 0 0 0 0 7fff000000000048 ...`; runs without have neither).

Fix: the runner records that the host ended main (`lx_ending`), and main's halt is reported
only when main halted by itself (an unsupported instruction, transfer or access), which stays
reported in full. A real failed import is still named by the host (`trace::fault_line`) and by
`DONE`. Test: the runner's text compiled with Apple clang in a harness, both cases.

## Fault 3: timestamp query pools

Hypothesis (brief): too many timestamp pools live at once for Metal's counter sample buffers.

Evidence, from source: every `Commands` (`resources/commands.rs`) makes its own pool of two
timestamp queries (`Timestamps::create`), and `Commands` are made by nine owners, four of them
on demand (`wave_stream.rs`, `render/stream_uploads.rs`, `render/unwaited.rs`,
`render/flight.rs`). MoltenVK backs each timestamp pool with one `MTLCounterSampleBuffer`; the
device refuses a new one past its limit ("Cannot allocate sample buffer") and MoltenVK falls
back to CPU-side times for that pool, so those batches' "GPU" times are not the device's.

Fix: the pairs of queries come from shared pools kept by the device's `Context`
(`resources/timestamp_pools.rs`): a pool holds `PAIRS` pairs, a `Commands` claims one pair and
gives it back when it is dropped, and a pool whose pairs are all free is destroyed. `PAIRS` is
1 on every host but macOS, which gives exactly the calls made before (one pool of two queries
per `Commands`, destroyed with it), so Windows is unchanged; on macOS one pool serves many
`Commands`, so one counter sample buffer does. Every batch keeps its device time. Test: the
claim/release bookkeeping without a device, and an opt-in device test.

What the limit is: Apple documents no number of counter sample buffers a device makes
(its `MTLCounterSampleBufferError` names only "out of memory" and "invalid"), so none is
written here. What is
measured: with a pool per `Commands` the base walk logged the error 8 times, 5 of them in the
first 20 s; with shared pools the device test below holds 100 `Commands` on two pools and reads
device times from the first and the last, and the runs below log none.

## Results

| Fault | Commit | Test | Before | After |
|---|---|---|---|---|
| 2 | `0cab51d5` | `lift::runner_macos_c::entry::tests` (2) | `lift thread halted thread=1 ... rip=7fff000000000048` in the runs where main reached an import after the quit | no such line; `DONE` alone says the run ended |
| 3 | `213acf08` | `resources::timestamp_pools::tests` (4), `resources::timestamps::tests::many_commands_share_timestamp_pools_and_each_measures` (opt-in device test) | 8 `[mvk-error] ... MTLCounterSampleBuffer` lines a walk | 0 |
| 1 | `00f1d285` | `startup_sync::tests::image::the_unlock_a_refused_relock_leaves_over_is_the_titles_own`, `startup_mutex::object::tests` (2) | 32 `os: mutex unlock refused` lines at start-up | 0; one line saying what the title does |

Runs, all from this worktree with `target/release/psxrs-build`, MoltenVK, the title image
built here (`games/FirstLight`, with the runner of `0cab51d5`):

- `build/play/20261211-170946-fault-diag1` (`firstlight-smoke`, the two diagnostic switches,
  faults 2 and 3 fixed, fault 1 not yet): the trace above. It was this folder's first run, so
  its module and pipeline caches were cold (a 10 s pause while they were made; one capture
  retried); 0 counter-sample-buffer lines.
- `build/play/20261211-173015-fault-smoke1` (`firstlight-smoke`, all three fixes):
  `"success": true`, `runtime_faults: []`, exit 0, 10 of 10 steps. `player.out.txt` line 7 is
  the one note (`os: mutex 0x848005380: thread 18 unlocks it once more than it holds it ...
  (said once)`); no `unlock refused`, no `mvk-error`, no `halted`. The batch-time lines still
  carry device times for every kind of batch (`243 full, GPU 462 ms`; the base's same window
  had `255 full, GPU 3 ms`, the CPU-side times of pools the device had refused).
- The full walk, run by the lead at acceptance on `f5302917` (the wave's agent was stopped
  before it):
  - `build/play/20261211-174913-acc-fault` (this folder's first full walk, load 9.8):
    `"success": false`, none of the three faults (0 `unlock refused`, 0 `halted`, 0
    counter-sample-buffer lines), but two `error: game capture unavailable: no retained game
    frame` at 131 s and 168 s, the cold-cache side finding below. Pier median 62.5 ms.
  - `build/play/20261211-175820-acc-fault2` (the same binary and image again, load 3.9):
    `"success": true`, `outcome: completed`, no runtime faults, exit 0. Pier median 62.2 ms;
    the pier's captures show the same picture as the base's.

Gates on `f5302917` (lead): `cargo fmt --all --check` 0, workspace clippy `-D warnings` 0,
workspace tests 7,426 passed and 0 failed, the style test 0.

Unproven: the capture fault on a cold cache is not fixed, so a first walk in a new folder
still ends "failed"; longer routes were not run; the Windows runner's own copy of the watch
is unchanged.

## Side findings (rows for the ledger, not fixed here)

- **Windows F6 prints the same refusal for this title's sequence**
  (`runner_transport_c/sync.rs`, `sync_refused`): the image answers EDEADLK, 0, EPERM as the
  console does and logs `lift image: mutex unlock refused 80020001 by the image (F6)`. The
  same bookkeeping belongs there (a relock answered EDEADLK remembered by thread in the
  runner); it is Windows-only code that this host cannot compile or run.
- **`[mvk-error] VK_INCOMPLETE: Error writing pipeline cache data: Failed to write 4 bytes to
  output stream`** at a run's end, once in `fault-diag1` (cold cache) and twice in
  `psxrs-fps/build/play/20261211-150530-f2-5-merged`. MoltenVK logs it when the cache grows
  between the size query and the data query of `vkGetPipelineCacheData` (`pipeline_cache.rs`,
  `save`); ash asks again, so the saved file is whole. The harness's scan does not match the
  line. Seen in a run, not a failure today.
- **A first run on a new title folder** (cold `cache/`) pauses about 10 s at 20 to 30 s while
  modules are translated in the frame, and a capture taken then is retried or reported
  (`error: game capture unavailable`). The run after it does not.
