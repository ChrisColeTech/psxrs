# FLMAC-RECORDER-MAP — CPU plan before code

`ce894d01`, `flmac-recorder-map`, `psxrs-flmac-verify`. The previous
Metal trace (`4f1afc80:docs/waves/FLMAC-STEADY.md`) found one ~4.75 ms
render encoder per selected flip and gaps overlapping recording. Identify
the pass and test whether the recorder already has work at those gaps.

* Restrict changes to `gpu`'s `renderer/recorder.rs`, `platform/render`
  pass recording and actual copy sites, focused recorder-map helpers and
  tests. Follow a ready stamp with the existing draw job; record host
  encode spans and pass membership without changing device commands.
  Inspect available target identity/write counters and shader hashes.
* Opt in to a bounded time window and finite record capacity, with
  explicit incomplete coverage. Anchor monotonic times for offline joins
  to the existing trace and frame CSV. Keep the disabled path cheap.
  No new waits, pass boundaries, queue, retirement, executor or watch
  changes. Report unresolved mappings and scheduling as unknown.
* CPU tests for gating, grouping, timing, truncation and identity. No
  game, device or dump access. Docs/14 serial gates, 600 s each:

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib recorder_map
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

## Implemented

Mac only. `PSXRS_DIAG_RECORDER_MAP=delay_s:duration_s:MiB:absolute-path`
is read once, at the first recorder-ready or target creation hook.
Delay is unsigned 16-bit seconds; duration and row memory are nonzero
unsigned 8-bit quantities. Missing/malformed settings disable it. One
device claims one window per process. The hot path when off has a cached
gate, optional ready token in the existing job and empty-map branches;
no diagnostic clocks, hashes, allocations, logging or new synchronization
per draw. Disabled cost has not been benchmarked.

`renderer/recorder.rs` stamps after target/pipeline admission just before
`push_frame`, on job entry and after acquiring the existing device lock.
The stamps travel with that exact job. `platform/render/recorder_map.rs`
keeps reserved scalar rows with the existing pass; no live guest data,
image references or device ownership moves to the writer. No new GPU
commands, waits, pass boundaries, queue changes or per-draw output.
The first job finishing at/after the deadline seals the buffer. One
detached in-process thread writes it once, outside the device lock, to
a new file only. A stalled/ended run may never publish: reject missing
or partial files. The cap covers in-memory rows; decimal text is larger.
At 128 MiB and 96 bytes/row, ~1.39M rows vs ~0.9–1.1M expected for 16 s
at the previous booth density. Overflow keeps the prefix and counts loss.

### Decode `recorder-map-v1 ns`

`recorder_map_events.rs`: each line is `kind batch pass [decimal fields]`
in recorder order, zero-padded to ten unsigned words. Keep integer ns.
Batch ordinals count `Batch::record` command buffer starts, pass ordinals
restart per batch. Neither is a Metal ID. Ignore leading partial batch
0 and passes without complete `P…E`; require a closing footer
`end <row_count> lost 0` and verify the count.

| Kind | Payload in order |
|---|---|
| S | monotonic before, Unix ns, monotonic after; per batch and at seal |
| B | time after begin, Vulkan command buffer handle (may repeat) |
| A | color export + 1 (0 depth), guest address, target lifetime, writes before first draw, mip, layer, Vulkan format |
| C | before/after actual `cmd_copy_image`, source address, lifetime, writes, region width, height, source aspect mask |
| P | before/after `cmd_begin_rendering`, render width, height |
| D | ready, job taken, device entered, draw commands start/end, linked pixel fingerprint, SPIR-V word count, guest pixel hash, guest hash present, producer thread fingerprint |
| E | before/after `cmd_end_rendering` |
| X | failed job: ready, taken, entered, failure time, producer; invalidate affected work |

