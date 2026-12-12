# 18 — macOS gameplay roadmap: audited remaining work

Audit ID: **MACOS-ROADMAP-AUDIT**, 2026-12-10. Source baseline: `macos` `db480e44`;
last code merge `909c2744` (L1-GFX7). This roadmap supersedes the *remaining-work predictions*
in docs/16 and qualifies docs/17's conclusions; it does not rewrite their historical evidence.
Audit record: [MACOS-ROADMAP-AUDIT](waves/MACOS-ROADMAP-AUDIT.md).

## Execution update after R18 integration

This audit describes `db480e44`; its “current source” citations and proposed
allocations refer to that baseline, not today's code. R18 work is now merged at
`73bd6973`; use [docs/20](20-MACOS-HANDOFF.md) for the current checkout, commands,
verification and remaining work. docs/19 is the previous wrap.

- Lane stencil resolution is fixed and device-tested on both drivers.
- Unsafe copied-buffer aliases now use the existing wave fallback; both alias
  fixtures pass. Logical compute target extents, shared writes and mip/layer views
  are corrected and device-tested.
- Lazy draw texture patches and watch-aware compute texel reuse are implemented;
  live checking found no stale reuses on the exercised routes.
- A current First Light baseline and successful trace were collected. The
  packed-image route later reached the pier at 6.269 fps; known
  graphics/audio/mutex faults remain. The 6.057 fps figure and the earlier
  172/190 ms and 52.3 ms GPU figures below are historical.
- Packed float32 is in the live image and was routed. The microbenchmark is
  not a gameplay-speed result. The image hash and the route are in
  `docs/waves/R18-FL-CPU-FP.md` and docs/20.
- First Light is the exclusive focus until working; Second Son is deferred.
  The owner permits concurrent owner-game load and autonomous related fixes/runs;
  the per-experiment approval requests below are superseded.
- Only the main worktree remains. Old `r1` is a retained branch, not a checkout;
  its unproven changes were not merged. Completed-run raw evidence was cleaned;
  docs/19 lists the preserved summaries and unfinished CPU-FP artifacts.

The remaining work packages and falsifiers below still guide the work, but do not
reopen the completed fixes or treat old source findings as unresolved by default.

### Execution update, 2026-12-11 (end of day): where each package stands

