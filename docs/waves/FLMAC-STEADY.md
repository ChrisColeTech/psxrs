# FLMAC-STEADY — where to spend the next Mac lift grant

Offline at `a4219d92`. **Measure one moving booth window with Metal System
Trace + Time Profiler before choosing a kernel or queue change.** The largest
measured device category is graphics batches; the larger wall-time opportunity
is the delay between submissions. Neither counter identifies the limiting work.

## Two budgets, same warm run

`build/play/20261213-025555-flmac-clock-stop-warm` (retained **pre-stage**
host, `FLMAC-CLOCK-STOP.md`). Recut `frames.csv` against `steps.jsonl`
offline (PID 352, exit 0), shift +1.518016 s, whole intervals from first
reply to last request, dropping **every** interval overlapping a capture.
031–033 moving booth: 85 flips, mean 69.71, p50/95/99 70.46/75.04/82.47 ms.
035–037 first dash: 31, mean 100.27, 87.49/202.27/224.39; four >100 ms.
Zero counted translations/creates in either; `compile_lane` is not counted.
Booth is the cleaner steady sample. Burst tails aren't a steady budget.

Nearby complete ~10 s progress groups, **not** the exact cuts, ms/flip
unless stated (`player.out.txt:2356–2393,2522–2559`):

| End +s (flips) | 351.978 (145) | 371.991 (105) |
|---|---:|---:|
| Draws / dispatch packets | 3,188 / 228 | 3,851 / 203 |
| Graphics batch spans, all / full only | 23.61 / 15.03 | 28.30 / 22.81 |
| Wave-stream spans (includes lane work) | 7.29 | 8.87 |
| Device span union / uncovered gaps ≥100 µs | 30.92 / 37.77 | 37.19 / 57.78 |
| Gaps ending at full / wave | 26.22 / 5.78 | 40.62 / 12.73 |
| Submissions / queue calls | 54.94 / 39.88 | 62.23 / 50.61 |
| Command submit wall / exclusive dispatch timer | 66.74 / 12.33 | 92.80 / 23.29 |
| Programs / hand-off / bind wait | 15.96 / 8.39 / 11.19 | 26.79 / 11.17 / 8.57 |
| Looks / reads / batch waits | 32.41 / 21.26 / 10.03 | 44.48 / 27.72 / 10.62 |

* **Device:** even uninterrupted measured coverage exceeds 16.67 ms by
  14.25/20.52 ms at mean states 7.7/6.9 of 15. `batch_times` sums spans
  by flush, `gpu_gaps` unions waited spans. Near equality here is not proof
  of engine saturation. `render/record_draw::prepare` includes transfers;
  wave runs also carry non-shader work. ~9 target-part images and ~100 MB
  allocated/flip in both groups are **not** copy counts or bandwidth.
  Older pier Metal traces (`DEV6-FL` § change 2, `3fcdf01e`) found render
  14.25–14.32, lighting first half 3.56–3.58, long dispatch encoders
  6.27–6.29 and image copies 3.07–3.09 ms/flip. Useful suspects only:
  different scene/build, before ISSREF concurrent dispatch and chain render.
* **Feed:** command submits occupy 9.68/9.74 s per group. Full batches
  carry 87/91% of draws; 3,049/2,883 gaps before them average 1.25/1.48 ms.
  A gap names the next arrival, not its cause. `flight::send` → `send_ahead`
  → `command_joined::due` can hold ready work behind the prior timeline;
  the 1 ms alone rule is for held wave-only work. Older `W-FL-MAC-BASE`
  lines 1420–1465: submit thread 808/820 samples receiving, recorder 298
  waiting, looks 303 waiting; command 112 in `before_host` mutex wait and
  129 in lane compile. Includes blocking and a burst; no warm attribution.
  Concurrent/nested times cannot be added. Don't retry WAIT/FEED wait
  shifts, ISSREF 8b dispatch on looks (48.6 vs 38.9 ms), arbitrary batch
  growth, watch bypass, retirement or more descriptor-copy tuning.

## Proposed grants only — one measurement, no build