`targets.rs` assigns a lifetime on new image creation, not a level
change. Pair it with the existing write count; neither the address nor
the count alone is unique. `record_draw::prepare` notes attachments for
the upcoming pass. `parts::record` captures only issued draw-part copies
(top-left, depth 1), not shared hits, transfers in compute or all blits.
`record.rs` emits every successful draw including continuations; `pass.rs`
records actual close, including closes outside a draw. Linked fingerprints
hash `Shared`'s cached hash, not guest code; use the separate guest field
when present. No pixel has length zero. Direct draws have zero job times.

## CPU evidence, 2026-12-13

All gates sequential, as above. PID / launch load / outcome:

* 4790 / 1.49,2.03,3.30 / 0: initial four focused tests. After adding
  the pre-lock stamp, producer identity and failure/expiry coverage,
  4914 / 1.46,1.95,2.94 / 0: **5/5**. CPU-only synthetic requests and
  regions: invalid/bounded settings and inactive pass; separate ready
  and command times, pixel changes, continuations, direct draw reset
  and handle reuse; failed job marking; generation/write and copy extent
  distinction; overflow, clock brackets, footer and write error. New
  diagnostic, no pre-existing failing product test.
* 4947 / 1.65,1.97,2.93 / 0: **7,805 passed, 0 failed, 43 ignored**
  across 143 summaries including repeated modules and guarded returns;
  library 819/0/3. No Vulkan or dump opt-ins.
* 6612 / 10.22,4.81,3.93 / 1: formatting; wrapped three files.
  6644 / 14.30,6.71,4.68 / 0 fmt; 6653 / 10.73,6.39,4.61 / 0 Clippy.
* 6802 / 10.43,6.56,4.70 / 0: 13.31 s release build; arm64
  `target/release/psxrs-build` SHA-256
  `bad718139d5527992aa35ba06775d63c505cb36ba59d815e05c7dced2f5501ff`.
  PIDs gone. `git diff --check` clean. Existing docs/14 grant edit
  belongs to the lead. No live coverage or speed claim.

## Proposed diagnostic grant only

One M2 Ultra lift, no rebuild, same verified `FirstLightClock` image
`9d43da74…`, manifest `f91cd39a…`, patched driver `4b720b6d…`, fresh
APFS clone of seed `638a9299…` with original restored on every exit.
Same 720 s + 60 s cleanup, lock, observer, harness, owned player and
single attached profiler as FLMAC-STEADY. Include the map writer thread
in player lifetime. Preserve load, RSS, PIDs, faults and exits.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-recorder-map \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env 'PSXRS_DIAG_RECORDER_MAP=344:16:128:{run}/recorder.map' \
  --env 'PSXRS_DIAG_DRAW_RECORD={run}/pixel-metadata'
```

The last setting alone keeps `StageTrace` (`draw_trace.rs:158–165`).
Require **no** `PSXRS_DIAG_DRAW_RECORD_PIXEL`: `draw_record_chosen.rs`
then selects nothing, so no replay, dump or forced inline recording.
Metadata adds work outside the window too. No draw trace or serializing
diagnostics. Check hit coverage, no `.drec` and normal dispatch grouping.

Attach once immediately after 031 completes with confirmed forward
pad, live progress, PID/parent/path verified. Skip if unsafe or late.
`RUN` is the new absolute run directory, `T="$RUN/recorder.trace"`.
180 s outer including finalization; terminate only owned profiler on
expiry. No retry. After all owned PIDs exit, serial CPU exports 180 s
each, verify TOC schemas first; read-only analysis 120 s per invocation
(`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`).

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s --output "$T" --no-prompt
xcrun xctrace export --input "$T" --toc --output "$RUN/toc.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' --output "$RUN/gpu.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-application-encoders-list"]' --output "$RUN/encoders.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="time-profile"]' --output "$RUN/cpu.xml"
```

