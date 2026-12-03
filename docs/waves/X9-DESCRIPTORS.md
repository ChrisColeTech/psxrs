# W-X9 / P02 — completion-owned descriptor arenas

## Brief and plan before code

Base `54b56f3`; branch `wave-x9-descriptors`; worktree `D:\Projects\psxrs-x9-descriptors`.
Implements docs/09 §5.2 only. Exclusive heavy CPU grant; all GPU/device/window/title execution
prohibited, including idle devices. No game build/relink, subagents, quiet-machine wait or detached
processes. P03 sampler/view caching and P05 overlap remain separate slices.

1. Trace draw construction, recording, synchronous submission, query validation, error cleanup
   and renderer destruction. Settle the no-premature-reset/drop contract before wiring the arena.
2. Add bounded completion-owned descriptor blocks, initially 256 sets and 8,192 of each current
   descriptor type. Count actual requirements with checked arithmetic, support dedicated oversize
   blocks, retain at most two normal blocks after completion. Allocate both stage layouts together.
3. Remove descriptor-pool ownership from DrawObjects. Keep sets immutable for each recorded draw.
   Reset only after successful completion or explicit command-buffer discard; poison failure paths
   and retain resources while completion is uncertain. Preserve counted-clear behavior.
4. CPU-test block accounting, retry-once behavior, failures and lifecycle guards with an injectable
   device boundary where useful. Write opt-in device fixtures for repeated 128-draw batches,
   unique live sets, counters and ordering. Retain the existing 300-scene byte-equality route.
5. Clear inherited opt-ins; run focused CPU tests, fmt/clippy with warnings denied, workspace gate
   and 44-script gate with `PYTHONDONTWRITEBYTECODE=1`. Device early returns are not GPU evidence.
6. Review diff/status/log -10; commit only owned files with configured identity, no push/main/ledger.
   Report Built, Tests, Verified, Unproven, Slips, Questions and exact proposed GPU commands.

## Expected files and boundaries

- `crates/gpu/src/services/platform/render/{objects,sets,held,mod}.rs`.
- New `descriptor_arena.rs` and focused capacity/device/lifecycle pieces if line limits require.
- Relevant constants and focused CPU/device test files; layouts only for descriptor requirements.
- Any necessary command-completion API adjustment is first documented as a dependency; no overlap.
- This wave document. No shader/pipeline-key, PS5 watch, host ABI, runtime or ledger edits.

## Acceptance

Repeated 128-draw fixture: zero pool create/destroy after warmup; distinct live sets; at most one
normal allocation call per draw for both stages. Checked capacities, bounded retention, one fresh
retry for pool exhaustion/fragmentation only, no reset while referenced, and no cleanup assumption
that a failed fence wait means completion. Allocation/record/query failures remain named. Mutation
proof for early reset where meaningful. Performance gain remains unknown; accepted PS5 P01 active
baseline is 56.90 fps, PS4 historical tutorial baseline 14.85 fps. No 60 fps promise.

First CPU implementation/gate target about 45 minutes; report a bounded blocker instead of folding
later patches into this wave. Release the CPU grant after owned commands have exited.

## Results

CPU implementation and milestone gates completed; device execution awaits a separate grant.

### Lifecycle decision before implementation

`Commands::submit` currently discards the result of `device_wait_idle` on failure. P02 therefore
must not trust its comment that every error is quiescent. Keep Commands behavior unchanged in this
slice: successful submit is the fence-completion proof; failed submit conservatively quarantines
all renderer-owned batch resources (including commands, targets, draw memory and descriptor arena)
until process exit, with the renderer poisoned. Never reset/recycle on that path. This exceptional
retention is explicit, not a claim of leak-free recovery or a second GPU retry.

Add a small renderer-local retention/retirement guard, tested with CPU drop probes. Normal completion
checks queries, explicitly discards the command buffer, releases draws and resets arenas. Shutdown
discards an unsubmitted recording before freeing its resources. Pool leases prevent reset while
any draw still holds sets, and an arena pending-state guard also rejects reset even if a draw lease
were erroneously released early. The arena remains a movable owner for later P05 slots.

### Built

- `DrawObjects::build` counts sets and actual STORAGE_BUFFER/UNIFORM_BUFFER/SAMPLED_IMAGE/SAMPLER
  demands across the vertex and optional pixel stage using checked `Capacity` arithmetic. Both
  layouts are allocated in **one** Vulkan call per normal draw; the returned count is validated.
  `stage_set` only fills the newly allocated set. No update-after-bind or per-set free is added.
