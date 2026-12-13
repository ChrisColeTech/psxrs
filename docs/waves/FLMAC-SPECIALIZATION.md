# FLMAC-SPECIALIZATION — Mac lift, CPU-only lane reuse

## Plan

`flmac-specialization`, `abc3bb8f` from `29d38555`. Six warm lane
refusals involved type 8 vs compiled 9. A fallback is not itself proof
of a stale module. Test fresh vs cached selection before changing reuse.

* In `crates/gpu/src/services/renderer/compute_lane{,_for,_run}.rs` and
  focused tests, isolate the production CPU lookup and pre-device checks.
  Use fixed gfx7 code with a direct T# at s0 and s4, 9→8→9, reverse order,
  address-only, indirect, truncated and unsupported controls. Check the
  module, binding validation, SPIR-V and downstream pipeline identity.
* Only correct demonstrated stale reuse. Preserve the planning bound,
  refusals and wave fallback. Inspect `compute_state.rs` and
  `platform/wave_bank.rs`; only touch them if required.
* Docs/14:211–222, sequential 600 s each, Mac validator throughout, no
  device or dump opt-ins: `cargo test --locked -p gpu --lib compute_lane`
  before and after any correction, `cargo test --locked -p gpu`,
  `cargo fmt --all --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`.
  Record PIDs, results, limits and proposed device checks here.

## Evidence before correction

The first focused gate used the original `(Key, LaneFor)` identity. I
extracted `LaneState::module` and `compute_lane_run::descriptors` so the
tests use the production cache, compiler and pre-binding decision without
creating a device. The fixtures exercise `DispatchModule::lane_inputs`
with the real buffer bindings and guest descriptors, stopping before
device resource creation. They use floating-point loads without samplers
or image stores. The tests advance the last successful selection after
binding; they do not claim a recorded dispatch.

`83058` reproduced five failures out of seven:

* With the same code, `[64,1,1]` group and `14 << 1` resources, fresh
  9 (Plane) and 8 (Line) compiled and validated. Both direct T# s0
  (output s8) and s4 (output s0) reused Plane for type 8 and refused at
  binding 1: `the module wasn't compiled for this T#'s type, 8 (it was for
  Plane, Some(9))`. The reverse transition reused Line for 9. The four-word
  `r128` T# had the same defect. A cached unsupported type 14 poisoned a
  later valid 9. The indirect table and address-only controls passed.
* A first attempt to include direct types only in the post-plan table
  comparison passed the original seven (`83113`). Adding a one-coordinate
  program exposed another failure (`83167`): a 2D plan and the real Plane
  both refused the missing second coordinate. The next Line, valid fresh,
  inherited `image_load: reads Vgpr(2), which nothing has written`. A
  failed plan has no module from which to discover the path. The correction
  therefore needs to precede **both positive and negative** typed lookups.

## Correction and boundaries

* `compute_lane_for.rs` extracts only direct T# user-word spans in fixed
  program order from the planning module. On a refused plan it uses
  `shader::dispatch_reads` once to name direct inputs to the unassumed
  compile. Only named direct image paths participate; no inferred type
  for an unresolved path. Four/eight-word spans are checked as a whole.
* `compute_lane.rs` keeps those spans by the existing code/group/resources
  key. The 2D plan remains shared. Before any typed lookup, project only
  word 3 bits 31:28 from each current span, with missing distinct from type
  zero. Add that vector to `Numbered` alongside `Key` and `LaneFor`. The
  same identity is hashed for `LaneRun.key`; no addresses or texture bytes
  are keyed. `or_insert_with_key` avoids the old second specialization clone.
* `compute_lane_run.rs` keeps the descriptor check order and `Again` /
  `Refused` results. When checking texel numbers, order and degamma, the
  held descriptor fields have already compared equal. Indirect types use
  the existing table mechanism. No extra planning iteration, relaxed
  validation, new fallback, global `compute_state::Key` or pipeline cache
  format change.
* The CPU regression is in renderer **module selection**. `wave_lane.rs`
  also needs distinct local pipeline keys even with equal binding kinds;
  the new module hash supplies that distinction. The persistent `WaveBank`
  already uses actual SPIR-V bytes and binding kinds. It cannot correct a
  refusal before `lane_inputs` completes. Neither `compute_state.rs` nor
  `platform/wave_bank.rs` needed editing.

## Verification

All commands sequential, 600 s per invocation, with
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val` and no other PSXRS/VK opt-ins.
All listed PIDs verified gone.

| Command | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib compute_lane` original key | 83058 | 2.15/2.12/2.93 | 101, 2 passed / 5 failed |
| Same, post-plan attempt | 83113 | 1.91/1.92/2.68 | 0, 7 passed |
| Same, added controls | 83167 | 2.99/2.35/2.75 | 101, 10 passed / 1 failed |
| Same, pre-lookup key | 83234 | 2.39/2.14/2.50 | 0, 11 passed |
| Same, use successful plan for path discovery | 83334 | 2.23/2.06/2.33 | 0, 11 passed |
| Same, final span assertions | 83404 | 2.50/2.20/2.35 | 0, 11 passed, 773 filtered |
| `cargo test --locked -p gpu` | 83427 | 2.25/2.16/2.33 | 0, 7289 passed, 0 failed, 41 ignored, 143 summaries |
| `cargo fmt --all --check` | 84110 → 84114 | 19.28/8.65/4.86 → 10.27/7.76/4.72 | 1 wrapping/import order, corrected by patch, then 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 84129 | 7.09/7.22/4.63 | 0 |

