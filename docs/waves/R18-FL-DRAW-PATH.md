# R18-FL-DRAW-PATH — attribute and fix First Light draw preparation

**Owner revision, 2026-12-10:** standing authority now covers all related
First Light blockers, files, bounded runs, profiling and tests without routine
approval pauses or per-wave run counts. Continue through dependent fixes toward
correct gameplay/graphics and ~60 fps; Second Son remains deferred. Earlier
scope/grant wording below is history. Sequential agent workloads, dump safety,
owned-PID cleanup, stop on device loss and editor-only source changes still apply.

## Brief

Base `83993a8298e9903f57976ff80b78aac3c109f920`, branch `r18-fl-draw-path`,
worktree `/Users/chris/Projects/psxrs-r18-baseline`; accepted baseline assets kept.
First Light exclusively. Deliver current draw-preparation attribution and a
localized fix of the largest demonstrated avoidable cost, with real before/after
evidence. A diagnosis alone does not close this wave.

Read-first context: AGENTS.md, docs/00, docs/04, docs/18, R18-STENCIL and
R18-BASELINE. Prior 380–395 s pier reads-phase mean was 91.445 ms, not proven
on-CPU time. Graphics, mutex refusals, audio and progression remain open.

Hypothesis: a bounded number of preparation/queue/hazard costs explain the
reads-phase wall time; aggregate timers and sampled stacks can identify a
removable repeated operation or synchronization without changing guest semantics.
Falsifier: the measured cost is required visibility/ownership waiting, or a
candidate merely shifts time elsewhere with no matched-scene benefit.

## Scope and expected files

- `crates/gpu/src/services/renderer/recorder.rs`
- `crates/gpu/src/services/platform/wave_flight.rs`
- `crates/gpu/src/services/renderer/request_draw.rs`
- A focused aggregate timing module and registration/report hook if needed.
- Localized fix/tests at those boundaries; request an explicit expansion if the
  measured cause is elsewhere.
- This report. No main ledger, unrelated optimization or further agents.

No per-draw logging, blind queue-limit changes, weakened ordering, resource
lifetime, labels or interrupts. Preserve named errors and correctness.

## Grants and verification

Sole sequential heavy CPU allocation: targeted tests, format, relevant clippy,
workspace implementation gates; release host build 1800 s. Reuse the game image
only while CPU runner ABI/source is unchanged, recording host/image identity.
Two First Light MoltenVK route runs, labels `r18-fl-draw-base` and
`r18-fl-draw-fixed`, 780 s each, local `games/FirstLight/FirstLight_data`.
Record load and owned PIDs; psxrs-only fault watcher excludes log itself; owner's
game may coexist. Close through socket, confirm exit. Stop on hang/device loss.

One trace on the baseline after visually confirming pier via in-process capture:

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s \
  --output "$PWD/build/r18-fl-draw-path/fl-pier-metal.trace" --no-prompt