- `Held` owns `DescriptorArena`; each draw holds a pool lease instead of owning/destroying a pool.
  A normal block holds 256 sets and 8,192 of each type. An oversized demand creates a checked larger
  block; completion retains at most two normal blocks and destroys all oversized/excess blocks.
  Existing batch limits are unchanged. Pools are created lazily, not for an empty request.
- Pool exhaustion/fragmentation gets **one fresh-block retry**. Non-pool errors propagate without
  retry; failed attempts conservatively consume capacity until retirement. Pool creation failure
  leaves no owner to destroy. A partially failed reset poisons the arena against new allocations.
- Arena states distinguish ready, recording, pending and poisoned. Reset requires ready state and
  **zero outstanding draw leases**; its epoch advances on reset. Whole arena ownership can move
  with future recording slots; no overlap or second slot is implemented here.
- `ending.rs` preserves synchronous submit/query semantics, explicitly discards command recording,
  releases the completed draws and resets descriptors/draw memory. Empty finishes do no reset work
  unless an aborted draw allocated descriptors. Counted draws still run alone with their own query.
- Renderer-owned resources use a shared retention guard. A failed draw submit or failed command
  discard quarantines resources; subsequent drawing refuses. A query failure after successful
  completion still discards/releases/resets and returns the query error. Normal shutdown discards
  an unsubmitted recording before field destruction. `Commands` itself was **not changed**.
- Per-arena creation, trim-destruction, allocation-attempt and reset counters support verification.
  They are simple counters, not a new profiling/report subsystem. The device fixture prints its
  PCI placement and batch counter deltas for lead review.

Exact changed files (prefix `R = crates/gpu/src/services/platform/render/`):

| Concern | Files |
|---|---|
| Policy/errors | `crates/gpu/src/constants.rs`, new `crates/gpu/src/constants/descriptors.rs` |
| Arena | new `R/descriptor_arena.rs`, `R/descriptor_capacity.rs`, `R/descriptor_device.rs`, `R/descriptor_recycle.rs` |
| Wiring/retirement | `R/held.rs`, `R/mod.rs`, `R/objects.rs`, `R/sets.rs`; new `R/ending.rs`, `R/retirement.rs` |
| Tests | new `R/tests/descriptor_arena.rs`, `R/tests/descriptor_fake.rs`, `R/tests/descriptor_batches.rs`, `R/tests/retirement.rs`; `crates/gpu/tests/constants/mod.rs` includes the real new constants |
| Report | `docs/waves/X9-DESCRIPTORS.md` |

No layout/pipeline/shader key, sampler/view cache, P01 watch, CPU backend, host ABI, configuration,
ledger, game package or other worktree edit.

### Safety/lifetime argument

1. An allocated set is new and immutable once recorded. The arena owns its pool and the draw's
   lease adds ownership until the draw is released; trimming/reset cannot race a live lease.
2. Before the synchronous draw submit, the arena becomes pending. A successful `Commands::submit`
   includes successful fence wait/reset; only that success permits query collection and retirement.
   Returning an error, including fence-wait failure, **never** counts as completion.
3. After successful completion: query result → explicit command-buffer reset/discard → draw
   resource release → arena completion/reset. Even if a query fails, the same cleanup occurs and
   the failure is returned. Thus reset cannot leave an executable recording referring to recycled
   descriptors. Pool leases are all released before the arena calls Vulkan reset.
4. On an uncertain submit, the returned draws are retained immediately, and the shared guard
   retains commands, targets, Held (draw memory, images, pipelines and arena), and batch state.
   Their context/device Arcs stay owned. No reset, resource destructor or second submission occurs
   through this renderer. Dropping a standalone pending arena also retains its blocks defensively.
5. This **intentionally retains resources until process exit on the exceptional uncertain path**.
   It is not leak-free recovery and does not turn a failed wait into success. A later explicit
   quiescence/recovery mechanism would be a separate change. Normal completion/refusal/shutdown
   remains reclaiming. Other preexisting upload/readback error paths are not claimed audited or
   repaired by P02; this guard governs the draw batch and its descriptor-owned resources.

### Tests — executed CPU evidence

Commands ran foreground in `D:\Projects\psxrs-x9-descriptors`. Before command groups, inherited
device/title opt-ins were removed (environment only):

```powershell
foreach ($name in @([Environment]::GetEnvironmentVariables('Process').Keys)) {
    if ($name -like 'PSXRS_*' -or $name -like 'VK_*') {
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
}
```