`tests/compute_lane.rs` and `tests/compute_lane_checks.rs` verify 9→8→9
at s0, s4, via an `s_load_dwordx8` table, and short s4; 8→9→8 at s4.
Each sequence ends with exactly one plan and two variants. Reused results
equal fresh shape, bound words, pipeline key and SPIR-V at every step.
The two types have different SPIR-V and keys; return to the original type
recovers both. `spirv-val --target-env vulkan1.3 -` succeeded on all 15
fresh sequence outputs and the one-coordinate Line. Address-only changes
rebind without growing the cache. Truncated direct/short/table data is
refused after warming, short upper words are zero, type 14 remains refused
including on repeated attempts, and valid input recovers after refusal.
The existing WaveBank codec regression passed. GPU opt-in bodies did not run.

## Next grant proposal — not run

First add a focused opt-in `compute_lane` device fixture in the same test
scope. Use one persistent `LaneState`, `WaveRunner` and device for each
9→8→9 sequence, direct s0 and s4. Bind one-row textures with distinct
input patterns and compare all 64 lanes against known texels plus output
guards after settlement. Require lane success (no wave fallback), correct
1D/2D views, return to the initial key and no third final pipeline. Include
the indirect and moved-address controls. The existing `lane_path_images`
suite is useful for parity but creates a new runner per call and cannot
on its own prove reuse.

After review and CPU gates, propose one foreground invocation of each
below per ICD in order: patched MoltenVK, SDK MoltenVK, SDK KosmicKrisp,
M2 Ultra, 600 s each, Cargo and its test child only. Verify selected
library, opt-in, body counts, load, PIDs and exits; stop on failure or
safety event, no automatic retry.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu --lib \
  compute_lane::tests::device -- --test-threads=1
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu \
  --test lane_path_images -- --test-threads=1
```

First Light's six logged refusals, actual rendered output, the cost of
the added lookup and any frame-time benefit remain unverified. No GPU,
game, release build or dump use in this wave.

## Follow-up plan — `c1a86a0c`, docs/14:207–222

Check the negative planning path with unresolved T# locations and failed
descriptor analysis. Require proof before caching a typed answer. Add an
opt-in persistent device fixture under renderer tests, exercising the actual
lane selector, one runner, moved inputs, refusals, guard words, and pipeline
build counts separately from module keys. Repeat the sequential CPU gates
with the Mac validator. Then, only on success, the two granted foreground
commands per ICD in ledger order. Stop on any device failure or safety event.

### Failed planning: reachable, now closed

PID 84447 failed the new regression on `c1a86a0c` (11 passed, one
failed). Remove the second coordinate from direct s4 and prefix 17
`s_mov_b32 s4, s4` instructions. `dispatch_reads` returns an image with
no path, yet unassumed lane compilation succeeds for Line and fails for
Plane. With no planning module, the old `filter_map` omitted the path,
so both outcomes had the same empty type vector. An analysis error also
became an empty set through `unwrap_or_default`.

`direct_images` now returns `None` on either error or any unknown image
path. Only complete results populate `direct` (including a known empty
set for indirect-only programs). Without that entry `LaneState::module`
refuses **before** looking up or inserting a specialization. Both orders
retain just the failed plan. This deliberately sends even a potentially
compilable Line with incomplete discovery to the existing fallback.
A truncated instruction proves the analysis-error branch; the earlier
one-coordinate fixture still recovers with a known path. A separate CPU
control repeats type 14 and recovers both valid variants for all three
sources. No guessed shape or changes to shader validation.

### CPU results

Same four commands as above, sequential, 600 s each, Mac validator
exported, Vulkan off. Loads are 1/5/15 minutes; all PIDs checked gone.

| Gate | PID | Load | Exit / outcome |
|---|---:|---|---|
| Focused before fix | 84447 | 2.13/3.23/3.64 | 101, regression above |
| Focused fixture build | 84540 | 1.95/2.67/3.32 | 101, callback tuple coercion; inline at call |
| Focused | 84546 | 1.90/2.61/3.29 | 0, 17 passed |
| fmt | 84586 | 2.52/2.71/3.31 | 1, wrapping corrected |
| Focused | 84605 | 2.27/2.63/3.26 | 0, 17 passed |
| gpu | 84638 | 2.49/2.66/3.26 | 0, 7295 passed, 41 ignored |
| fmt | 85305 | 6.81/4.16/3.79 | 0 |
| Clippy | 85324 | 7.81/4.50/3.91 | 101, duplicate private helper and constant chunks |
| Clippy | 85430 | 11.86/5.91/4.45 | 0, scoped allowance on shared integration helper and `as_chunks` |
| Focused | 85502 | 10.49/5.82/4.43 | 0, 14 CPU bodies + 3 opt-in returns, 773 filtered |
| gpu | 85527 | 9.32/5.72/4.42 | 0, 7295 passed, 0 failed, 41 ignored across 143 summaries |
| fmt | 85752 | 5.38/5.17/4.27 | 0 |

Both shapes validated again with `spirv-val --target-env vulkan1.3 -`
using the shared 64×1 fixture (`x = lane & 63`, `y = lane >> 6`).

### Device results — Apple M2 Ultra

Ran the two commands in the proposal above, once each per docs/14 ICD
in order, foreground, 600 s each. `PSXRS_VULKAN=1` throughout these six.
The launcher printed PID and load then exec'd Cargo; `DYLD_PRINT_LIBRARIES=1`
identified each test child's actual library. Checked both PIDs gone with
`ps` after each exit before advancing. No retry or observed safety event.

| Driver / body | Cargo / child | Load | Passed | Exit (both) |
|---|---|---|---:|---:|
| Patched MoltenVK / persistent | 85763 / 85764 | 4.32/4.95/4.22 | 3 | 0 |
| Patched MoltenVK / lane_path_images | 85768 / 85769 | 3.66/4.78/4.17 | 7 | 0 |
| SDK MoltenVK / persistent | 85778 / 85779 | 3.41/4.69/4.14 | 3 | 0 |
| SDK MoltenVK / lane_path_images | 85782 / 85783 | 3.26/4.62/4.12 | 7 | 0 |
| SDK KosmicKrisp / persistent | 85786 / 85787 | 3.14/4.55/4.10 | 3 | 0 |
| SDK KosmicKrisp / lane_path_images | 85791 / 85792 | 3.44/4.56/4.11 | 7 | 0 |

Loaded paths relative to `/Users/chris/`, with dyld UUID prefixes:

* `Projects/psxrs-issref/build/moltenvk/lib/libMoltenVK.dylib` `25B9B65A`
* `VulkanSDK/macOS/lib/libMoltenVK.dylib` `C16FF101`
* `VulkanSDK/macOS/lib/libvulkan_kosmickrisp.dylib` `CCF7DE1B`

`tests/compute_lane_device.rs`: direct s0, direct s4 and one-hop indirect
each keep one `DispatchState`, runner, bank and section through
9→8→9→9 (moved)→14→14→8→9. Call `DispatchState::lane` directly, settle
each step. Require 64 distinct lane texels with changing step tags, all
RGBA channels within 1e-6, 16 poison words intact on each side and all
256 output words untouched on refusal. Across the three drivers: 54
successful lane dispatches, 18 refusals. The seven existing image tests
per driver cover load, mip load, sample, gather, integer fetch, forced
degamma and guest store.

Module evidence: one plan, two successful typed entries with distinct
keys and correct shapes, one cached type-14 error. Pipeline evidence:
an empty `WaveBank` without preload/store reports 1 then 2 made at
dispatch and stays at 2, **18 total across nine runners**. `take` counts
before `Objects::create`; successful execution and settlement establish
creation succeeded. This does not measure internal driver compilation
or persistent cache hits across launches.

### Next matched gameplay grant requested — not run

Request one `cargo build --release --locked -p cli --bin psxrs-build`
(600 s, Mac validator), record new host SHA-256, verify unchanged v2
image `6c67e49c7d3e9f6488754bf64db8b21b552991f5c38b37975ffa64661dccfc51`,
lock, scenario, patched driver and store baseline. Then one M2 Ultra
`flmac-ramp` using the docs/14 FLMAC-CAPTURE-V2 warm command verbatim
except `--label flmac-specialization-ramp`. Same bounded observer,
harness and player, 720 s + 60 s cleanup, capture recovery, G40, socket
quit and safety stops per FLMAC-CAPTURE; no automatic relaunch. Record
PIDs, load, independent exits and restart warnings. Check the six known
hashes for the old mismatch, replacement refusals and first-use builds;
silence alone does not prove execution. Inspect visual parity and match
031 reply→033 request (booth) and 035→039 (burst) by landmarks. Compare
whole-interval FPS, p50/95/99, >100 ms and creates against warm 14.395
and 10.027 FPS respectively. Reject mismatched cuts; label any new builds
as confounded and request a separate warm replay before claiming speedup.

## Granted lift verification — 2026-12-13, `flmac-specialization` `7a87af10`

**One launch.** `build/play/20261213-002051-flmac-specialization-ramp`.
The six old mismatch reports disappeared and six new 1D lane pipelines
appeared. Strong evidence of the intended change; no direct success log
by guest hash. Neither fixed cut shows a demonstrated speedup. Both
finished before the six first-use builds. This is the isolated branch;
no attribution to work from another base.

### Reproduction and ownership

Docs/14:207–226, sequential, 600 s build then 720 s + 60 s cleanup:

```sh
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-specialization-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

