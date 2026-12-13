# FLMAC-CLOSE-PROGRESS — Mac lift stall and close attribution

Plan first, 2026-12-13. `flmac-close-progress` from `5d872ec3` in
`/Users/chris/Projects/psxrs-flmac-resources`. FLMAC-RESOURCES stopped
at 6342 flips / 12794 GNM before capture 011 or any timed recorder probes.
The UI still answered. Later, quit reached the presentation close worker
deadline without a presenter stop line. No stack. Separate the two events:
does command execution stop inside a non-frame job, frame, idle or outside
the worker? On shutdown, does queue join return before presenter drain?
Neither a particular lock nor a device wait is established.

* Only `crates/build/src/cli/{play/closing,lift_run/graphics,lift_run/graphics/queue}.rs`,
  `crates/gpu/src/services/{command_thread,host,close_gate}.rs` and
  dedicated `close_progress*` siblings/tests. Compare `11903517` (its
  SourceClose is absent here), keep the reporting boundary around the
  existing report, no changes to source retention or lifetime policy.
* Default off, explicit Mac path. One independent bounded observer of scalar
  atomics, no worker-side output or new locks. Target only the lift's
  outer command queue, not similarly named recorder threads. Record enqueue,
  job identity and frame tag, idle selection, actual completion and fault
  apart from discard. Latch close milestones for worker entry, stop callback,
  closing publication, queue stop/disposal/join, renderer report, presenter
  drain/detach and cache. Preserve call order, results, shutdown deadlines
  and normal controls. Missing/partial snapshots remain unknown.
* Discriminators: hold a running frame and stop against it; compare held
  idle and held presenter after gate closure. Demonstrate independent
  observation during blocks, deterministic bounded rescue, errors retained,
  no phantom progress from discarded work, disabled and saturated output.
  No builds of games, live runs, device opt-ins, dumps or profiles.
* Docs/14 serial CPU gates, 600 s each, validator set. Record PIDs,
  results, remaining uncertainties and a separate future bounded request.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib close_progress