| Exact command | Result |
|---|---|
| `cargo test -p gpu --lib descriptor_arena::tests -- --test-threads=1` | **7 passed**, actual CPU arena policy/driver-boundary execution |
| `cargo test -p gpu --lib retirement::tests -- --test-threads=1` | **5 passed**, actual retirement function and resource-drop probes |
| `cargo fmt --all` then `cargo fmt --all --check` | final exit 0 |
| `cargo clippy --all-targets -- -D warnings` | final exit 0 |
| `cargo test --workspace --quiet` | final **2,237 reported passing results**, 0 failed, exit 0; style gate included |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p 'test_*.py'` | **44 passed**, 24.115 s, exit 0 |
| `git diff --check` | exit 0 |

The first broad `descriptor_` filter reported 8 passing results: six then-existing CPU cases and
two **device tests returning early**. It is not evidence that eight device/CPU behaviors executed.
The final targeted filter excludes those device tests. The final workspace total also includes
opt-in early returns and repeated source tests compiled into integration binaries; it is not a
unique-behavior count. An earlier full gate passed 2,229 before adding per-kind exhaustion coverage;
the final full gate supersedes it. The scripts were unchanged by that final test-only addition.

**What the CPU tests prove:**

- Three 128-draw batches, two layouts per draw: **one pool created total**, zero pool destruction
  during those batches, **384 allocation calls**, 256 distinct live sets per batch; no new pool
  creation after first warmup. The fake device destroys the one pool exactly once at normal drop.
- Empty request makes no pool/allocation; one-stage requests work; mismatched layout counts,
  arithmetic overflow and unsupported descriptor kinds are rejected. Each of the four descriptor
  types can exhaust independently while set capacity still remains.
- Exact block capacity, a spill block and oversized demand are accounted; after retirement only
  two normal blocks remain and the oversized block is destroyed. Both exhaustion error kinds retry
  once on a new pool; a second exhaustion returns failure without a third attempt.
- Non-pool allocation failure keeps the earlier draw's lease intact; reset while that lease remains
  fails. Creation failure has zero creates/destroys/allocations; reset failure prohibits subsequent
  allocation. No successful allocation/result is fabricated in these cases.
- Pending reset fails even after an erroneous early lease drop. Completion with a live lease also
  fails reset; dropping it after completion permits reset.
- Retirement order is fence → query → discard → drop → reset. Failed wait causes no query,
  discard, drop or reset; other guarded renderer resources remain retained too. Failed recording
  discard retains resources. Query failure still cleans up safely and remains an error. Reset
  failure propagates and ordinary owners drop once.

The driver-boundary fake supplies inert numeric handles and injected Vulkan results; it performs
no device calls. This proves the **production arena algorithm**, not driver allocation behavior.
The retirement tests invoke the same function the real renderer uses, with drop/event probes.

**Early-reset mutation proof, executed:** using apply_patch, temporarily removed the pending/ready
state condition from `descriptor_recycle.rs::reset`, leaving the lease-count guard intact. Ran:

```powershell
cargo test -p gpu --lib descriptor_reset_before_fence_is_refused_even_after_early_lease_drop -- --nocapture --test-threads=1
```

Exit **101**, one executed test failed at **“no proof of completion”**. The mutant recycled after
leases were dropped despite pending work. Restored the state condition with apply_patch; all
targeted and final gates passed. No mutation or weakened assertion remains. New CPU tests were
not run against a wholly reverted old checkout (its arena API does not exist); no such claim.

### Verified

CPU accounting, error propagation, ownership guards and mutation sensitivity above. The final
process check at **21:56:48** found no worktree executable or matching compiler/test/Python command
remaining; no process needed killing. An earlier post-gate sample was 4% total CPU, not an in-test
performance measurement. No quiet-machine wait. Only the assigned heavy CPU grant was used.

### Unproven / proposed GPU grant

No GPU/device/window/title execution, release host build, game build or relink was performed.
The two new device fixtures were compiled and returned early with opt-ins cleared. Real Vulkan
pool reuse/validation, 300-scene byte equality and both-title performance/regression acceptance
remain owed. There is no claim that P02 raises PS5's accepted 56.90 fps to 60.

After lead CPU review, proposed **sole bus04** GPU commands, sequentially, **180 s each**, with
owned cargo/test PIDs and availability checked immediately before each launch. Verify validation
layer presence/version and printed PCI placement. No idle-GPU self-allocation or automatic retry:

```powershell
$env:PSXRS_VULKAN='1'
$env:VK_LAYER_PATH='D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'
cargo test -p gpu --lib descriptor_device_ -- --nocapture --test-threads=1
cargo test -p gpu --lib services::platform::render::batches -- --nocapture --test-threads=1
```

First command must actually execute **2 device cases**, verifying repeated 128-draw allocation
counters, unique live sets, pixels, empty refused draw retirement, counted draw reuse and shutdown
with a recorded draw. Second runs the existing batch ordering/counting/refusal/fullness/failure
fixtures. Any new validation error or device reset stops acceptance; known 04441 remains named.

Preserved 300-scene comparison route (not executed), separate 180 s grants for baseline/candidate:

```powershell
# In a lead-designated gate worktree pinned to accepted base 54b56f3:
$env:PSXRS_BATCH_PIXELS_OUT='D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin'
cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
# After successful baseline, clear OUT. In this candidate worktree:
$env:PSXRS_BATCH_PIXELS_IN='D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin'
cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
```

The lead must verify the baseline worktree/target path, pin/hash the baseline artifact, and set
only the appropriate IN or OUT variable for each command. Both retain their built-in together
versus one-draw-at-a-time comparison over 300×40 draws, and the candidate must also match all
baseline bytes. If a 180 s bound is insufficient, report the incomplete run rather than extending
or retrying without a renewed grant. Title checks follow their own grant, not this CPU slice.

### Slips

None. Only scoped renderer/constants/tests/doc files changed with one-file apply_patch and cargo
fmt. The arena was split by allocation versus recycling concern before the style gate to keep
source files within 200 lines. No source/test behavior was changed to conceal a failed gate.
No main/push/ledger, device launch or later-patch implementation.

### Questions

None blocking the bounded CPU slice. Lead review should explicitly inspect exceptional quarantine
ownership and the normal completion/discard ordering, then grant focused GPU verification. Both
normal-path performance and driver-level correctness remain unproven until that grant.

## Granted GPU/title continuation — 2026-12-02

Lead reviewed `e14b398` and accepted conservative uncertain-submit quarantine as an explicit slice
limitation. Exclusive CPU plus sole **GPU1 / PCI 00000000:04:00.0** grant: the two device filters
and candidate 300-scene comparison above, sequentially, 180 s each. Baseline is read-only:
`D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin`, accepted source `54b56f3`, SHA-256
`5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c` (verified before launch).
The lead reports its own baseline passed in 17.76 s with only two known 04441 messages.

Only if all three pass: build the release host, then foreground Tetris 240 s / 480 s enclosing
bound and Neptunia 360 s / 600 s enclosing bound against preserved read-only slot packages.
No game build/relink, extra GPU suite, GPU0, detached launch or automatic retry. New VUID,
assertion failure, device loss or reset stops this grant. P03 remains out of scope.

Initial 22:03:52 preflight: bus04 0% / 0 MiB, no listed process; no matching project/compiler/
Python process found. CPU sample 3%; bus02 carries desktop applications. Validation JSON/DLL
exist at the path above. No quiet-machine wait. Actual results follow.

### Built

No source/test change during verification. Candidate remains `e14b398`; only this report changes.
Release host build (`cargo build --release -p cli --bin psxrs-build`, cleared PSXRS/VK environment)
started 22:06:19 and passed in **35.69 s**. No title rebuild/relink and no baseline worktree edit.

### Tests — actual GPU execution

All three authorized commands ran foreground, sequentially, with `PSXRS_VULKAN=1` and
`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`, layer path as above. Cleared inherited opt-ins
before each; only the scene comparison set `PSXRS_BATCH_PIXELS_IN`. OUT was never set.

| Exact command | Local start | Result |
|---|---|---|
| `cargo test -p gpu --lib descriptor_device_ -- --nocapture --test-threads=1` | 22:04:33 | **2 passed**, 0.59 s; no validation message |
| `cargo test -p gpu --lib services::platform::render::batches -- --nocapture --test-threads=1` | 22:04:56 | **5 passed**, 1.40 s; no validation message |
| `cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1`, IN = verified baseline path | 22:05:25 | **1 passed**, 18.30 s execution, 5.50 s compile; known 04441 twice |

Printed placement was domain0/bus4/device0/function0 for the descriptor cases; the scene host
named RTX5090 PCI bus04. Each post-command process query found the test/cargo processes gone,
bus04 returned to 0 MiB/0%; boundary CPU samples were 5%, 5%, 2%. No quiet-machine wait.

**Real descriptor counters** (not inferred from source):

| End of 128-draw batch | Pools created total | Pools destroyed total | Allocation calls total | Pool resets total |
|---|---|---|---|---|
| 0 | 1 | 0 | 128 | 1 |
| 1 | 1 | 0 | 256 | 2 |
| 2 | 1 | 0 | 384 | 3 |

Each batch asserted **256 distinct live sets**, one allocation call/draw for both stages,
and exact red pixels. Reset while referenced was refused. The second fixture actually exercised
post-allocation refusal, empty-finish retirement, counted-draw reuse and dropping an unsubmitted
recording. Existing batch tests passed counted isolation, refusal, full-batch memory reuse,
replacement/cache ownership and failure/shutdown checks.

**300 scenes ×40 draws:** candidate pixels matched the accepted `54b56f3` baseline byte-for-byte;
each also matched one-draw-at-a-time execution, and all 300 seeds were distinct. Baseline SHA-256
remained `5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c` after comparison and
after title runs. The comparison read the baseline; it never rewrote it.

Validation is **not globally clean**: scene comparison emitted two
`VUID-VkImageViewCreateInfo-image-04441` errors on transfer-only presenter images, the same kind
and count reported by the lead's baseline. No new VUID, assertion, device-loss or reset occurred.
The grant's stop condition was therefore not triggered. No automatic retry or extra GPU test.

### Verified — title commands and lifecycle

After clearing PSXRS/VK opt-ins, `PYTHONDONTWRITEBYTECODE=1`, exact foreground commands:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-descriptors\target\release\psxrs-build.exe --seconds 240 --label p02-tetris --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py neptunia-battle --source D:\Projects\psxrs\target\accepted-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-x9-descriptors\target\release\psxrs-build.exe --seconds 360 --label p02-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Enclosing bounds were **480000 ms / 600000 ms**. Both player and report generation completed
within those bounds; no timeout recovery or rerun was needed. Validation was enabled for device
tests, not title performance runs. All title outputs below are under this worktree's `build/play/`.

| Run | State and result |
|---|---|
| `20261202-220733-p02-tetris` | Player PID **17384**, route complete **126.8 s**, `result.json`: **240.7 s, exit 0**, normal quit, test_run_used 0, image unchanged |
| `20261202-221415-p02-neptunia` | Player PID **21248**, route complete **210.5 s**, `result.json`: **360.7 s, exit 0**, normal quit, test_run_used 0, image unchanged |

The original report windows `[300,590]` and `[430,513]` are outside these shorter runs. Their
whole-run means/empty-window zero FPS are not accepted gameplay/checkpoint numbers. Read-only
summaries selected complete rows in verified states:

```powershell
py scripts/play.py summary build/play/20261202-220733-p02-tetris 170 220
py scripts/play.py summary build/play/20261202-221415-p02-neptunia 260 350
```

**PS5 active Tetris: regression concern, not a speed acceptance.**

| Metric | P02, 170–220 s | Accepted P01, same selected interval |
|---|---|---|
| Flips / elapsed | **2,613 / 50.1 s = 52.18 fps** | **2,848 / 50.1 s = 56.90 fps** |
| Row medians | **18.3, 18.0, 18.1, 18.3, 17.9 ms** | 17.4–17.5 ms |
| Row p95 range / worst frame | **19.4–27.1 ms / 31.3 ms** | 18.3–18.5 ms / 24.1 ms |
| Draws | 83,843 (~32.09/frame) | 91,342 (~32.07/frame) |
| Whole gfx10 buffer time | **42.371 s / 16.22 ms per frame** | 42.394 s / 14.89 ms per frame |
| Nested draw-building time | **18.585 s / 7.11 ms per frame** | 16.756 s / 5.88 ms per frame |
| Nested device time | **19.634 s / 7.51 ms per frame** | 21.551 s / 7.57 ms per frame |
| Batch waits, target-shown + alone | 2.66 + 3.45 s | 2.50 + 3.79 s |
| Texture fallback reads / time | **2,613 / 7 ms** | 2,848 / 10 ms |
| CPU samples | **7–8%** | 7–8% |

P02 whole-buffer/build/device totals are sums of `player.out.txt` lines **868,915,962,1009,1056**;
texture fallback rows **869,916,963,1010,1057**. P01 equivalent lines were read from
`D:\Projects\psxrs\target\accepted-p01\build\play\20261202-211553-p01-tetris-skip\player.out.txt`.
These nested timings must not be added together. P01 texture skipping remains active: P02 selected
window **42,035 skipped uses**, cumulative skipped 66,178→108,213. Last emitted whole-run watch
row: **135,936 uses, 124,641 skipped, 890 genuinely changed, 0 unknown**. Skip mode is not a fresh
unchanged-byte validation run; P01's checking evidence remains separate.

Inspected 1920×1080 captures: Tetris `067-watch.png` at 172.9 s shows a falling purple piece and
TIME **00:00:43**; `076-watch.png` at 218.8 s shows a falling orange piece and **00:01:29**.
No menu/game-over is included, and the window far exceeds 120 active frames. P01's corresponding
clock was 00:00:44→00:01:29, but boards/backgrounds differ. This is a useful same-phase historical
comparison, **not a same-scene repeat**. FPS is about **8.3% lower**, and p95 worsened. Increased
building time is visible while device time/frame is nearly unchanged; that does not establish
the cause. **Hold performance acceptance pending lead regression review / a separately granted
matched baseline-candidate check.** No rerun, speculative fix or P03 work was attempted.

**PS4 Neptunia tutorial regression checkpoint:** 260–350 s gives **1,350 flips / 90.2 s = 14.96 fps**,
row medians **66.6–66.8 ms**, row p95 **68.2–69.2 ms**, worst frame **81.0 ms**. CPU **15–17%**;
GPU1 observed about **14–23%**, 1,064 MiB. Captures `064-watch.png` (262.6 s) and final
`083-watch.png` (359.2 s) both show **Basic Controls 1 / Normal Attack / page 1/5**, not free combat.
The historical 14.85 fps tutorial result is close, but used a later window and different conditions;
no isolated FPS gain is claimed.

Its actual counters: **61.11 s submit**, **395,550 draws**, **23.9 s reads**, **19.0 s batches**,
**4.0 s programs**, **3.56 s device setups**, **6.10 s watch looks**; 13,500 batches = 12,150 EOP
and 1,350 full. GPU times **5.80 + 6.13 s**, waits **9.94 + 9.01 s**. No new draw-data buffers or
targets and no kept-stream uploads in this window. Representative raw block: lines **44323–44342**.
Full submit includes nested timings; approximately 45.3 ms/frame remains in submit. Descriptor pool
allocation counts are proven by the dedicated device fixture; title logs do not print per-arena
pool counters, so no per-title pool-allocation measurement is invented.

Both complete title logs have **zero refusal/fault/stop lines**, no quarantine/poison error and no
draw-survey bypass. Captures showed no new rendering corruption in the inspected checkpoints.
This does not establish full console parity, physical controls or sustained X9 playability.

**SHA-256 integrity**, measured before titles and after both exited, unchanged:

| Artifact | Hash |
|---|---|
| Release host | `93b76760267b6fcde20cacabe874a0de6a7669924ea04f5a84f3130f3fa19f44` |
| Tetris image | `986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c` |
| Tetris manifest | `ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd` |
| Neptunia image | `09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5` |
| Neptunia manifest | `2ba511e77c1783beeb5e9f5428cc3dfc61c484f4b32efe19385d22a8aca6295e` |

Cleanup: after Tetris at **22:13:58**, no player/guest/compiler/Python remained and bus04 was empty
before Neptunia launched. After Neptunia at **22:21:23**, bus04 was **0 MiB/0%** and no player/guest/
compiler remained; the concurrent read-only summary launcher PID32532 was the only matching process.
It returned, and the final **22:22:49** query found no matching project/compiler/Python processes.
Both recorded player PIDs were absent; no kill needed. System event queries covering 22:04:33
through cleanup found no Display/nvlddmkm event. No workload was launched on bus02. CPU/GPU grants
are released with this report. No quiet wait or unexplained gap between measured commands.

### Unproven

Descriptor reuse and the tested lifetimes/pixels are device-verified; **two-title performance
acceptance is not met** because Tetris is slower in the observed comparison. Attribution and
repeatability remain unproven. Exceptional quarantine remains an explicit limitation, not tested
driver-reset recovery. Known 04441 persists. Neptunia free combat, sustained 60 fps, physical controls
and audio acceptance are unproven. No further GPU work is authorized by this completed grant.

### Slips

None. All five GPU workloads were explicitly granted and sequential, with cleanup before the next.
No new VUID/assertion/reset occurred; no retry, title rebuild/relink, package write, main/push/ledger
change or P03 implementation. The report states the performance concern rather than masking it.

### Questions

No implementation question for the owner. Recommendation to lead: retain P02 as correctness-proven
but performance-pending; renew only a bounded matched P01/P02 comparison to distinguish scene/load
variation from the higher building time before accepting it or issuing the next patch.

## One matched-pair grant — brief before runs (2026-12-02)

P02 remains **held, not merged**. Lead authorizes exactly two sequential foreground Tetris runs:
preserved P01 host first, existing P02 host second, each 240 s with 480 s enclosing tool bound.
Only this agent owns GPU1/bus04; no heavy CPU work, code change, build, third run or P03. Use the
same current P02 harness, unchanged route and preserved slot image. Reset/device-loss/new fault
ends the grant without retry. No OS/GPU setting changes or quiet-machine wait.

Existing evidence compared before launch: 170–220 s windows had similar 7–8% CPU and ~32 draws/frame,
but P02 52.18 versus P01 56.90 fps; building 7.11 versus 5.88 ms/frame, device 7.51 versus 7.57.
Raw-row sources are listed above. Thus device-allocation causality is not established; do not patch
gfx10 building merely because that timer grew.

Window rule, fixed before seeing results: compare early active Score Attack around game clock
**00:00:40–00:01:20**, deriving each run's wall-clock offset from captured game clocks. Select four
whole progress rows with midpoints nearest game-clock 45/55/65/75 s; use the enclosing low/high
timestamps in `play.py summary`, not the scenario's out-of-run default window. Confirm captures
bracket active falling pieces, no menu/game-over. Report total flips/elapsed and row distributions,
per-frame component costs and load. Boards/backgrounds may differ; disclose rather than claiming
deterministic same-scene input. No window selection based on which FPS looks better.

Source inspection before the pair: `ending.rs` explicitly resets/discards the command buffer and
resets pools at each completed batch; Tetris has 12 counted-clear batches plus target-shown. Pools
are sized for 128 draws, so reset cost for tiny clear batches is a concrete candidate if regression
persists. `Commands::begin` calls vkBeginCommandBuffer with RESET_COMMAND_BUFFER pool capability;
after explicit reset it begins an initial buffer, so **two reset API actions are not established**.
The explicit discard protects recorded-reference lifetime; quarantine/fence/lease checks cannot
simply be removed. Driver allocation/thread behavior is not measured by the existing rows.

At 22:29:08: both host hashes match their recorded values, preserved image matches `986b73a3...`;
bus04 0 MiB/0%, P8, graphics180/memory405 MHz, no listed process or project/compiler/Python process.
Bus02 desktop load remains present. Clock observations are boundary samples only; do not infer
in-run throttling from idle clocks. Actual pair commands/results follow.

### Built / commands executed

Documentation only; no build, code edit, setting change or extra probe. Exactly two authorized
foreground commands, 480000 ms enclosing bound each, cleared PSXRS/VK environment and
`PYTHONDONTWRITEBYTECODE=1`:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs\target\accepted-p01\target\release\psxrs-build.exe --seconds 240 --label p02-paired-base --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-descriptors\target\release\psxrs-build.exe --seconds 240 --label p02-paired-candidate --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
```

