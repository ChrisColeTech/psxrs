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