* Cargo 85838 exit 0 (13.41 s, load 2.21/3.72/3.83), gone before
  launch. No inherited VK/PSXRS overrides or competing player found.
  Observer 85959 exit 0, harness 85960 **exit 1**, owned lift player
  85961 **exit 0** (child and executable checked). Launch load
  2.51/3.37/3.68; screen sharing, WindowServer, OpenCode and Terminal
  active. Harness 10–34%, 29/31/34% at +346.7/356.7/367.1 s.
  Atomic `/Users/chris/Projects/psxrs/build/gpu.lock` held through player
  and harness exit. Player gone +499.056, harness +569.530 observer s.
  All PIDs verified gone and lock absent. No retry or safety intervention.
* Preflight, scenario definition and steps match the retained v2 warm
  replay. Manifest CUSA00575 + patch, `nm -gU` confirms `_lx_hook`,
  `_lx_runner_run`, `_lx_runner_lifecycle_v2`. SHA-256 before and after:
  host `d43d1fbe4600763be02cc61d47242aff555a45c038fec74bbcbbb1d821671d43`,
  image `6c67e49c7d3e9f6488754bf64db8b21b552991f5c38b37975ffa64661dccfc51`,
  manifest `32b39fd7ed9d15a77cc7a3142363e084fe762527a0e57aa0efb90342ed2ac08f`.
  ICD `ca22418e4c2f7b4458f6181461fe057c7a88e558f2615b50fa89a5f7bb473fd8`,
  dylib `4b720b6dd7509069a1494112b9d83262a1ff789c9aea4f7f579a70c4bffc71ea`;
  `player.out.txt:354` identifies patched MoltenVK 1.4.2 psxrs.
* Observer watched complete control, metrics, frame and log lines using
  vnode events and a monotonic deadline independent of events. Harness
  owned the 2 s status timeout, capture recovery and socket quit. Status
  and progress tracked separately from compiler completions. Validated
  baseline kind-4/5 records and credited 184 new kind-4 keys by header,
  version, length, SHA-256, order-zero key and embedded in-run Unix ns;
  62 timestamped dispatch builds separately. No mute, recovery, observed
  loss/reset/freeze, forced exit or relaunch.