Outputs under this worktree's `build/play/`:

| Run | Player PID | Route done | Result |
|---|---|---|---|
| `20261202-223040-p02-paired-base` | 15316 | 126.9 s | 240.7 s, exit0, normal quit, test_run_used0, image unchanged |
| `20261202-223719-p02-paired-candidate` | 11784 | 128.4 s | 240.6 s, exit0, normal quit, test_run_used0, image unchanged |

Both report generators finished inside their enclosing bounds. No game was rerun after a timeout.
No title fault, quarantine/poison error, device loss or reset was observed. There was no third run.

### Tests / verified window selection

The predeclared game-clock rule selects **180–220 s** in both runs, not the report's `[300,590]`.
Opened base `067-watch.png` at 173.1 s, game **00:00:44**, and `074-watch.png` at 208.8 s,
game **00:01:19**. Opened candidate `068-watch.png` at 174.6 s, game **00:00:44**, and
`075-watch.png` at 210.2 s, game **00:01:19**. Both show active falling pieces at 1920×1080.
Offsets are approximately 129–130 s; the four complete rows ending near 180/190/200/210 have
midpoints nearest the preselected 45/55/65/75 game seconds. No FPS-driven window adjustment.

```powershell
py scripts/play.py summary build/play/20261202-223040-p02-paired-base 180 220
py scripts/play.py summary build/play/20261202-223719-p02-paired-candidate 180 220
```

