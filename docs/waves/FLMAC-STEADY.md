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

## Measurement — `55a11739`, 2026-12-13

**47 matched flips. Prioritize feeding the recorder and identifying one
repeated fragment-heavy pass.** Rendering dominates both GPU cuts. Keep
compute in contention: the planned depth-zero filter misses real dispatch
IDs. No evidence for optimizing lane-image scans on this leg.

### Ownership and outcome

* One `build/play/20261213-032834-flmac-steady`, commands and limits above.
  Preflight hashes matched, host/image/manifest matched again after exit.
  All starting store payloads, lengths, versions, filenames and kind 3–5
  keys checked; counts as required. `player.out.txt:354,368–391`: patched
  MoltenVK 1.4.2 concurrent dispatch and chain render, 67,961,458 bytes
  loaded in 140 ms, 5,233 modules and 1,244/397 pipelines in 1,055 ms.
  363 bank handouts, 34 dispatch builds, 1,268 graphics worker builds,
  zero draw builds, 91 translations / 47 ms over the **whole** route.
* Observer **802 exit 0**, harness **803 exit 1**, owned player **804
  exit 0**. Launch load 2.39/3.01/3.73, attach 5.85/4.44/4.10;
  screen sharing, Chrome, WindowServer and Terminal active. Harness
  25/23/22/23% at +344.6/354.8/365.3/375.6 s. After 031 file/reply,
  forward pad, live frames and PID/parent/command recheck, profiler
  **824 exit 0** (+347.596–383.291 observer s, 35.698 s including
  finalization). No safety event, recovery, conditional sample or retry.
* 136/136 steps, 88 captures, 1,828 statuses, 9,762 frame rows, 483
  metrics records. Zero skipped draws. Harness failed solely on 14
  primitive-restart warnings. Quit 2012, `DONE` at `14018de50` from
  `140480f97` kind 4, backend status 0, no leak counts, guest log clean.
  Worker stop and surface destruction +492.123 spawn s; socket quit
  491.97 → acknowledged detach and shell closed 492.26 front s. Mac
  G40 true in report and replay. Player gone +492.791, harness done
  +558.016 observer s. Lock released; independent PID/lock checks clear.
