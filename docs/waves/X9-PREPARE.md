# W-X9 / P04 — scratch reuse and structural descriptor reads

## Brief before code

Base `86eab42`, branch `wave-x9-prepare`, worktree `D:\Projects\psxrs-x9-prepare`.
Same implementation agent; exclusive heavy CPU slot only. No GPU/window/title execution,
game rebuild/relink, subagents, main/push/ledger edits or quiet-machine wait.

1. Retain capped shader byte-comparison scratch while preserving exact read/compare/invalidation.
2. Retain write-watch report capacity under the existing tracker mutex, <=1 MiB; oversized
   reports remain complete using temporary storage. Keep query/reset/record atomic and all
   mapping/protection/epoch checks and unknown behavior.
3. Cache structural WordPath/descriptor shapes with module/resource identity, never guest bytes
   or resolved pointers. Resolve parent hops freshly; coalesce only adjacent/overlapping resolved
   terminal words in one draw. Failed combined reads fall back to original exact reads/errors.
4. Wire production PS4 resolution and the shared PS5 resolver where applicable. Reuse stable
   per-use decode storage; no across-draw or whole-submit byte snapshot.
5. CPU proof: warm scratch capacity, changed first/last bytes, oversized cases, 64 adjacent
   descriptors -> one terminal read, disjoint/protected holes, fresh nested pointers, overflow,
   map/protect and failed combined reads. Differential generated cases and integrated mutation
   proof where practical. Then fmt/clippy, workspace milestone and 44 Python tests, opts cleared.

Expected files: renderer `sources.rs`, `stages.rs`, `bindings.rs`, `pool.rs`, focused new
scratch/read-plan pieces and tests; minimal module/binding/PS5 resolver wiring if required;
lift protocol `write_watch.rs` and focused tests; relevant retention constants. No sampler/view,
submission/clear/present, HLE ABI or shader semantic changes. Plan references: docs/09 P04, §6.2.

Target: one coherent CPU-gated slice within about 45 minutes. Mechanical reduction is required;
title gains remain unproven. If real structural boundaries prevent safe integration, deliver
independently valid scratch work and identify the exact blocker instead of inventing snapshots.

## Built

- `Sources` retains up to **1 MiB per source keeper** for the byte-exact `now` comparison.
  Larger reads use temporary storage without replacing warmed small scratch. Failed/changed
  reads still reload through the original loader; immutable cached source bytes stay separate.
- Tracker `Pages` owns its reusable `Vec<u64>` report under the existing mutex. Capacity is
  bounded by **1 MiB of bytes**, not one million entries. Query/reset and recording still occur
  in one lock scope, with the original before/after layout, epoch and unknown/off checks.
  Large reports are fully queried/recorded from temporary storage. Host-base overflow returns
  unknown rather than constructing a wrapped address.
- Compiled PS4 modules own structural plans for image-shape specialization, stream descriptors
  and resource bindings. PS5 cached modules wrap the same unchanged compiled shader plus a
  structural binding plan. Plan identity is the existing full module key/owned resource shape;
  no separate hash-only identity or shader semantic/cache-key change was introduced.
- Each preparation call resolves every pointer hop freshly, in dependency order, using an
  eight-byte pointer buffer. Only resolved terminal ranges are sorted/coalesced. A union must
  overlap or touch the prior end and stay <=**64 KiB**; it cannot cross a hole or add speculative
  bytes. Inline words are freshly copied from this stage's user data. Fixed-width results decode
  from stable scratch, preserving original field order.
- Failed union reads rerun original exact WordPath reads, including fresh pointer traversal.
  Field errors are retained until that binding consumes them, so a later descriptor failure
  cannot supersede an earlier binding/data/format error. There is no fallback to previous bytes.
- PS4 `bound`, stream resolution and specialization and PS5 `resources::bound` use the new
  production path. PS4 pool/module scratch and PS5 renderer-module scratch are reused, cleared
  after every callback (including errors), and discarded above the 1 MiB retained cap. Addresses,
  result bytes and errors are not exposed/reused across calls, draws, CE/DMA or layout changes.
  This is per-preparation-call storage, not a whole-submit snapshot. No extra write-watch exists.

Exact changed files; `R=crates/gpu/src/services/renderer/`,
`W=crates/build/src/cli/lift_run/lift_protocol/`:

| Concern | Files |
|---|---|
| Constants | `crates/gpu/src/constants.rs`, new `constants/prepare.rs`; `crates/build/src/constants/guest.rs` |
| Source scratch | `R/sources.rs`, `R/tests/sources.rs`, new `R/tests/source_scratch.rs` |
| Watch scratch | `W/write_watch.rs`, `W/tests/write_watch.rs`, new `W/tests/watch_scratch.rs` |
| Plan/resolution | new `R/read_plan.rs`, `R/read_resolve.rs`, `R/word_path.rs` |
| PS4 wiring | `R/mod.rs`, `R/modules.rs`, `R/stages.rs`, `R/pool.rs`, `R/bindings.rs`, `R/bound.rs` |
| PS5 wiring | `R/gfx10/modules.rs`, `R/gfx10/stage.rs`, `R/gfx10/resources.rs` |
| Plan/integration tests | new `R/tests/read_plan.rs`, `R/tests/read_edges.rs`, `R/tests/prepare_bindings.rs`, `R/gfx10/tests/prepare.rs`; `R/gfx10/tests/modules.rs` wiring |
| Report | `docs/waves/X9-PREPARE.md` |

The narrow PS5 wrapper and PS4 module wiring are necessary to retain structure with immutable
module identity; no shader model change was needed. The original WordPath implementation was
split by concern to keep source/test line limits. Invalid read lengths/address wrap are checked.

## Tests

Before command groups, inherited `PSXRS_*` and `VK_*` variables were removed from the process
environment. All commands ran foreground in this worktree under the CPU grant.