### Route and timing

`result.json`: 498.9 s, 136/136 steps, 94 input events, 1821 logged
status replies, 9622 CSV flips, 486 metrics rows. Last sampled status
9616 frames / 9616 accepted presents, not a final present count.
88 in-process 1920×1080 PNGs. Visual inspection of contact sheets, not
a desktop capture: camera changes on the flashlight and officer (right
stick left/up +282.783/+287.036); forward +346.512–358.483, past booth
and light, 034 Circle prompt. Circle + forward +361.567–364.575, purple
burst 035, shed 036, left gap 037, past shed 038, cooler 039. Left
correction +366.059–367.262, W +368.215–372.185. No red border in these
cuts. 042 bright transition, 043 aerial, 049–055 Salmon Lake, police
objective by 060. Later Seattle Center rooftop and tower, then drop to a
ledge by the road, 085–088 near stationary. **Reject 078–080 as paired**:
prior warm sheet 7 goes from street to wall/roof, current from dark brick
ledge toward tower. Current 6.024 FPS there includes 38 creates and 136
translations. No whole-route comparison.

Read-only `play_frames` analysis (86086, 86126, 86164), spawn shift
+1.810081 s; whole intervals from first capture reply to last request,
nearest ranks, intermediate captures included. Same computation reproduces
`20261212-231522-flmac-capture-v2-warm` at +1.507928 s.

| Lift cut | n | FPS | p50 / p95 / p99 / max ms | >100 ms | creates / translations |
|---|---:|---:|---|---:|---|
| Warm 031–033 | 93 | 14.395 | 71.12 / 76.19 / 82.27 / 82.27 | 0 | 0 / 0 |
| Current 347.940–354.513 | 90 | 13.879 | 72.26 / 76.55 / 85.06 / 85.06 | 0 | 0 / 0 |
| Warm 035–039 | 80 | 10.027 | 91.16 / 165.72 / 218.41 / 218.41 | 15 | 0 / 0 |
| Current 362.999–370.844 | 79 | 10.290 | 89.63 / 132.06 / 343.75 / 343.75 | 12 | 0 / 0 |

Current totals 6484.694 and 7677.702 ms, excluded edge intervals
72.39/74.63 and 96.83/95.98 ms. Minimum 64.88 / 79.68 ms. Descriptive
−3.6% / +2.6% FPS; load, camera, cache histories and captures vary.
Flip 8353 ending +365.207 took 343.745 ms without capture overlap or
creates (programs 94.78, read looks 93.62, descriptor reads 77.37 ms).
These counters overlap; they do not explain the entire interval.

### Store, six programs and limits of identification

Warm store, **new lane variants cold**. `player.out.txt:368–391` accepted
the prior final `pipelines.bin` (file SHA-256
`abd7db281dda2b11ae05c628d4c5b1d926e8cb49c2211f2f6cb7357e90fd64c5`),
73,445,708 payload bytes in 911 ms. `modules-dbacdfa94084e0d6` read 5543
modules (5529 draw, 14 wave), queued 1326 graphics and 439 wave-bank keys
in 1463 ms. Final kind 1–5 counts 6163/14/1783/1510/500, deltas
+634/0/210/184/61. Verified payload digests and lengths, kind 3–5 key
digests, and final Vulkan wrapper length and digest (83,634,312 bytes,
file `23fbf12d83b2c51bf8bd8eba60082a6e407c3ef58031612962b5fef18e3823f9`).
No `VK_INCOMPLETE` this time.

**Negative evidence:** none of the six prior hashes or type-8 mismatch
messages in the current player log. Zero `unresolved lane image paths`.
Only `a8b68717` (no binary64) and `c73c37c1` (integer SGPR as lane mask)
at lines 438 and 2478, both present before. `tell` logs first refusal
per hash only, not counts or successes.

**Positive evidence:** read-only store joins (86089, 86110, 86119,
86131). Of 61 new kind-5 records, all use the lane layout (binding 0
storage buffer); 53 no image, two 2D, **six 1D**. Each new file mtime
matched a different logged dispatch completion within +0.64–2.22 ms;
only +17.397 s / 1.1 ms had no new key. Times are correlation, not a
recorded program ID. Decode each length-prefixed SPIR-V key into kind 3.
All six have local size 64×1×1 and one `OpTypeImage` Dim 0. For each,
the set of single-word `OpConstant` literals >65535 uniquely matches an
older 2D lane pipeline with identical binding layout. Exactly one prior
1D wave-layout module contains that set, with **the same 12 additional
literals** for all six. Prior v2 ramp refusal → next dispatch build →
nearest kind-5 file (1.53–2.44 ms) supplies the candidate guest hash.
Warm refusals `:2576–2579,2799–2800` match the image slots. Prefixes
below are SPIR-V keys, not guest hashes.

| Candidate hash | Slot | Old wave 1D | Old lane 2D | New lane 1D | Literals | End s / build ms |
|---|---:|---|---|---|---:|---|
| 406fbf28 | 11 | cb44b38e13 | 6c64e71169 | 86ee0f5158 | 28 | 377.875 / 538.3 |
| 8607c0db | 11 | ea7ea54e42 | eed2ea1f72 | eea4fd7ebb | 21 | 378.235 / 356.8 |
| ae955b19 | 11 | ea4d888a42 | 969cd499c2 | 8e2474fa96 | 30 | 378.947 / 592.3 |
| 6148a7c6 | 11 | 9f06882786 | ef364b6c30 | 887e84ffbf | 28 | 379.500 / 546.1 |
| c83407ff | 10 | 659b776e89 | ee56e411b7 | c620a1427c | 27 | 386.463 / 541.9 |
| deed60fb | 11 | 82a49e7a78 | e7ea71688b | a6d8261550 | 26 | 387.133 / 666.5 |