```

180 s outer limit including finalization and prompt termination; no retry.
Keep adjacent unprofiled windows. Aggregate counters must still be useful if
trace export fails. Real captures reviewed; no screen capture.

## Built

Added inclusive aggregate wall timers around preparation/first pass/indices/
streams/bindings/tail, recorder queue/ahead/drain/lock, and host hazard lock/
retirement. They use the existing progress measurement switch and report interval;
no per-draw output or semantic change. Added module
`services/measured/draw_path.rs`, registered/reported by `measured/mod.rs`.

Diagnostic host SHA-256
`61589da697d99713f44a5423582b3df25426b5f497caeaa6a0cc0e0cd6bf1468`.
Game image remains
`0d0ea6f656c4f568c517b0bcae7d063d9ba892194ff0cce234a35b1a73dce4a2`;
no CPU runner or ABI source changed. Identity saved in `base-identity.json`.

## Tests

CPU-only `cargo test -p gpu --locked` with validator passed; GPU opt-in unset.
GPU all-target clippy passed. Style initially caught recorder at 202 lines;
condensed redundant module documentation, then style passed. Release host built
successfully. Logs under `build/r18-fl-draw-path/`.

### Lazy patch implementation checkpoint

Implemented bounded dirty-range comparison and lazy full materialization:
unchanged dirty spans return no replacement, while a later differing span
copies the original immutable snapshot once and patches already-read bytes.
No range is re-read to defer the copy. Scratch is bounded to 256 KiB per
chunk; ranges are intersected with the kept copy on both ends, and arithmetic
overflow falls back instead of reading wrapped addresses. Owned stream results
and checking mode still materialize/compare the whole result where required.

Counters report known-range compared lengths and actual full materializations,
including owned unchanged results. They measure bytes/calls, not promised time.
The gfx10 CPU texture-watch test adapter gained the same owned-result method;
its existing fixtures still use unknown-range fallback, while real patch
semantics are tested in the library.

Before fix: three new regression failures (unnecessary equal-span replacement,
below-copy read and straddling-range read address). After: 11 patch tests pass,
covering existing fallback/checking behavior plus later-span changes, immutable
input, bounded large spans, before/after-copy errors and overflow.
GPU crate tests passed. Workspace tests: **5677 passed, 0 failed, 30 ignored**;
GPU opt-in unset. Mac and Windows-target workspace clippy passed.
No CPU runner rebuild needed; release host rebuilt for candidate.
Candidate route comparison remains pending at this checkpoint.

### Candidate route completed

Checkpoint `ac755899`, host
`3ca2d8c4995b5d6cd0db083350d575762cda6015663b051d56ad480d153f68ae`,
unchanged game image. Run `build/play/20261210-174045-r18-fl-draw-fixed`,
496.9 s, 49/49 steps, clean socket quit; harness/player 55108/55112 and watcher
exited. Zero device-watch hits. Runtime mutex faults still fail the report.
Both candidate contact sheets were visually compared with baseline: faces/pier
remain rendered; green patches, white outlines and washed-out lighting persist.
Different animation/camera positions prevent pixel-equality claims.

| Unprofiled window | baseline median/p95 ms | candidate median/p95 ms | load |
|---|---|---|---|
| 350–380 s, standing pier | 163.503 / 171.605 | 190.881 / 199.596 | baseline 15–17%; candidate 51–54% |
| 380–390 s, standing pier | 165.170 / 172.972 | 187.845 / 200.244 | baseline 14%; candidate 60% |
| 450–480 s, scripted walk | 284.994 / 297.231 | 237.904 / 256.699 | baseline 21%; candidate 69–73%; different positions |

**No end-to-end speed gain proven by this unmatched-load pair.** The requested
91 ms figure from the previous wave was not a stable cost: this diagnostic
baseline's standing-pier preparation was about 47 ms/frame. Recorder-ahead
waiting was only about 0.1 ms/frame in its progress blocks, so blindly raising
queue limits is unsupported.

The candidate's ~10 s steady block ending 364.081 s reports **9,901,767,412
bytes** of known-range patch comparisons, but only **83,528,436 bytes** of
actual full materializations (owned stream results included). The old algorithm
copied the full kept length for each such comparison. This establishes roughly
99.16% fewer full-copy bytes for that observed work, not a 99% frame speedup.
Other nearby blocks agree (~9.9 GB compared, 79–83 MB materialized).
Exact windows/counters are in `base-windows.json`, `fixed-windows.json`,
`base-boundaries.json` and `fixed-boundaries.json`.

Standing authority permits a bounded interleaved follow-up rather than claiming
an invalid gain. The next independently measured blocker is compute's full
texel reread/compare path (11.394 ms/frame sampled), being addressed separately
in `R18-FL-COMPUTE-TEXELS.md`. Current core fix and fixtures are checkpointed;
First Light's overall speed/graphics/progression goal remains open.

## Verified

Baseline `build/play/20261210-171456-r18-fl-draw-base`: 495.4 s, all 49 steps,
clean socket quit, player exit 0. Report still fails on known runtime faults;
no psxrs device-fault watcher hits. Harness/player/watcher 41159/41163/41158
exited. Both contact sheets and pier capture 014 visually inspected: pier,
minimap/prompt and subsequent camera changes; white outlines/washed-out scenery
and bright hair remain. No correct-picture or full gameplay claim.

Owner's NFSMWRecomp PID 37150 was present early (about 398–748% CPU), absent
from later snapshots around the pier. Load history is retained; this is not
a matched-load comparison with the previous wave.

### Successful replacement trace

After capture 014 confirmed the pier, profiler PID 42112 attached only to
player 41163. Six-second requested recording; trace duration 6.864074 s;
record/finalize process exited 0 in 31.51 s, within the 180 s outer bound.
No retry. TOC, time-profile and GPU interval XML exports succeeded and are kept.

`same-frame-analysis.json` aligns the trace start
`2026-12-10T17:21:28.487-05:00` with the CSV's Unix start. Only 33 whole
guest-frame intervals within trace seconds **0.578509–6.354813** are used.
Mean frame interval **175.04 ms**. GPU intervals are filtered to PID 41163,
Active, nesting depth 0, clipped to exactly that interval and unioned:

| Metric | ms per whole frame |
|---|---:|
| GPU busy union | 40.607 |
| Compute union (subset) | 21.313 |
| Vertex union | 10.010 |
| Fragment union | 12.907 |

Vertex/fragment overlap; do not add them or add GPU busy to host waits.
GPU workload alone still exceeds 16.7 ms. Time Profiler contains only Running
samples; its 1 ms weights are sampling estimates, not thread wait durations.
Within the same 33-frame span:

| Thread / inclusive stack group | sample weight ms/frame |
|---|---:|
| Command thread `0x4cd500`, total | 66.515 |
| Recorder `0x4cd4f0`, total | 37.485 |
| Guest worker `0x4cd4fb`, total | 72.182 |
| Command: draw preparation | 21.576 |
| Command: first pass (inside preparation) | 9.485 |
| Command: binding construction (inside preparation) | 8.212 |
| Command: page patching (inside binding construction) | 5.242 |
| Command: compute texel cache | 11.394 |

The inclusive rows overlap. They do not constitute an additive frame budget.
Current aggregate boundaries put most preparation wall time in binding
resolution and little in recorder-ahead waiting; exact unprofiled windows and
post-fix comparison remain to be finalized.

### Localized avoidable work identified

The command thread's draw-preparation samples include full cached-image copies
and zero initialization in `renderer/kept_patch.rs:37-38`, called through
`texture_patch.rs`. It allocates/copies every kept byte before examining dirty
ranges, even if none of those ranges differ. In the entire sample export,
195 ms of sample weight is under `kept_patch::patched`, including 129 ms at
memmove and 60 ms at zero initialization. The same-frame clipped subset is
173 ms / 33 frames = 5.242 ms/frame; this is a cost, not a promised speedup.

Separate, larger command-thread work is in compute's `wave_texels` full reread/
compare path. It is outside this draw-preparation fix; no cache-coherency
shortcut is assumed. Required synchronization is not being removed.

## Unproven

Candidate gain/correctness, remaining wall-versus-running-time split and the
full First Light goal. Trace waiting-thread states are absent; off-CPU intervals
must not be invented from sample weights.

## Slips

None.

## Questions

Request scope expansion for the localized draw patch fix:

- `crates/gpu/src/services/renderer/kept_patch.rs`
- `crates/gpu/src/services/renderer/texture_patch.rs`
- Their focused tests under `renderer/tests/`.

**Approved brief extension:** lead authorized these files and the remaining
`r18-fl-draw-fixed` run. Compare dirty ranges before allocating the whole copy;
on the first differing bytes, copy the immutable kept snapshot once and apply
each already-read range without reading it again. Test equal dirty spans,
later-span changes, clipping, fallback, errors and checking mode. Use bounded
allocation/materialization evidence; 5.242 ms sampled cost is not a promised
gain. Required CPU/style/workspace gates and release build precede candidate.

Compare reported dirty ranges first; materialize the full immutable replacement
only on the first actual difference. Preserve all required reads, range clipping,
errors, unknown-watch fallback and checking mode; do not mutate bytes held by
queued draws. Demonstrate no full materialization for equal dirty ranges and
byte-correct changed output/error handling. No out-of-scope fix edited yet.