| Exact command | Final result |
|---|---|
| `cargo test -p gpu --lib prepare_ -- --test-threads=1` | **9 passed**, 0 failed, 0.07 s |
| `cargo test -p cli --bin psxrs-build write_watch::tests -- --test-threads=1` | **8 passed** (2 new, 6 existing), 0 failed, 0.90 s |
| `cargo test -p cli --test style` | **2 passed**; also in final workspace gate |
| `cargo fmt --all` then `cargo fmt --all --check` | exit0 |
| `cargo clippy --all-targets -- -D warnings` | final exit0; includes all test-target checking |
| `cargo test --workspace --quiet` | **2,480 reported passed, 0 failed, 10 ignored**, exit0, 95.983 s |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p 'test_*.py'` | **44 passed**, exit0, 24.177 s |
| `git diff --check` | exit0 |

**11 new CPU cases** executed. Default workspace totals also include repeated source tests and
opt-in early returns, not executed GPU coverage. No GPU/window/title opt-in was enabled.
Initial Clippy caught unused test imports and constant-size `chunks_exact_mut`; corrected these
in source/test wiring without suppressions. No full pre-change run is claimed for APIs that did
not exist at the base.

Coverage and mechanical evidence:

- 1,000 warmed source comparisons retain identical scratch pointer/capacity and the same cached
  value; first and last byte mutations each invalidate it. >1 MiB source reads stay byte-exact
  and do not replace small scratch. Existing unreadable-source tests continue to pass.
- 1,000 **actual Windows write-watch queries** on a test reservation retain report pointer/
  capacity; first/last page writes and layout changes remain visible. A synthetic oversized
  report records all **131,073 page entries**, including the last, while preserving warm small
  storage. Query failure leaves epoch unchanged; existing unknown/layout/floor tests pass.
  This proves reusable scratch allocation paths; it is not a claim that page-history insertion
  or the kernel never allocates.
- **64 adjacent descriptors -> one 1,024-byte GuestAccess read**, through real PS4 `bound` and
  PS5 `resources::bound`, with changed roots/data on later calls. The PS4 fixture compares all
  returned sampler fields with the old 64 exact reads/decodes. Resource shapes are generated
  test fixtures, not claimed retail shader measurements.
- Exact overlapping unions, protected gaps, separate disjoint reads, 64-KiB span splitting,
  failed union -> 64 original reads, exact protected-field error, protection removal/remap data,
  changed two-level pointer parents, user-data bounds and length/address overflow are checked.
- 50 generated mixed inline/direct/nested shapes (32 fields each) equal an independent original
  traversal oracle. Scratch is empty between calls; warmed decode/address/byte storage retains
  its pointers. Windows MAP/UNMAP/PROTECT invalidation uses the existing layout counter tests;
  descriptor protection/remap cases model the GuestAccess boundary, not new OS mapping probes.

**Executed integrated mutation proof:** temporarily capped union spans at 16 bytes in
`read_resolve.rs`, ran
`cargo test -p gpu --lib prepare_integrated_ps4_bindings_reduce_64_reads_to_one_and_follow_new_root -- --nocapture --test-threads=1`.
Exit **101**, one failure at `prepare_bindings.rs:91`, “integrated terminal reduction”:
actual **64 reads of 16 bytes**, expected **one read at 4096 of 1024 bytes**. Restored the cap
immediately; final focused/workspace gates above passed. No mutant or weakened assertion remains.

## Verified

Mechanical comparison/report scratch reuse and integrated descriptor-read reduction above.
Pointer values and bytes are refreshed at each use, checks/fallbacks remain active, and structural
plans are retained with the compiled module rather than guest addresses. No game bytes were read
from owner dumps. Final process check at 06:06:13 found no owned compiler/cargo/worktree/Python
process; no process needed termination. No quiet-machine wait or detached work was used.

## Unproven

Real-title read shapes, release preparation time, device pixels and FPS remain unproven. 64 KiB
is a conservative initial union bound, not a measured optimal span. Nested pointer reads are
still exact and may repeat; plans do not deduplicate or cache pointer values across calls.
Resource-data read sizes, protection/alias checks, shader validation and per-use watch remain.
No pacing diagnosis, sleep/timing hack or assumption that all remaining frame time is computation.

Proposed later sole-bus04 GPU checks after lead review, sequential **180 s each**, not executed:

```powershell
# Clear inherited options; verify bus04 ownership and installed validation layer first.
$env:PSXRS_VULKAN='1'
$env:VK_LAYER_PATH='D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'
$env:PSXRS_BATCH_PIXELS_IN='D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin'
cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
[Environment]::SetEnvironmentVariable('PSXRS_BATCH_PIXELS_IN',$null,'Process')
cargo test -p gpu --test gfx10_textured -- --nocapture --test-threads=1
```

Reverify baseline hash `5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c`;
OUT unset. Preserve known 04441 debt, stop on any new VUID/assertion/reset/device loss. Bounded
title checks/counter comparison against accepted P03 need their own grant. Neptunia baseline is
the tutorial checkpoint, not free combat; no P04 FPS gain or <=3% prep regression acceptance yet.

## Slips

None identified. One-file apply_patch/cargo fmt only; scoped production/test changes. CPU-only
grant respected, no game rebuild, push/main/ledger or P05/P06 implementation.

## Questions

None blocking CPU review. The coherent scratch + production structural-plan slice is delivered;
lead review and separately granted device/title evidence are the next acceptance steps.

Final 06:12:21 check: no owned build/test process, total CPU boundary sample 4% (not an in-test
timing/load measurement). The slice took about 48 minutes against the 45-minute aim, including
fresh compilation and the full gates. CPU slot released with this committed handoff.

## Granted device/title acceptance — scope before execution

Lead reviewed `7fc692e`; exclusive CPU/sole GPU1 PCI04 grant, five workloads maximum: validated
300-scene baseline comparison and gfx10_textured (180 s each), then own release-host build only;
Tetris checking and skipping (240 s each, 480 s enclosing bounds), then Neptunia (360 s, 600 s).
Checking must show zero disagreements before proceeding. No retry after assertion/new VUID/reset/
device loss. No package/source change or relink. Clear inherited PSXRS/VK options per group.
Use the unchanged isolated silent/no-focus harness; preserve reports if post-player reporting
times out. Initial 06:17:10 preflight: bus04 0 MiB/0%, no project/compiler/Python process;
approved baseline and game-image hashes verified, Khronos manifest API1.4.363 and DLL present.
Tetris primary rule: complete rows with midpoint game clocks 40–80 s, plus the whole captured
active interval; exclude countdown/menu/game-over by captures. Neptunia: same tutorial checkpoint,
row stamps [260,350) if captured throughout, otherwise disclose a changed stable interval.

### Built

Candidate stayed `7fc692e`; only this report changed. Both device gates passed, then
`cargo build --release -p cli --bin psxrs-build` passed in **33.993 s** at 06:19:28. Host SHA-256:
`4afd0cb90f00426afa186ed6e4952bae199f793cb9e82be057e7818bf972ee32`. No game build/relink.

### Tests

Ran the two exact validation commands proposed above, with PSXRS_VULKAN=1 and the verified
Khronos layer. IN was the approved baseline for scenes only; cleared before gfx10_textured;
OUT unset. Each command had a 180-second bound and printed bus04. Baseline hash verified before
and after: `5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c`.

| Launch | Workload | Result | cargo -> cargo -> test PIDs |
|---|---|---|---|
| 06:18:21 | `device_batch_scenes` | **1 passed**, 17.47 s + 5.66 s compile; 300x40 scenes byte-equal to baseline and alone execution | 31164 -> 12692 -> 31356 |
| 06:19:03 | `gfx10_textured` | **3 passed**, 0.94 s + 1.31 s compile; exact textured pixels and named refusals | 31740 -> 26184 -> 13704 |

Only known `VUID-VkImageViewCreateInfo-image-04441`: **two** scene messages and **four** textured
messages, on transfer-only presenter images. No new VUID/assertion/device loss/reset. Not globally
validation-clean. Availability/owner absence and prior process exit were checked before every run.

Cleared inherited PSXRS/VK options for each title, PYTHONDONTWRITEBYTECODE=1. Exact commands:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-prepare\target\release\psxrs-build.exe --seconds 240 --label p04-tetris-check --env PSXRS_WATCH_CHECK=1 --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-prepare\target\release\psxrs-build.exe --seconds 240 --label p04-tetris-skip --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py neptunia-battle --source D:\Projects\psxrs\target\accepted-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-x9-prepare\target\release\psxrs-build.exe --seconds 360 --label p04-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Raw runs under this worktree's `build/play/`; foreground clocks under `target/p04-*-telemetry.jsonl`.
The unchanged silent/no-focus harness performed its existing preflight and bus checks. A temporary
foreground wrapper passed argv unchanged and joined its read-only clock sampler on exit.

| Run folder | Harness / player PID | Route / result | Whole command |
|---|---|---|---|
| `20261203-062044-p04-tetris-check` | 31308 / 36072 | 141.1 s / 240.6 s, exit0 | 366.234 s (<480) |
| `20261203-062742-p04-tetris-skip` | 16768 / 25940 | 126.7 s / 240.8 s, exit0 | 360.422 s (<480) |
| `20261203-063412-p04-neptunia` | 14760 / 27420 | 210.8 s / 360.7 s, exit0, **one logged failure below** | 405.063 s (<600) |

All closed normally with test_run_used0 and unchanged images. No report timeout/replay. Check run
was scanned before skip: last cumulative report **70,881 uses, 63,339 unchanged-byte checks,
1,349 genuinely different changed comparisons, zero unknowns, zero disagreements**. Genuine
changes occurred earlier in the run; the active window's cumulative different count stayed 1,349.
All check rows show zero disagreements. Skip's last report: 142,719 uses, **131,028 skipped**,
875 genuinely changed comparisons, zero unknowns. Checking overhead is not a P04 performance baseline.

### Verified

**Tetris:** inspected check sheet-7 and captures 066 (146.5 s, game00:00:01), 075 (192.3 s,
00:00:41), 084 (238.2 s, 00:01:20); skip sheets6/7 and 059 (132.0 s, 00:00:03), 067 (172.7 s,
00:00:43), through 080 (238.6 s). Active falling pieces, no selected menu/game-over. Checking
game time progresses differently: use captured clocks, not a constant wall offset. Available
primary midpoint rows are check200–230 (roughly game43–69), skip180–210 (roughly game45–75),
versus accepted P03 corrected200–230 (roughly game44–74). Different pieces/boards remain; no
identical-scene claim. Whole spans use all complete rows inside the captured active bounds.

| Tetris metric | Accepted P03 corrected | P04 skipping | P04 checking |
|---|---:|---:|---:|
| Primary flips / elapsed / FPS | 2,213 / 40.036 s / **55.275** | 2,223 / 40.038 s / **55.522** | 1,037 / 40.104 s / **25.858** |
| Primary draws/frame | 32.0899 | 32.0670 | 32.0810 |
| Primary row medians, ms | 17.9–18.0 | 17.8–18.0 | 37.9–39.1 |
| Primary p95 / worst, ms | 19.2–19.3 / 24.1 | 18.7–19.1 / 23.6 | 40.6–42.2 / 50.5 |
| Building ms/frame; ms/draw | 5.986; 0.186552 | **6.031; 0.188090** | 24.393; 0.760370 |
| Device ms/frame; ms/draw | 7.796; 0.242949 | 7.958; 0.248159 | 9.321; 0.290549 |
| Whole flips / time / FPS | 3,884 / 70.065 s / 55.434 | **4,998 / 90.084 s / 55.482** | 2,072 / 80.179 s / 25.842 |
| Whole median / p95 / worst ranges, ms | 17.7–18.0 / 19.0–19.3 / 25.0 | 17.8–18.2 / 18.7–19.1 / 24.6 | 37.7–39.1 / 39.6–42.7 / 50.5 |

Skip primary building/draw is +0.82%, device/draw +2.14%, FPS +0.45% versus P03; no >3% preparation
regression established. Raw skip totals: 71,285 draws, buffers/build/device **33,922/13,408/17,690 ms**;
check **33,268 draws, 36,931/25,296/9,666 ms**. Check texture reads total 18,284 ms (**17.632 ms/frame**);
skip 2,223 texture reads total 5 ms. PS5's existing measured-descriptor/watch-look counters are
not active (`measured/mod.rs` explicitly excludes PS5 submits): their printed zero is **unmeasured**,
not evidence of zero descriptor reads. PS5 reduction is CPU-fixture evidence, not quantified title evidence.

**Neptunia:** captures 061 (247.6 s), 081 (349.1 s) show **Basic Controls 1 / Normal Attack /
page1/5**, not free combat. Compare the same nine row stamps [260,350), after tutorial is captured.
P04 **1,381 flips / 90.272 s = 15.2982 fps**, P03 **1,350 / 90.238 s = 14.9604**; both **293
draws/frame**. Current medians **66.1–66.5 ms**, p95 **68.2–70.5**, worst **76.7**; P03
**66.6–66.8 / 68.7–70.5 / 83.7 ms**. Approximately 66.7-ms cadence remains an observation,
not a CPU-bound/pacing diagnosis. No timing/sleep change or isolated +2.26% FPS-gain claim.

| PS4 actual title metric | P03 corrected | P04 |
|---|---:|---:|
| Descriptor read calls, total | 6,003,450 | **1,342,332** |
| Descriptor calls/frame; calls/draw | 4,447; 15.1775 | **972; 3.3174** |
| Descriptor bytes, logged total / frame / draw | 108.9 MB / ~80,667 B / ~275.31 B | **107.5 MB / ~77,842 B / ~265.67 B** |
| Descriptor read time, total / frame | 5,914.1 ms / 4.381 ms | **1,255.1 ms / 0.909 ms** |
| Reads phase, ms/frame | 17.559 | **13.026** |
| Programs phase, ms/frame | 2.983 | **2.411** |
| Watch looks/frame; time ms/frame | 2,228; 4.531 | **2,228; 4.076** |
| Submit / device setup / batches, ms/frame | 39.724 / 1.516 / 10.052 | **33.797 / 1.585 / 9.878** |

Descriptor calls/frame fell **78.14%**, so reduction is **real-title, not synthetic-only**. MB in
logs is decimal and rounded to 0.1 MB per row; byte normalizations are approximate, not exact
unlogged byte counts. Unchanged 2,228 watch calls/frame confirms no watch bypass. Reads phase fell
25.81%; device setup rose ~0.070 ms/frame and is reported rather than hidden. Nested timings
are not additive. Title scratch-allocation counts are not exposed: warm allocation evidence
remains the CPU tests. Selected title rows report zero new GPU draw buffers/targets, a narrower metric.

Read-only summaries: `py scripts/play.py summary <run> 200 239.999` (check), `180 219.999` (skip),
`260 349.999` (Neptunia); whole check `160 239.999`, skip `150 239.999`. P03 references are preserved
under `D:\Projects\psxrs\target\accepted-p03\build\play\20261203-044858-p03-corrected` and
`20261203-050459-p03-corrected-neptunia`. Raw graphics lines: check **1035/1082/1129/1176**;
skip **911/958/1005/1052**; Neptunia **44058/44344/44630/44924/45360/45646/45932/46218/46648**.
Detailed read/timer lines follow each graphics row. Row distributions are not pooled percentiles.

Observed active CPU: check7–8%, skip10–12%, Neptunia14–16%. GPU1 samples: check870–1012 MHz,
405 MHz memory/P8; skip1477–1560 MHz, 810 MHz/P5; Neptunia1252–1522 MHz, 810 MHz/P5. Each title's
memory was 760/760/1,064 MiB. P03 corrected Tetris recorded CPU7–8%, graphics1492–1612 MHz,
810 MHz/P5; comparable Neptunia baseline GPU clocks were not recorded. These disclose load/state
differences, not a hardware explanation. No clock/power/priority changes or added quiet wait.

### Unproven / end-of-run failure

Both Tetris full logs have zero faults. Neptunia has **one** failure despite result.json exit0:
`player.out.txt:46954`: `sceVideoOutSubmitFlip ... gpu present: Vulkan surface capability query
failed with VkResult -1000000000` (`VK_ERROR_SURFACE_LOST_KHR`). It follows the completed 350-s
block, beyond the selected rows. `game/run.log:1417–1419` records quit360.02 s and window closure
360.05 s; the failure itself is untimestamped, so occurrence after quit is **unproven**. Same
surface-loss class was previously reported by BATCH/P03; no incidental fix or retry was attempted.
Do not call this run fault-free. No device-loss/reset or System Display/nvlddmkm event was found.

Mechanical P04 acceptance is supported by exact device pixels, checked watch behavior and real
PS4 call/preparation reductions; Tetris normal-mode preparation stayed within the regression bound.
Lead must disposition the explicit surface-loss finding. No sustained 60-fps/free-combat claim,
or attribution of all residual frame time to computation. No new experiment is proposed here.

### Slips

No source/package edit, relink, retry, detached workload, main/push/ledger change or extra GPU run.
Exactly five authorized workloads; all title commands including reports totaled **1,131.719 s**
(18.86 min), and all individual bounds held. Hashes of host, baseline pixels, both images and
manifests matched their accepted hashes: Tetris
`ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd`, Neptunia
`2ba511e77c1783beeb5e9f5428cc3dfc61c484f4b32efe19385d22a8aca6295e`.
At **06:41:34** all owned processes were gone and bus04 was **0 MiB/0%**; no kill needed. Slots
released; only read-only analysis/reporting followed. Final 06:53:10 process check was also empty.

### Questions

No implementation question. Lead disposition of the named surface-loss finding remains needed;
P05/P06 await acceptance and a new accepted-base brief. No extra experiment is requested here.

# S7c / S7d — Neptunia submit reads and per-draw CPU (lane 1, docs/11 S7c/S7d)

Base: `wave-x9-present` at `2e1693b` (main `945f8a5` merged). Source of the numbers:
lane 3's S1 (`HARNESS-LANE.md` "S1", runs N1/N2). Neptunia free combat is about 67 ms a frame
on thread 1. Submit takes 35.4 ms of it over 296 draws:

| Part | ms/frame |
|---|---:|
| Reads phase (S7c) | 16.5 |
| Batch recording (S7d) | 5.5 |
| Programs 2.6, draws 1.7, buffers 1.0, release-parts 0.9, pipelines 0.4, textures 0.2 (S7d) | 6.8 |
| GPU waits (S7b, not this lane's diagnosis) | 5.1 |

## What is known, and what isn't

- **P04's tutorial run (`X9-PREPARE.md` table above), reads phase 13.0 ms:** descriptors
  0.9 ms (972 calls), watch looks 4.1 ms (2,228 a frame, about 1.8 µs each), buffers about
  2 ms.
- **S1 combat:** reads are 16.5 ms. Watch looks 4.4 ms, buffers 1,436 reads 2.2 ms, texture
  bytes 6.7 MB 1.3 ms.
- **Unattributed:** about 8 ms of the 16.5, plus the internal split of S7d's 12.3. The
  progress lines that would split them (per-kind reads and times, same-draw repeats, repeats
  between points, and every span: looks, kept streams, index ranges, stream words, texture
  set-ups, pool takes, device set-ups) were on in N1, but its raw logs were deleted.
- **Why the looks are not cut by skipping across draws:** a look is one destructive
  write-watch report under the tracker mutex (`lift_protocol/write_watch.rs`, lane 2's file).
  docs/09 §6.2 rejects whole-submit or cross-draw "unchanged" shortcuts. Any cut must keep a
  look at each use, or prove the same answer by a rule docs/09 accepts.

## Plan

1. **Profile (one grant, CPU-side analysis after).** One Neptunia run from main's harness in
   this worktree:
   - Scenario: `neptunia-observe`, `PSXRS_LIFT_PROGRESS=1`, no sampler, about 420 s.
   - Host: this branch's release build. Package: `09ce5872…`, copied into this worktree.
   - Read the progress rows over the free-combat window (verified on captures). Write a table
     of reads time by kind and span, the reads-phase remainder (preparation CPU), and S7d's
     per-draw split. Rank by ms a frame.
2. **S7c cut**, chosen from step 1's ranking and written here before code. Candidates, each
   with what keeps it correct:
   - (a) fewer looks per draw: one look per distinct range per draw, using the same-draw
     repeat counts;
   - (b) a cheaper look on the gpu side (scratch, no allocation per look);
   - (c) coalescing adjacent buffer or stream reads within one draw, as P04 did for
     descriptors;
   - (d) moving preparation work that does not depend on guest bytes out of the per-draw path.
   Every exact check, the watch per use, and the target/HTILE alias rules stay. Nothing is
   kept across draws without the watch's answer at that draw.
3. **S7d cut** from the same rows: repeated per-draw work. Candidates are the pipeline key and
   state hashing, descriptor writes, the pipeline lookup, barrier bookkeeping, and pool takes.
   Cache by full key only, as P03 did.
4. **Measure each cut on the CPU first.** Use the existing synthetic scene fixtures
   (`device_batch_scenes`, 300 × 40, byte-equal) for correctness, and component counts (calls,
   reads, µs a draw) in a CPU test where the code allows. Then one matched Neptunia A/B (same
   scenario, same window rule; docs/09 §7.2 ≤3% rule) per item, after the Tetris A/B in the
   queue.

Files expected: `gpu/src/services/renderer/{bindings,bound,stages,read_plan,read_resolve,sources,
texture_reads,texture_watch}.rs`, `renderer/mod.rs`, `platform/render/*` for S7d; lane 2's
`write_watch.rs` only through the lead, if the ranking points there.

## Profile grant request (step 1)

```powershell
# from D:\Projects\psxrs-x9-present, PYTHONDONTWRITEBYTECODE=1, inherited PSXRS_*/VK_* cleared
py scripts/play.py neptunia-observe --source target\packages\neptunia-slots `
  --exe target\release\psxrs-build.exe --seconds 420 --label s7-reads-profile `
  --env PSXRS_LIFT_PROGRESS=1 `
  --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Bus 04, one run, about 8 minutes wall with a 600-s bound. It proves the reads and per-draw
split in free combat. Without the sampler the progress cost is about 4% (S1 N1 vs N2).

## Profile result (granted run `build/play/20261203-232342-s7-reads-profile`)

Host `2e1693b` (release `1a77eef4…`), package `09ce5872…` (unchanged), bus 04, test run, player
exit 0. The harness reports "failed" because this is an observation-only scenario with no
automatic pass. Free combat outside the tutorial is verified on capture 078: Purple Heart,
Legion Dogoo, HUD and minimap. Progress row at 279–302 s (`player.out.txt:46287-46306`):

- 150 frames in 10.0 s, median 66.8 ms, 292.6 draws a frame.
- Submit 33.5 ms a frame, reads phase 13.7 ms.
- Nested timers overlap, so the parts below are not additive.

| S7c (reads phase) | ms/frame | Count/frame |
|---|---:|---:|
| Watch looks (`NtGetWriteWatch` on the runner's handle) | **4.33** | 2,295 (1.89 µs) |
| Buffer reads | **2.19** | 1,426, of which 318 again in the same draw (0.43 ms) |
| Stream words (integer streams to words) | **1.16** | 148 (7.9 µs) |
| Index reads (3.2 MB/frame, not watched) + index ranges | **0.99 + 0.48** | 246 |
| Descriptor reads (after P04) | 0.96 | 1,003 |
| Pool takes | 0.82 | 1,746 |
| Texture set-ups 0.41, kept streams 0.33, stream reads 0.15 | 0.89 | |

| S7d (per draw) | ms/frame | Note |
|---|---:|---|
| Release-parts | **2.45** | 350 µs per batch. `give` only pushes, so this is images destroyed past the 256 MiB part pool (about 30 parts of 1920×1080) |
| Programs phase | **2.45** | 293 loads, byte-exact compare each |
| Device set-ups | **2.34** | Includes part images made again |
| Draws (recording) | 1.78 | |
| DMA | 1.11 | 585 packets |
| Buffers phase 0.69, draw packets 0.51, constant engine 0.49 | 1.69 | |

**Ranked cuts:**

- **S7c:**
  1. Looks (lane 2, through the lead). One `NtGetWriteWatch` over the union of a draw's
     watched ranges when they are close together, recorded under the same lock. Per-draw
     sharing is allowed by docs/09 §6.2. First count the span lengths.
  2. Buffers: remove same-draw repeat reads, then coalesce adjacent ranges in one draw.
  3. Stream words: keep the converted words with the kept stream bytes. It is a pure function
     of identical bytes.
  4. Watched indices with a kept min/max.
- **S7d:**
  1. Part copies shared within a batch.
  2. Program watch (docs/09 §6.2 size sweep first).
  3. Device set-ups.
  4. Draw recording.

## First cut: share a target part within a batch (S7d 1)

Each draw that samples a padded target through a smaller texture gets its own part copy: an
image plus a copy recorded before the draw. Draws in one batch that sample the same target,
at the same size and format, with no draw into that target in between, copy the same texels.

**Change.** Each target counts the draws that write it. The batch keeps
`(target address, extent, format, write count) → part image`. A later draw in the same batch
with the same key binds that image and records no copy. The image stays owned by the first
draw's objects, so it is released with the batch. A draw into the target raises the count, so
no copy is shared across a write. Batches never share. This means fewer copies, fewer images
over the pool limit, and less GPU copy work.

**Tests:**
- Synthetic (device): two draws sampling one target share one copy; a draw into the target
  between them gives a second copy.
- `device_batch_scenes` (300 × 40) stays byte-equal.
- A CPU-countable test of copies per batch.
- Then the Neptunia A/B.

Built as `c65865a`. Device tests are written: the parts tests now assert one shared copy and
a fresh copy after a write. They have not run yet. The batch-scene byte-equal run goes with
the next grant.

## Second cut: watched program identity (S7d-2)

**Where the time goes.** The programs phase is 2.45 ms a frame, 8.4 µs per draw. Each draw
calls `Sources::get` (`renderer/sources.rs`) for the vertex program, the fetch shader and the
pixel program, and each call reads every place it was made from again and compares the
bytes. Module keys are not the cost: `Shared` keeps a precomputed hash and compares pointers
first. So the cost is about three cross-process reads plus compares per draw.

**Change.** Each `Source` keeps the stamp of a write-watch look made before its bytes were
read (when it was made, or when it was last compared equal). On `get`:

1. When the source's reads span at least `PROGRAM_WATCH_BYTES`, one look covers the union of
   its read ranges since that stamp.
2. "Unchanged" (no page written, layout unchanged) returns the kept value with no read. This
   is the same rule as textures and streams (READS.md (g)).
3. Any other answer (unknown, changed, no stamp) does the full exact compare as today. When
   the compare finds the bytes equal, the source keeps the new stamp; when they differ, the
   value is made again under that look.
4. Hash-only equality is never used.
5. `PSXRS_WATCH_CHECK` compares every time and counts disagreements under a new `programs`
   kind.
6. Smaller sources keep byte reads (docs/09 §6.2).

**Threshold.** It comes from the docs/09 §6.2 sweep: 256 B to 128 KiB, five repetitions,
read+compare against look, through `ProcessMemory` on a write-watched region. The fixture is
same-process, so it approximates the runner's cross-process cost; that is recorded with the
numbers.

**Tests:** CPU tests over a fake `GuestAccess` with a scripted watch:
- unchanged skips the read;
- changed with equal bytes keeps the value and takes the new stamp;
- changed with different bytes makes the value again;
- unknown compares;
- checking mode compares and counts;
- below the threshold, no look.

**Sweep result** (same-process, median of 5 × 2,000; µs per call):

| Bytes | 256 | 512 | 1 K | 4 K | 16 K | 128 K |
|---|---|---|---|---|---|---|
| Read + compare | 0.14 | 0.76 | 0.96 | 2.24 | 4.05 | 13.17 |
| Look | 0.29 | 0.29 | 0.30 | 0.30 | 0.31 | 0.41 |

The threshold is 512 B. Built as `0f8e1cf`. Checking mode and the unknown case reuse the
texture/stream `watch_check` paths and are not tested separately: checking is read once
from the environment.

## Next Neptunia step (plan on paper, 2026-12-04; no runs)

Source: run `20261204-020808-wm-a` (host `ff3869c`, everything merged), last progress row.
192 frames in 10.04 s, median 50.6 ms (3 vblanks), p95 56.1. Per frame, thread 1:

| Part | ms | Count/frame |
|---|---:|---:|
| **Submit** | **27.6** | |
| ↳ reads phase | 12.4 | |
| ↳↳ watch looks | 5.2 | 3,069 |
| ↳↳ buffer reads | 1.70 | 1,136 |
| ↳↳ descriptor reads | 1.01 | 1,026 |
| ↳↳ pool takes | 0.98 | 2,695 |
| ↳↳ kept streams 0.40, texture set-ups 0.38, stream reads 0.42, texture reads 0.37 | 1.57 | |
| ↳ batches (6 EOP batches waited 3.47 ms; full 0.27) | 4.04 | 7 |
| ↳ programs | 2.40 | 300 |
| ↳ draws 1.74, device set-ups 1.58, DMA 1.16, buffers 0.84 | 5.32 | |
| ↳ constant engine 0.48, draw packets 0.45, packet runs 0.45, pipelines 0.35, frees 0.19 | 1.92 | |
| **Mutex lock + unlock imports on thread 1** (host time only) | 2.7 | 2,020 |
| **Not measured here:** lifted game code (S1: 10.6), transport for about 3,000 imports (S1: 10.0 at 3.2 µs), equeue wait after S7b, present (about 0.4) | about 20 | |

**`watch_many`, hit rate (estimated from the A/B; no counter yet).**
- Calls fell from 3,045 to 2,784 while about 293 batch calls a frame were added. So batched
  answers replaced about 554 of 3,045 looks, an 18% hit rate.
- Each report got dearer: look time rose 1.5 ms.
- Why it misses: a plan copies the previous same-program draw's ranges. Stream ranges follow
  each draw's own index range, so they rarely repeat; textures, programs and indices mostly do.

**Redesign worth doing: exact ranges, not predicted ones.**
- Split each draw's reads into resolve (descriptors, reach, texture keys: every range and its
  since-stamp, no look), then one `watch_many` with exactly those ranges, then read/compare
  with the answers. Every look is then batched (100% hit by construction) and stays inside
  the draw.
- The resolve steps already compute each range before its look (`bound.rs`,
  `bindings::add_streams`, `index_bytes.rs`), so this is a reordering, not new logic.
  Stream ranges need the index ends first: indices stay a single look ahead of the batch.
- Ceiling: lane 2's 73.9% shareable with 64-page groups. 3,069 looks would become about
  1,100 reports, saving up to about 3.5 ms.
- First a counter (planned, taken, missed by range, missed by stamp) on the current batch, to
  confirm the 18% and confirm that streams are the misses. CPU only.

**Next cuts, ranked (upper bounds, ms/frame):**
1. **EOP batch waits, 3.5 (lane 1 with lane 2).** Six end-of-pipe batches a frame are still
   waited for. Find which guest waits or label reads force each one (S7b's lane-2 diagnosis
   named the equeue wait). Any EOP whose label nobody reads before the next batch can be sent
   instead (the P05 path).
2. **Watch looks, ≤3.5 (lane 1):** the exact-range `watch_many` above.
3. **Mutex imports, 2.7 host + transport (lane 2, S7a):** 2,020 lock/unlock imports a frame
   still reach the host. S7a's in-image fast path either hasn't landed in this package or
   isn't taken. A relinked package is needed to tell.
4. **Pool takes, ≤0.9 (lane 1, small):** 2,695 takes a frame, each a linear scan of kept
   buffers (`pool.rs::taken`). Size-class free lists make a take O(1). CPU-provable with a
   micro test.
5. **Programs, ≤2.4 (lane 1):** S7d-2 removed program reads (2.49 → 2.37). What is left is
   per-draw stage work (module key, image-read tables, link lookups); profile before cutting.
6. Device set-ups, DMA and draw recording (4.5 together): no single item stands out; leave
   them until 1–5 have landed.

Game code (about 10.6) and the transport (about 10) are lanes 2 and 3: the transport by S5
handles and in-image answers, game code by S6/S8 if a sample shows dispatch.

## S7c-2, S7c-3, S7c-4 (CPU done; device run and Neptunia A/B pending)

| Commit | Change | Rule kept | Profile cost addressed |
|---|---|---|---|
| `65d42fe` S7c-2 | A buffer range bound twice in one draw is read once. The memo is cleared when each draw's reads begin | Sharing only within a draw (docs/09 §6.2) | 318 repeats, 0.43 ms |
| `b57186f` S7c-3 | Integer-stream words are kept with the kept stream bytes, keyed by format, stride and offset | A pure function of bytes the watch already proved unchanged; new bytes drop them | 148 conversions, 1.16 ms |
| `70cf034` S7c-4 | Index bytes go through the watch like streams (`index` watch-check kind). Least/greatest index is kept with kept bytes | Per-use look; read, compare and keep on any other answer | 246 reads (3.2 MB) 0.99 ms + ranges 0.48 ms |

Not done: coalescing adjacent buffer ranges (S7c-2 second half). No span-length data yet;
the next Neptunia progress run can count them.

**A/B hosts.**
- A: main `700b8c8`, built from an extracted tree under `target\ab-a` (`308ad123…`).
- B: `f08ec84` (S7d-1, S7d-2 and the present-mode log on `700b8c8`), `target\release`
  (`c8faf401…`). It is not rebuilt until after the A/B.
- Both use the same unrelinked `neptunia-slots` package.
- S7c-2/3/4 get their own A/B later.

Superseded by the lead: one A/B for all five cuts. B was rebuilt from `92945f1`
(`b8034b4d…`).

## Granted runs (2026-12-04, bus 04)

**Device tests** (validation layer, binaries built from `92945f1`), 0 VUID in all:

| Binary | Result |
|---|---|
| gpu lib `services::platform::render::` | 68 passed, incl. the shared-part tests and `counted_batches` |
| `device_batch_scenes` | 300 × 40 scenes byte-equal, batched against one draw at a time |
| `gfx10_htile_batches` | passed |

**Neptunia A/B.** Scenario `neptunia-observe` with `PSXRS_LIFT_PROGRESS=1`, same package. The
last three progress rows of each run are free combat (captures 080 checked in A and B):

| Run | Load | Frames | Row medians ms | Submit | Reads | Programs | Release-parts | Set-ups | Batches |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|
| A `700b8c8` | 16–19% | 448 | 66.7, 66.9, 66.7 | 34.6 | 14.2 | 2.49 | 2.70 | 2.26 | 5.96 |
| B `92945f1` | 23–31% | 506 | 62.0, 64.4, 50.8 | 28.8 | 13.2 | 2.39 | 0.00 | 1.60 | 4.29 |
| A2 | 18–19% | 455 | 65.2, 66.8, 66.8 | 33.8 | 14.8 | 2.53 | 1.77 | 2.12 | 5.36 |
| B2 | 19% | 532 | 51.4, 51.9, 50.4 | 28.0 | 12.8 | 2.34 | 0.00 | 1.58 | 4.17 |

All figures except frames and medians are ms/frame.

**Components, A → B:**
- Indices: 1.04 → 0.015 ms, 252 → 3.6 reads.
- Index ranges: 0.54 → 0.01.
- Stream words: 1.18 → 0.03.
- Buffer reads: 1,455 → 1,140, 2.18 → 1.73 ms.
- Watch looks rise: 2,343 → 3,087, 4.39 → 5.36 ms. These are the new program and index
  looks.

**Watch-check rows (B, B2).** Program and index uses have 0 disagreements and 0 unknown.
Skipping mode never read unchanged ranges back, so "different" is 0 by construction.

**Frame rate.** Free combat moved from about 66.7 ms (4 vblanks) to about 50–52 ms (3 vblanks)
in the matched-load pair, about +17% frames. The submit saves about 5.8 ms. The rest of the
frame step comes from the frame no longer missing the third vblank; the equeue wait (S7b) is
not attributed here.

**Fault in B2, at quit only.** At 307 s, after the pipe's quit and after
"presentation detached", before `DestroyWindow`, guest thread 82 took a host access
violation (`c0000005`, rip `7fff0000000001f5`, source `142000388`,
`player.out.txt:46472`). The measured rows end before it. A, A2 and B did not show it. The
close path (P07a) is the same in A and B, so this needs a ledger row, not a revert.

### B2 quit fault: diagnosis (CPU, from the log and source)

**Who reported it.** `lift host exception` is written by the **runner's** vectored handler
(`lift/runner_c/fault.rs`), inside the lifted guest's own process, on the faulting thread.

**The fault.**
- `instruction=00007FFB3023329F` is in a Windows system DLL of the runner.
- `access=0` is a read, of `target=10ff8c8`. That is a runner host address below guest
  memory (`outside-guest`), not guest memory and not anything the player process owns.

**What thread 82 was doing.**
- Guest thread 82's stack holds `ThreadPool3`: it is the title's thread-pool worker.
- Its guest `rip` is `LX_HOST_BASE + 0x1f5` (`runner_transport_c/self_id.rs`), host import 501
  in the package's `runner.c` table, which is libkernel `WKAXJ4XBPQ4`, `scePthreadCondWait`.
  The worker was parked in a condition wait served by the player over the transport.

**When.** Between "presentation detached" (`.319`) and `DestroyWindow` (`.326`), after the
pipe's quit at 307 s. That is when the player halts the run. The runner's main thread then
writes `DONE` and `stop_threads()` terminates guest threads that are still running
(`lift/runner.rs:81`, `runner_transport_c.rs:85`). The worker, woken from its import by the
halt, races that teardown.

**Why the S7 cuts can't reach it.**
1. Everything S7 changed runs in the **player** (gpu crate): part images, kept stream words
   and index ends (player-heap `Arc`s), the per-draw buffer memo, program and index watch
   lookups.
2. The player touches the runner only through `ReadProcessMemory` and `NtGetWriteWatch` on its
   process handle (`services/platform/guest_process.rs`). Both return a failure status for bad
   or unmapped ranges. They never fault the target process, and `NtGetWriteWatch` only reads
   and resets write-watch bits; it never unmaps or reprotects.
3. After "presentation stop", the close gate refuses every device entry with
   `LifecycleStop`, so no renderer work (and no S7 path) runs after detach.
4. The runner binary is the same file for A and B: same unrelinked package `09ce5872…`.
   The player's quit order is the same code in both (P07a/G40 ordering, merged before
   `700b8c8`). The race exists in A; it was hit once in four runs.

**Disposition.** A runner teardown race, lane 2's area: a guest thread returning from a host
import while `DONE`/`stop_threads` tears down. It needs a ledger row with this evidence. No
change in lane 1's files fixes it; the S7 cuts stay as they are.

## Neptunia end-of-pipe waits: diagnosis from source (2026-12-04, no runs)

**Figures** (wm-a, per frame): 6 end-of-pipe batches with 3.65 ms of GPU time; 3.47 ms of it is
waited on the CPU. Almost none overlaps.

**Where the wait is.**
- `EVENT_WRITE_END_OF_PIPE` only sends its batch and queues the label write with its completion
  (`executor/operation.rs:45-53`, `Ordered::push`).
- The waits come later, in `Ordered::through`, from one of two callers:
  1. **Buffer end** (`executor/renderer.rs::finished`): every command buffer, run whole or
     stopped, finishes the open batch and settles every pending write before
     `sceGnmSubmitCommandBuffers` returns. This is P05's kept "submit-return completion
     boundary" (docs/09 P05 row).
  2. **Overlap** (`Ordered::before`): a packet's own read or write overlapping a pending label,
     for example a `WAIT_REG_MEM` on it.

  Only end-of-shader and memory waits force a settle in the stream (`needs_draws_done`).
- Neptunia's flushes are 6 end-of-pipe and 1 full batch a frame, with no "buffer end" batch, so
  each buffer ends right after its last end-of-pipe. The buffer-end settle then waits for the
  GPU to finish the batches it just sent: that fits a wait of nearly the whole GPU time.
- **Instrumented (`4940de7`):** two spans, `buffer-end waits` and `overlap waits`, split it in
  the next progress run.

**The fix, if the buffer-end wait carries it.**
- Return from the submit with the writes still pending, as the console does. Its GPU runs
  after `sceGnmSubmitCommandBuffers` returns, and the guest learns of completion through the
  label write and the end-of-pipe event.
- A completion owner (one thread, or the next host entry) waits for each pending completion in
  order. It then writes the label (and its 64-bit clock value) and raises the end-of-pipe event
  at that moment, not at submit return.
- Unchanged:
  - packet order of the writes;
  - an overlapping executor access still waits (`before`);
  - an end-of-shader or memory wait still settles;
  - a failure suppresses the writes after it (docs/09 P05 rules);
  - flips and captures still wait (submit-return only).

**Who owns what.**
- Lane 1 (`gpu`): the executor side, the deferred queue outliving the submit, and the
  completion owner.
- Lane 2 (`os`): the event side. Today the end-of-pipe events are returned from `submit`
  (`GraphicsEvent::EndOfPipe`) and triggered when it returns; they must be deliverable later,
  from the completion owner.

**Bound.** Up to 3.5 ms a frame, plus the GPU's 3.65 ms overlapping the next frame's CPU work.

**Risks to rule out first.**
- A guest that reads a label right after submit expecting it written: the console doesn't
  promise that, but a title that relies on our current behaviour would show it.
- Memory the guest frees or reuses after submit while a batch still reads it. The batches
  hold device copies, not guest memory, so the risk is only the label write target.

**Next.** One Neptunia progress run with `4940de7` names the split. Then the design goes to the
lead as a lane 1 plus lane 2 change.

**Survey of label use (risk check, from source and logs, before any code):**

- **Neptunia (PS4).**
  - Per frame (wm-a, `measured points`): 1 command buffer, 10 fences, 9 labels,
    **0 interrupts, 0 events**, and 1 in-stream memory wait.
  - Its end-of-pipe packets raise no end-of-pipe event, so deferring them needs **no lane 2
    event change** for this title.
  - The labels are read either by a later packet (the one memory wait: today `Ordered::before`
    within a submit) or by guest CPU code, which the logs can't show.
  - Thread 104's 42,000 `scePthreadYield` calls a frame fit a CPU poll. Deferral makes a poller
    see the label later, when the GPU is done, as on the console; a single read straight after
    submit would see "not yet", which the console allows too.
  - The pending writes must outlive the submit, so that the next submit's packets still order
    against them (`before` across submits).
- **Tetris (PS5):** a `RELEASE_MEM` already finishes the draws in the stream and writes its
  label at once (`gfx10/effects.rs:26-60`). The PS4 executor's deferred queue isn't used, so the
  change doesn't touch Tetris.
- **Design narrowed by this:**
  - Defer only label-only end-of-pipe writes.
  - An end-of-pipe that raises an interrupt keeps today's submit-return completion, so no title
    needs late events. The lane 2 part is then empty unless a title shows interrupt-raising
    end-of-pipes on its critical path.

**Neptunia run prepared:** host `target\ab-nep` (main `4711c91` + `a27a82c` + `4940de7`,
`c6b27226…`). The copy is relinked with it in this worktree: image `06956de9…`, main's runner.

**Result** (run `20261204-035139-eop-split`, quiet window; exit 0, no fault, no G44 abort).
Free combat, last row: 217 frames in 10 s, median 44.1 ms, p95 48.7.

- **Buffer-end waits: 217 for 0.3 ms in all; overlap waits: 0.** Deferring end-of-pipe writes
  would save about nothing. **The design is dropped.**
- "end of pipe … waited 691 ms" in batch times is the completion's own record
  (`completion.rs::waited`), not CPU blocking.
- The CPU time spent on batches is the `batches` phase: 3.8 ms a frame (823 ms / 217). That
  covers 7 queue submits a frame and any slot-retirement wait in `send`.
- **Next step for the 3.8 ms:** split `batches` into submit and retirement wait before any
  change.

Same row, per frame, after S7a (relinked package):

| Part | ms/frame |
|---|---:|
| Submit | 27.3 |
| Reads phase | 12.7 |
| Watch looks (3,074) | 5.15 |
| Batches | 3.8 |
| Programs | 2.3 |
| Device set-ups | 1.5 |
| DMA | 1.2 |
| Pool takes | 1.0 |

### Batches split (lane 1)

`batches` now times sends only: a batch's end and its queue submit, counted once a batch.
A new `batch-waits` phase times fence waits:
- a synchronous batch's wait, inside `Commands::submit_timed`;
- a flight slot's retirement in `send` (`retire_sent`);
- a pending end-of-pipe write's wait in `deferred.rs`, uncounted.

`Commands::submit` keeps its old behaviour through `submit_timed` with no timer, so the
compute tests' copy of the module is unchanged. The device test `device_batch_label` counts
batches at send, not at retirement; it runs with the next device grant.

**Next:** the Neptunia free-combat row with the split. If waits dominate, the cut is a third
flight slot or a later retirement. If sends dominate, the cut is fewer submits (the 6
end-of-pipe batches a frame).

**Result (2026-12-04, image B on bus 04, run `20261204-051549-nep-split`).** Over 22
progress rows, 23,034 batches:
- sends 1,123 ms (49 µs a batch);
- **waits 8,624 ms (374 µs a batch)**.

In the 12 busy rows it is 43 vs 349 µs. About 7 batches a frame puts sends at about 0.3 ms
and waits at about 2.5 ms a frame. Waits are 88%: the CPU waits for the GPU to finish
batches it just sent.
- That is F1's ground: on a command thread these waits leave the guest's thread. Before F1,
  the cut would be a third flight slot.
- The run stopped at 229.7 s in a G44-style abort (`mutex unlock refused 80020001 by the
  image`, thread 1, then `DONE 1`). Recorded, not rerun.
- `device_batch_label` on bus 04: the batch counts match the test, `[(_, 1), (_, 0),
  (_, 1), (_, 0)]`. The draw counts don't (3 and 0 where the test has 2 and 1). Main's tree
  (7e251c4) fails too, in both draws and batches (`[(3, 0), (0, 0), (0, 2), (0, 0)]`), so
  the draw-count failure was already on main and needs its own row.