Same FLMAC-CAPTURE deadlines and single control issuer. Conditional
`sample "$PLAYER_PID" 3 -file "$RUN/history.sample.txt"` once, 30 s
outer, only on 10 s without flip/verified build advance or 5 s delayed
close. Stop immediately on hang, mute UI, unexpected failure, loss,
reset or freeze. Retain known restart warnings and exact recoverable
cache-size diagnostic, verify final payload. Require socket quit, G40,
all exits and seed restoration; no relaunch.

### Alignment, falsifiers and unknowns

1. As in FLMAC-STEADY, require ≥30 whole moving, capture-free booth
   intervals within 031 reply–033 request and shared stream coverage,
   no counted builds. Report all exclusions, tails and skew. Use adjacent
   `S` anchors (`Unix − midpoint`, half-bracket uncertainty), check drift,
   trace epoch precision and jumps. Reject unstable or ambiguous joins.
2. Match `P/E` brackets to application **Encoding** start/end on the
   recorder TID, not GPU execution times. Patched `MVKCommandBuffer.mm`
   `beginRendering` → `beginMetalRenderPass` and `endRendering` wrap
   Metal encoding under prefill. Estimate residual epoch offset only
   from unique ordered multi-pass sequences; verify on held-out batches.
   Check pass ordering, adjacent `C` extents/order and buffer boundaries.
   Never force one blit per copy or assume one encoder per pass on
   splits/merges. Join to Active intervals by PID, Metal buffer and
   encoder IDs. Report matched/total passes, copies, draws, GPU ms and
   ambiguous/unmapped counts. Union all active depths and separately
   depth zero. Require unique mappings for ≥90% of recurring >2 ms
   render encoders before naming a shader set. Rank pixel hashes across
   **all** draws in those passes; a pass time is not a shader time.
3. Derive first/last ready and encode spans by `D` order per pass/batch.
   For a gap before a matched buffer, ready after gap start proves
   late input for that draw only. A later ready on the same serial
   producer before this job was taken bounds the previous successful
   push's return: intersect `[next ready, taken)` with the gap for a
   conservative queued-backlog interval. Use only ordered, non-reentrant,
   contiguous records. Separate `[taken, entered)` from recording and
   sum unions, not nested durations. A ready timestamp alone does not
   prove enqueue. Use existing `gpu_gaps`, batch waits and queue counts
   as context. No reservation/submit ID in scope: end of encoding is
   **not** commit, and unexplained post-encode gaps stay unknown.

## Live result — `a11d95f2`, 2026-12-13

**Identified 40/40 long render encoders. The recurring pass is fragment
heavy; the next copy is cheap. For wall time, prioritize continued-draw
object preparation on the recorder.** In the 40-flip booth cut, 12.96
ms/flip of GPU gaps overlap demonstrably queued draws in the very buffer
that ends the gap. That is an opportunity window, not predicted savings.

### Run and verification

* `build/play/20261213-051923-flmac-recorder-map`, exact commands above,
  no rebuild. Host before/after and actual lift log `bad71813…01ff`;
  image, manifest, patched ICD and driver hashes matched. MoltenVK
  1.4.2 psxrs, concurrent dispatch and chain render on. No per-dispatch
  timers, forced waits, trace printing, pixel selection or `.drec`.
  220.7/217.0 dispatch packets per flip in adjacent progress groups
  vs 2327/143 and 2121/126 wave runs/flip, consistent with grouping.