cargo test --locked -p cli --bin psxrs-build close_progress
cargo test --locked -p gpu -p cli
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
```

## Implemented

`PSXRS_DIAG_CLOSE_PROGRESS={run}/close.progress`, with `{run}` expanded
to an absolute directory. Mac only at lift Graphics creation. Missing,
empty or relative path disables observation. No global capture of every
`gpu-commands` thread: the outer `graphics/queue.rs` supplies four scalar
atomics only to its own lazy `CommandThread`. Nested recorder, binding
and other queues still use the ordinary constructor. No additional
per-job allocation, lock, I/O, clock, polling, or reference to an owner
of guest/device state. On the hot path the off case checks the optional
observer; when on, the enqueue hook stores a number under the existing
lock. The worker marks the already-selected job after unlocking. Reentrant
inline calls are inside the outer job, not separately numbered.

* `command_thread.rs`, `close_progress_command.rs`: pending and returned
  jobs distinguished from `Queue::ended` (also counts discarded work).
  Same stop logic including unlock before disposing captures, no join on
  self and original panic handling. Job, post-job lock, selected idle,
  final accounting, failure cleanup and join are different boundaries.
* `play/closing.rs`, `lift_run/graphics.rs`, `graphics/{queue,close_progress}.rs`:
  bracket worker spawn/entry/return, lifecycle callback, publication of
  closing under the existing mutex, queue stop and Host call. Same
  asynchronous worker, error returns, panel and runtime sequencing. No
  extra shutdown wait or modification of the front's 20 s deadline.
* `host.rs`, `close_progress_host.rs`, `close_gate.rs`: bracket original
  renderer try-report, closing publication, existing stop note, acquisition
  of the retained presenter, actual detach result, cache reacquisition,
  save and outcome. Existing output remains in its original relative
  order; new markers only touch atomics. No new diagnostic logging or
  allocation under locks. Cache errors do not replace detach results.
* New CPU controls under `gpu/src/services/tests/close_progress_{command,gate}.rs`
  and `build/src/cli/{lift_run,play}/tests/close_progress.rs`.

### Evidence format and limits

One detached `close-progress` writer owns only scalar telemetry. Creates
a **new** file, never truncates; reads without touching any application
lock even if the command or close worker is stuck. 100 ms between samples,
at most 9000 rows (nominally 900 s; scheduling and I/O can delay them).
No unbounded channel. Only the observer formats rows. No attempt to
flush by blocking exit. Missing output, a gap, partial last row or missing
terminal record cannot establish a worker state. Header
`close-progress-v1 us pid=<player>`, then:

```
index mono_before unix_us mono_after [queued, active, returned, stop_bits] close_bits host_bits
```

Use complete consecutive rows only, validate PID, index, clock order and
sampling gaps. Each timestamp pair brackets the reads, **not** the time
of each operation. Align Unix to spawn/CSV, check drift via the monotonic
brackets, and intersect with actual status replies. Relaxed atomic words
are independently readable, not one consistent transaction. At transitions
require repeated observations or the appropriate latched return bit; don't
order different words within a sample. Bits accumulate for that run; on
multiple stops (including Drop) they are a union, not per-call intervals.
`end joined` means front reaped the worker (including errors), not G40;
`end released` means reader outlived its other signal owners;
`end saturated` means no coverage beyond the cap. No end line guaranteed
on process exit, including fast normal exit. Use the existing G40 oracle.

* `queued` is cumulative outer enqueues. Active and returned are unsigned
  packed words. `word >> 8` is the FIFO ordinal, 1-based; 0 means unseen,
  all-ones 56-bit value means saturated (identity unknown). Flags 0x10
  frame-ending job, 0x20 selected idle, 0x40 failed. `active & 15`:
  1 executing job, 2 job returned before idle decision, 3 executing idle,
  4 idle returned, 5 failure cleanup/hook, 6 between jobs (including
  waiting or already exited; use stop bits). `returned` is the last job
  whose callback and any selected idle have finished, before final queue
  accounting. It is **not** a GPU fence, GNM count or guest flip number.
  A stable 1 or 3 with later enqueues differs from a stable 6 with no
  further arrivals. Do not subtract discarded tail jobs as completions.
* `stop_bits`, bit positions 0–10: entered, queue locked, disposing after
  unlock, disposed, queue poisoned, stop on worker, taking handle, joining,
  joined successfully, join panic, no handle (also possible lock poison).
* `close_bits` 0–9: spawning, worker entry, stop callback entry and
  return, closing lock attempt and publication complete, queue stop entry,
  no initialized thread, queue stop returned, host call. 10–17: no host,
  host returned, successful worker result, failed result, front reaped,
  spawn error, publication lock error, host error.
* `host_bits` 0–9: report entry, report returned (may have skipped a busy
  renderer), gate closing published, before presenter acquisition, acquired
  and entering detach, detached, detach error, drain error, gate returned,
  cache lock attempt. 10–15: save entry, saved, no save, save error, cache
  lock error, host path end. `GateClosed` without `Draining` is before
  the retained lock, including the pre-existing close-order output.

### Windows reconciliation

Checked `11903517^..11903517`. Of the six existing files only `host.rs`
overlaps. `git apply --check` on its isolated diff refused context at
old line 110; a context-reduced **check only** located the unchanged
five-line report at 121. No patch applied. Keep that branch's import,
field and `SourceClose::new(&mut renderer)` construction. In this version
replace just `Host::close_report`'s old `try_lock`/`kept_lines` body with
`self.source_close.report(&self.renderer);`. Retain the delegate to
`close_window_observed` and its single call to `close_report` between
Report and Reported. No duplicate report, presenter close or cache save.
No SourceClose in the 6342 host or this CPU result; no combined build
or Windows verification claimed.

## CPU evidence — 2026-12-13

Commands above in order, validator set, no Vulkan or dump flags. PID /
launch load 1,5,15 / exit. No pre-existing product failure reproduced;
these test the new evidence against controlled blocking.

* 45302 / 1.51,1.94,2.75 / 0, **5/5 GPU**. Running frame while the
  second job's capture is discarded: queued 2, active 0x111, returned 0,
  joining, then returned 0x110 and joined. Idle blocked 0x123, then
  0x160 and original injected error after release. Saturation sentinel
  and disabled real command execution. Held presenter → draining without
  acquired → blocked detach after release → original detach error. Poison
  during acquisition reports drain failure, never invokes detach.
* 45328 / 3.38,2.30,2.87 / 0, **5/5 CLI**. Real asynchronous close held
  in stop callback before publication, then successful no-host join;
  observer during held publication lock; reader sees live job despite
  simulated sink failure, command finishes; invalid/off, three-row cap
  and joined footer; lifecycle lock poison reports error before stop.
  Held callback controls have bounded channel rescue, no real device.
* 45374 / 3.56,2.52,2.91 / 0, **8476 passed, 0 failed, 43 ignored**
  across 162 summaries including repeated modules and guarded returns.
* 47611 / 8.59,5.04,3.89 / 1, fmt import/brace/blank-line corrections.
  47652 / 12.19,6.39,4.44 / 0 fmt. 47662 / 11.22,6.47,4.50 / 0
  workspace Clippy, existing translator manifest warning. PIDs gone;
  `git diff --check` clean. Lead's docs/14 edit predates this work.

## Next proposal — separate grants, not run

No performance profile or automatic rerun. First have lead coordinate the
active-job boundary with Windows and independently check the CPU fixtures.
If the safety review permits a diagnostic, first request one release gate
`cargo build --release --locked -p cli --bin psxrs-build` (600 s) and
pin its SHA-256. Then request one supervised Mac M2 Ultra warm `lift`
`flmac-ramp`, 720 s + 60 s cleanup, observer/harness/verified player
only plus **one conditional stack sample**. Reuse the FLMAC-RESOURCES
lock, original inode and verified cache-only clone/exchange/finally
restoration, patched driver, v2 image/manifest, single control issuer,
status and capture deadlines. No resource map, metadata or attached
Metal profiler. Require PID-matched, advancing snapshot indexes before
accepting evidence. A writer failure or stale stream is missing evidence.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 \
  --source /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --exe "$PWD/target/release/psxrs-build" --label flmac-close-progress \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env 'PSXRS_DIAG_CLOSE_PROGRESS={run}/close.progress'
```