1. One M2 Ultra lift allocation, same checkout, exclusive GPU lock, observer,
   harness, verified child and one attached profiler. 720 s + 60 s cleanup.
   Require retained host `7b41e337…`, image `9d43da74…`, manifest `f91cd39a…`,
   patched ICD/driver and post-warm store (`760fb675…`, kinds 5231/2/1478/
   1244/397), full package hashes per clock-stop report. Driver checks:
   ICD `ca22418e4c2f7b4458f6181461fe057c7a88e558f2615b50fa89a5f7bb473fd8`,
   dylib `4b720b6dd7509069a1494112b9d83262a1ff789c9aea4f7f579a70c4bffc71ea`.
   Abort on mismatch; this
   profiles the retained binary, **not** a build of `a4219d92`.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-steady \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

   Attach once immediately on completed 031 with forward pad confirmed,
   live progress and PID/executable rechecked. `RUN` = new absolute run
   directory, `T="$RUN/steady.trace"`. Skip if late or unsafe. 180 s outer
   bound including finalization (`R18-FL-DRAW-PATH`: 6 s took 31.51 s).

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s --output "$T" --no-prompt
```

   Same clock-stop monitor, load/PIDs/exits and capture recovery deadlines.
   One conditional `sample "$PLAYER_PID" 3 -file "$RUN/history.sample.txt"`
   (30 s outer) only after 10 s without flip or verified build progress
   or 5 s delayed close; never delay safety action for sampling.
   Stop on hang, unresponsive control, fatal, loss,
   reset or freeze. End owned profiler on timeout; no retry, second control
   issuer or relaunch. Verify socket quit, worker detach, runtime exit, G40,
   all owned PIDs gone before release. Report restart warnings separately.

2. After exit, CPU-only serial exports, 180 s each, plus read-only analysis
   and synthetic checks (120 s, `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`).
   Confirm schemas/run number in TOC before exporting; missing data stays unknown.

```sh
xcrun xctrace export --input "$T" --toc --output "$RUN/toc.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' --output "$RUN/gpu.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-application-encoders-list"]' --output "$RUN/encoders.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="time-profile"]' --output "$RUN/cpu.xml"
```

## Analysis tests and decision

* Keep normal grouping. `resources/timestamps.rs` already brackets command
  buffers; `wait_sent` reads after existing completion. No extra queries,
  waits or markers. `LANE_TIMES`, `DISPATCH_TIMES`, `WAVE_ALONE`, draw-alone
  and batch-sync modes distort concurrency. The driver's `tlgcs` marker
  ends the encoder. `DEV3-FL` counted 778 counter-sample blits/flip in
  serialized profiling. `mvkTlgGpuBusyNs` is approximate, not a breakdown.
* Align trace epoch to **this** CSV and capture/pad clocks. Require ≥30
  whole moving, capture-free booth intervals with no counted builds; retain
  slow frames, report exclusions and profiled skew vs warm. Test PID,
  active/depth-zero filters, XML references, edge clipping and overlapping
  synthetic intervals. Union by encoder ID and label, not channel alone:
  vertex/fragment, dispatch, image/buffer blits, counter samples, unknown.
  Report overlap and each class's exclusive coverage (union minus union
  without it), repeated long encoders and last work before gaps. Check
  union ≤ elapsed; never assign a mixed encoder to one shader or equate
  exclusive coverage with recoverable time. Time Profiler gives running
  weights only; split packet/recorder by stack, looks/binds/submit by TID.
* Rank repeated ≥3 ms/flip exclusive device groups and ≥3 ms/flip running
  producer stacks separately. If lane-image analysis qualifies, CPU A/B
  immutable per-module atomic/read flags and sample-binding pairs instead
  of repeated `compute_lane_images::{atomic,integer_samplers}` scans.
  Test direct/built, integer changes, atomics and refusals against original;
  keep live descriptors and order. If render/copy dominates, first map hot
  encoders to passes and actual copies; ISSREF item 6 failed pipeline format
  validation, so no speculative fetch port. If queue readiness is ambiguous,
  next measure bounded reservation→submit IDs/times joined to existing spans,
  not a scheduling change. No implementation grant here. Reject any later
  candidate on output/order mismatch, shifted waits or no repeatable matched
  wall and targeted-cost reduction. This trace is diagnostic, not a speed arm.