* TOC confirmed run 1 and all schemas; serial TOC/GPU/encoders/CPU
  exports **890/902/904/906 exit 0**. Read-only Python PIDs 760, 919,
  920, 924, 925, 939, 940, 977, 980, 993, 1009 exit 0. Analysis 922
  exit 1 sorting mixed list/tuple intervals; normalized pairs and reran
  offline. CPU counts below resolve frame references as well as stack
  references (discard 977's unresolved stack breakdown).

### Selection and skew

Sheet 3: officer → booth → light, forward `pad-read` +345.843–357.894.
Spawn Unix 1797150514.904459, CSV start 1797150516.363, trace start
1797150864.215 (+349.310541), TOC 6.911666 s. First CPU/GPU player
observations at trace +0.394559/0.395122; both extend past +6.90.
031 reply to 033 request +347.302202–353.815124: 86 whole intervals;
59 inside nominal trace, 54 after requiring both streams started. Drop
seven overlapping 032 (+350.350979–350.778120), no other exclusions.
Zero counted creates/translations; no slow-tail trimming. CSV 8215–8221
and 8229–8268 give half-open trace windows **[0.397344,0.945708) and
[1.478677,4.443207)** by consecutive flip ends (3 µs total difference
from summed rounded intervals). Never bridge the capture hole.

| Moving booth | n | FPS | mean / p50 / p95 / p99 ms |
|---|---:|---:|---|
| Matched trace | 47 | 13.379 | 74.742 / 74.750 / 87.162 / 88.463 |
| Prior warm, same offsets from 031 reply, own capture removed | 50 | 14.334 | 69.766 / 70.960 / 75.149 / 82.471 |
| This full 031–033 minus capture | 79 | 13.486 | 74.152 / 74.340 / 87.208 / 91.283 |

Matched mean +7.1%; not a measure of profiler overhead alone. Different
load and expanded warm store. Nearby 139/126-flip groups (`:2352–2357`,
`:2425–2430`) show 32.31/35.12 ms Vulkan span union, 39.67/43.84 ms
gaps, GPU state 7.0/7.8 of 15. Not Metal active intervals or exact cuts.

### What occupied the device

All XML references resolved. Synthetic PID/state/depth negatives, reference
lookup, disjoint clipping, nested/adjacent unions and leave-one-out
subtraction passed. Of 67,986 GPU rows, 30,297 selected PID 804 Active
depth-zero rows match **22,237** distinct (command buffer, encoder) IDs
and application labels, including clear suffixes. Union per class and
exclusive = total minus union of all other classes, clipped to both
windows. No unknown labels. Depth-zero vertex/fragment/compute channels
6.39/11.46/7.57 ms; vertex/fragment overlap 0.061. Compute channel
includes blits. All values below ms/flip.

| Class | Depth 0 union / exclusive | All active depths union / exclusive |
|---|---:|---:|
| Begin rendering | 17.683 / 17.529 | 17.734 / 15.247 |
| Dispatch | 2.569 / 2.568 | 7.161 / 6.709 |
| Copy image | 3.859 / 3.855 | 4.072 / 3.997 |
| Counter sampling | 1.010 / 0.895 | 1.053 / 0.398 |
| Copy buffer | 0.027 / 0.027 | 0.032 / 0.024 |
| Clear color | — / 0.043 | 2.453 / 0.043 |
| **Player union / uncovered** | **25.228 / 49.514** | **29.604 / 45.139** |

* Primary inter-class shared coverage 0.181; union 24.99/25.27 in
  the two windows, always below elapsed. Sensitivity: 908/24/1 additional
  rows at depths 1/2/3. Of 1,243 application dispatch encoders starting
  inside the windows, 169 appear **only** at depth 1. Unioning all active
  rows by ID/time (23,061 IDs) adds 4.376 ms, not their summed duration.
  Dispatch-exclusive ≥3 ms on 17/47 vs 47/47 flips; render and image
  copies qualify on 47/47 either way. Do not infer shader time from
  nesting or count clear time twice. Other processes' depth-zero work
  covers only 1.55/1.08 ms of the respective holes.
* **One render encoder >2 ms in every selected flip**, 3.045–6.667,
  median 4.749, mean 4.752 (fragment 4.473, vertex 0.279). Exclusive
  4.705 primary, 2.436 with nested work included. Always between another
  render and an image copy in the same buffer ignoring counter markers.
  Example Metal frame 35, buffer 74553299452, encoder 74553299462.
  5,023 depth-zero image copies between renders in-buffer cost 3.254
  ms/flip. Neither a sea shader nor redundant self-copies proven.

### Feed in parallel

2,802 primary internal gaps ≥100 µs, 46.39 ms/flip; 41.98 after a
counter marker. Ignoring those markers for **labels only**, render to
render accounts for 22.70 ms. All-depth sensitivity: 2,673 gaps, 42.12
ms, render to render 22.67. Of these, 3.88 ms stay inside one buffer.
For cross-buffer gaps, intersect with the next buffer's first encoding
start to last encoding end: 3.37 ms before, **22.69 during** (21.77
recorder, 0.92 packet), 12.18 after. An encoding envelope includes
pauses; end is not commit. Queue readiness and lost time remain unproven.

13,403 Running samples, fixed 1 ms weights. Inclusive weighted ms/flip
below; last column is sample **count** inside those 21.77 ms/flip of
recorder-envelope gap intersections. No off-CPU durations or additive
thread budget. Symbols include mutex syscalls, clocks and tracing.

| Stack-verified role / TID | Total | Selected inclusive stacks | In intersection |
|---|---:|---|---:|
| Recorder `dbf051` | 44.79 | record_overlapped 39.83, objects 25.04, record draw 10.77, Textures::image 5.89 | 880; objects 586, image 151 |
| Binds `dbf053` | 40.17 | bound::add 10.60, Recorder::record 7.51 | 956; add 249 |
| Looks `dbf052` | 37.28 | DrawWords::prepare 8.83, LookBatch::batch 8.47 | 946; batch 215 |
| Packet `dbf062` | 34.72 | stages::load 14.13, run_lane 4.32 | 621; load 326 |
| Submit `dbf064` | 1.28 | vkQueueSubmit 0.74 | 1 |

### Decision for the next grant

1. **First code A/B: recorder single kept-texture hit.** 277 samples
   under `Textures::image`, 166 with mutex symbols; 151 in the above
   gap intersections (3.21 weighted ms/flip). `texture_room::index`
   shares the map with looks. `render/textures.rs:77–97,125–136` sends
   even one `Kept` through `texture_batch::images`: allocates a result
   vector and locks for stamp/LRU, then `texture_room::make_room` locks
   again even below budget. For one `Kept` under limit, retain
   `uploads.release_done()?`, use counter, measurement and `kept_image`
   identity check exactly once, return the existing Arc directly. Keep
   batch path for new/over-limit cases. No skipped validation, shared
   watch change, stale reinsertion or extra lock across driver calls.
   Count actual eligible hits, allocations and lock acquisitions; test
   replacement between lookup/use, eviction, stamp/LRU, last-owner
   refusal and upload errors against original (`tests/kept_textures.rs`).
   Reject if rare, contention just moves, or matched unprofiled wall/tails
   and recorder cost don't improve. 5.89 ms is inclusive, not a saving.
2. **Device follow-up:** correlate the repeated pass and surrounding
   copies with bounded pass ordinals, target/write generations, pixel
   hashes and actual copy extents before changing shaders or transfers.
   Keep grouping; no per-dispatch split. Require exact mapping, output
   parity and lower active union as well as wall. If readiness is still
   ambiguous, join reservation/submit times to IDs before tuning holds.
3. Lane-image scans do not clear the gate: two named packet samples,
   zero `compile_lane`; inlining limits attribution. Defer. No new run
   or implementation implied by this measurement.