Read the diagnostic passively alongside completed status, frame and
validated build records. Flag the first flat command ordinal separately
from last present, capture request and quit. If controls stay responsive,
no safety stop is pending and **10 s** elapse without present advance
or verified new build while frames were expected, recheck exact player
PID, parent, executable and test root. Start asynchronously, once:

```sh
/usr/bin/sample "$PLAYER_PID" 3 -file "$RUN/close-progress.sample.txt"
```

Separate **8 s outer bound** including finalization; never wait on this
in the supervision loop. Stop only that owned sampler on expiry or
shutdown. If previously unused and close alone stalls, allow the same
single sample at +5 s after quit instead. Never delay a stop, capture
deadline, 20 s front guard or cleanup to collect evidence. No restart
after a fault. Preserve errors, G40, process exits, lock and seed checks.

If a plateau recurs, compare the pre-quit command/idle serial and stack
with the later stop bits. A join pending on that same ordinal prioritizes
the active call's wait chain; a returned queue stop refutes join as the
current close blocker. Drain without acquisition vs acquired without
detach distinguish presenter contention from work inside detach. If
commands keep progressing while flips stop, investigate upstream flip
production/presentation rather than declaring a parked worker. Missing
stacks, censored intervals or fast transitions stay unknown. No claim
of a fence, lifetime defect, GPU reset or diagnosis of historical 6342.

## Live result — `87186593`, 2026-12-13

**No sustained stall in this run.** All 4777 snapshots were readable.
At close the queue was briefly joining an active non-frame job. That job
returned; the worker joined, the presenter detached and the cache was
saved. **G40 true.** Neither sample trigger fired. This validates the
observation path in a progressing run, not a fix or cause for frame 6342.