This establishes new 1D lane pipeline creation at dispatch, not a direct
guest-hash→successful GPU execution trace or game 9→8→9 sequence.
The six cost 3241.9 ms (`:2603–2611,2692–2697`), in flips 8477, 8479,
8594 (948.693, 1384.138, 1478.089 ms). The earlier cold wave sum
8752.2 ms and previous warm zero builds are different cache conditions,
not a measured saving. The wave-bank name covers both paths.

### Tail, close and next milestone

`:4305–4311` and CSV agree on 2011 creates (8 first row): 1508 graphics
worker + 2 at draw (81.1/87.9 ms), 439 wave-bank boot (351 handed out)
+ 62 at dispatch totalling 10099.3 ms, versus 83 / 8306.8 ms previously.
634 translations / 364 ms excludes direct lane compiles. 413 intervals
>100 ms, 53 >250 ms, 5 >1 s (prior 424/44/4); 40 of 53 and all five
respectively had creates. Worst flip 9471 +479.382–483.209, 3826.895 ms,
24 creates including 23 dispatch builds / 3069.7 ms, draw pipeline
phase 339.59 ms; overlaps 083. Flip 9220 1346.972 ms, zero dispatch
builds but 1162.02 ms pipeline phase. Flip 9289 1097.024 ms, six
dispatch builds / 801.7 ms. No summing overlapping phases.

88 full nine-event captures. Median/max ms enqueue→dequeue 0.628/2.033,
host 38.63/2249.87, PNG 400.65/467.44, feedback→reply 0.643/0.765,
overall 443.29/2680.43 (083 longest). Quit 2005 enqueue/dequeue/reply/
written at 497.944415/497.945490/497.945509/497.945534 s; `:4301–4303`
splits the reply around backend metrics. `DONE 1 0 0 0 0 0 14018de50
140480f97 4`, status 0, 66,747,196 calls, `game/lift-run.log:3` clean.
Worker stop then surface destroyed Unix 1797139750.144; front socket
quit 497.95 → detach and shell close 498.25 in order. **Mac G40 true**
(`report.md:161`, independent `play_close.summary`). No cleanup errors.
Harness failure solely 14 primitive-restart `VK_ERROR_FEATURE_NOT_PRESENT`
warnings, zero skipped draws. Not a passing qualification.

**Next milestone proposed, not run:** bound a same-base warm repeat to
the same route and observer after adding opt-in, non-waiting per-hash
lane outcome and bank hit/build joins for the six candidates. Require
all six actually observed, lane success, no replacement refusal and
no repeat builds for their retained keys. Keep that hitch check separate
from steady gameplay. Prioritize a CPU critical-path breakdown of draw
program/descriptor reads, watch lookups and submission waits before
changing reuse. In the matched cuts the per-flip CSV averages for
programs/reads/batch waits were 15.25/20.43/13.44 and 27.94/28.78/11.63
ms. Mixed progress buckets ending +352.42/+372.47 show 3044/3917 draws
per flip, GPU busy 32.09/38.17 ms, idle 39.95/59.07 ms, idle before
`full` 27.62/43.40 ms, mean GPU states 6.6/7.2 of 15. These are adjacent
aggregate samples, not proof of a specific wait cause. Even removing
idle alone would leave more than 16.67 ms at those clocks.

Process note: the build PID wrapper omitted `PYTHONDONTWRITEBYTECODE=1`
and one read-only preflight store listing used bare `python3` without
that setting. The observer, harness and post-run analysis used the
absolute Homebrew interpreter and bytecode suppression. Only this wave
doc changed in the working tree.

## FLMAC-LANE-PROOF plan — `abbde785`, `flmac-lane-proof`

Add a bounded runtime hash filter and record actual lane decisions, direct
descriptor types, selected variants and synchronous pipeline acquisition
outcomes. Distinguish recording from GPU completion. No added synchronization
of device work, cache-policy changes or title constants. Expected files:
renderer `compute_lane{,_for,_run}.rs` as needed, sibling trace helper,
`platform/wave_bank.rs` and focused tests. Check positive, refusal and
disabled paths, attribution and bounds. Run only the five sequential CPU
gates in docs/14 with the Mac validator, 600 s each. Propose the warm
diagnostic for separate approval.

### Implementation and evidence contract

The preceding ramp associated compiled shaders by constants, bindings
and time. It could not join a guest program to `Lane::Ran`. This diagnostic
places one scope around `DispatchState::lane`, including its refusal and
error exits. No title or hash constants in the implementation.

* `compute_lane_trace.rs`, under `compute_lane_run`: the renderer's bank
  reads `PSXRS_DIAG_LANE_PROOF` at construction. Select 1–16 distinct
  comma-separated hexadecimal u64s, optional `0x`, up to 320 bytes.
  Unset, empty, `0`, malformed, duplicate or oversized lists disable it.
  A selected hash with no lane attempt prints `rows=0`, not a success.
* `compute_lane.rs` observes direct user spans at the actual typed lookup.
  `direct` is `(start SGPR, current type)`; unknown path set, no direct
  paths and a missing descriptor are respectively `None`, `Some([])` and
  a missing type inside a pair. `compiled` lists `(binding, shape, type
  if available)` from the selected module; `variant` is its local u64
  identity. Each typed lookup clears the prior attempt, so planning and
  `Again` don't inflate terminal counts or lend a failed variant a key.
  `Refused` is counted even after the first per-hash warning. `Error` is
  the default for exits without a recorded or refused result.