| Metric | Paired P01 base | Paired P02 candidate |
|---|---|---|
| Flips / exact row elapsed | **2,146 / 40.042 s = 53.59 fps** | **2,273 / 40.044 s = 56.76 fps** |
| Row medians | 18.5, 18.6, 18.4, 18.5 ms | 17.5, 17.5, 17.5, 17.6 ms |
| Row p95 range / worst frame | 19.8–20.1 ms / 25.3 ms | 18.5 ms / 24.5 ms |
| Draws / draws per frame | 71,010 / **33.09** | 72,944 / **32.09** |
| Whole gfx10 buffers | 33.848 s / **15.77 ms/frame** | 33.782 s / **14.86 ms/frame** |
| Nested building | 13.475 s / **6.28 ms/frame** | 13.141 s / **5.78 ms/frame** |
| Nested device | 17.097 s / **7.97 ms/frame** | 17.346 s / **7.63 ms/frame** |
| Device per draw | **0.2408 ms** | **0.2378 ms** (about 1.2% lower) |
| Batch waits, target shown + alone | 2.01 + 2.85 s / **2.26 ms/frame** | 2.04 + 3.10 s / **2.26 ms/frame** |
| CPU samples | 8–9% | 8–9% |
| Observed active GPU1 utilization / memory | about 13–15% / 760 MiB | about 14–16% / 760 MiB |
| Refusal/fault/stop lines, window and whole run | **0 / 0** | **0 / 0** |