### Launch, exit and integrity

`build/play/20261213-174735-flmac-close-progress`, one M2 Ultra `lift`
run, exact command above under docs/14, 720 s + 60 s cleanup. No rebuild,
map, metadata, timing probes, profiler, manual control, retry or relaunch.
The lead's release was checked before and after, and the actual host
agrees in `game/lift-run.log:1`:
`7b56f21fe9be7ab6baa5fe46df65d2ed67c6797a30e147e268c4c9a82727887a`.
Same verified v2 `FirstLightClock` lift image `9d43da74…`, manifest
`f91cd39a…`, ICD `ca22418e…` and dylib `4b720b6d…` as FLMAC-RESOURCES.
`player.out.txt:354,369` MoltenVK 1.4.2 psxrs on Apple M2 Ultra,
concurrent dispatch and chain render enabled.

* Supervisor **49989 exit 0**, harness **49993 exit 1**, player **49994
  exit 0**. Both startup notes verified the same child's PID, parent,
  full host, package and test root. Launch load 2.15/5.53/5.23; observer
  +256.969 load 3.95/4.41/4.78, RSS 6891696 KiB, CPU 384%. At +483.006
  load 5.84/5.18/5.02, RSS 9042624 KiB, CPU 54%. Sampled peak 9238976
  KiB. Harness load 19/18/17% near +245/255/265 spawn s. Player absence
  verified by +498.061 observer s, harness exit +561.152. Independent
  `ps` check all three gone. No loss/reset/freeze or safety stop.
* Free before and under atomic `psxrs/build/gpu.lock`. APFS cache-only
  `clonefile` and `renamex_np(RENAME_SWAP)` reversed in finally. Original,
  clone, active and restored sorted tree SHA-256
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475**, wrapper `cfacb28a…2628` independently
  rechecked, lock gone. Used clone `build/flmac-close-progress` inode
  **34700297** separate. 8553 starting records, 70,920,416 cache bytes
  loaded in 236 ms, 5324 modules read and 1268 graphics/430 wave queued
  in 1174 ms. 354 modules translated, 1357 graphics worker builds, two
  at draw, two wave builds at dispatch. Validated 91 new graphics keys;
  final kinds 5676/2/1592/1359/431. Verified record lengths, versions,
  digests, filenames and keys for kinds 3–5. Final 73,192,278-byte cache
  payload, length, digest and Vulkan header/UUID verified; wrapper SHA-256
  `d72175fc8880a6d9febebd35d9334c5e5eda6f7c7c009c97e7e6846a09767d97`.
* **Strict failure solely 14 primitive-restart warnings**. 136/136 steps,
  486 metrics, 1821 status replies, 796 mac-ctl events, 88 in-process
  1920×1080 PNGs, no capture recovery, zero skipped draws. Silent audio
  device 2 false, eight underruns. Sheet 1 shows the flashlight prompt at
  009–011; sheet 8 shows the player crossing a doorway and reaching a
  fence. 10048 CSV rows, 10047 intervals, p50/95/99/max
  39.553/93.404/144.168/1062.090 ms, 390 >100 ms. No speed comparison.
* Read-only `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`
  (120 s each) 50186 result/G40/controls, 50195 snapshot validation,
  50196 stores and seed, 50207 plateaus and frame cross-check, all exit 0.

### Snapshot coverage and first flat work

`close.progress` 357269 bytes, SHA-256
`52608ce189d21b489598909ac83615423115f2794ccefbb445d1c601fe5d81c1`.
PID 49994, complete newline-terminated rows 0–4776, no gaps in indexes,
no footer. Unix spawn 1797202055.909046, CSV shift +1.948954 s. Using
snapshot Unix microseconds, coverage +0.569177…493.851158 spawn s.
Monotonic spacing min/median/p95/max 100.022/101.992/110.062/113.937 ms,
read brackets ≤7 µs. Unix minus monotonic midpoint relative to spawn
568846–568954 µs, maximum adjacent change 3.5 µs. Enqueue, active serial,
return serial and latched bits monotone; no observed ordinal inversion,
failure flag or saturation. This samples states, not every transition.