* `compute_lane_run.rs` captures the actual `LaneDispatch` keys after
  `halves`, before recording. `Recorded` requires `Lane::Ran`: accepted
  for recording, possibly already submitted, **not** a GPU completion,
  output check or timing. No change to defer, settle, fallback or keys.
* `platform/wave_bank.rs` captures only successful `take` paths on the
  recording thread. `preloaded` = `get_or_build` returned an existing
  object, possibly after an existing worker wait. `built` = created here,
  including when the dispatch built a queued key itself. Each take includes
  the existing full length-prefixed SPIR-V SHA-256, not the kind-5 filename.
  `wave_lane.rs:135–142` calls `take` only on a runner-local miss and keeps
  the object before any ring retry. Only for `Recorded` is `local` the
  number of keys without a take. For cuts the two keys are ordered but a
  lone take is not attributed to a particular half. Local u64 keys are
  decimal and process-local, not the full `(key, binding kinds)` map key.
* Thread-local observations do not sample differences in global counters.
  Up to four direct and four compiled images per row, 32 distinct rows per
  selected hash per bank; repeated rows increment a saturating count.
  Aggregation uses `try_lock` only, with no lock held across dispatch.
  `dropped` counts contention or row overflow. Formatting is deferred to
  `WaveBank::line` via `DeviceRenderer::kept_lines` on close. `host.rs`
  itself uses `try_lock`: missing summaries, `unavailable`, nonzero drops,
  truncation or broken framing invalidate a completeness claim. Aggregates
  cannot establish temporal 9→8→9 order. No new GPU query, wait, cache
  lookup, file writer or per-dispatch print.

### CPU gates — no device or game

Sequential, 600 s per command, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`,
no GPU, trace or dump opt-ins. Python by absolute path with
`PYTHONDONTWRITEBYTECODE=1`. All listed PIDs checked gone.

| Command | PID | Load 1/5/15 | Exit and outcome |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib compute_lane` | 86338 | 2.23/2.68/3.44 | 0; 22 passed (19 CPU bodies, 3 opt-in returns), 773 filtered |
| `cargo test --locked -p gpu` | 86375 | 3.14/2.86/3.49 | 0; 7300 passed, 0 failed, 41 ignored, 143 summaries |
| `cargo fmt --all --check` | 87045 | 10.82/6.38/4.84 | 1; wrapping and trailing blank line |
| `cargo fmt --all --check` | 87049 | 6.97/5.92/4.73 | 0 after scoped edits |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 87074 | 5.49/5.65/4.66 | 0 |
| `cargo build --release --locked -p cli --bin psxrs-build` | 87243 | 4.68/5.48/4.64 | 0; 13.39 s |

Five new tests; no pre-existing diagnostic to run them against.
`tests/compute_lane_checks.rs` compares real traced s0/s4 9→8→9 and two
type-14 refusals with fresh untraced selection, checking descriptor, shape,
variant, no false recording and one terminal count per attempt. The four
`tests/compute_lane_trace.rs` cases cover exact/disabled selection, bank
sources versus local and unsuccessful exits, cuts versus other threads,
and contention/overflow/incomplete descriptors. Bank and recording events
in these unit tests are injected, not Vulkan results. Existing shape and
SPIR-V validation passed. No test here proves live driver attribution.

Release host SHA-256
`296334ccc86ce7e232ba3e2df6a50c96c9b3c3aec76ae06997de1f5b96de06b5`
contains the switch and summary prefix. Image, manifest, patched ICD and
dylib still match the preceding verification. Read-only check 87244 exit
0: same 6163/14/1783/1510/500 records, checked kind-5 digests and all six
candidate kind-3 SPIR-V keys from the table above. `pipelines.bin` still
`23fbf12d83b2c51bf8bd8eba60082a6e407c3ef58031612962b5fef18e3823f9`.

### Proposed warm lift grant — not run