Traceability: both `player.out.txt` files' graphics rows **911,958,1005,1052** and gfx10 rows
**915,962,1009,1056**. Totals divided by total flips produce the per-frame values; row FPS were
not averaged. Distributions are the existing row medians/p95 and maximum, not invented pooled
percentiles. Building/device are nested in buffers and must not be added to that total.

The candidate is **5.9% faster in this pair**, not slower. Its 56.76 fps is within about 0.25%
of the original P01 56.90 result. The original P02 52.18 regression therefore **did not repeat**.
However, the paired baseline now has about one extra draw per frame, and captures show different
background patterns/boards. Equal game clocks do not make them identical workloads. The direction
reversal is evidence against a stable 8.3% P02 penalty; it does **not** prove a 5.9% P02 speedup.

### Decision and bounded next experiment

**No persistent regression was established, but this pair is inconclusive for strict matched
performance acceptance. Keep P02 held pending lead disposition; do not claim an FPS gain or start
P03.** The pair's absolute FPS difference exceeds the 3% equivalence threshold, and the changed
draw count prevents explaining it as measurement noise alone. The changed device path is within
~1.2% per draw and batch wait/frame is essentially unchanged; unmodified building cost also moved
with the workload. There is no causal basis to optimize gfx10 building as a P02 correction.