This roadmap is the plan the lead works from. Every brief names its work package, and
quotes that package's gate and falsifier as the wave's own. The lead did not do that for
the waves below (owner's correction, 2026-12-11); the mapping was made afterwards. Ledger
rows in docs/14 hold each wave's numbers. First Light's pier: 133 ms a frame at the day's
base, 61 to 67 ms on `macos` at `8f471196`.

| Package | Waves, 2026-12-11 | State | Left |
|---|---|---|---|
| WP0 | each frame-rate wave's base profile and Metal trace | met for the pier at `8f471196` (`docs/waves/FPS3-FL.md`, `DEV3-FL.md`) | repeat after each merge; the pier's two levels (61 and 67 ms on one binary) are unexplained |
| WP1 | GFX2-FL (a store through a larger T# remakes the target) | no open resource row known | — |
| WP2 | lead's own work (uploads, target replace, part copies), FPS-FL, FPS2-FL, the image pools from `gameplay-60fps` | merged; gate not met as written: no run was an interleaved A/B, and lane-pool, ring and run capacities were raised together (FPS-FL), which the falsifier warns about | about 17 ms a frame of waits in dispatches (`hazard-retire` 6.4, fences 2.3, recorder drain 3.0); `label_ahead` has no device test; re-measure whether the raised capacities gain throughput or only residency |
| WP3 | FPS3-FL (closed, not merged: its step 2 gave 55.9 against 55.8 to 56.7 ms on the new base) | 61.4 to 57.8 ms by the wave, not accepted | draw preparation is spread under 1 ms a part and no draw repeats the frame before's; the wave names preparing draws on more than one thread; pass reasons are counted (`PSXRS_DIAG_PASSES`) but no pass was lengthened |
| WP4 | DEV3-FL, DEV4-FL, DEV5-FL, DEV6-FL (merged) | device frame about 26.8 ms after DEV6-FL (was 33.6 to 34.7): buffer loads branch on one length a buffer, a shared depth copy, the sea draws one pass, the lighting kernel cut at its last barrier (7.6 to about 6.0 ms), masked colour targets keep their copy, constant lane loads unguarded; pier 49.5 ms; the guard form for stores and atomics, and native subgroup forms for the small dispatches (a 64-lane wave on a 32-wide subgroup), disproved | render passes about 14.5 ms (cost a pixel, overdraw, early depth on the sea draws); small dispatches' bodies about 5.3 ms; image copies about 3.05 ms (a 1920×1088 target shown as 1920×1080: no view crops) |
| WP5 | GFX-FL, GFX2-FL | five artifacts fixed with fixtures and captures | the per-title checklist of categories does not exist; only the pier, the opening cutscene and the first street were seen, so later locations, particles, streamed mips and scene changes are unseen; the intro's intermittent Metal hang (ledger) |
| WP6 | MOV-FL (merged: movies in display order), FPS-FL (packed float32 and moves at the call site, no nap), FAULT-FL (running: the refused unlock, the halt at quit, timestamp pools) | guest render thread 42 to 54 ms busy a frame, off the critical path today | direct-memory sharing fixture; import coverage on longer routes; the guest thread becomes the bound once WP3 and WP4 land |
| WP7 | none | not started | all of it, then §11 on both titles |

Order from here, by this roadmap's own rules: WP4 is mandatory and the furthest from its
budget; WP3's large step (more than one thread preparing draws) and WP2's remaining waits
come with it; WP5's checklist is written before any claim that the picture is complete;
WP7 is last. Second Son stays deferred until First Light meets its gates.

## 1. Executive status and decision

**Neither title has met the gameplay gate.** First Light is controllable at the pier, with
inherited pad/keyboard evidence, but the latest recorded standing-pier median/p95 is
**172/190 ms**, about 6 fps. Its recorded GPU workload is **52.3 ms/frame**, including
**32.4 ms compute**. CPU scheduling/recording is now the leading problem, but eliminating CPU
overhead alone cannot make that GPU workload fit **16.7 ms**. Graphics remain incorrect.
Second Son has **no post-L1 validation**; its billboard tutorial is not proof of minutes of
free movement.

The next allocation should pair a **current two-title baseline/critical-path trace** with
small correctness probes for **lane stencil binding and copied-buffer aliases**. Then fix
measured serialization and command/recorder costs, while reducing the independently excessive
GPU work. Do not start with an arbitrary increase of queue limits, a wholesale CPU rewrite,
or an assumed 1–3 ms lighting kernel.

Two new source findings materially change the queue:

1. **W1 stencil support is not carried through the default lane image resolver.**
   `crates/gpu/src/services/renderer/compute_lane_images.rs:103-126` accepts only
   `sampled_target(at) == Some(at)`, explicitly leaving a separate stencil-plane address on
   the guest-memory path. The wave path resolves the alias and rewrites its key
   (`compute_wave_images.rs:80-86`). This is a confirmed source-path gap; whether it causes a
   particular remaining visible artifact is unproven.
2. **Lane translations are not persisted by W3c's module store.**
   `crates/gpu/src/services/renderer/compute_lane.rs:35-55,93-98` keeps compiled lane modules
   in a process-local map and calls `compile_lane` directly. Pipeline objects can still use
   `WaveBank` and its persisted SPIR-V/preload. A warm Vulkan pipeline cache is not a cached
   lane translation, nor proof of zero in-frame work.

**Goal and scope.** Both patched titles, lift backend, owner's settings, correct complete
textures/graphics, past the intro with a few minutes of real movement at about 60 fps and no
crash. This is docs/11:14-19's owner standard, with docs/13:1190-1196's physical pad, keyboard,
audible audio and per-title report. Percentiles are diagnostic evidence, not a replacement
owner gate; the historical 2×600 s/rolling-window table in docs/11 does not govern.

## 2. Evidence contract and availability

Tags used here:

- **S — source-confirmed:** directly read at this baseline; establishes behavior or a missing
  path, not its frequency or performance impact.
- **H — inherited measured/reported:** actual wave/run/commit named; not re-run by this audit.
- **I — inference:** plausible causal explanation, needs the specified experiment.
- **U — unproven:** absent, incomplete, confounded or non-comparable evidence.

Read in full: docs/13–17, W1, W1c, W2c, W3, W3c, S1, D2, D3, F1 and L1-GFX7; also the
read-only `r1` report, relevant M7 progression sections, docs/01 X7–X9/W-L/W-R rows, docs/02
§§2.4–2.8/5.2 and docs/11 §1. Reference designs are not console measurements. Owner,
2026-12-12: working functionality in a reference implementation is ported properly, GPL code
included, keeping the source's licence obligations (its licence text in `LICENSES/`, credit in
the README).

Available locally: `build/compute/` records and `build/d2/` records, logs, MSL and trace
bundles. Read `build/d2/dev-both.log:5-9` (84.04/84.16 ms harness timings, differing blob)
and `build/d2/l1-both.log:5-9` (71.26/87.82 ms, no differing-blob line). Those are old
standalone runs, not the current frame. Trace bundles were inventoried, **not re-exported
or independently reanalysed**. No PNGs were found under main-tree `build/`; no captures
were visually inspected. Main-tree `build/play/` and the deleted wave worktrees' L1/W1/W3c
raw runs were unavailable there. D2 explicitly says the original `fl1.trace` was deleted
([D2:62-64](waves/D2.md)); the 132 ms attribution cannot now be independently reconstructed
from that trace.

All visual judgments and live timings below are **H**, not this audit's own observation.
No game, window, GPU, build or test run was performed. Tests reported by prior waves remain
their evidence, including opt-in tests that a default workspace run may skip.

## 3. Assumption verdicts and corrections

Numbered document citations use their unique `docs/NN-*.md` file; wave names refer to
`docs/waves/<name>.md` (here **L1** means `L1-GFX7.md`, **R1** means `R1-DRAW.md`
in the read-only sibling worktree). GPU source abbreviations expand under
`crates/gpu/src/services/`; `constants/` expands under `crates/gpu/src/`.

| Claim / location | Verdict | Correction and evidence |
|---|---|---|
| docs/13 is a current inventory of missing Mac code (`13:200-208,1593-1626,1695-1699`) | **Corrected, S/H** | These are the rev-4 planning baseline, not today's compile/runtime state. M0–M6 and ML landed; x87 census found forms and software f80 landed, not “not needed” (`14:41-55`). Do not reopen completed port tracks from historical future tense. |
| Both titles render “correct pictures” (`14:52`, `15:20,29`) | **Corrected, H** | Non-black rendered scenes are not complete/correct graphics. `17:84-90` and L1:178-182 retain hair blocks, halos and green squares. The gate remains open. |
| Stencil was the face root cause (`16:25-29,262,293-301`) | **Corrected, H** | W1's actual plane contained 0/32/51/59, but the face remained wrong (`W1:93-106`, merge `d246509f`). A real binding bug was fixed; that did not establish the claimed face cause. |
| W-3 fixed the face | **Unproven cause, H/I** | W1c:186-200 proves a shared-SGPR mask bug/regression from `f2323e1d`; later W3/F1/L1 captures show faces. Chronology makes W-3 a strong candidate, not a face-specific controlled revert. |
| W1 covers current compute stencil reads | **Corrected, S** | Default lane resolver excludes plane aliases (`compute_lane_images.rs:103-126`); wave resolver supports them (`compute_wave_images.rs:80-86`). Existing low-level stencil test manually builds bindings (`platform/render/tests/stencil_views.rs:104-147`), so it does not establish lane resolver coverage. |
| 132 ms lighting → 1–3 ms lane kernel; 60 fps at W4; SS no later than FL (`16:179-185,352-354,422-430`) | **Corrected, H/U** | Predictions were not achieved. D2:45-64 found 53.2 ms in-frame on its older tree; zero-image records explained misleading standalone timing. L1's later total compute is 32.4 ms. No current hot-kernel attribution or SS speed ordering is proven. |
| The CPU is now the limit, so CPU cuts alone reach target (`17:22-23`) | **Confirmed leading limit; corrected sufficiency, H** | 52.3 ms GPU/frame is itself over budget (L1:147-156). Both CPU critical path and GPU service demand must fall. |
| W3 “no-wait stream” removed all waits (`17:40`, `16:356-372`) | **Corrected, S/H** | Draw/compute submissions can be asynchronous; image dispatches, host hazards, retirement, ring capacity and drains still wait. See §5. L1:167-170 reports remaining retire causes. |
| All 12.7–13.3 s of `programs` was translation (`16:108-110`) | **Corrected, H/S** | W3c:125-129 identifies read/hash/lookup time; translation alone was 505 ms cold in its SS run. Current `stages.rs:82-96` still performs program/fetch checks. |
| W3c proves all warm starts compile-free (`17:32`) | **Corrected, H/S** | One old SS warm run met the *restated* gate; warm3 translated four first-seen modules and cache load varied 56 ms→48.4 s (`W3c:151-165`). Current lane modules are process-local (§1). |
| Lane path is exact because it resembles shadPS4 (`17:119-120`) | **Corrected, S/H** | L1:107-128 explicitly records approximations and a copied/direct alias hazard. Loop cross-half reads use subgroup semantics; stores/atomics use device order. The wave model also had W-1…W-7 bugs. Neither path is an infallible oracle. |
| One 316 MB matching record proves graphics correctness (D2:146) | **Corrected scope, H** | It proves agreement on that record/build/settings only. F1:117-120 reports different lane/wave results on its pre-L1 code. Do not combine different revisions or math modes into a universal exactness claim. |
| No missing textures (`16:311`) | **Unproven beyond sampled scenes** | W1:124-145 shows tracing changed stream timing and some zeros were transient. Screenshots cannot establish all mip/layer/streaming/coherency paths. §6 defines a bounded coverage inventory. |
| Guest CPU is not limiting (`16:150-162,400-401`) | **Historical only, H/U** | No post-L1 guest critical-path measurement. Existing portable FP specialization and spin naps must be included before choosing another CPU optimization (§7 WP6). |
| R1 has an optimization gain (`17:47-57`) | **Unproven, H/S** | 54.5 vs 55.8 ms drawing CPU is noise; step2 is confounded. Branch lacks L1; signal changes and failed device tests need review. §9. |
| Windows-target clippy on Mac proves Windows (`17:94-96`) | **Corrected scope, S/U** | It type-checks/lints cfg arms, not Windows linking/execution/tests. CI jobs exist; green results for this exact commit were not inspected (§10). |
| Wait for a quiet machine (`17:53`, M7:2299) / correctness tests need no grant (`14:228-233`) | **Corrected process** | Follow this allocation and AGENTS.md: named lead grants, one Mac GPU/window workload; record concurrent load and use matched interleaved comparisons, not a quiet-machine prerequisite. |

Also stale: docs/00:199-201 still says KosmicKrisp defaults, contrary to the later D-M6 revision,
AGENTS.md:139-143 and docs/13:157-168. Use MoltenVK default and report fallback-driver gaps.
`platform/render/flight.rs:1` describes two slots although `constants/overlap.rs:4` sets six.
`renderer/wave_texels.rs:6` says macOS has no write watch despite the implemented tracker.
These are documentation/comment corrections for the lead, not edits made by this audit.

## 4. Budget: what can and cannot be added

| Quantity | Value / provenance | Interpretation |
|---|---|---|
| Latest recorded FL standing pier | 172/190 ms median/p95; L1 `l1-lane-3`, binary `1f99bf78`, merged in `909c2744` | H; 380–400 s, not a whole active-play result |
| GPU union estimate | 52.3 ms/frame; same L1 row | H; computed from trace busy fraction and median frame, not an independently synchronized CPU/GPU accounting |
| Compute union | 32.4 ms/frame; same row | Subset of GPU union, not an additional 32.4 ms |
| Vertex | ~11 ms, docs/17:19; F1 measured 11.35 ms on its earlier trace | H; refresh on merged L1. Vertex/fragment may overlap; do not sum them as draw union |
| Batch waits / reads | L1 reports 81/49 ms; docs/17/R1 log reading reports ~76 ms waits | H; different windows/counters. Timers can include waiting and multiple threads |
| Command phases | packet runs ~61, wave settles ~29, DMA ~14, bindings ~6.5 ms, docs/17:74-76 | H log interpretation; not exclusive on-CPU samples |
| Describe / recorder | 24.7 / 29 ms, D3:191-228 | H older sampled tree. Two threads; not 53.7 ms of serialized current frame |
| GPU optimization suggestions | D3 ≤7.6 ms copy-split, ≤3 ms batch-pass overhead | Historical rough ceilings, overlapping work categories, not promised savings |

Do **not** compute CPU time as `172 - summed fence waits`, add wait time to GPU busy,
or add describe/recorder/packet/read totals. D3:219-228 explicitly disproved W3's
`289 - 242 = 47 ms CPU` derivation. Likewise `172 - 52.3` is uncovered wall time, not
identified removable CPU execution. A low GPU busy fraction can arise from backpressure,
dependency stalls, guest pacing, or expensive host work.

At unchanged per-frame GPU service demand, 52.3 ms is roughly 19 frames/s worth of work,
even with ideal host overlap. This is a workload budget argument, **not a performance
prediction**: tracing, scene, load and improved scheduling may change the demand. Measure
whole-frame GPU unions again, and identify the longest dependency chain rather than fit
all counters into an artificial additive pie chart.

## 5. Current synchronization and backpressure audit

Source paths below are under `crates/`:

| Boundary | Current mechanism (S) | Smallest useful question |
|---|---|---|
| Guest → command thread | `build/src/cli/lift_run/graphics/queue.rs:1-12`: `AHEAD=1`, a guest-versus-command-thread bound | Does the guest stall on it while the command thread could consume more, or is the consumer already saturated? It is not “one GPU frame in flight.” |
| Command → recorder | `gpu/src/services/renderer/recorder.rs:35-36,96-110`: 640 draws and `wait_ahead`; `179-181` drains before device access | Which queue/lock/drain blocks the command thread, for how long, with how much work left? |
| Draw slots | `constants/overlap.rs:4`; `platform/render/slots.rs:73-84`; `flight.rs:114-155`: six total slots, oldest waited when no spare | Is wait due to small capacity, slow recorder submission, or genuine long GPU dependency? |
| Compute rings | `platform/wave_stream.rs:26-29,104-119`: 256 dispatches/run, four runs; full ownership retires | Can per-run ownership/status retire individually, rather than drain all? First measure blocked duration, not just retirement count. |
| Image dispatches | `renderer/compute_lane.rs:129-135` drains recorder; `compute_lane_run.rs:159-170` settles and writes back; `platform/render/stored.rs:118-139` finishes draws; `platform/wave_lane.rs:78-83,134-138` settles before/after | These remain deliberately synchronous. Can retained images/views/sets outlive recording safely and defer readback until an actual consumer? |
| Lane scratch/descriptor capacity | `platform/wave_lane.rs:120-149`: full parts settle; reset only when idle | Which resource fills first, and can per-flight reclamation replace global retirement? |
| Host memory hazards | `platform/wave_flight.rs:48-64`: overlap with pending writes/reads retires the stream | Identify exact reader/writer/range and first required completion. Distinguish emulator descriptor reads from guest CPU consumption. |
| Retirement | `platform/wave_stream_retire.rs:33-76`: waits all sent runs, reads status, notifies write watch, clears plans | Any partial-retire redesign needs independent status/range ownership, not just removal of `wait_sent`. |
| Device submission order | `platform/queue.rs:53-74`: one locked timeline chain; `wave_stream.rs:169-171`: broad barriers | Host waits and GPU-side ordering are different. Chain necessity was not isolated in W3:172-176. Narrow only with an imported-memory hazard proof and negative controls. |
| Labels and guest waits | `executor/wait_order.rs:36-48` refuses speculative reads when a pending writer makes the word unknown | L1:161-165 records a real freeze from reading a pending word too early. Faster queueing must retain this protection and interrupt order. |

The source supports “asynchronous stretches with bounded retirement,” not one unlimited,
wait-free command buffer. Removing necessary visibility/ownership waits would trade slowness
for corruption. Queue capacity is a diagnostic variable, not a cure by itself.

## 6. Graphics, textures and coherency inventory

| Item | Current confidence | Next evidence / closure |
|---|---|---|
| Faces/scalps | H improved in W3/F1/L1; W-3 likely cause, not isolated | Preserve matched face checkpoints. Only isolate a W-3 revert if causal certainty is needed for a new fix; do not spend a whole game bisect merely to rename history. |
| Pink-white hair, tile edges | H remains on both paths (`17:86`, W3:141-147) | Capture complete lighting inputs and per-tile list/count/output; compare before/after each relevant pass. A block matching workgroup size is a clue, not proof of LDS fault. |
| White edge halos / washed-out pier | H both paths; W1 stencil change did not close it | Find first pass introducing the rim using bounded post-pass bisection, depth/stencil/material inputs and matched camera. Examine sampling offsets, depth conventions and target dimensions. |
| Green cutscene squares | H `l1-wave-1` capture 012, also lane | Locate matching shot by scene, not capture ordinal; establish producer and first bad surface. Earlier calf/shoe/rip rows need a fresh explicit verdict, not implied closure from faces. |
| Lane stencil-plane alias | S missing resolver path (§1) | Route a known cleared stencil through the actual default lane resolver; it must read 59, not the deliberately different guest bytes. Then inspect live bindings on both titles. |
| Copied/direct buffer aliases | S whole-copy overwrite hazard | `platform/wave_lane_copies.rs:68-101` copies every stored span back; `wave_lane_record.rs:105-118` applies it after dispatch. A copied binding overlapping a direct stored binding can overwrite the latter's writes (also acknowledged L1:124-128). Probe two aliases with disjoint writes, then count live incidence; use canonical backing or hazard-aware routing. |
| Texture streaming/completeness | U beyond sampled scenes | Inventory format, shape, mip/layer range, guest span, target/stored alias, last writer and upload/dirty reason at selected scene checkpoints. Follow file/decode→guest write→cache invalidation→device view→sample for each missing/stale surface. Nonzero bytes alone do not prove correct format, mip or image. |
| CPU write-watch | S implemented; H old `PSXRS_WATCH_CHECK` zero disagreements | `build/.../single_process/access/track.rs:1-9,96-149` checks 16 KiB pages and mapping epochs; draw `renderer/texture_watch.rs:19-68` skips unchanged data. Revalidate CPU writes, DMA, draw/compute stores, remap/protect and mixed aliases before extending skip rules. |
| Compute texture cache | S still reads/compares | `renderer/wave_texels.rs:44-63` always reads guest bytes; lane uses it at `compute_lane_images.rs:125-126`. Do not call draw dirty tracking a universal compute cache solution. Kept device images also need CPU-write invalidation coverage. |
| Device-owned texture data in records | S diagnostic is incomplete by design | `renderer/compute_record_device.rs:50-80,97-130` patches level 0, logs unreadable surfaces and leaves unsupported layouts as memory. D2:155-161 retains a four-slice surface and mask as guest bytes. “Device record” does not mean every mip/layer/alias is valid. |
| f64 fallback | H `a8b68717` only observed FL fallback in L1; S fallback route | Preserve software binary64; W2c:61 shows real arithmetic, not convert-only use. Refresh per-title refusal/fallback counts. Successful compilation does not detect wrong-but-supported instructions. |
| Math / drivers | H F1 improves non-pixel rounding; residual KK gaps | F1:19-31 uses safe math **plus** Fma products, not safe math alone. Pixel math remains different; KK eight words and +0 folding remain open, wave pipeline creation failed historically. Record driver/version per result. |

**Eight S1 rows remain unresolved**, not certified benign: FL `9c61aa85`, `acc84892`,
`df95c20b`; SS `2c6b674a`, `6eb40b6d`, `aa2fefea`, `58652d72`, `9c58aa06`
([S1:51-99](waves/S1.md)). L1 changed ordering after that sweep. Reclassify on current
code/complete inputs: deterministic wrong value, allowed ordering with preserved relationships,
accepted approximation, or incomplete record. Equality of independent 32-bit word sets is
insufficient when records cross-reference atomic-assigned slots. The hot pair is additional:
D2's FL equality does not settle SS `ce1675e0`.

The lane policy deliberately uses subgroup-local cross-half answers in loops
(`shader/src/backend/spirv/wave_first.rs:10-16,77-79,149-157`) and device-order stores
(`shader/src/translate/store_order.rs:1-18`). Those choices may be acceptable on observed
programs; they do not guarantee console-exact semantics. Close an artifact by its actual
producer/consumer behavior, not by choosing whichever path produces a preferred screenshot.

## 7. Ordered work packages and stopping decisions

Each package is a fix-sized follow-up allocation with evidence and a stopping rule. GPU and
heavy gates need separate lead grants. No speedup or completion date is promised.

### WP0 — establish the merged baseline and explain one frame (first)

**Deliver:** per-title current route/state, binary/image hashes, driver/settings/cache state,
refusal/fault inventory; FL standing **and moving** frame windows; a synchronized
guest/command/recorder/GPU timeline. Run SS `secondson-load` promptly to expose L1 regressions.

Smallest experiment: one FL route with a short combined thread-state/Time Profiler/Metal trace
at the confirmed pier, plus one SS load route. Correlate flips/presents, submit serials,
queue depths, running/blocked time, image settles and wait reasons. Identify the first blocker
on each critical-path segment. Report profiler overhead against an unprofiled window.

**Gate:** every substantial uncovered interval has a named owner or is explicitly unresolved;
GPU union and per-class work use the same whole frames. Do not implement a queue-limit
change solely from old retirement counts. If SS regresses, fix that before promoting further
shared scheduling changes. Timed scripts may reach different scenes after a speed change:
align by state/capture, never seconds or ordinal alone.

### WP1 — close concrete resource correctness gaps (alongside WP0, before wait removal)

1. Test stencil-plane resolution through the **lane** entry and real renderer, using different
   guest-plane bytes from the device stencil. Fix alias/key/aspect handling consistently with
   wave/draw resolution; test read/write refusal and shared depth/stencil ownership.
2. Probe copied/direct overlapping V#s and two copied aliases, including cross-import-piece
   and padded/narrow ranges. Preserve both disjoint writes; reject or canonicalize unsupported
   overlap. Record actual title incidence with bounded counters.
3. Verify pending write/read plans cover descriptor tables, copied destinations, labels and
   images; current `PSXRS_DIAG_WRITE_PLANS` checks wave page logs, not an independent oracle
   for all lane stores. Add targeted independent expectations for lane hazards.

**Gate:** failing-before/passing-after resource fixtures on both drivers where supported,
no missing writes, correct stencil sample; same live scenes without regression. If neither
gap explains hair/halos, close the resource bug and retain the artifact investigation.

### WP2 — remove measured serialization without losing ownership (after WP0/WP1)

Rank by **critical-path blocked duration**, not total waits across threads:

- Image dispatch lifecycle: retain resources through completion, record transitions in order,
  keep stored images device-resident and read back only for actual CPU consumers.
- Retire only required/completed submissions; split shared status and scratch ownership where
  necessary. Reclaim per-flight descriptor/word/copy slots rather than globally settling.
- Separate queue backpressure, recorder mutex/drain time and guest frame pacing. Change one
  capacity at a time only if the trace shows starvation from that bound.
- Examine conservative global timeline/barrier scope after memory-alias coverage exists.

**Gate:** same labels/interrupts, `WAIT_REG_MEM` results, CPU/GPU coherency and shutdown;
no premature reuse, no new fault or image difference; interleaved A/B reduces the identified
critical-path interval and improves or preserves scene-matched frame distribution.
**Falsifier:** capacity increases merely grow residency/input latency, or waits move elsewhere
without throughput improvement. Stop increasing limits; fix the consumer/dependency instead.
Never use “waits <2 ms” as proof when GPU demand or required readback still dominates.

### WP3 — command/recorder work and draw passes (after WP0; integrates with WP2)

Measure current packet parsing, program read/hash/lookup, descriptor resolution, page watches,
guarded memory reads, allocations, descriptor updates, MoltenVK encoding and target-part
creation separately. Use D3/R1 as leads, not current budgets.

Choose the largest demonstrated cost. Candidate changes: retain valid resolved state;
batch descriptor writes or use supported push descriptors; reuse views/parts by explicit
generation; longer compatible render passes; move eligible padding copies before a pass
only when their last writer is already ordered before that point. Record why each pass ends.
Padding copies implement real 1088→1080 semantics (`platform/render/parts.rs:1-6`), so simply
removing them changes sampling. Input attachments/framebuffer fetch cover own-pixel reads,
not arbitrary texture coordinates. R1 reports MoltenVK lacks feedback-loop layout; recheck
capabilities before selecting an extension-dependent implementation.

**Gate:** lower on-CPU work on the measured thread plus scene-matched frame benefit; correct
depth/stencil/aspect/format/layer behavior; resource lifetime bounded. If sampled overhead
does not reproduce in counters/microbenchmarks, do not optimize a sampling-skid artifact
(R1's clock-read warning). Evaluate R1 pieces under §9, not as one presumed win.

### WP4 — reduce GPU service demand (mandatory, not postponed until “CPU done”)

Refresh current merged per-encoder costs and lighting dispatch identity, with complete live
inputs. The old 53/47/~30 ms hot-kernel figures are not interchangeable; docs/17's ~30 ms
attribution lacks a current per-kernel trace in this audit.

If lighting still dominates, use a device-image record plus per-line GPU capture to test
register pressure/live ranges, dependent access chains, remaining subgroup/barrier cost and
packed 16-bit stores. D2's low occupancy/spills support register pressure as a hypothesis;
they do not prove an optimization or a minimum gain. Preserve F1 rounding. For draw/copy
work, use WP3 pass reasons and GPU unions, not summed vertex+fragment durations.

**Gate:** measured reduction in kernel/encoder and whole-scene GPU work, unchanged validated
outputs, no new artifacts. **Falsifier:** fewer instructions/registers/barriers fail to reduce
device time, or only blank-input records improve. Stop that approach and profile the actual
limiter. The full GPU frame must ultimately fit the 16.7 ms throughput budget; CPU overlap
cannot substitute for this.

### WP5 — settle remaining graphics and streaming faults (starts with WP1 evidence)

Prioritize the first bad surface for hair, halos and green squares; trace backward to the
writer and forward to the first wrong consumer. Re-record the S1 rows and SS lighting kernel
where current evidence is incomplete. Minimize heavy draw tracing: W1 showed it changes
stream-in behavior. Use narrowly selected frames/resources and explicit capture completeness
logs. An absent writer in a slowed diagnostic run is not proof of absent game data.

Maintain a per-title checklist of world, character skin/hair/clothes, shadows, transparent
surfaces, particles, post-processing, HUD, streamed texture mip/layer transitions and scene
changes. Mark unseen categories unseen. Revisit later locations and camera directions; a
single pier image cannot close texture completeness.

**Gate:** each known artifact is fixed with a causal fixture or localized experiment and
matched live capture; unresolved mismatches have a defensible semantic verdict, including
consumer-level proof where ordering differs. No blanket “all textures load” claim.

### WP6 — guest CPU/HLE and progression (profile now; optimize if causal)

The arm64 portable FP path already specializes operations
(`crates/translator/src/c_fp_fast.rs:114-144`), but uses generic FP semantics under those
entry points. The runner already naps
after repeated TSC reads (`build/src/lift/runner_macos_c/cpu.rs:29-42`). Re-measure guest
running time, import work, spins and naps with the faster GPU before choosing NEON/FPCR
batching, dispatch or HLE fast paths. Maintain MXCSR rounding, DAZ/FTZ, NaNs, signed zero and
atomic ordering; any changed CPU semantics need targeted reference tests and real rebuilt
game images.

**Concrete later-path risks:** direct-memory sharing remains absent: the HLE records physical
ranges (`os/src/startup_memory.rs:104-122`), but Mac `ImportArgs::map_memory` ignores
`_physical`, `_flags`, `_alignment` and calls `access.map`
(`build/src/cli/lift_run/single_process/import_args.rs:57-68`). Validate overlapping physical
maps and mapping flags with a small fixture; implement actual shared backing before claiming
parity. This is not proof that today's scene uses aliases. Refresh static import coverage and
dynamic named stops on longer routes; old missing-import counts are not current coverage.

Triage the inherited `mutex unlock refused` reports (W3c:173-174, F1:168-170): identify call
site, modeled return and guest handling. Do not suppress them merely because old routes also
reported them, or equate exit 0 with a successful gameplay report.

**Gate:** fixes address a measured frame dependency or a reproduced progression fault, retain
reference semantics and pass both-title routes. If guest work is off the critical path, defer
its speed rewrite; continue progression, save/load and scene-transition checks.

### WP7 — warm/cold delivery and both-title final gate

Separate five costs: reading/hashing programs, lane/draw/wave translation, Vulkan pipeline
creation, driver library loading, and first-use rendering. Instrument lane compile calls
explicitly: direct `compile_lane` in `compute_lane.rs:50-55` does not call W3c's translation
counter. Zero in that old counter can miss real translation.

Persist lane translation inputs/results if measured useful, with full semantic specialization,
translator version and driver math identity. Keep invalidation/corruption checks; never serve
a pipeline for a merely similar descriptor layout. `renderer/device.rs:109-112` waits for
pipeline-cache load before queuing preloads; test immediate warm restart and restart after
another title, plus genuinely new scene permutations. Cold work must be reported separately,
not hidden by prewarming the benchmark.

**Gate:** known-route warm startup has accounted-for compilation and no unexplained stalls;
new permutations remain correct and named; cold startup remains responsive and completes.
Then complete §11 at actual owner settings on both titles. Cache improvement does not close
steady 60 fps or graphics gates.

## 8. Proposed grants: exact initial runs, not performed

Run from `/Users/chris/Projects/psxrs` only after the lead grants the wave, commands, timeout
and owned PIDs and confirms binaries/images correspond to the audited or intended revision.
Building stale/missing binaries is a separate heavy-build grant. Use the mandated psxrs-only
fault watch, excluding the log process itself; stop on device loss/hang, no automatic retry.

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-walk \
  --exe target/release/psxrs-build --label audit18-fl-baseline
```

Grant timeout **780 s** (scenario is 660 s; capture/close allowance). Required artifacts:
`report.md`, `frames.csv`, player/guest logs, in-process captures, binary/image identity and
load record. Question: does current default reach the same pier and moving route, with which
faults/fallbacks and frame cost? Request a **20 s maximum** attached combined trace at the
confirmed pier in that same grant; the lead must supply the locally available combined
template path and exact `xctrace` command before attachment. Do not assume a named custom
template exists or schedule a blind attach at a wall-clock time.

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py secondson-load \
  --exe target/release/psxrs-build --label audit18-ss-baseline
```

Grant timeout **600 s**, sequentially. Same artifacts. Question: did L1 regress the billboard
route? This command is **not** Second Son gameplay acceptance. Follow with a separately
granted motion/tutorial-to-world route after its first unresolved transition is understood.

Optional bounded record check, only with a separate GPU/test grant and already-built test:

```sh
PSXRS_VULKAN=1 \
PSXRS_DIAG_D2_RECORD=build/d2/crec-fl-dev/00000000a2fcc356.rec \
PSXRS_DIAG_D2_PATH=both PSXRS_DIAG_D2_REPEAT=1 PSXRS_DIAG_D2_DIGEST=1 \
cargo test -p gpu --release --test diag_hot_pair -- --nocapture
```

Run timeout **120 s**, excluding any separately granted build. Required: raw log, full
input identity/completeness assessment, output digests and differing blobs if investigating a
mismatch. Question: does this old record still agree on current code? It does not substitute
for a new SS/device-image recording or a live-frame time. Never infer speed from its
upload-inclusive duration as if it were only the lighting encoder.

## 9. R1 disposition: evidence and candidates, not accepted code

Read-only branch/worktree `r1` / `/Users/chris/Projects/psxrs-r1`, `ee1cc529`, base `5ebaf551`.
Inspected its report and diff inventory, plus signal-guard and cross-batch part-cache diffs.
No merge, branch edit, build or test was done. It is not a current-baseline A/B.

- R1:95-105 establishes no proven drawing-CPU gain: 54.5→55.8 ms step1; step2's extra heavy load
  invalidates comparison. Fewer timestamp blits alone do not demonstrate faster gameplay.
- Useful candidate diagnostics: pass-reason counts. Candidate changes: timestamp gating,
  cross-batch copied-part reuse, lookup/hash/environment overhead reductions.
- `sigsetjmp(...,1)`→`(...,0)` with handler-side `pthread_sigmask(SIG_UNBLOCK,...)` changes
  fault recovery semantics, not just speed. Require repeated guarded read/write faults,
  signal-mask preservation/chaining and concurrent write-watch coverage before acceptance,
  with a rebuilt runner image. No direct test is established by the report.
- Cross-batch reuse now depends on every draw/compute/fill/recreated target advancing a
  correct generation and on completion lifetime. Check all write paths, alias formats,
  stencil/depth planes and target recreation; do not infer validity from an unchanged address.
- Reproduce the reported `depth_ranges` (two), own-depth read-only, `stored_srgb` and
  `batch_timing` failures on the relevant base and proposed updated branch. W1:88-91 previously
  established some as pre-existing; that does not settle the new branch's complete set.

**Recommendation:** lead selects individual justified pieces after WP0, brings the candidate
onto current `macos` in its own allocation, and measures interleaved A/B under matched,
recorded load. Reject unproven or semantically unsafe pieces independently. No credit toward
the 60 fps budget until that comparison passes.

## 10. Remaining port scope outside Lane A's gameplay critical path

**Lane B remains in scope**, not canceled and not a replacement shortcut for GPU fixes.
B-0 passed at `a65b8dd9` against Lane A, six cases ×2,000 rounds with a negative control
(`14:54`); AF/PF, stack and call-memory coverage remain limited. B-1 needs an arm64
instruction-selection backend and Mach-O writer, B-2 an AAPCS64/Mach runtime, B-3 shared
HLE/title boundary parity, B-4 CLI `native|both` delivery (docs/13:1277-1318).
No Rosetta. No Lane-A phase waits for B, but overall port-complete claims must distinguish it.

**M1b remains separate and gated** by osxrs R1 and owner acceptance of a cross-repo dependency
(docs/13:1246-1250). Its acceptance is unchanged generated-C goldens and translator behavior,
not a projected game speedup. R1-DRAW is unrelated to osxrs R1.

**Release/launcher:** ML's minimal app and smoke evidence do not prove a self-contained Mac
release. docs/13 §4.9/§8 still owes Mac-aware staging/pruning, bundled loader/driver with
relative ICD paths and operation without the development SDK; AGENTS.md:129-130 still
forbids using the Windows-only build scripts for this. Track alongside packaging, not ahead
of concrete gameplay blockers.

**Windows proof:** `.github/workflows/ci.yml:10-24,29-41` retains real Windows jobs, and
`:45-58,62-74` Mac/launcher jobs. The current workflow does not contain docs/13 §7's proposed
cross-target steps or explicit `PSXRS_LIFT_PROBE=1 mac_reference` step. Report default-test
skips honestly and allocate semantic gates explicitly. This audit did not inspect CI run
results. Before integration, lead obtains green **actual Windows CI for the exact proposed
commit**, including launcher/tests; Mac cross-target clippy alone cannot establish that.
Mac gameplay needs no Windows recording/oracle; Windows regression protection is a separate
integration obligation.

## 11. Both-title coverage and end-to-end exit checklist

| Coverage | First Light | Second Son |
|---|---|---|
| Latest gameplay-region evidence | H L1 standing pier, 172/190 ms; controls inherited | H pre-L1 billboard tutorial only; current regression check owed |
| Beyond intro | H reaches pier | H reaches billboard; sideways/rattle/R2 painting observed, tutorial completion not proved |
| Full movement gate | Not met: slow and artifacts | Not met: current behavior, tutorial exit and minutes of movement unproved |
| Specific next checkpoint | Same pier then moving/streaming route | Current billboard, motion/rattle/spray completion, then actual world movement |

M7:2276-2299 records sideways accepted (`mo1`), rattle accepted (`mo2`), paint landing
(`mo3`), most stencil painted (`mo4`); `mo5` stopped at capture. This is substantial input
progress, **not** proof of completing the tutorial. `scripts/scenarios.toml:359-365`'s
`secondson-load` waits and captures; it does not exercise that completion.

For **each title**, lead and owner close these with current evidence:

- [ ] Correct base+patch/title IDs, image/binary revision, lift backend, driver/settings,
  dimensions and frame source recorded; dumps unchanged and DLC excluded.
- [ ] Normal interactive launch past intro, owner-observed controllable gameplay and a few
  minutes of real movement at about 60 fps using physical pad and keyboard. Automated socket
  control is additional evidence, not a physical-device claim.
- [ ] Gameplay timings come from that active window, not a 60 fps movie, repeated presents,
  standing-only pier, or a load-screen average. Record frame distributions and load without
  substituting new arbitrary percentile rules for docs/11's owner standard.
- [ ] Known hair/halo/green/stencil/alias faults closed; current scene/streaming inventory
  shows correct textures, mip/layer selection, lighting, depth, transparency and HUD.
  Unseen content is explicitly outside the demonstrated coverage, not silently “all correct.”
- [ ] Fresh fallback/refusal/mismatch inventory; no diagnostic skipping/overrides used for
  accepted play. Every reported runtime fault investigated, not filtered to obtain “pass.”
- [ ] Game audio heard at normal rate; motion-dependent progression and input actually work;
  representative scene transition and save/reload exercised to expose later HLE/memory gaps.
- [ ] Cold/warm/new-scene behavior accounted for; no unexplained pipeline/texture stall,
  device loss, host freeze or resource growth on the demonstrated route.
- [ ] Per-title `play.py` report and in-process captures reviewed; clean socket quit and all
  owned PIDs gone. Distinguish visual inspection from control/process checks.
- [ ] Required changed-crate and semantic tests, validator, format/lint/workspace gates and
  actual Windows CI recorded by the lead; driver differences named.
- [ ] Owner accepts the picture and gameplay. Lane B, M1b and release scope reported
  separately before any broader “macOS port complete” claim.

**Stopping rule:** each experiment ends in a localized fix, a falsified candidate, or a named
next smallest missing observation. Do not keep accumulating speculative optimizations while
the current critical path, record completeness or graphics producer remains unknown.