One M2 Ultra launch with this host, unchanged v2 CUSA00575 + patch,
same isolated base and expanded store, no rebuild. Harness, owned player
and bounded observer, 720 s + 60 s cleanup, FLMAC-CAPTURE observer,
atomic lock, recovery and safety rules, socket quit, check PIDs and G40.
Stop on safety event; no automatic relaunch.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lane-proof-warm \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env PSXRS_DIAG_LANE_PROOF=406fbf28,8607c0db,ae955b19,6148a7c6,c83407ff,deed60fb
```

Verify load, hashes, actual preload, player opt-in and six complete
`lane-proof` summaries. For each candidate require positive `Recorded`
counts at s0 type 8, compiled Line 8 at the predicted slot, actual key
and matching retained SPIR-V on acquisition. Separately check Plane 9,
distinct keys, local reuse, builds, refusals and errors. A different
digest pairing falsifies that prior association; a build instead of a
preload is a warm miss, not necessarily a lane failure. Report absent
hashes as unobserved. Match 031–033 and 035–039 visually and by input,
report full-interval tails and creation costs separately. Do not infer
speedup from these diagnostic counts or a different route.

## FLMAC-LANE-PROOF warm lift — 2026-12-13, `b0b20930`

**All six guest hashes positively recorded both direct s0 types.** All
12 predicted SPIR-V keys were acquired from preload, then reused locally.
Zero selected dispatch builds, refusals, errors, drops or truncated rows.
This closes the hash attribution question at the recording boundary.
It does not establish GPU completion per dispatch or a steady FPS gain.

### Run and controls

One M2 Ultra invocation of the **exact command above** (docs/14:207–223),
`build/play/20261213-004832-flmac-lane-proof-warm`, `flmac-lane-proof`,
720 s + 60 s cleanup. No rebuild, retry or relaunch. No inherited PSXRS
or VK overrides. Same scenario definition and steps as the preceding
specialization ramp. `run.json` confirms lift and the exact six-hash
selection. `nm -gU` confirmed `_lx_hook`, `_lx_runner_run` and v2 marker.
Host SHA-256 before and after and in `game/lift-run.log:1`:
`296334ccc86ce7e232ba3e2df6a50c96c9b3c3aec76ae06997de1f5b96de06b5`.
Image `6c67e49c…` and manifest `32b39fd7…` unchanged before/after;
ICD `ca22418e…` and library `4b720b6d…` match the full hashes above.
`player.out.txt:354` confirms MoltenVK 1.4.2 psxrs.

Observer 87321 exit 0, harness 87322 **exit 1**, owned player 87323
**exit 0**. Checked parent and executable, acquired the ledger lock by
atomic mkdir, released after both children exited. All three PIDs gone
and lock absent. Player gone +493.663, harness +567.549 observer seconds.
Launch load 1.87/3.95/4.17, WindowServer, screen sharing, OpenCode and
Terminal active. Harness load 8–32%, 26/25/25% at +346.4/356.6/367.1.
Observer used complete lines, vnode notifications and independent
monotonic deadlines, tracking status, control IDs/ticks, frames, metrics
and completed work separately. Only the harness issued controls. No
capture recovery, safety trip, observed freeze/reset/loss or forced exit.

### Direct observations, not inferred by timestamp

`player.out.txt:3847–3876`: six headers, each `dropped=0 rows=4`, all
24 rows intact and `Recorded`. Every row has exactly one direct descriptor
at s0, matching compiled type and shape at the indicated binding, and
one actual runner key equal to the selected variant. Each row pair below
has **one preloaded take, the listed local hits and zero builds**.
`SPIR-V` is the logged digest prefix; `store` is the separate kind-5
key prefix over that digest **and binding kinds**, recovered by unique
full-digest join, not printed by the trace. The u64 variant/runner keys
are local to this process.

| Guest | Slot | s0 → compiled | Variant = runner key | SPIR-V | Store | Recorded | Local |
|---|---:|---|---:|---|---|---:|---:|
| 406fbf28 | 11 | 9 → Plane | 15567534173171447511 | 6c64e71169 | 7c5509061dc9 | 7 | 6 |
| 406fbf28 | 11 | 8 → Line | 13516383342417079491 | 86ee0f5158 | 331dba2a15ba | 4 | 3 |
| 8607c0db | 11 | 9 → Plane | 5758851753434237795 | eed2ea1f72 | 1da75ce60681 | 7 | 6 |
| 8607c0db | 11 | 8 → Line | 92282802650257886 | eea4fd7ebb | 432adfcbef90 | 4 | 3 |
| ae955b19 | 11 | 9 → Plane | 7159018319219933368 | 969cd499c2 | 17376ba4019a | 7 | 6 |
| ae955b19 | 11 | 8 → Line | 5088510952859959630 | 8e2474fa96 | 83ca04f009b4 | 4 | 3 |
| 6148a7c6 | 11 | 9 → Plane | 3470200111284057296 | ef364b6c30 | 2a8e7c61ac5d | 494 | 493 |
| 6148a7c6 | 11 | 8 → Line | 3061682260482508433 | 887e84ffbf | 5b73ae7218eb | 352 | 351 |
| c83407ff | 10 | 9 → Plane | 9169251538339930028 | ee56e411b7 | 982c7edd289a | 7 | 6 |
| c83407ff | 10 | 8 → Line | 13888003997778516836 | c620a1427c | 8fdf2fbf81bf | 6 | 5 |
| deed60fb | 11 | 9 → Plane | 13147462837480681400 | e7ea71688b | 06661a4a6971 | 7 | 6 |
| deed60fb | 11 | 8 → Line | 14321034590587035605 | a6d8261550 | 0877783cae37 | 6 | 5 |

529 Plane (6 bank + 523 local), 376 Line (6 + 370): **905 recorded,
12 preloaded, 893 local**. All 12 SPIR-V digests match the earlier
associations. Each matched one pre-existing kind-5 record and its
kind-3 payload, binding 0 storage buffer, one sampled image, 13 bindings
for `c83407ff`, 14 otherwise. No unresolved-path warnings; only prior
`a8b68717` binary64 and `c73c37c1` lane-mask refusals (`:437,2471`).
`Lane::Ran` proves recording, not when submitted, executed or completed.
Preloaded does not rule out waiting for a worker. Aggregates do not
establish 9→8→9 order, a per-flip attribution or per-shader output.

### Matched movement and remaining stalls

Visual inspection of in-process sheets 3–5, 7–8 and guest pad reads:
right stick left/up +282.670/+286.970, forward +346.470–358.460 past
officer, booth and light, 034 Circle prompt, Circle + forward
+361.365–364.358, purple burst 035, shed 036, left gap 037, past shed
038 and cooler 039. Left correction +365.941–367.111, W +368.120–372.132.
041 sprint, **042 white** (prior bright transition), 043 aerial, then
Salmon Lake and police objective. The next frames recover; no claim of
pixel equivalence. Reject 078–080 as paired: park and sculpture this time
versus brick ledge and rooftop before. 083–088 against a wall/bench,
not a forward-walking sample.

Whole intervals, `play_frames` shift +1.850796 s, nearest ranks, first
reply to last request, intermediate captures included. Prior is only
`20261213-002051-flmac-specialization-ramp` on this isolated line.

| Cut | n / total ms | FPS | p50 / p95 / p99 / max ms | >100 ms | creates / translations |
|---|---|---:|---|---:|---|
| Prior booth | 90 / 6484.694 | 13.879 | 72.26 / 76.55 / 85.06 / 85.06 | 0 | 0 / 0 |
| 031–033 +347.853–354.351 | 93 / 6432.032 | 14.459 | 70.11 / 75.66 / 84.78 / 84.78 | 0 | 0 / 0 |
| Prior burst | 79 / 7677.702 | 10.290 | 89.63 / 132.06 / 343.75 / 343.75 | 12 | 0 / 0 |
| 035–039 +362.865–370.796 | 82 / 7836.691 | 10.464 | 87.98 / 123.41 / 347.39 / 347.39 | 9 | 0 / 0 |

Edges excluded 68.08/72.15 and 84.09/100.53 ms; minima 56.16 and
78.52 ms. No 60 Hz intervals. Different load, cache state and diagnostic
overhead; these differences aren't an A/B speedup. 041–048 lost the
four >250 ms intervals (max 1478.089 → 242.123 ms). No creates between
+40 and +423 s. The earlier six builds totalling 3241.9 ms did not recur.
The burst hitch did: flip 8350 at +364.996 took 347.385 ms without a
create or capture overlap, programs 95.22, reads 64.61, batch waits
58.48 ms. Another non-build stall 8768 at +402.704 took 417.384 ms
before 054, programs 210.01 and reads 125.21 ms. Timers can overlap.

`player.out.txt:368–391,3843–3846,3879`: accepted 83,634,312 bytes in
157 ms from prior `23fbf12d…` file; 6177 modules, 1510 graphics and
500 wave-bank keys queued/read in 1440 ms. Graphics 1595 worker / 0
draw builds, wave-bank 500 built at boot, 367 given, 16 dispatch builds
totalling 1298.9 ms **outside the six** (prior 62 / 10099.3 ms overall).
CSV matches 2111 creates including eight first-row; 251 translations /
140 ms. Final kind 1–5 counts 6414/14/1859/1595/515. Observer validated
1510 + 85 graphics keys, 500 baseline bank keys and 16 distinct logged
dispatch completions. Post-run length and payload checks plus kind 3–5
digest verification: 15 new lane-layout bank files match 15 completions
by mtime within +0.94–1.83 ms, +17.404 s / 1.2 ms unmatched. Final
86,253,859-byte payload length and SHA-256 verified, file SHA-256
`417b318034c86300a64b863200fcca92d43a25d1e2a64a89e2f21165675ba194`.

400/23/2 intervals >100/250/1000 ms versus prior 413/53/5. Of 23 over
250 ms, 13 had creates. Both >1 s stalls occurred on the divergent route:
9417 +451.832–452.843 (1010.548 ms, 14 creates, 23 translations,
874.637 ms graphics pipeline phase) and 9599 +472.026–473.477
(1451.351 ms, 19 creates, 29 translations, 1237.590 ms graphics pipeline
phase). Both began before overlapping captures 073/081, neither had a
dispatch build. The preceding 9598 alone spent 508.812 of 599.406 ms
in pipelines. Zero draw-thread builds does not imply zero pipeline waits.
Flip 9669 instead had three dispatch builds / 338.1 of 423.14 ms.
Earlier 689/858/706 ms loading stalls near +17/116/130 also occurred
in the prior ramp, without creates in those intervals.

### Exit and evidence limits

493.5 s player, 136/136 steps, 94 inputs, 9852 CSV flips, 485 metrics
rows, 1821 logged statuses (last 9844 frames and accepted presents).
88/88 1920×1080 PNGs and complete nine-event capture traces. Median/max
ms enqueue→dequeue 0.62/1.90, host 33.08/728.81, PNG 391.67/483.72,
overall 430.33/1133.64 (081 longest). Quit 2005 enqueue/dequeue/reply/
written 492.525225/492.526273/492.526284/492.526291; `:3838` reply
interleaves with `DONE`. Lift backend 0, 65,606,003 calls, clean
`game/lift-run.log:3`. Worker stop then detach Unix 1797141405.334,
`game/run.log:2204–2206` socket quit 492.53 → front detach 492.82 →
shell closed 492.83. **Mac G40 true** in report and independent replay.
No cleanup errors, zero skipped draws. Harness failed solely on 14
primitive-restart `VK_ERROR_FEATURE_NOT_PRESENT` warnings. Read-only
analyses 87391, 87403, 87451 and 87485 exited 0.

### Next steady-state proposal — eliminate redundant graphics key copies

Target `platform/render/pipeline_bank.rs:67–83` and `single_flight.rs:89–98`
with focused CPU tests, outside read-watch and retirement. **14,034,579**
ahead asks vs 1595 graphics builds including preload. `Recorder::queue`
asks per draw. `PipelineBank::ask` clones the vector-bearing `PipelineKey`
before `Flight::queue` even on an already-adopted hit; `contains_key`
then `adopt` probes it again. The command thread and recorder are separate:
the CSV pipeline phase (3.83/5.09 ms per flip in booth/burst) includes
recorder-side key construction and `take`, not a measurement of that clone.
Mixed buckets ending +352.46/+372.51 have 3120/3848 draws per flip,
GPU busy 31.63/38.23 ms, idle 37.55/58.12 ms, idle before full batches
25.99/42.71 ms, mean states 7.8/7.3 of 15. Idle attribution is not causation.

Propose a borrowed queue probe for graphics ahead asks under the existing
single lock: return immediately for an adopted hit, preserve first-asker
adoption for equal store keys (`W3c.md`), clone only for insertion or
adoption. Keep worker ownership, feedback recomputation at record time,
ordering, LRU, failure retry and wave-bank behavior. Prove clone counts
and exact queued/building/ready semantics, race and eviction cases before
any separately granted timing comparison. Measure command-thread ask
time and matched tails; reject if savings are negligible. This removes
specific repeated CPU work, not the entire frame deficit or cold hitches.