Choose a **code-local retirement-cost experiment**, not another title-test loop, if further proof
is required. Proposed scope for the next explicit grant (not executed here):

1. Add a CPU fixture for alternating 12 single-counted-draw batches plus one multi-draw batch,
   verifying reset counts, pending/lease guards, retention limits and immutable sets. Keep all
   existing quarantine/discard/error semantics. No HLE, shader or gfx10-building change.
2. Request one deterministic Vulkan micro-cost invocation, at most 120 identical synthetic frames
   after bounded warmup, 180 s enclosing limit. Time only pool allocation/reset and command
   discard/begin separately, count every API call, and compare identical inputs/pixels. This
   isolates the decision **large default pool per counted clear versus demand-sized clear pool**.
   No GPU invocation is authorized by this report.
3. If large-pool recycling shows meaningful exposed cost (proposed decision threshold 0.25 ms per
   synthetic 13-batch frame), minimal candidate correction is a demand-sized pool class for known
   single counted draws, retaining the current normal block for multi-draw batches. Preserve the
   two-block total retention bound, checked capacities, one fresh retry and all completion gates.
   If it does not, reject that correction and present the unchanged foundation to the lead with
   this workload-variance evidence; do not keep inventing title runs.

On the other suspects: explicit `vkResetCommandBuffer` plus the next `vkBeginCommandBuffer` is
an extra API call compared with relying on implicit reset, but beginning an already initial buffer
is not proof of a second driver reset. Any change must retain the guarantee that no executable
recording can use recycled sets; never remove discard wholesale, especially at unsubmitted
shutdown. Descriptor allocation stays on the renderer-owning host thread; P02 introduced no
allocation worker or thread-affinity change. Driver-internal effects are possible, not diagnosed.
Quarantine correctness remains accepted and untouched by either candidate experiment.