* APFS `clonefile`, `renamex_np(RENAME_SWAP)` under exclusive lock.
  Before, cloned, active and restored tree SHA-256
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`;
  original inode 33322475 restored. Used clone `build/flmac-recorder-map`
  inode 33531941 retained. Starting 70,920,416 bytes loaded in 136 ms;
  5,324 modules read, 1,268 graphics/430 wave queued in 1,139 ms.
* Observer **6913 exit 0**, harness **6914 exit 1**, owned player
  **6915 exit 0**, launch load 1.42/3.88/4.03. After 031 reply/file,
  pad, frame/present 8249 and PID/path recheck, profiler **7026 exit 0**
  at +348.135–383.637 observer s (35.504 s including finalization);
  attach load 9.26/6.15/4.92. Harness 6–42%, 38/37/36% near +345/355/
  366. Player CPU ~399% in cut. RSS MiB (98 samples) +345/350/355/360
  7121/7145/7182/7218; peak 9330 at +490.2. No safety event, recovery,
  conditional sample or relaunch.
* 136/136 steps, 88 in-process 1920×1080 PNGs, 796 control events,
  483 metrics, 1,828 status replies. Last status +491.25 flips/GNM/
  accepted 10225/22232/10225, final 10234 flips. Quit 2012 all four
  events, `DONE` RIP/source/kind `7fff0000000001b6/1485001b0/3`,
  backend 0, guest log clean, no leak counts. Worker stop and surface
  destroyed +491.999 spawn s; front socket quit 491.51 → acknowledged
  detach 491.83 → shell closed 491.84. **Mac G40 true** in report and
  replay. Player gone +492.762, harness done +566.542 observer s.
  PIDs and lock independently clear before serial exports.
* Harness exit 1 solely **14 MoltenVK primitive-restart warnings**.
  No skipped draws, two known lane fallbacks. Audio device 2 verdict
  false (15 underruns). Whole-run p95/99/max 89.898/128.853/859.940
  ms; 325 >100 ms. 561 translations/307 ms, 1,439 graphics worker
  builds, zero at draw, 390 bank handouts, three dispatch builds
  (10.7 ms). Zero `VK_INCOMPLETE`. Final store 5883/2/1665/1439/432,
  record lengths, version, payloads and kind 3–5 keys verified. Saved
  75,480,473 bytes, matching wrapper length, payload SHA and Vulkan
  header; file `d0d4e3ecdef22821199d1dfb7a6bed0b94d808c4b7f8925d26a874487fd0e315`.
* Run 1 schemas confirmed. Serial TOC/GPU/encoder/CPU export PIDs
  7122/7134/7135/7136 exit 0. Read-only analysis 7138/7139/7141/7156/
  7171/7196/7232/7298/7302/7319/7333 exit 0. First offline calibration
  expression had a syntax error (PID not printed); 7153
  parsed the version line as a row, exit 1. Corrected offline only.

### Matched cut and clock proof

Sheet 3 confirms officer → booth → light; guest forward +346.457–358.476.
Spawn Unix 1797157163.654031, CSV shift +1.865969 s. TOC start
1797157514.249 (ms precision), duration 7.021559 s; CPU/encoder/player
GPU start +0.434246/0.434612/0.434726 trace s, all extend past +7.00.
031 reply–033 request +347.84366–354.39937 spawn s: 92 whole intervals,
53 in nominal trace, 45 after common start, five overlapping 032 removed.
**8313–8352**, trace `[0.800225,3.737462)` s, 40 whole intervals,
no counted builds. Mean 73.431 ms, 13.618 FPS; p50/95/99 75.053/
81.277/102.713, including slow flip 8316. Same relative offsets from
031 and own captures removed: prior B1/B2 n=43 each, 69.984/68.538
ms mean. Here +4.9%/+7.1%; different load, preload and diagnostics,
not an overhead estimate. Full capture-free booth 83 flips, 70.742 ms.

* `recorder.map` 116,449,371 bytes, header/footer checked, **947,194
  rows, lost 0**, no X. 702,836 D, all with guest hashes, one producer,
  monotone ready/taken/entered/commands and no re-entry. 8,217 B,
  37,499 P and E each, 104,371 A, 48,554 C, 8,218 S. Discard partial
  leading batch (41 orphan draws and close) and trailing open pass.
* For each P, interpolate adjacent S Unix-minus-monotonic midpoints
  to search ±1.5 ms around the coarse trace epoch. S bracket median/
  max in cut 42/417 ns. Full-map offset changed ~57 µs over 16 s,
  largest consecutive change 4.125 µs (0.958 µs in cut). Wall clock
  **slews** relative to trace time. Fit the two monotonic clocks directly:
  on recorder `0xdeb50c`, require equal ordered render counts per Metal
  command buffer and intersect `[encoder start − P.after, start − P.before]`
  and corresponding E/end bounds for every pass. Do not match by GPU time.
* Across the interior trace, 602 unique ≥3-pass even batches constrain
  `trace_ns − map_ns` to `[−348725152542,−348725151251]`; choose
  **−348725151897 ns**. All 602 odd held-out batches admit it (joint
  `[−348725152583,−348725151251]`). S projections run 227–239 µs later
  in the cut. One unmatched singleton at +0.706573 outside the cut.
  No order inversions. At both uncertainty endpoints all **1,412/1,412**
  selected batches still match uniquely (2978–4389); encoder work after
  B and before next B, minimum margins 2.480/18.687 µs.
* 43,183 application encoders, 66,049 GPU rows, 26,022 CPU samples;
  XML references resolved. In cut **6,608/6,608** recorder render
  encoders, **119,370/119,370** draws inside matched passes. All 8,562
  C calls overlap exactly one same-buffer copy encoder before the matching
  P and after the prior E if present, robust to offset bounds. First C
  brackets each start; subsequent 3,916 calls contained. **4,646/4,646**
  recorder blits, 1–6 calls each, all within one upcoming pass group.
  The 160 packet-thread blits are outside the map; no allocation counts
  substituted for copies.

### Device and recurring pass

PID 6915 Active, clipped to the same 40 intervals. All 25,316 depth-zero
rows and 855/6/1 deeper rows joined by Metal command buffer + encoder
ID and label (19,264 IDs). Union / exclusive ms per flip, exclusive by
removing a class and recomputing union:

| Class | Depth zero | All depths |
|---|---:|---:|
| Player union | 24.854 | 29.849 |
| Begin rendering | 17.796 / 17.639 | 17.838 / 15.429 |
| Dispatch | 2.075 / 2.058 | 7.279 / 6.813 |
| Copy image | 3.892 / 3.886 | 4.110 / 4.030 |
| Counter sample | 1.015 / 0.876 | 1.068 / 0.386 |

All render coverage mapped, including four render encoders absent at
depth zero. Recorder blits explain 3.683/3.892 and 3.780/4.110 ms
respectively. Other processes cover only 0.977 ms of all-depth holes.

**40/40 >2 ms render encoders uniquely mapped at both depth cuts**,
one per Metal frame. All-depth mean 4.942 ms (fragment 4.636, vertex
0.306), range 3.709–7.300. Exclusive 2.675 vs 4.883 depth zero.
Host P→E median 0.360 ms. Pass ordinal 6 ten times, 8 thirty times.
Example Metal frame 55, buffer/encoder 74724304463/74724304473,
batch/pass 2997/6. All 40 have the same 12 draws, in this order:

| Guest pixel | Linked fingerprint | Words | Draws/pass (total) |
|---|---|---:|---:|
| `d4b68fad` | `9a978fad71690c1a` | 29787 | 2 (80) |
| `dd80372e` | `bfaedc494a8a1139` | 42383 | 2 (80) |
| `dd80372e` | `407be91a18ee21fd` | 42396 | 8 (320) |

1920×1088 color `8fd9d0000` format 97 and depth `86b218000` format
130, mip/layer zero. 40 distinct lifetimes per address. Preceded by
one `fa2ea78e` draw; **no C entering the hot pass**. Always followed
by exactly one 1920×1080 color copy of that same generation, writes
advanced by 12, then `7e39e9d8` into `8fc9e0000`, unchanged depth
generation/count. Single-copy blit mean **0.022 ms**. The shader set
and ten-draw pattern agree with DEV5-FL's sea family; the trace does
not assign its cost to individual draws or prove object identity.
All 12 draws were already queued before the first was taken in every
instance. The 40 gaps before these buffers totaled only 0.281 ms/flip.

### Ready backlog versus late input

All-depth internal holes ≥100 µs: 2,144, **40.905 ms/flip**. Keep only
gaps ending at the first GPU work of a matched buffer: 1,023, **26.281
ms/flip**. Exclude 2.735 same/resumed and 11.889 before other buffers.
725 gaps before 128-draw batches account for 23.038 ms/flip. Relative
to the upcoming buffer's host encoding envelope, 0.325 before, 20.159
during, 5.797 after. Post-encode cause unknown; no commit/submit join.

* First ready later than gap start in 40/1,023 (0.259 ms/flip before
  first ready); **last** later in 659 (17.821 ms before last ready).
  That is not 17.821 ms starvation: earlier draws can be in flight.
  Median ready→taken 155 µs, p95 3.388 ms. Taken→entered median
  42 ns, p95 291 ns. Job order and same producer verified across
  adjacent rows. Ready→taken overlap is an upper bound of 22.495
  ms/flip. Union of `[next ready, taken)` gives **18.501** proven
  queued during these gaps, **12.963** restricting to the very next
  buffer. Shrinking both ends 10 µs still leaves 16.243 across buffers.
* In matched gaps, `[previous commands end, next ready)` with positive
  width covers 1.609 ms/flip (0.976 for the incoming buffer), possibly
  including cleanup; not necessarily idle. Taken→entered covers 0.131.
  Proven queue overlap with `[entered, commands end)` is 14.589,
  including **10.223** before commands on continued draws. These are
  intersecting intervals, not additive savings. Nearby Vulkan groups
  ending +352.422/362.439 s: 39.43/42.85 queue calls, gaps before
  full 26.33/30.71, batch waits 10.71/11.44 ms/flip, state 7.7/7.9.
* 11,069 Running samples in cut; inside proven backlog × matched gaps
  recorder 667, binds 654, looks 581, packet 397. Recorder 582 under
  `record_overlapped`, 349 under `RenderDevice::objects`, 166 under
  `record::draw`, 14 with map symbols. Inclusive, not off-CPU times.

### Next optimization — continued-draw descriptor preparation

The strongest feed target is **not** the long pass's copy. Guest pixel
`6353e48b` (linked `3e73b99dc184653a`, 8,837 words) has 49,324 draws
in 376 pure passes but only 0.452 GPU ms/flip. 337 entire buffers of
128 such draws; 295 incoming gaps, 9.878 ms/flip. Its 48,948 continued
draws spend 12.604 host ms/flip between device entry and commands,
5.746 intersecting proven backlog × matched gaps, 5.132 even requiring
the executing draw's own incoming gap. Of 207 recorder samples there,
184 under objects, 79 texture setup, 47 `Textures::image`, 20 pipeline
key, 19 descriptor symbols, 59 clock paths. No one leaf accounts for
the entire interval.

Propose a CPU differential **pipeline-owned descriptor plan plus
recorder-local reusable write scratch** in `platform/render/{pipeline,
key_parts,objects,sets,descriptor_writes}.rs` and focused tests. Derive
checked non-table demand, ordered binding/type slots and capacities from
the exact pipeline layout once. Fill fresh per-draw infos in existing
order, form borrowed writes only after storage is stable. Keep fresh
sets/leases, resource checks, stamp updates, offsets and errors; fall
back on unsupported layouts. Never key correctness on a pixel hash.
Measure actual shape frequency and complete setup cost before extending;
test sparse bindings, tables, layout changes, failure then reuse and
queued ownership. Reject if allocations merely move, eligibility is
low, or matched exposed time and wall do not fall with identical output.
No pipeline-resolve retry (REC-FL change 3), blanket copy elision or
queue change justified. Separate grants required.
