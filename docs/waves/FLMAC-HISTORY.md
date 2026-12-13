# FLMAC-HISTORY — submission history lock order

## Plan

`flmac-history` at `ef8570e9`, CPU only, docs/14 FLMAC-HISTORY.
Use the offline finding in `b0ce657e` as a hypothesis, not a diagnosis
of frame 9117. Work only in `crates/gpu/src/services/platform/`
`in_flight.rs`, `in_flight_report.rs` and focused history siblings/tests.

1. Reproduce the inversion on the current history path with isolated
   state, controlled CPU completion proofs and bounded rescue. Check both
   normal history and loss reporting before changing lock order.
2. Move polling and final proof disposal outside the history lock. Retain
   bounded work and storage, submission order, exact generation identity,
   confirmation, readiness/error meaning and probe snapshots.
3. Exercise concurrent mutation, reuse, cap, disposal, failed readiness
   and probe mode. Run the four sequential CPU gates, 600 s each with
   the Mac validator and no device/game opt-ins. Record counts, PIDs,
   results and limitations here.

## Diagnosis and red gate

`ef8570e9` and `17f90755` have identical `platform/in_flight*` source.
The offline report (`b0ce657e:docs/waves/FLMAC-KEY-REUSE.md`, “Concrete
wait cycle”) describes this possible order:

1. A joined fence waiter holds its state while waiting for its proxy.
2. A producer holds global `STATE` and polls that fence to prune history.
3. `gpu-submit` needs `STATE` in `submitted` before it can assign the
   proxy. The loss reporter could hold the same lock across the same poll.

To test the history side without a device, I extracted the original
`sent`/`submitted` bodies and report entry behind a parameterized history
mutex. The production entry points use `STATE`; tests use private rings.
Before changing lock order, PID **89595** ran the exact focused filter:
10 passed, **4 failed**. Both prune and report returned
`history blocked confirmation needed by the poll`. Both ready removal and
capacity eviction returned `last owner dropped under history`.

The fake completion signals entry into `is_done` and cannot return until
the test supplies a proxy-assignment token. The test tries the **same**
mutex required by confirmation while the poll is parked. If available
it executes production `submitted` before allowing the poll to return;
if unavailable it releases the poll first and fails after joining. Both
channel waits have a five-second rescue bound. No sleeps or inference
from a slow thread. Drop sentinels independently check mutex availability.
This proves the lock dependency with controlled CPU proofs, not that
these three threads were in this order on frame 9117.

## Correction

* `in_flight.rs` routes the normal entry points through
  `in_flight_history.rs`. Under one lock, move the open recording,
  assign its monotonic submission number, enforce the 24-entry cap,
  publish the new submission, and copy just the older head's number and
  `Done` if present. Publish before polling so concurrent senders cannot
  reorder handoffs around a slow poll. A concurrent report may therefore
  see a still-unpruned prefix.
* Move any capacity victim out of the mutex. If that head was pending
  or snapshot-only, stop there, as the old ready-prefix rule did. For
  each ready candidate, reacquire only to remove the **same numbered
  front** and get the next older candidate. Stop on a changed front,
  pending proof, probe snapshot or this handoff's number. The popped
  submission and cloned proof are released outside the lock. No buffer
  handle comparison as a substitute for generation identity, no retry
  on concurrent replacement, no write-back of an old snapshot.
* At most 24 prior polls per handoff, including a capacity victim. Each
  successful match advances the front; later appends are excluded by the
  original number. No new per-submit snapshot vector or full history copy.
  A pending head needs no second lock. The cap remains in force even
  during a blocked poll. This bounds work, **not** time inside a poll.
  `submitted` still confirms the latest occurrence in buffer-list order,
  at most once, without skipping a contended lock.
* `in_flight_report.rs` copies just the bounded sent ring, not the open
  recordings or pipeline map. Sorting, readiness checks, formatting,
  printing and snapshot disposal occur outside `STATE`. Queue places
  and bindings reflect snapshot time; readiness is sampled later.
  `in_flight_probe.rs` only gains `Clone` on passive trace metadata.
  Probe records still have no live `Done`. Error readiness remains
  “ready or failed”, never proof of completion or submission acceptance.
  The existing one-shot loss thread and failure reporting remain in use.

## Regression coverage

`platform/tests/in_flight_history.rs`:

* The two blocked polls and two final-owner checks above now pass.
* Stall a ready poll, reuse the same buffer, let another sender prune
  and confirm in reverse order with a duplicate. The late result cannot
  remove the new generation or change either queue place.
* Hold a report snapshot over concurrent prune, reuse and confirmation.
  It retains the original proof and original unconfirmed record; the
  live report has only the new confirmed record. The last snapshot
  reference drops outside the mutex.

`platform/tests/in_flight_prefix.rs`:

* A full ready ring polls exactly the 24 older proofs, never the new one.
* Evicting a pending head does not prune through it. A later failed
  ticket remains reportable and its actual wait still returns error.
* More than a ring of probe generations on one buffer retain only 24
  snapshots, reject stale signal evidence, confirm only the latest,
  and perform zero polls or live proof retention.

Existing binding compression, report order, failed generation, joined
proof, handle reuse and empty replacement tests passed too.

## CPU gates

Sequential, 600 s each, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`
throughout. No device, game, dump or diagnostic opt-ins. Python wrappers
used `/usr/bin/python3` with `PYTHONDONTWRITEBYTECODE=1`. Loads below
are 1/5/15 minutes. All listed PIDs checked gone.

| Command | PID | Load | Exit / result |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib in_flight` original order | 89595 | 2.28/2.25/3.16 | 101, 10 passed / 4 failed |
| Same after correction and controls | 89619 | 2.07/2.19/3.03 | 0, 18 passed |
| Same with loss-owner race | 89642 | 2.24/2.19/2.96 | 0, 19 passed / 777 filtered |
| `cargo test --locked -p gpu` | 89660 | 2.43/2.24/2.97 | 0, 7653 passed / 0 failed / 43 ignored, 143 summaries |
| `cargo fmt --all --check` | 90313 | 9.89/5.41/4.17 | 1, assertion wrapping in `tests/in_flight_prefix.rs` |
| Same after scoped wrap | 90330 | 10.68/5.96/4.40 | 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 90348 | 12.25/6.61/4.67 | 0 |

The final filter ran 15 tests in `platform::in_flight` (nine new),
plus four other names containing `in_flight`. Device opt-in returns
in the full suite do not demonstrate device execution.

## Limits and next evidence

This removes the history-lock edge only. No evidence here identifies
the original stall, proves clean live shutdown, measures CPU cost or
verifies a real driver-loss report. The old-ticket proxy wait and
command-thread stop findings in the offline report are separate.
For attribution, first review bounded, nonblocking stage markers for
submission confirmation, pending proxies and command join. A future
separately granted Mac lift check should exercise ordinary history:
`PSXRS_DIAG_FLIGHT=1` changes the very proof-retention path at issue.

## FLMAC-HISTORY-VERIFY — 2026-12-13, `cd7eccf7`

**136/136 steps and 88/88 captures, but failed shutdown.** The worker
logged surface destruction and saved the cache. Five seconds into close
`lift-run` was still executing a guest clock loop. The front aborted at
20 s; Mac G40 false. No repetition of A's sustained stop at 9117 on
this traversal, but **the streets differed**. This run neither identifies
the cause of A's stall nor proves it fixed.

### Scope, commands and ownership

`flmac-history-verify` against `17f90755`: only submission history,
its tests and documentation differ. No graphics key-reuse experiment.
Docs/14 FLMAC-HISTORY-VERIFY, one 600 s release build followed by one
M2 Ultra lift verification, 720 s + 60 s cleanup. In
`/Users/chris/Projects/psxrs-flmac-verify`:

```sh
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-history-verify \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

* Build 90977 exit 0 in 12.39 s, load 7.97/7.00/5.34, gone before
  launch. Host SHA-256 `048d318ac61a82b364bd344a4908d9a1535c2eed2292def7074675d606d0b415`
  before and after and in `run.json` and `game/lift-run.log:1`.
  Unchanged v2 image `6c67e49c7d3e9f6488754bf64db8b21b552991f5c38b37975ffa64661dccfc51`,
  manifest `32b39fd7ed9d15a77cc7a3142363e084fe762527a0e57aa0efb90342ed2ac08f`.
  Confirmed `_lx_runner_lifecycle_v2`, `_lx_runner_run`, `_lx_hook`.
* Preflight 90979 exit 0. Original cache inode 32889077, 10,398 files /
  511,552,623 bytes, full relative-path/content tree digest
  `947e1b13e7479c48dddf88883e7631db6de132ea67e4147219799638266da17f`
  rechecked under the GPU lock before spawn. Identical to A's initial
  seed, not A's output. Scenario definition, steps, source and image
  match A. Ordinary history: no inherited PSXRS/VK overrides, no
  `PSXRS_DIAG_FLIGHT` in player settings. Patched MoltenVK 1.4.2 psxrs
  (`player.out.txt:354`, sample `:519` UUID `25B9B65A…`).
* Run `build/play/20261213-015016-flmac-history-verify`. Observer 91009
  exit 0, harness 91010 **exit 1**, verified player 91011 **exit −6**
  (SIGABRT). Launch load 3.91/6.00/5.11; WindowServer, Terminal,
  OpenCode and screen sharing active. Harness 13–30%, 23/22/21/21%
  at +346.6/356.8/366.8/376.9 s and 23/22/20% at +458.2/468.5/478.6.
  Player gone +515.746, harness gone +581.732 observer seconds. All
  owned PIDs checked gone, atomic GPU lock released. No relaunch.
* External observer followed FLMAC-CAPTURE: separate status, frame,
  metrics, control IDs/ticks and validated build progress, checking
  monotonic deadlines during file activity. Only the harness issued
  controls. No recovery, manual stop, observed device loss/reset or
  display freeze. No 10 s interval without either presentation or
  verified build progress triggered sampling. The **5 s close** trigger
  fired once at observer +500.655. Rechecked parent and executable,
  ran `/usr/bin/sample 91011 3 -file "$RUN/history.sample.txt"`
  asynchronously, PID 91052 exit 0 after 3.778 s (10 s bound), load
  5.53/5.38/5.12. SHA-256
  `4ba43e86586a52329d7483e02f1492102fd8c66d665c966393c67dca353feb14`.

### Movement, commands and frame latency

Visual review of in-process sheets 3–8. Past the officer, booth and
light, 034 Circle prompt, 035 burst (visible bright magenta wedge at
right; no pixel-parity claim), 036 shed, left gap 037, past shed and
cooler 038–039. Guest forward +348.083–360.057, Circle + forward
+363.045–366.234, left correction +367.590–368.779, W +369.788–373.795.
042–044 aerial, 049–055 Salmon Lake and overpass, 057 white transition,
058 police objective, Seattle Center wall and roofs 061–072.

**Street control:** A's 073–075 showed Georgetown, curb and bus, then
076 failed. Here 073 was on a brick wall, 074–076 climbed to a roof
above elevated rail, 077–080 passed the train/hotel and another wall,
081–088 Market District, eventually against a wall. Guest Circle +
forward +455.514–463.616 and +465.741–473.780, W +475.776–487.687.
Do not score the final stationary view as walking or treat the rooftop
as a matched replay of the Georgetown road.

`steps.jsonl` status samples in spawn seconds:

| s | Game flips | GNM submits | Accepted presents |
|---:|---:|---:|---:|
| 448.09 | 9076 | 19385 | 9076 |
| 451.06 | 9147 | 19573 | 9147 |
| 458.22 | 9294 | 19979 | 9294 |
| 463.21 | 9331 | 20106 | 9330 |
| 465.73 | 9354 | 20198 | 9354 |
| 468.21 | 9382 | 20310 | 9382 |
| 475.63 | 9470 | 20650 | 9470 |
| 494.64 | 9731 | 21731 | 9731 |

The last status is not the final present count. CSV flip 9117 ended
at +449.783 (39.446 ms, no creates), near 071's wall, not the same
work as A's flip. The last CSV flip was 9742 at +495.341. GNM counts
are completed host buffer runs, not direct proof of device completion.

Read-only analysis 91092 exit 0, `play_frames` shift +1.852433 s.
Whole intervals between first capture reply and last request, nearest
ranks, intermediate captures included. Counts are creates/translations.

| Cut / spawn seconds | n | FPS | p50 / p95 / p99 / max ms | >100 ms | Counts |
|---|---:|---:|---|---:|---|
| 031–033 booth 349.520–356.063 | 89 | 13.938 | 69.24 / 91.45 / 92.74 / 92.74 | 0 | 0 / 0 |
| 035–039 burst 364.549–372.457 | 81 | 10.421 | 88.86 / 124.66 / 223.20 / 223.20 | 12 | 0 / 0 |
| 073–076 roof 455.477–461.455 | 65 | 10.977 | 102.02 / 166.92 / 401.65 / 401.65 | 33 | 5 / 8 |
| 076–080 rail 462.192–471.710 | 97 | 10.312 | 91.92 / 176.58 / 431.92 / 431.92 | 22 | 5 / 0 |

Booth/burst edge intervals excluded 74.55/95.20 and 86.14/96.97 ms.
A's corresponding 14.092/10.292 FPS and p95 74.60/177.27 ms are
descriptive only. Different load, timing and cache acceptance, one run.
Mixed progress buckets ending +357.882/+367.937/+377.987/+468.218:
GPU busy/idle/idle before full per flip 33.70/40.66/30.08,
35.52/54.78/38.81, 37.95/56.53/45.04 and 42.65/70.66/54.30 ms;
mean clock states 7.1/7.3/7.4/6.6 of 15. Not cut-specific attribution.

### Store and stalls

`player.out.txt:368,796–797,3701–3707`: accepted the baseline
`417b3180…` file, 86,253,859 bytes loaded in **84,825 ms**, 6428
modules read and 1595 graphics + 515 wave-bank keys queued in 85,126 ms.
A reported 145,674 ms for load; neither timer isolates driver creation,
writer acquisition or merge. 38 dispatch builds / 1254.5 ms before
the load line, seven / 541.1 ms later. 14,405,735 ahead requests;
1624 graphics worker builds, zero at draw, 515 wave-bank boot builds,
328 given, 45 at dispatch. CSV agrees on 2184 creates (8 first row),
96 translations / 49 ms. New kind 1–5 records +96/0/32/29/7. Verified
29 new graphics keys with embedded completion times +428.969–477.560;
seven new lane-layout keys correlate by mtime to separate later builds
within 0.86–1.81 ms. Post-run wrapper and payload check passed,
87,446,623 bytes saved, file SHA-256
`c13f1665937c11a8b68c975e50a0577840d0112dab6b7f23c0f21652c1aea378`.

430/20/4/1 intervals over 100/250/500/1000 ms. Worst flip 464
+16.732–27.431, 10,698.774 ms with 142 creates, 8956.316 ms pipeline
phase and eight dispatch builds / 1017.5 ms. Verified build activity
inside that interval. Flips 3259 and 3526 took 843.512 and 714.861 ms
without creates. Flip 9400 +470.369 took 431.919 ms with four dispatch
builds / 340.7 ms; 9486 +477.602 took 608.407 ms with 19 translations,
five creates, 504.60 ms pipeline phase. Timers may overlap.

### Controls, sample and failed close

Analyses 91104 and 91169 exit 0. 1821 statuses, 82 input events,
485 metrics rows, 88 in-process 1920×1080 PNGs. All 796 `mac-ctl`
records accounted for: 88 nine-event captures and four quit events.
No failed control reply, no no-frame response or retry. Median/p95/max
ms: enqueue→dequeue 0.64/1.25/1.59; host→PNG 35.24/156.14/2180.08;
PNG→publish 406.77/435.46/489.48; enqueue→written 450.45/512.86/2196.35.
Longest 001. Capture 076 ID 1865 completed in 736.303 ms
(`:3369–3377`); 088 replied at +495.348.

* Quit ID 2005 enqueue/dequeue/reply/written at control seconds
  494.961589/494.962592/494.962616/494.962631 (`:3697–3700`).
  Worker stop then **presentation detached: swapchain retired, surface
  destroyed** at Unix 1797145111.779 (+495.422 spawn s), followed by
  cache save. Unlike A, both worker markers exist. No `DONE`, backend
  status or final lift end line. `game/run.log:2204–2205` front socket
  quit 494.96 → fatal 514.96, no front detach acknowledgement or shell
  close. `report.md:159` and independent `play_close.summary` give
  **Mac G40 false**. Harness failure: nonzero player exit and 14
  primitive-restart `VK_ERROR_FEATURE_NOT_PRESENT` warnings. Zero
  skipped draws, no cleanup error list entries. Existing binary64 and
  lane-mask refusals `:457,2459`; no unresolved lane or device loss log.
* `history.sample.txt:24–41` shows AppKit pumping inside `close::wait`.
  `:198–241` puts `lift-run` in `single_process.rs:106` → `LiftImage::run`
  → `lx_runner_run` → guest `f_140436dd0` → `f_14029f9f0` →
  `f_14060bb40` → `lx_tsc`. Of 1459 observations, 1438 at the
  `f_14060bb40 +1688` branch, 1397 under `nanosleep` there. This is
  sampled residency, **not** one three-second sleep. Pipeline workers,
  the remaining commands thread, looks, binds and labels show condition
  waits; `gpu-submit` is receiving (`:242–371`). No presentation-close
  thread or history-lock cycle visible during this sample.
* `crates/build/src/cli/play/run/host.rs:30–44` requires **both** worker
  success and runtime exit. The Mac front's generic 20 s failure text
  therefore does not establish a failed surface destruction. The sample
  points to runtime exit as the outstanding condition during observation.
  It cannot identify the guest condition being awaited or cover all 20 s.
* Read-only cross-check of the actual unchanged package: generated
  `chunk_00055.c:18892,18900` contains `lx_cancel_poll(c)` before the
  clock reads, including the `L_14060bbd0` back edge. But
  `psxrs_cpu.h:209–213` defines it as **0** outside `_WIN32` plus
  `LX_GUEST_LINKED` (`crates/translator/src/c_header.rs:143–147`).
  `runner.c:328–336` only samples time and briefly naps. The image has
  `_lx_tsc` and v2 lifecycle marker but no `_lx_cancel_poll`. Existing
  hook/import stop paths are not a poll at this site.

**Next proposal, CPU only:** exercise a Mac lifted clock/pause loop with
no imports or hook crossings and a controlled host stop. Prove a bounded
main-thread return through the existing host-requested ending path while
preserving genuine guest faults and ordinary clock semantics. Separately
exercise successful detach with a still-running runtime and report the
actual outstanding close stage. Keep the safety deadline. No image or
production changes in this verification; any new build or replay needs
a separate grant.