### Cleanup, integrity and limitations

Baseline cleanup at **22:37:04**: no project/compiler/Python process, bus04 0 MiB/0%, P8,
graphics180/memory405 MHz; identical idle values immediately before candidate launch. Final
cleanup at **22:43:48** again had no matching processes, bus04 empty at the same idle clocks.
After read-only summaries, **22:45:55** process query was also empty. No kill needed. Event queries
from 22:30:40 through final cleanup found no Display/nvlddmkm event. Boundary clocks do not measure
in-run clocks, and no throttling or hardware diagnosis is claimed. CPU/GPU settings were unchanged.

Final hashes equal their recorded values: P01 host `5c8fe851...5ab789`, P02 host
`93b76760...fa19f44`, image `986b73a3...7f3f2c`, manifest `ffcf5d17...f4b4cd`; the full hashes are
recorded above. Both result files independently record unchanged images. Source package remained
read-only. This pair did not re-run validation-layer suites; previous known 04441 debt remains.

Only this document changed; diff/whitespace review precedes its commit. No CPU test/build was
needed for the report. GPU slot released; no processes or pending workloads retained. Commands
finished within their 480 s bounds; the two player runs plus report generation occupied about
13 minutes, with no unexplained wait. Reporting/analysis follows those completed commands.

### Slips / questions

No resource/source ownership slip, extra run, build, main/push/ledger edit or P03 work. No owner
implementation question. Lead decision: disposition of the unchanged lifetime foundation under
this inconclusive workload match, or the single bounded retirement-cost experiment above.