* First nonempty index 13. First repeated triple indexes 15–16, +2.169887
  to 2.279920: queued = active = returned 50, low byte 0x36, **between**
  jobs after a frame with selected idle. No active blockage established.
  First sustained non-frame job observed ≥0.5 s was ordinal 2299 at
  +16.809453…17.331488, inside flip 460 (725.967 ms); it resumed.
* Flip **6342 completed at +248.177031**. Index 2400 at +248.189137:
  31923 queued / 31922 executing / 31921 returned. The earlier failure's
  elapsed plateau +256.364699…344.49 instead spans 852 snapshots with
  returned serial 32983→41602 and no equal adjacent return serials.
  Between 010 reply and 011 request all 290 snapshots likewise advance;
  011 succeeded at +281.847. Last status +493.00 frame/flips/accepted
  10040, GNM 22175. Elapsed landmarks and ordinal matches are controls,
  not proof the same commands or poses were executed.
* Longest pre-close flat triple: indexes 4660–4669, +481.804675…482.755060
  (**950.385 ms observed span**, not exact duration). 53406 queued, 53399
  active non-frame, 53398 returned. Next snapshot +482.865088 returned
  53416. Flip 9920 ends +482.770472, 1062.090 ms with 958.006 pipeline
  ms, 19 modules, seven pipelines and 13.632 batch-wait ms. Seven verified
  new graphics completions +481.829…482.757. Plausible compilation work,
  not a specific key-to-job wait proof. No comparable multi-second plateau.
  No active idle callback caught in flight; 413 between-job rows carry
  the selected-idle bit. The longest repeated positive accepted-present
  status span was 0.75 s. Neither 10 s no progress nor +5 s delayed close
  occurred. **No sample PID/file; no stack attribution.**

### Close: what was actually observable

Snapshot times below relative to spawn, not the front's local clock.
`player.out.txt:3917–3923` quit 2005 enqueue/dequeue/reply/written,
DONE RIP/source/kind `7fff000000000163/140a690a0/3`, backend 0, zero
reported leak counters. `game/run.log:2204–2206` front socket quit
493.16 → acknowledged detach 493.45 → shell closed 493.46.

| Index | Spawn s | Queued / active / returned | Stop / close / host masks (decimal) |
|---|---:|---|---|
| 4773 | 493.530852 | 54454 / 54449 job / 54448 | 0 / 0 / 0 |
| 4774 | 493.640912 | 54457 / 54456 job / 54455 | 207 / 127 / 0 |
| 4775 | 493.741108 | 54457 / 54456 between / 54456 | 463 / 895 / 1855 |
| 4776 | 493.851158 | 54457 / 54456 between / 54456 | 463 / 895 / 1855 |

4774 recorded worker entry, stop callback return, closing publication,
queue stop, unlocked queue disposal and join entry, no joined bit yet.
4775–4776 show successful join and queue return, Host entered, renderer
report returned, gate closed and drained, detach succeeded, cache lock
acquired and save entered. Final queued ordinal 54457 did not appear as
an executed return; this is consistent with one discarded tail, not a
stranded active job. The sampled join transition is bracketed, not a
100 ms join duration. `player.out.txt:3928–3930` independently logs
presenter stop and detach at Unix 1797202549.587 (+493.677954, ms
precision), then cache saved. No separate observed dwell in drain or
detach. The snapshot stream ends **inside the save bracket**: saved,
host return, worker result, reap and footer were not captured by it.
This is censored evidence, not evidence of a stuck save. G40 true in
both report and independent `play_close.summary`, socket reply `quitting`,
no cleanup errors.

**Decision:** keep the bounded observer as a discriminator. No evidence
here supports changing join, drain, detach, cache policy or deadlines.
If a later separately authorized workload reproduces a plateau, capture
the conditional stack on its first qualifying ordinal and compare that
ordinal to the close masks. This run cannot localize the old 6342 wait.
