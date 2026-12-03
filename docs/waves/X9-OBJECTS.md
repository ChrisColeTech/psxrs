# W-X9 / P03 — immutable sampler/view reuse and grouped descriptor writes

## Brief and plan before code

Base `08a7e5b`, branch `wave-x9-objects`, worktree `D:\Projects\psxrs-x9-objects`.
Same implementation agent continues accepted P02. Exclusive heavy CPU grant only: no GPU/device,
window/title opt-in, game build/relink, detached work, subagents or quiet-machine wait.

1. Trace current Image/target/part-image and DrawObjects destruction and P02 quarantine ownership.
2. Implement device-scoped sampler cache (1,024 retained full keys) using every emitted creation
   field, effective clamped anisotropy and float bit equality. Eviction releases cache ownership
   only; recorded draws retain immutable owners until completion.
3. Add image-allocation-owned view caches (32 full keys/image). No guest-address or bare reused
   Vulkan-handle identity, no Image↔View strong cycle. Views/parent allocations stay alive for draws,
   and views are destroyed before images. Part-image contents are still copied each draw.
4. Build stable descriptor info storage before making pointer-bearing writes; issue one update
   call per nonempty stage, with identical sets/layouts/bindings and no in-flight mutation.
5. CPU tests: every key field/float bits, capacity/eviction/error cleanup, 1,000 same-key uses and
   1,000 replacement/eviction cycles, old leases and drop order. Compile opt-in pixel/lifetime
   fixtures but do not execute their GPU path. Test actual production cache algorithms at a
   bounded driver boundary; no successful-create counter without a real production Vulkan call.
6. Clear inherited opt-ins; focused CPU tests, fmt, clippy -D warnings, workspace and 44-script gate
   with PYTHONDONTWRITEBYTECODE=1. Inspect diff/status/log -10 and commit scoped files only.

## Expected files / ownership

- `crates/gpu/src/services/platform/render/{sets,objects,held}.rs`, focused new sampler/cache and
  descriptor-write pieces; module declarations and focused tests as needed.
- `services/platform/resources/image.rs` and focused view/ownership pieces; part-image wiring only
  where the parent allocation must be retained. Resource contents/layout/barrier rules unchanged.
- Relevant constants and CPU/device test fixtures; this document.
- No P04 reads, P01 watch, P05 overlap, P07 present policy, P08 ABI, shader keys or ledger edits.

## Review gates

Full Eq keys, never hash-only matching; complete emitted create inputs. Bounded retention, valid
uncached misses permitted, named allocation errors. Cache eviction cannot destroy a recorded
resource. P02 quarantine retains all new owners. No dangling write-info pointers after Vec growth.
No third-party code transcription. Performance unknown until a later real-title grant.

First coherent CPU-gated slice target ~45 minutes. If scope exceeds that, explicitly report any
unfinished P03 portion rather than claiming completion. Final report: Built, Tests, Verified,
Unproven, Slips, Questions. Release CPU grant after owned commands exit; no push/main changes.

## Ownership choice before implementation

Reuse the existing bounded full-key `Kept<K,V>` cache, not a new generic cache framework.
Sampler owners retain their device; Held owns the device-bound cache and each draw an Arc lease.
For views, split the immutable Vulkan image/memory allocation from Image's mutable layout/cache
controller. The image-owned cache and each view retain that allocation; the allocation owns no
cache. A view's Drop destroys its Vulkan view before releasing its allocation Arc. Thus evicted
views keep their parent alive without an Image↔View cycle, including targets and pooled part images.
Part images keep their controller/cache when reused but are recopied exactly as before. P02's
existing quarantined Held/draw owners cover the new leases without changing retirement policy.

## CPU handoff — 2026-12-02

### Built

- Sampler keys contain all emitted creation fields, including flags/defaulted comparison/border
  fields, independent U/V/W modes, float bits and effective device-clamped anisotropy. Creation
  uses the key alone. The renderer/device-bound cache retains 1,024 keys; each draw owns Arc leases.
- Each Image controller owns a 32-key view cache and an Arc to its immutable allocation. A view
  retains that allocation, which owns no cache. Replacing a target/texture controller or evicting
  a view cannot release an allocation still referenced by a draw. Raw handles and guest addresses
  are not cache identities. The existing whole-image view stays owned by the allocation.
- Texture, target and pooled part-image descriptors use these owners. Part-image copies and all
  existing layout/barrier decisions remain in their original paths. A reused view does not imply
  reused contents. Draw retirement clears leases; the existing P02 quarantine retains them on
  uncertain completion, including their device and parent allocation ownership.
- Descriptor infos accumulate in owning storage. Only `Writes::apply(&self, ...)` builds pointer-
  bearing writes, after growth has ended; one Vulkan update occurs per nonempty stage. Empty stages
  make no update. Sets are still newly allocated and immutable once recorded.
- Creation counters increment only after successful driver calls; the descriptor-update counter
  increments after its actual Vulkan call. CPU tests substitute the narrow driver boundary, not
  the production cache algorithm. Source-including test crates include the real constants/Kept.

Exact files, with `R = crates/gpu/src/services/platform/render/` and
`I = crates/gpu/src/services/platform/resources/`:

| Concern | Files |
|---|---|
| Policy | `crates/gpu/src/constants.rs`, new `crates/gpu/src/constants/objects.rs` |
| Samplers/writes | new `R/sampler_key.rs`, `R/sampler_cache.rs`, `R/descriptor_writes.rs` |
| Render wiring | `R/held.rs`, `R/mod.rs`, `R/objects.rs`, `R/parts.rs`, `R/sets.rs` |
| Image ownership | `I/image.rs`, `I/mod.rs`; new `I/image_allocation.rs`, `I/view_key.rs`, `I/view_cache.rs` |
| CPU tests | new `R/tests/sampler_key.rs`, `R/tests/sampler_cache.rs`, `R/tests/descriptor_writes.rs`, `I/tests/view_key.rs`, `I/tests/view_cache.rs` |
| Sampling fixture | new `R/tests/object_scene.rs`, `R/tests/object_caches.rs` |
| Test wiring | `crates/gpu/src/lib.rs`, `crates/gpu/tests/compute/services/mod.rs`, `crates/gpu/tests/constants/mod.rs` |
| Report | `docs/waves/X9-OBJECTS.md` |

### Tests

Foreground commands ran in this worktree with inherited opt-ins removed before test/gate groups:

```powershell
foreach ($name in @([Environment]::GetEnvironmentVariables('Process').Keys)) {
    if ($name -like 'PSXRS_*' -or $name -like 'VK_*') {
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
}
```

| Exact command | Final result |
|---|---|
| `cargo test -p gpu --lib sampler_ -- --test-threads=1` | 9 passed, 0 failed; 7 sampler-cache/key cases, 1 descriptor case, 1 existing sampler case |
| `cargo test -p gpu --lib view_ -- --test-threads=1` | 5 reported passed: 4 CPU cases and 1 device case returning early |
| `cargo test -p gpu --lib descriptor_writes -- --test-threads=1` | 2 passed, 0 failed |
| `cargo test -p gpu --lib object_scene_compiles_sampling_bindings_without_a_device -- --test-threads=1` | 1 passed, 0 failed |
| `cargo fmt --all` then `cargo fmt --all --check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` | final exit 0 |
| `cargo test --workspace --quiet` | 2,379 reported passing results, 0 failed, exit 0; final confirmation 33.979 s |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p 'test_*.py'` | 44 passed, 24.111 s, exit 0 |
| `git diff --check` | exit 0 |

The filters overlap. There are **14 new CPU cases and two new opt-in device cases**; the latter
returned before creating a device. Workspace totals include opt-in early returns and repeated
source tests compiled into integration binaries, not 2,379 unique executed behaviors. The style
gate is included. The truncated earlier workspace output was superseded by the concise final
confirmation above; it was not assumed successful from missing output.

CPU assertions cover:

- Every emitted sampler/view key field independently changes equality and emitted input. Float
  signed zero/NaN payloads remain bit-distinct where emitted; anisotropy preserves the previous
  `wanted.min(device_max)` behavior, including its NaN handling and disabled-device fallback.
- 1,000 sampler/view hits create once at the driver boundary. Cache drop and 1,000 evictions retain
  live draw leases. Sampler devices with equal numeric handles remain separate owners.
- 1,000 view allocation replacements deliberately reuse the same fake raw image handle. Old leases
  survive controller/cache destruction; the event sequence is view, image, memory. Cache ownership
  has no cycle. Capacity 1,024/32, injected creation failure and zero-capacity misses are checked.
- P02 quarantine retains sampler leases on uncertain completion. The existing retirement tests
  continue exercising normal completion and failure cleanup; new view leases use the same owners.
- 1,000 mixed descriptor infos force Vec growth before pointer creation, then verify every pointer,
  binding, offset/range and one callback. Empty stages make zero calls; sampler infos survive.
- Sampling fixture shaders compile for normal/swizzled and nearest/linear variants without a device.

These new APIs do not exist at the accepted base; no pre-change failing run or mutation experiment
is claimed. Initial integration builds exposed an unused Image controller field, a missing Kept
module in the compute source-including fixture, and duplicate format inclusion. Fixes were a
test-only controller memory-type field, the real Kept inclusion, and a test-only self crate alias
for the shared fixture's public SPIR-V relinker. Warnings/checks were not disabled.

### Verified

CPU key equality, bounded production cache policy at the driver boundary, lease/drop ordering,
descriptor info pointer lifetime, and the gates above. Source review traced Image/Allocation/View
ownership, DrawObjects release, part-image reuse and P02 `ending.rs` quarantine integration.
Successful object ownership is distinct from image contents/layout; this patch caches only the
immutable handles. Parent allocations remain live even after their controllers are gone.

At 23:26:37 local, the pre-confirmation total CPU sample was 1%; no matching cargo/rustc/clippy/
clang/project or worktree executable process was listed. This is a boundary sample, not an in-test
load profile or performance result. No quiet-machine wait or detached command was used.
Final process check at 23:30:39 local found no owned worktree executable, compiler, cargo or
matching Python/project command remaining. No process needed termination; the CPU grant is
released with this report after the foreground Git handoff finishes.

### Unproven

This is a CPU-gated implementation handoff, not full P03 device/performance acceptance. Actual
Vulkan create counts, sampling pixels, validation, 300-scene equality and active-title performance
remain unmeasured. The device fixtures cover 1,000 same-key draws, swizzle/filter changes, one
allocation replacement and reused part-image content changes, but have only been compiled.

Remaining plan coverage before device acceptance includes **1,000 replacement/eviction pixel
cycles and a direct cached-versus-one-shot sampling comparison**. The current 1,000-cycle test
proves CPU ownership with inert handles, not absence of stale GPU pixels. The old one-shot path
is available in accepted P02 source/binaries, but no in-tree legacy-constructor comparison switch
was retained. The existing scene comparator supports an external pre-P03 pixel baseline. These
coverage gaps must be completed or explicitly settled by the lead before calling P03 accepted.

No GPU/device/window/title execution, release-host build or game build/relink occurred. No FPS
gain is claimed. P02's intentional process-lifetime quarantine remains exceptional-path behavior,
not leak-free recovery. The preexisting presenter `VUID-VkImageViewCreateInfo-image-04441` remains
named validation debt; this report does not claim validation-clean execution.

Proposed later **sole GPU1 / PCI 00000000:04:00.0** grant after CPU review: sequential commands,
**180 seconds each**, availability checked immediately before each, with owned cargo/test PIDs
tracked through exit. Verify installed validation layer and printed PCI placement. Stop on a new
validation error, device loss/reset or assertion failure; no automatic retry. Not executed here:

```powershell
$env:PSXRS_VULKAN='1'
$env:VK_LAYER_PATH='D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'
cargo test -p gpu --lib objects_device_ -- --nocapture --test-threads=1
cargo test -p gpu --lib descriptor_device_ -- --nocapture --test-threads=1
cargo test -p gpu --lib services::platform::render::batches -- --nocapture --test-threads=1
```

The first filter must actually execute two device cases; the following filters retain P02 arena
and batch-ordering coverage. The extended replacement/comparison fixture needs its own reviewed
command before launch. For the existing 300-scene regression, a further 180-second command is:

```powershell
$env:PSXRS_BATCH_PIXELS_IN='D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin'
cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
```

P02's report records that baseline as source `54b56f3`, SHA-256
`5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c`, and P02 byte-equality passed.
Its current presence/hash must be reverified before a later grant; OUT must remain unset. The
candidate comparison must check every byte and retain its built-in together-versus-alone check.
Title comparisons require a separate grant and matched active states for the lift backend.

### Slips

No editing/process-rule slip identified in this handoff. Scoped changes used one-file apply_patch
and cargo fmt. The incomplete GPU fixture/legacy-comparison coverage is explicitly listed above,
rather than represented as completed acceptance. Initial build failures were corrected in source.

### Questions

None blocking CPU review. The next step is lead lifetime/key review and completion of the named
device-test coverage, followed by an explicit GPU grant. P04 is not started by this handoff.

## Follow-up brief before test changes — continued CPU grant

Base `ba22df8`; same worktree/branch and agent. Lead requested completion of the two device-fixture
gaps before any GPU grant. This invocation compiles device cases only; all GPU opt-ins stay cleared.

1. Add a bounded 1,000-cycle actual-device replacement/eviction fixture using small sampled images.
   Retain old draw view/sampler leases while commands remain queued, remove old image controllers,
   and track parent allocation liveness through completion and final normal drops. Check pixels
   each cycle, full keys/layouts, eviction and resource counts without giant retained allocations.
2. Add cached versus one-shot sampling comparison with independent old-P02 creation inputs.
   Use test-only capacity controls/fresh owners and the existing renderer/recording machinery;
   no runtime flag, alternate production backend, or product workaround for a test.
3. Add narrow test-only observation/control access where necessary, split fixtures by concern at
   250 lines/file, and CPU-test independently constructed creation inputs and fixture requests.
4. Run focused CPU checks, compile all test targets, style/fmt/clippy. Reuse the already-passing
   workspace milestone unless implementation changes justify repeating it. Record early returns
   separately from actual execution; update this report and commit on the wave branch.

Expected files: focused `render/tests/object_*` fixtures and test-only access in sampler cache and
image/view ownership modules, their module wiring, and this wave document. Proposed GPU filters
will be listed with separate 180-second limits. No device reset/wait probe, title or P04 work.

### Built — follow-up fixtures

Both previously named **fixture implementation gaps are now filled**. Their GPU assertions remain
unexecuted; this supersedes the earlier missing-fixture status, not its unproven device results.

- `render/tests/object_cycles.rs`: one device case, exactly 1,000 cycles. Four persistent 8x8
  outputs and at most two live 2x2 sampled source generations bound image memory. Capacity one
  forces A -> B -> A view/sampler eviction; normal/swapped channels and nearest/linear states
  distinguish the keys. The source content alternates red/green between cycles and generations.
- Each cycle records the old source and three samples, removes its Image controller, then records
  a replacement source and sample at the same guest address. It asserts six draws remain queued
  without a hidden batch completion. Removing controllers is a test-only stress of ownership
  beyond ordinary `ensure` (which flushes replacements), not a change to production synchronization.
- Weak allocation probes assert three old view owners and one replacement owner after both
  controllers are removed. All test-owned strong leases are dropped **before submission**; weak
  view probes then assert one draw owner each. Only the real DrawObjects leases keep both image
  generations alive. After successful finish, all sampled views/parents must be gone; releasing
  the remaining sampler cache lease must clear all sampler probes. Every cycle reads and checks
  all four outputs. Expected aggregate normal owner releases: 3,000 samplers, 4,000 sampled views,
  2,000 source image/memory allocations; four output allocations must also expire on renderer drop.
  These are weak-owner observations plus production create counts, not a driver object census.
- `render/tests/object_compare.rs`: one device case, 32 cached-versus-fresh draws across all four
  normal/swapped and nearest/linear combinations. Both sides use the same existing renderer,
  shader/pipeline/descriptor allocation and recording/retirement code. The reference has capacity
  zero and additionally creates independent one-shot sampler/view owners on every use. It replaces
  only the new, never-recorded set's infos before ordinary recording; no in-flight set is mutated.
- `render/tests/object_reference.rs`: the reference sampler info is built directly from SamplerSpec
  using old P02 semantics, without SamplerKey. View type/format, channels and full subresource range
  are independently specified from the fixture's intended RGBA8 interpretation, without ViewKey
  or target_channels. Thus common key/creation-input bugs are not reproduced by the reference.
  One-shot owners retain their parent and share P02's Retained quarantine guard. Normal Drop counts
  actual destroy calls. Every comparison checks exact byte equality and an independent analytic
  pixel expectation; four distinct outputs are required. Expected cached creates are 2 samplers
  and 2 views, versus 32 of each independent one-shot object, all normally destroyed.
- Fresh creation is established by create counters and distinct Arc owners, not unequal raw
  sampler handles: Vulkan may deduplicate identical sampler creations. Both fixtures assert the
  sampled source layout is SHADER_READ_ONLY_OPTIMAL and track parent release.
- `render/tests/object_inputs.rs`: three CPU cases check all emitted sampler fields/float bits
  against independent P02 inputs (36 combinations), independent view swizzles/full ranges, and
  all four small sampling requests. Existing complete-key mutation tests are retained.

Existing-file changes: `render/tests/{object_caches,object_scene}.rs` module/small-request wiring;
`render/sampler_cache.rs`, `resources/{image,view_cache}.rs` test-only controls/probes. The controls
only replace cache retention with `Kept::new(limit)` (0 or 1 in these fixtures); they do not reset
creation counters, change keys, inject success, alter driver calls, or modify pool/record/wait
behavior. The allocation probe owns only a Weak reference. All new accessors are `#[cfg(test)]`.
There is no product runtime flag or second renderer implementation.

### Tests — follow-up actually executed

The same cleared PSXRS/VK environment prefix above was used for every command group. All commands
ran foreground under the continued CPU grant.

| Exact command | Result |
|---|---|
| `cargo test -p gpu --lib object_inputs_ -- --nocapture --test-threads=1` | **3 new CPU cases passed**, 0 failed |
| `cargo test -p gpu --lib sampler_cache::tests -- --test-threads=1` | 4 passed |
| `cargo test -p gpu --lib sampler_key::tests -- --test-threads=1` | 3 passed |
| `cargo test -p gpu --lib resources::view_ -- --test-threads=1` | 4 passed; this filter excludes the opt-in part-view case |
| `cargo test -p gpu --lib descriptor_writes::tests -- --test-threads=1` | 2 passed |
| `cargo test -p gpu --lib object_scene_compiles_sampling_bindings_without_a_device -- --test-threads=1` | 1 passed |
| `cargo test --workspace --all-targets --no-run --quiet` | exit 0; all test targets compiled, no test bodies executed |
| `cargo test -p cli --test style` | 2 passed, all source/test line limits satisfied |
| `cargo fmt --all` then `cargo fmt --all --check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` | exit 0 |

Total distinct CPU cases exercised: **17 focused GPU-crate cases plus 2 style cases**. New cases:
**3 CPU executed, 2 device compiled only** (4 P03 device cases now exist). No device test filter
was invoked in this continuation, even for an early-return result. The previous 2,379-result
workspace/44-script milestone was not repeated: this follow-up adds tests and cfg(test) controls,
not production behavior. All-target compilation/clippy and style were rerun after final fixture
review changes. The first compile caught an invalid associated-constant import for ash's swizzle
newtype; it was fixed with qualified constants, without weakening any check.

### Verified — follow-up

Independent reference input equality and fixture shader/request construction executed on CPU.
All device fixture code type-checks, all targets compile, and Clippy/style/fmt pass. Reviewed the
test capacity controls, weak-only parent probes, queued-draw ownership and one-shot destruction/
quarantine path. No actual Vulkan creation, sampling, submission, reset/wait or GPU probe ran.

At 23:41:07 local, a process query found no matching compiler/cargo/worktree executable or Python
command; total CPU boundary sample was 6%. This is not an in-test timing/load claim.
Final 23:44:00 process check again found no owned build/test process; none needed termination.
The continued CPU grant is released with the committed handoff after foreground Git exits.

### Unproven — exact proposed GPU filters

Real pixels, real creation/drop assertions, validation, elapsed time and title performance remain
unproven. Full P03 is not accepted. After lead review, request sole GPU1 / PCI 00000000:04:00.0,
with a separate **180-second** limit per command, foreground owned PIDs and availability/layer/PCI
verification immediately before launch. These are proposals only; no GPU grant was used here:

```powershell
# After clearing inherited PSXRS/VK opt-ins, under an explicit grant only:
$env:PSXRS_VULKAN='1'
$env:VK_LAYER_PATH='D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'
cargo test -p gpu --lib objects_device_1000_replacement_eviction_pixel_cycles -- --nocapture --test-threads=1
cargo test -p gpu --lib objects_device_cached_matches_independent_one_shot_sampling -- --nocapture --test-threads=1
```

Each filter selects exactly **one** new device case. The cycle case must report all 1,000 cycles
and the asserted owner totals; the comparison must report 32 byte-equal draws and 32 created/
destroyed independent samplers/views. Stop on failure/new VUID/reset/device loss, with no automatic
retry. A timeout is an incomplete run, not permission to extend the grant. Earlier P03/P02/scene
filters remain separately reviewable; neither new filter launches those cases or any title.

### Slips — follow-up

None identified. The brief was updated before test edits. All changes were one-file apply_patch
plus cargo fmt; no runtime workaround, unrelated gate rerun, GPU execution or later-patch work.

### Questions — follow-up

None. Ready for lead review and its explicit resource allocation; GPU verification remains owed.

## Granted GPU/title verification — 2026-12-02

Lead accepted CPU ownership/control review of `ba22df8` + `42cc98c` and granted exclusive CPU
plus sole GPU1 / PCI 00000000:04:00.0, all other agents paused. Exact sequence, 180 s each:
`objects_device_` (all four cases), `descriptor_device_`, `services::platform::render::batches`,
then `--test device_batch_scenes` with only the approved baseline IN set. Khronos validation is
required. Stop the grant on assertion/new VUID/device loss/reset; no automatic correction/retry.

Only if all four pass: build the release psxrs-build host, then existing foreground lift harness
scenarios tetris-gameplay (240 s, label p03-tetris, 480 s tool limit) and neptunia-battle (360 s,
label p03-neptunia, 600 s tool limit) with preserved accepted-sampler packages and approved hashes.
Clear inherited PSXRS/VK variables for release/title commands; retain the existing harness's
preflight, foreground and test-run rules. At most these six GPU workloads; no relink/source change.

Initial 23:46:14 availability: GPU1 PCI04 0 MiB/0%, no listed process on that bus and no matching
project/compiler/Python process. GPU0 PCI02 carries desktop applications and is excluded. Layer
manifest names VK_LAYER_KHRONOS_validation, API 1.4.363. Further preflight/results follow below.

### Built — granted verification

Candidate source/tests stayed at `42cc98c`; only this report changed. After all four validation
commands passed, `cargo build --release -p cli --bin psxrs-build` passed in **34.675 s** at
2026-12-03 03:27:29, with inherited PSXRS/VK variables cleared. No game build/relink occurred.
Release host SHA-256: `ec6cbc94db640513420ba34a83222714ff047ea1f01e788e56d35e22a2c993e7`.

### Tests — actual device execution

Before each command: cleared inherited PSXRS/VK variables, verified bus04 0 MiB/0% and no bus04
owner/process, and checked previous project processes were gone. Validation manifest and DLL
were present at `D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin`; set
`PSXRS_VULKAN=1`, `VK_LAYER_PATH` to that directory and
`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`. No validation suppression was added.

| Exact command (all with `-- --nocapture --test-threads=1`) | Local launch | Executed result |
|---|---|---|
| `cargo test -p gpu --lib objects_device_` | Dec 2, 23:47:39 | **4 passed**, 4.11 s tests, 2.72 s compile; no validation message |
| `cargo test -p gpu --lib descriptor_device_` | Dec 3, 03:26:18 | **2 passed**, 0.54 s; no validation message |
| `cargo test -p gpu --lib services::platform::render::batches` | Dec 3, 03:26:34 | **5 passed**, 1.35 s; no validation message |
| `cargo test -p gpu --test device_batch_scenes` | Dec 3, 03:26:49 | **1 passed**, 18.11 s tests, 5.65 s compile; known 04441 twice |

All exited 0 within their 180-second bounds; no assertion, new VUID, device loss or reset occurred.
Foreground output monitoring retained the exact cargo argv and would stop on the first new error.
The first command used an inline standard-library monitor; the later commands used its temporary
file equivalent outside the repo. No detached workload or retry was used. Recorded cargo/test
PIDs: first root **19920** (test child PID not captured); descriptor **14232 -> 13220 -> 11116**;
batch **1916 -> 19916 -> 14088**; scenes **29544 -> 27484 -> 32756**. All exited. The command
timestamps contain a gap between the first and second invocation; it is not test execution time
or a measured quiet-machine wait. Availability was freshly checked before continuation.

**Actual assertions now passed:**

- 1,000 same-key draws: one sampler and one sampled view creation, no new creation after warmup,
  unique live stage sets, and 1,000 descriptor updates for the two-binding nonempty pixel stages.
  Swizzle, nearest/linear filtering, target replacement and part-image recopy pixels passed.
- 1,000 eviction/replacement cycles: all four outputs checked every cycle while old and new
  generations were queued together. Actual production creation/weak-owner assertions passed:
  **3,000 samplers, 4,000 sampled views, 2,000 parent allocations** normally released, plus all
  four output allocations at shutdown. Test strong leases were dropped before submission.
- Independent reference: **32 byte-equal draws**, all four filter/swizzle outputs distinct and
  analytically correct; **32 independent samplers and 32 views created and destroyed**. Cached
  side created two of each; uncached production owners also created each use and retired normally.
- P02 descriptor counters after three 128-draw batches: one pool, zero pool destructions during
  the batches, allocation counts **128/256/384**, reset counts **1/2/3**. Refusal/empty-finish,
  counted-draw, full-batch, replacement and shutdown cases passed.
- **300 scenes x40 draws** matched the approved external baseline byte-for-byte, and their own
  together-versus-one-at-a-time output. Only `PSXRS_BATCH_PIXELS_IN` was set for this command;
  OUT was unset. Baseline SHA-256 was verified before and after:
  `5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c`.

The scene test emitted **two `VUID-VkImageViewCreateInfo-image-04441` errors** for transfer-only
presenter images, matching the accepted baseline's named debt. Validation is not globally clean.
Printed placement for object/descriptor tests and scene host was domain0/bus4/device0/function0.

### Verified — title runs and raw comparisons

Cleared inherited PSXRS/VK variables again and set `PYTHONDONTWRITEBYTECODE=1`. Exact commands:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-objects\target\release\psxrs-build.exe --seconds 240 --label p03-tetris --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py neptunia-battle --source D:\Projects\psxrs\target\accepted-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-x9-objects\target\release\psxrs-build.exe --seconds 360 --label p03-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Both foreground commands, including report generation, finished within 480/600-second enclosing
bounds. No timeout salvage or rerun was needed. The unchanged harness performed its two bus04
availability checks, quiet `--test-run`/foreground-preservation checks and live bus monitoring.
Its 30-second availability interval was retained, not an added wait for low CPU load.

| Run under `build/play/` | Player PID / route complete | Result |
|---|---|---|
| `20261203-032855-p03-tetris` | 25948 / 140.5 s | 240.6 s, exit0, normal quit, test_run_used0; 11,957 total frames, 84 captures |
| `20261203-033543-p03-neptunia` | 21924 / 211.2 s | 360.8 s, exit0, normal quit, test_run_used0; 14,806 total frames, 83 captures |

Total frames include loading/menus. The reports' default windows [300,590] and [430,513] fall
outside these shorter runs and were not used as gameplay results. Read-only summaries:

```powershell
py scripts/play.py summary build/play/20261203-032855-p03-tetris 190 230
py scripts/play.py summary build/play/20261203-033543-p03-neptunia 260 350
```

**Tetris active comparison:** inspected 1920x1080 captures `074-watch.png` at 186.8 s (game
00:00:44), `075-watch.png` at 191.9 s (00:00:49), `082-watch.png` at 227.9 s (00:01:25),
`083-watch.png` at 233.0 s (00:01:30), plus sheet-7. Pieces are falling throughout, with no menu
or game-over. The start offset is about 143 s, versus about 130 s in P02. Selection 190–230 uses
the nearest complete ten-second rows to P02's game-clock checkpoints, rather than reusing its
180–220 wall interval. Midpoint game times differ by about three seconds due to row granularity.
No window was selected for its FPS. P02 `068-watch.png` at game 00:00:44 was also opened: its
board/pieces and geometric background differ from P03's circles/background. These are not
deterministic identical workloads.

| Metric | Accepted P02 paired candidate, 180–220 s | P03 active, 190–230 s |
|---|---|---|
| Flips / exact elapsed / FPS | 2,273 / 40.044 s / **56.76** | 2,117 / 40.041 s / **52.87** |
| Row medians | 17.5, 17.5, 17.5, 17.6 ms | 18.8, 18.8, 18.8, 19.0 ms |
| Row p95 / worst frame | 18.5 ms / 24.5 ms | 19.6–19.9 ms / 25.8 ms |
| Draws / draws per frame | 72,944 / **32.0915** | 70,006 / **33.0685** |
| gfx10 whole buffers | 33.782 s / **14.862 ms/frame** | 34.056 s / **16.087 ms/frame** |
| Nested building | 13.141 s / **5.781 ms/frame** | 13.635 s / **6.441 ms/frame** |
| Nested device | 17.346 s / **7.631 ms/frame** | 17.589 s / **8.308 ms/frame** |
| Device per draw | **0.23780 ms** | **0.25125 ms** |
| Batch waits, shown + alone | 2.041 + 3.095 s / **2.260 ms/frame** | 1.591 + 2.927 s / **2.134 ms/frame** |
| Batch GPU spans, shown + alone | 1.312 + 0.783 s | 1.296 + 0.759 s |
| CPU / observed active GPU1 / memory | 8–9% / about 14–16% / 760 MiB | 8–9% / about 13–16% / 760 MiB |

P03 is **6.86% lower FPS** than the specified P02 baseline; draws/frame are **3.04% higher**,
and device cost/draw is **5.66% higher**. Workload variance prevents attributing this directly to
P03, but it does not erase the regression concern. Building also increased; batch waits/frame
decreased. **Hold performance acceptance for lead disposition**, rather than claiming a speedup
or declaring the entire slowdown explained by one extra draw.

Traceability: P03 graphics lines **988/1035/1082/1129**, gfx10 lines **992/1039/1086/1133**;
P02 paired graphics **911/958/1005/1052**, gfx10 **915/962/1009/1056** in their player.out.txt.
Totals divided by total flips give frame costs; nested timers are not added together. P03 selected
texture fallback reads: **2,117, 8 ms**, with no unknown watch and no shader compile. Skipped uses
increase **80,128 -> 116,262** across the window (36,134 skipped). This skip run is not a new
byte-validation/check-mode test. View/sampler release timers print 0 ms in these rows; their integer
precision does not prove zero execution cost. Title logs do not expose sampler/view create counts.

**Neptunia tutorial comparison:** inspected `064-watch.png` at 263.2 s, `083-watch.png` at
359.8 s and sheet-1. They show **Basic Controls 1 / Normal Attack / page 1/5**, not free combat.

| Metric, both 260–350 s | Accepted P02 | P03 |
|---|---|---|
| Flips / elapsed / FPS | 1,350 / 90.236 s / **14.96** | 1,349 / 90.303 s / **14.94** |
| Row medians / p95 range / worst | 66.6–66.8 / 68.2–69.2 / 81.0 ms | 66.6–66.9 / 70.2–73.6 / 83.9 ms |
| Draws / per frame | 395,550 / **293** | 395,257 / **293** |
| Whole submit | 61.112 s / **45.268 ms/frame** | 54.172 s / **40.157 ms/frame** |
| Reads phase | 23.946 s / **17.738 ms/frame** | 24.169 s / **17.916 ms/frame** |
| Device setup timer | 3.5646 s / **2.640 ms/frame** | 2.1721 s / **1.610 ms/frame** |
| View + sampler release phases | 0.316 s / **0.234 ms/frame** | 0.029 s / **0.0215 ms/frame** |
| Batch waits, EOP + full | 9.937 + 9.014 s / **14.038 ms/frame** | 7.270 + 5.959 s / **9.807 ms/frame** |
| Batch GPU spans, EOP + full | 5.797 + 6.129 s / **8.834 ms/frame** | 5.870 + 5.760 s / **8.621 ms/frame** |
| CPU / active GPU1 / memory | 15–17% / about 14–23% / 1,064 MiB | 15–19% / about 10–18% / 1,064 MiB |

Tutorial throughput differs by **-0.15%**, with broader p95 tails. Lower observed submit/setup/
release/wait costs did not increase FPS; they are measured component differences, not an isolated
P03 causal speedup. P03 counters: **12,141 EOP + 1,349 full batches**, 3,005,572 watch looks
(6.5163 s), 5,999,003 descriptor reads (108.8 MB, about 5.9 s). Both windows have zero new draw
buffers/targets or kept-stream uploads. P03 graphics row references:
**44060/44346/44632/44918/45360/45646/45932/46218/46626**; a raw timer block is **44346–44365**.
Row percentiles are reported as row ranges, not invented pooled percentiles.

**Integrity and cleanup:** both complete player logs have zero actual refusal/fault/stop, survey,
quarantine/poison, new VUID or device-loss lines. A broad substring scan initially matched seven
Neptunia `default`/`action_default` lines; inspection confirmed these are not faults. The harness
independently reports no anomalies and normal exit. Both image hashes still equal their approved
values, and manifests are unchanged: Tetris
`ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd`, Neptunia
`2ba511e77c1783beeb5e9f5428cc3dfc61c484f4b32efe19385d22a8aca6295e`.
The baseline pixel hash also remains unchanged. At **03:42:59**, all owned project/compiler/
Python processes were gone and bus04 was 0 MiB/0% with no process. No kill was needed. System
Display/nvlddmkm event query since the initial grant preflight returned **zero events**. Exactly
the six granted GPU workloads ran; the GPU grant is released. Only read-only analysis/reporting
followed the completed title commands.

### Unproven — acceptance boundary

Device correctness/reuse/lifetime fixtures and external scene equality now pass. This does not
prove sustained 1080p60, physical gameplay controls, free combat, or title-level cache hit counts.
Tetris's lower FPS and higher per-draw device cost require lead regression disposition before full
P03 performance acceptance. The captures/counters establish workload differences, not a diagnosis
that clears the candidate. No additional run or speculative correction was made under this grant.

### Slips — granted verification

No source/test, main, ledger, push, relink or extra GPU workload change. Foreground commands stayed
within their individual limits; the calendar gap between validation invocations is disclosed.
No automatic retry, validation suppression or assertion weakening. The optional psutil availability
check failed before execution; standard-library PID/output monitoring was used instead.

### Questions — granted verification

No implementation question. Lead decision remains performance disposition of unchanged `42cc98c`
given passing correctness gates, stable tutorial throughput and the active Tetris regression
concern. P04 remains unstarted; any further experiment needs a new explicit grant.

Final pre-commit check at **03:50:09** again found no owned executable/compiler/Python process
and bus04 at 0 MiB/0%. CPU and GPU grants are both released with this handoff. Only this report
is staged; configured identity is unchanged and the attribution footer is omitted as requested.

## One bounded matched Tetris pair — rule recorded before launch

Lead holds P03 performance acceptance while accepting its device correctness. New exclusive
GPU1/bus04 grant: exactly two foreground 240-second tetris-gameplay runs, preserved P02 host first
(`p03-paired-base`), unchanged own P03 host second (`p03-paired-candidate`), 480-second tool bound
each. Same accepted-sampler tetris-slots image; clear inherited PSXRS/VK options. No build/source
change, third run, profile or automatic retry. Stop on new fault/reset/device loss.

**Predeclared selection, independent of FPS:**

1. Infer each run's game-clock offset from at least two readable active captures. The primary
   comparable interval is game seconds **40–80**, selecting complete progress rows whose midpoint
   game clocks lie in that interval. Exclude menus/loading/game-over by captures, never by FPS.
2. Also report the **whole verified active window**: every complete progress row fully between
   the first clearly active gameplay capture and last active capture (or before game-over).
3. Secondary matched-draw subset: within those full active windows, pair rows chronologically
   one-to-one by nearest midpoint game clock, at most **10 seconds apart**, requiring draws/frame
   to differ by **at most 0.25**. Use all qualifying pairs, no FPS ranking; unmatched rows remain
   in the full-window report. If no such pair exists, explicitly report no matched-draw evidence.
4. Sum flips/time and component totals before dividing. Report row distributions, building/device/
   flip and recorded call timings per frame and per draw. Similar game states or draw counts do
   not prove identical shaders/textures/work. No pooled percentile inferred from row percentiles.
5. Record existing harness CPU/GPU load plus read-only GPU clock/P-state and host CPU counter
   samples during each foreground command, with the same sampler on both. Keep outputs outside
   source; do not change clocks/power/priority or wait for low load.

Existing P03 raw rows were re-read before the pair: graphics 988/1035/1082/1129 and gfx10
992/1039/1086/1133. Exact selected totals: 2,117 flips/40.041 s, 70,006 draws, buffer/build/device
34,056/13,635/17,589 ms, gfx10 flips 2,321 ms; CPU 8–9%. Against the specified earlier P02 pair:
FPS -6.856%, draws/frame +3.044%, device/draw +5.656%; batch waits/frame 2.134 versus 2.260 ms.
P03 per-frame buffer/build/device 16.087/6.441/8.308 ms. This is the concern to reproduce, not
evidence that it is already attributed to caching. The earlier Neptunia component saving is useful
but not end-to-end speed proof.

03:54:09 preflight hashes verified: P02 host
`93b76760267b6fcde20cacabe874a0de6a7669924ea04f5a84f3130f3fa19f44`; P03 host
`ec6cbc94db640513420ba34a83222714ff047ea1f01e788e56d35e22a2c993e7`; source image
`986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c`.

### Built — bounded pair

Report only; unchanged P02/P03 hosts above, no build, source/test modification or runtime option.
Exactly two authorized foreground commands ran, with `PYTHONDONTWRITEBYTECODE=1` and cleared
inherited PSXRS/VK variables:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs\target\accepted-p02\target\release\psxrs-build.exe --seconds 240 --label p03-paired-base --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-objects\target\release\psxrs-build.exe --seconds 240 --label p03-paired-candidate --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
```

A foreground temporary wrapper passed those argv unchanged and sampled read-only clocks/counters
about every 10.6 seconds on both runs. It joined its telemetry thread before exiting. Raw samples
are `target/p03-paired-{base,candidate}-telemetry.jsonl`; no harness/source file was altered.

### Tests — pair execution and stop condition

| Output under `build/play/` | Harness / player PID | Route / player result | Whole command |
|---|---|---|---|
| `20261203-035726-p03-paired-base` | 35796 / 34548 | route 129.0 s; 240.7 s, exit0, test_run_used0 | 359.968 s, within 480 s |
| `20261203-040409-p03-paired-candidate` | 34512 / 35752 | route 125.2 s; 240.8 s, exit0, test_run_used0 | 355.968 s, within 480 s |

Both images remained unchanged and both control-pipe quits returned normally. Base has zero
fault/refusal/stop lines. **Candidate has one new import failure despite harness exit0**:

```text
player.out.txt:1168:
lift import failed: library=libSceAgcDriver function=sceAgcDriverSubmitDcb nid=UglJIZjGssM thread=4 caller=0x140a8058f reason=gpu gfx10 submit: the gfx10 buffer at 0x880c00580: PM4 packet at word 1817: gpu present rendered: Vulkan surface capability query failed with VkResult -1000000000
```

`-1000000000` is `VK_ERROR_SURFACE_LOST_KHR`, not device loss. The following report explicitly
marks a Flip and Release **not done**. The error follows the completed 230.084-second progress
block; it has no timestamp. Front log lines 1098–1100 record quit at 240.24/240.27 s and window
closure at 240.28 s. This is consistent with a close/present race, but cross-file ordering does
not prove the error occurred after quit. Do not classify this candidate as fault-free or hide
the error behind result.json's `completed` status. Its primary/full performance rows had already
been emitted before the error line and remain diagnostic measurements, not clean acceptance.

The grant stopped on discovery of that error in the completed command's full-log summary. No
third run, correction or retry followed. At 04:10:29 all owned processes were gone and bus04 was
0 MiB/0%, P8, graphics180/memory405 MHz. Display/nvlddmkm events since pair launch: **zero**.

### Verified — predeclared windows and comparisons

Opened first active captures, sheets 6/7 and individual game-clock captures. Base `059-watch`
(129.2 s) and candidate `057-watch` (125.4 s) still show countdown; they are excluded. Base
`060-watch` at 134.3 s and candidate `058-watch` at 130.6 s show falling pieces at game 00:00:03.
Base `068-watch` at 175.0 s and candidate `066-watch` at 171.2 s both show 00:00:43. Later
candidate `074-watch` at 211.8 s shows 00:01:24; base sheet-7 also provides later clocks. Offsets
are approximately **131–132 s / 127–128 s**, with integer game-clock/capture granularity.

The rule therefore selects primary rows stamped **180/190/200/210 s in each run**, with midpoint
game clocks approximately 43/53/63/73 versus 47/57/67/77. Equal wall selection here is a consequence
of the predeclared rule, not an assumption of equal route completion or identical work.

Whole verified active spans: **134.3–236.0 s base, 130.6–232.2 s candidate**. Candidate's final
237.3-second capture shows a gray-block fill/end transition and is excluded; the preceding active
232.2-second capture is the bound. Every complete row fully inside those spans is retained:
**150/160/170/180/190/200/210/220/230**, nine rows each. Menus/countdown/end transition are not
counted as active gameplay. Different pieces and starfield versus hexagonal backgrounds remain
visible, so equal draw counts still do not prove an identical workload.

Matched-draw subset: **eight pairs**, rows **160 through 230** paired in chronological order.
Each pair is about four game seconds apart and within 0.25 draws/frame. The sole excluded pair
at 150 s differs by **0.2852 draws/frame** (31.5682 versus 31.8534), so it fails the predeclared
threshold; it remains in the whole-window results. No FPS-ranking selection was used.

| Window | P02 base | P03 candidate | Candidate difference |
|---|---|---|---|
| Primary flips / time / FPS | 2,259 / 40.044 s / **56.413** | 2,194 / 40.043 s / **54.791** | **-2.875% FPS** |
| Primary draws/frame | **32.067729** (72,441 draws) | **32.067001** (70,355 draws) | essentially equal |
| Primary device/draw | **0.236689 ms** | **0.248938 ms** | **+5.175%** |
| Whole flips / time / FPS | 5,100 / 90.083 s / **56.614** | 4,966 / 90.092 s / **55.121** | **-2.637% FPS** |
| Whole draws/frame | **32.021765** (163,311 draws) | **32.062626** (159,223 draws) | +0.040861 draws/frame |
| Whole device/draw | **0.236359 ms** | **0.248161 ms** | **+4.993%** |
| Matched flips / time / FPS | 4,528 / 80.083 s / **56.541** | 4,400 / 80.086 s / **54.941** | **-2.830% FPS** |
| Matched draws/frame | **32.079064** (145,254 draws) | **32.089545** (141,194 draws) | +0.010482 draws/frame |
| Matched device/draw | **0.236255 ms** | **0.248523 ms** | **+5.193%** |

**Primary exact raw totals and normalization** (times nested where noted; do not add them):

| Component | Base total ms | P03 total ms | Base / P03 ms per frame | Base / P03 ms per draw |
|---|---:|---:|---|---|
| gfx10 buffers | 33,858 | 33,871 | 14.988 / 15.438 | 0.467387 / 0.481430 |
| Nested building | 13,429 | 13,555 | 5.945 / 6.178 | 0.185378 / 0.192666 |
| Nested device | 17,146 | 17,514 | 7.590 / 7.983 | 0.236689 / 0.248938 |
| gfx10 flips | 2,747 | 2,276 | 1.216 / 1.037 | 0.037921 / 0.032350 |
| Present phase | 661 | 689 | 0.293 / 0.314 | 0.009125 / 0.009793 |
| Batch waits, shown + alone | 5,062 | 4,511 | 2.241 / 2.056 | 0.069878 / 0.064118 |
| sceAgcDriverSubmitDcb calls | 33,875 (2,262 calls) | 33,872 (2,190 calls) | 14.996 / 15.438 | 0.467622 / 0.481444 |
| sceAgcSetCxRegIndirectPatchAddRegisters | 1,087 (342,798 calls) | 1,056 (331,833 calls) | 0.4812 / 0.4813 | 0.015005 / 0.015010 |

Call rows were deduplicated between the same progress line's most/longest lists. Call and graphics
snapshots have slightly different boundaries, so submit-call counts need not equal flips exactly.
These are named emitted call totals, not a fabricated sum over all HLE calls or a profiler.

Whole-window buffer/build/device/flip totals: base **76,122/30,134/38,600/6,176 ms**, candidate
**76,122/30,273/39,513/5,159 ms**. Corresponding ms/frame:
**14.926/5.909/7.569/1.211** versus **15.329/6.096/7.957/1.039**; ms/draw:
**0.466117/0.184519/0.236359/0.037817** versus **0.478084/0.190130/0.248161/0.032401**.
Matched-subset totals: **67,697/26,812/34,317/5,491 ms** versus
**67,677/26,959/35,090/4,584 ms**, with device ms/frame **7.579 versus 7.975**.

Primary distributions: base medians **17.5/17.6/17.7/17.7 ms**, p95 **18.3–18.8**, worst **23.8**;
candidate medians **18.2/18.1/18.1/18.2 ms**, p95 **19.3–19.6**, worst **26.5**.
Whole-window medians/p95/worst: base **17.4–17.7 / 18.3–18.8 / 24.3 ms**; candidate
**17.6–18.2 / 18.9–19.8 / 30.2 ms**. These are row distributions, not pooled percentiles.
Matched subset retains base **17.5–17.7 / 18.3–18.8 / 24.3**, candidate
**17.6–18.2 / 19.0–19.8 / 30.2 ms**.

Traceability: both runs' primary graphics rows **911/958/1005/1052**; whole graphics rows
**770/817/864/911/958/1005/1052/1099/1146**, with gfx10 four lines after each. Read-only analysis
uses the existing progress parser for phases plus direct raw gfx10/call rows. The independent
full-log scan still records the candidate failure, regardless of window selection.

**Load/clock observations, not a hardware diagnosis:** the harness sampled active CPU load
**8–9% base / 9–11% candidate**. Extra read-only samples over verified active captures:
GPU graphics **1530–1612 / 1492–1590 MHz**, memory **810 MHz both**, **P5 both**, GPU utilization
**14–16% / 13–16%**, memory **760 MiB both**. Windows ProcessorInformation reported nominal
ProcessorFrequency **3366 MHz** and PercentProcessorPerformance **96** for both active sample
sets; these are aggregate Windows counters, not a per-core effective-frequency measurement.
Sampled CPU utility was **7–9% / 9–14%**. The same telemetry ran on both; no clock/power/priority
change or quiet-machine wait occurred. The modest observed clock/load differences do not establish
hardware as the cause, and are not used to dismiss the measured per-draw disadvantage.

### Unproven — decision and one bounded code proposal

**The device/draw disadvantage reproduced above 3%, even with matched draw counts.** The original
6.86% FPS gap narrowed to about 2.9%, but the repeated ~5.2% device/draw increase is evidence
against explaining the entire concern by one extra draw/frame. Background/shader/texture state
and CPU load still differ; this is not an isolated causal proof. Keep P03 held for a bounded
code-local correction decision and the new surface-loss finding, rather than another title loop.

Concrete next candidate, **proposed only, not implemented**: specialize the small image-owned
view cache with a last-hit **resident index and full-key equality** before a bounded 32-entry
lookup, retaining the current mutex and LRU eviction semantics. A compact resident-entry vector
can avoid a full HashMap hash/probe for repeated one/few-view images without an extra owning hot
Arc or a pinned entry outside the 32-key bound. Capacity zero/one, old leases, fallible creation,
creation counters and view-before-parent drop behavior must continue passing unchanged tests.
Limit changes to view retention and its focused tests; leave sampler ownership, image contents,
descriptors and synchronization alone. This is a hypothesis to test, not a promised 5% recovery.

Source evidence: `resources/view_cache.rs:50–62` locks on every lookup and calls
`Kept::get_or`; `services/kept.rs:68–72,91–101` performs HashMap lookup/full-key hashing and clones
the Arc on every hit. `ViewKey` is fixed-size; **there is no established heap allocation on a hit**.
The sampler path also hashes and clones but the Arc is the accepted lifetime lease; removing it
is not an acceptable shortcut. The proposed bounded lookup targets identifiable added CPU work,
without pretending its isolated cost was measured by this pair. Require focused CPU policy/key/
lifetime tests and a separately granted existing device-fixture comparison before title acceptance;
no new profiling run or extra feature has been launched here.

The separate surface-loss hypothesis has source support: `front/.../commands.rs:113–118` sets
closing, calls `quit_requested`, then immediately destroys the HWND; `gpu/.../present/swapchain.rs:
75–82` queries surface capabilities during present and propagates failure. These paths were not
changed by P03. Review producer-stop/window-destruction ordering under its own brief; do not hide
SURFACE_LOST or count its unexecuted Flip/Release as success. Exact cross-thread timing remains
unproven, so this report does not declare the new failure harmless or definitively preexisting.

### Slips — bounded pair

No extra GPU run, retry, build, source change, main/push/ledger edit or automatic optimization.
Both foreground commands completed within bounds, including reports; total command time was
**715.936 s (11.93 minutes)**. Source/host hashes were unchanged between runs and after both;
manifest stayed `ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd`.
The new error was discovered by the full-log summary after the player closed, then the grant
was stopped. It is explicitly retained in the report; no clean-run claim is made for candidate.

### Questions — bounded pair

Lead disposition requested: a single scoped view-cache lookup correction versus retaining the
held candidate, plus ownership of the surface-loss/close-order finding. No third title run is
proposed. P04 remains unstarted and must branch only from accepted main after P03 disposition.

Final pre-commit check **04:21:07**: no owned player/harness/telemetry/compiler process; bus04
0 MiB/0%, no retained workload. Grant released. Only this report is committed on the wave branch,
using configured identity and no attribution footer.

## CPU correction brief before code — image-view last-hit lookup

Base `e3768ad`, same worktree/branch. Exclusive CPU grant only; no GPU/window/title execution,
including idle devices. One bounded image-view retention correction; no host/surface, sampler,
descriptor, renderer policy or P04 change. Surface-loss remains a separately reported finding.

Source decision: `Kept` exposes only key-based access; an external hot Arc would duplicate cache
ownership and bypass its LRU updates, while calling `Kept::get` still pays the hash lookup.
It cannot safely provide this fast path without changing generic internals. Leave `Kept` unchanged
and use a view-only resident vector, ordered LRU -> MRU, under the existing mutex. The last-hit
resident index is **derived as len-1**, not stored as an independently stale index. Revalidate the
FULL key at that current slot under lock and clone its current owner. Cold hits move the resident
to the MRU end; misses create before evicting the oldest. This single recency representation avoids
duplicate LRU/generation state and has no pointer/index token outside the lock. Capacity 0 returns
an uncached owner, capacity 1 replacement and reset invalidate the derived index automatically.

Expected files: `resources/view_cache.rs`, focused `resources/tests/view_*` tests and this report;
view key fields/emission and allocation ownership remain authoritative. Keep 32 retained owners,
all draw leases, failure behavior and parent-before-memory teardown. Hot hits remove full-key
hashing/probing and recency-counter writes; they retain the mutex, full Eq and one Arc clone.
No claim that HashMap hits allocated, or that this alone explains the measured ~12 us/draw gap.

CPU proof: every key-field mutation, actual hot/cold/miss comparison counts, exact LRU ordering,
capacity 0/1/32, slot replacement/reset, create failure, old leases and normal drop order. Compare
policy traces with the previous Kept-backed algorithm at the real view driver boundary. Optionally
run one bounded CPU old/new hit microcomparison (at most 5 s each); no title extrapolation.
Run fmt/clippy, focused CPU cases, all-test-target compilation and the full workspace milestone
because production code changes. Report actual CPU execution separately from opt-in early returns.

### Built — CPU correction

Implemented the scoped view-only resident lookup in `resources/view_cache.rs` (129 lines).
Private `Residents` owns at most 32 `(ViewKey, Arc<ImageView>)` entries in LRU -> MRU order;
the existing `Views` mutex protects the entire lookup/create/retain operation. Generic `Kept`
is unchanged. No external hot Arc, independent recency table or stored stale index was added.

The actual hot index is `entries.len().checked_sub(1)`, derived afresh under the lock. The key
at that slot is compared using unchanged full `ViewKey::Eq`, then the CURRENT slot's Arc is
cloned. No old key/value snapshot is consulted. Thus reuse of a numeric slot after eviction is
generation-safe without a second generation counter: the key and owner are fetched together
from the current resident. Empty/reset/capacity-zero caches have no index; cold-hit movement or
replacement changes the final slot before the lock is released.

| Path | Mechanical work now | Work removed / tradeoff |
|---|---|---|
| Repeated MRU hit | mutex, one full-key equality, one Arc clone | no full-key hashing/probe or LRU counter writes; MRU order already correct |
| Other resident hit | full hot-key check, bounded search, move entry to MRU, one Arc clone | no hashing; up to 32 total key comparisons and at most 31 entry moves |
| Miss | bounded key checks, real create, success counter/Arc owner; evict oldest if full | bounded vector movement replaces HashMap insertion/oldest scan; failed create changes no residency |
| Capacity zero | real creation, returned owner only | no retained entry or last index |

No heap allocation was established on the previous HashMap hit, and no allocation saving is
claimed there. Both hot paths retain synchronization and draw leases. New vector storage grows
only while filling on misses; a cold hit removes/reinserts within existing capacity. Mixed-key
performance can differ from repeated-hit performance, so the bounded scan is an explicit tradeoff.

Files changed: `resources/view_cache.rs`, test module wiring in `resources/tests/view_cache.rs`,
new `resources/tests/view_residents.rs` and `resources/tests/view_policy.rs`, plus this report.
View keys/emitted creation inputs, allocation ownership, samplers and grouped writes were not
changed. Production ImageView Drop still destroys the view before releasing its parent Arc.

### Tests — CPU correction

All PSXRS/VK variables were cleared before command groups. Actual foreground results:

| Exact command | Result |
|---|---|
| `cargo test -p gpu --lib resources::view_ -- --nocapture --test-threads=1` | **9 passed**, 0 failed; 1 CPU microcomparison ignored by default; 0.07 s execution |
| `cargo test -p gpu --lib view_residents_cpu_hit_microcomparison -- --ignored --nocapture --test-threads=1` | **1 passed**, CPU only; 0.50 s execution |
| `cargo fmt --all` then `cargo fmt --all --check` | exit0 |
| `cargo clippy --all-targets -- -D warnings` | exit0 |
| `cargo test --workspace --all-targets --no-run --quiet` | exit0; all test targets compile |
| `cargo test --workspace --quiet` | **2,469 reported passed, 0 failed, 10 ignored**, exit0, 34.245 s; style gate included |
| `git diff --check` | exit0 |

**Five new regular CPU cases plus one explicitly selected CPU microcomparison** were added.
The focused regular filter includes four existing key/cache cases. Workspace totals include
repeated source tests and opt-in device/window early returns; they are not a count of distinct
executed GPU behaviors. The microcomparison remains ignored in the default workspace gate.
No Vulkan/window/title path or GPU timing was executed. Unchanged Python scripts were not rerun.

New counter/policy assertions actually exercised:

- After warming 32 residents, 1,000 same-key gets perform exactly **1,000 hot full-key checks,
  zero cold checks, zero creates**, retaining 32 entries. A cold hit to the oldest adds one hot
  and one cold check, moves it to MRU, and the next access uses only the hot check. The subsequent
  miss evicts the correct other key, not the promoted key.
- Every one of the **12 individual view fields** (flags/type/format/four channels/aspect/two
  mip fields/two layer fields) is mutated through capacity-one hot lookup. Each mutation misses;
  returning to the original key creates a new owner rather than recovering a stale old lease.
- Capacity zero/one, reset, replacement and failed creation preserve old leases and exact LRU.
  Failed creation does not increment the success counter or evict the MRU/LRU entries.
- Eight concurrent first users plus 800 hits yield **one created owner, 807 hot checks, zero
  cold checks**. Dropping the cache does not destroy the leased view/parent; dropping final leases
  produces the observed **view -> image -> memory** event order.
- **8,000 deterministic steps**, 2,000 at each capacity 0/1/2/32, compare the actual new cache
  against the prior mutex+unmodified-Kept algorithm using identical inert-driver create failures
  and retained leases. Returned handle identity, successful create count, live-handle sets and
  final normal release counts match at every step. This checks LRU behavior, not a second
  implementation used by production. Existing 1,000 replacement/eviction lifetime cases also pass.

### Verified — bounded CPU evidence and ownership

The microcomparison warmed 32 inert views and repeatedly requested the last key. Both arms used
the same uncontended mutex shape, full key input, one returned/dropped Arc and no further driver
creation. Previous: **370,000 gets / 250.5317 ms = 677.11 ns/get**. New resident path:
**2,035,000 gets / 250.0997 ms = 122.90 ns/get**. Both retained exactly 32 successful creates.
Each arm stayed far below the 5-second authorization. This is a single **debug/test-profile,
CPU-only repeated-hit** sample, including test counters on the new path, not release-driver or
title performance. No repeat, mixed-key timing series or GPU comparison was launched.

There is one resident owner per cached key, no extra hot owner outside the bound. A cache miss
creates successfully before eviction; eviction releases only cache ownership. Cold-hit movement
moves the resident Arc without releasing its view. The immutable parent allocation still owns
no cache, so the accepted view/parent ownership remains acyclic. Access and creation remain under
one mutex; test reset requires exclusive `&mut Views`. No new unsafe code was introduced.

At 04:34:30 the CPU boundary sample was 0%; no quiet-machine wait was used. At 04:38:46 no owned
worktree/compiler/cargo/Python process remained. All verification ran foreground under the CPU
grant; no GPU availability probe, device initialization, game launch or reset/wait test ran.

### Unproven — performance cause and separate surface-loss follow-up

This correction has CPU policy/lifetime evidence only. The observed ~554 ns/debug hot-get
difference cannot be mapped to the prior **~12 us/draw** gap without release/title lookup counts
and a newly granted comparison. Cold scans, actual hit distribution and real driver performance
remain unmeasured. P03 performance stays held; prior device results belong to pre-correction
`42cc98c`, while its fixtures have only been recompiled/early-returned for this correction.

Surface loss remains separate and unresolved. `BATCH.md:1421–1426` records the same surface
capability-query `VK_ERROR_SURFACE_LOST_KHR` after an earlier manual close; this makes a preexisting
issue **possible**, not proof of the timing/cause of the current occurrence. Current evidence:
paired candidate `player.out.txt:1168` is untimestamped, after the 230.084 s block; its front
`run.log:1098–1100` records ctl quit at 240.24 s, quit handling at 240.27 s and closure at 240.28 s.
Occurrence after quit is still **UNPROVEN**.

Separate P07 follow-up should correlate monotonic timestamps and thread/order for:
`front/src/services/platform/commands.rs:113–118` (closing store -> quit_requested -> DestroyWindow)
and `gpu/src/services/platform/present/swapchain.rs:75–82` (surface-capability query/error), plus
producer-stop acknowledgement and window/surface teardown. Establish whether a producer can still
enter present after the HWND is destroyed; preserve completion semantics and report failures rather
than suppressing SURFACE_LOST or counting the unfinished Flip/Release as success. No such tracing
or incidental host/surface fix was added here.

### Slips — CPU correction

None identified. Scope was recorded before code; source stayed within the authorized view cache
and focused tests. No generic cache modification, broad renderer rewrite, GPU run, main/push/ledger
edit or unrelated feature. Initial and final compile/test gates passed without weakening checks.

### Questions — CPU correction

None blocking the bounded correction. Lead review should assess the single resident-order/LRU
representation and bounded cold-scan tradeoff before any new GPU grant. P03 remains held and P04
unstarted; this report does not self-authorize further comparisons.

Final pre-commit process check at **04:43:11** found no owned build/test process. The CPU grant
is released with the committed handoff after foreground Git exits; no GPU grant was used.

## Corrected candidate final bounded GPU grant — scope before execution

Lead reviewed `fe7760e`. Exclusive CPU/sole GPU1 PCI04 grant, maximum three GPU workloads:
`objects_device_` (four cases), then external-baseline `device_batch_scenes`, each 180 seconds
with Khronos validation; only if both pass, build the corrected release host and run exactly
one existing foreground Tetris 240-second scenario, label `p03-corrected`, 480-second tool bound.
No retry, third title comparison, relink, game build, incidental P07 fix or source change.

Predeclared title rule stays identical to the bounded pair: infer game-clock offset from at
least two readable captures; primary rows have midpoint game times **40–80 s**. Whole active
window includes every complete progress row fully between first clearly active and last active
captures, excluding countdown/menu/game-over by images only. Against the last P02 base
`20261203-035726-p03-paired-base`, also pair all qualifying chronological nearest-game-clock
rows (<=10 s apart, <=0.25 draws/frame difference), without FPS ranking. Report primary, whole
and matched subsets, not just favorable rows. Baseline primary 56.413 fps / 0.236689 ms per draw;
whole 56.614 fps. Candidate FPS target is within 3% of baseline; no isolated causal claim.

Stop on new VUID/assertion/device loss/reset. Retain any surface-loss error and quit-ordering
uncertainty explicitly. This grant has no corrected PS4 title run: final PS4 regression remains
owed if merging, despite shared-renderer pixel checks and earlier healthy tutorial runs.

Initial 04:46:33 preflight: bus04 0 MiB/0%, graphics180/memory405 MHz, P8, no listed owner game
or project/compiler/Python process. Layer manifest API1.4.363; approved baseline pixel, P02 host
and source image hashes verified. Availability and process cleanup will be checked per command.

### Built — corrected final verification

Source remained `fe7760e`; report-only changes during this grant. After both device gates passed,
`cargo build --release -p cli --bin psxrs-build` passed at 04:48:16 in **10.414 s**. Corrected host
SHA-256: `de8468eef72d5ffb25f09d41d458323982de5b4af7ab0bec85eb28dff1c075ca`.
No relink/game build, source correction, retry or extra comparison was performed.

### Tests — corrected cache on the device

Cleared inherited PSXRS/VK variables before each group. Validation commands used
`PSXRS_VULKAN=1`, `VK_LAYER_PATH=D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin`,
`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`; manifest API1.4.363 and DLL verified present.
The second command alone set `PSXRS_BATCH_PIXELS_IN`; OUT remained unset.

```powershell
cargo test -p gpu --lib objects_device_ -- --nocapture --test-threads=1
$env:PSXRS_BATCH_PIXELS_IN='D:\Projects\psxrs-x6\target\p02-baseline-pixels.bin'
cargo test -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
```

| Local launch | Result | Owned cargo -> cargo -> test PIDs |
|---|---|---|
| 04:47:19 | **4 passed**, 3.93 s; no validation message | 29912 -> 35076 -> 16248 |
| 04:47:41 | **1 passed**, 17.12 s plus 3.68 s compile; known 04441 twice | 33904 -> 18348 -> 33628 |

Both exited 0 within 180-second enclosing limits. Every printed device placement was bus04.
Before each launch and after completion: bus04 empty, no owner game and previous owned processes
gone. No new VUID/assertion/device loss/reset occurred. Exactly two validation workloads ran.

New resident-cache behavior passed the unchanged real-device assertions: **1,000 stable draws**
reuse one sampler and sampled view, with grouped descriptor updates; **1,000 replacement/eviction
cycles** check pixels and queued parent leases, normal releases of **3,000 samplers / 4,000 views /
2,000 parents**, and four outputs at shutdown. The independent one-shot fixture passed **32
byte-equal draws** and 32 normal sampler/view creates/destroys. Part-image view reuse still
recopied changed pixels. These are corrected-code results, not inherited CPU/debug timing claims.

The **300 scenes x40 draws** matched every approved baseline byte and their own together-versus-
alone output. Baseline SHA-256 before/after:
`5a4413db914042ce2dbed5ed47a41f94c1f291662cf2676ad4dcf90be9d4e98c`.
The only validation errors were **two `VUID-VkImageViewCreateInfo-image-04441`** messages for
transfer-only presenter images, the existing baseline debt. No globally validation-clean claim.

### Verified — one corrected Tetris run

After clearing PSXRS/VK variables again, with `PYTHONDONTWRITEBYTECODE=1`, exact foreground argv:

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-objects\target\release\psxrs-build.exe --seconds 240 --label p03-corrected --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
```

Used the existing foreground telemetry wrapper and unchanged routes/harness. Output:
`build/play/20261203-044858-p03-corrected`; harness PID **32972**, player **36664**. Route complete
**148.3 s**; player **240.9 s, exit0**, normal quit, **test_run_used0**, unchanged image. Whole
foreground command including reports/telemetry: **363.812 s**, within 480 s. It produced **11,489
total frames and 88 captures**; that total includes startup/menus and is not an active FPS sample.
No timeout, replay or extra title run. Raw clocks: `target/p03-corrected-telemetry.jsonl`.

**Whole-log outcome:** zero actual refusal/fault/stop/survey/quarantine/poison/device-loss lines,
and no surface-loss occurrence in this run. Normal exit alone was not used as proof: the complete
player log was scanned independently. Previous surface-loss evidence is retained, not declared
fixed or proven after quit. System Display/nvlddmkm events during this grant: zero.

**Window selection from captures, not FPS:** `070-watch.png` at 148.6 s is countdown and excluded.
`071-watch.png` at 153.7 s shows active game 00:00:03; `079-watch.png` at 194.4 s shows 00:00:43;
`088-watch.png` at 240.0 s shows a falling piece at 00:01:29. Inspected these 1920x1080 images and
sheets 7/8; no menu/game-over in the selected span. Game-clock offset is about **151 s**, versus
about **131–132 s** for the retained P02 base. Different board/pieces and striped versus starfield
background remain visible; this is not deterministic identical-workload evidence.

- Primary rule selects corrected rows **200/210/220/230 s** (midpoint game clocks about 44/54/64/74),
  versus baseline **180/190/200/210 s**. The default scenario [300,590] window is not used.
- Whole active span is **153.7–240.0 s**, yielding all seven complete corrected rows **170–230 s**;
  baseline retains its nine complete rows **150–230 s**. The durations differ because this run's
  route finished later; neither run's whole window is trimmed for better FPS.
- Six chronological matched-draw pairs qualify: baseline **160/170/180/190/200/210** -> corrected
  **180/190/200/210/220/230**. Midpoint game clocks differ by roughly 0.05–0.09 s and draw counts
  differ by <=0.25/frame. Baseline150/corrected170 differs by **0.4823 draws/frame** and fails the
  threshold; both remain in whole-window results. Later base rows have no unused clock-matched
  corrected partner. No FPS-ranked subset or additional run was selected.

Read-only standard summaries:

```powershell
py scripts/play.py summary build/play/20261203-044858-p03-corrected 200 240
py scripts/play.py summary build/play/20261203-044858-p03-corrected 170 240
```

| Comparison | Last P02 base | Corrected P03 | Difference |
|---|---|---|---|
| Primary flips / elapsed / FPS | 2,259 / 40.044 s / **56.413** | 2,213 / 40.036 s / **55.275** | **-2.017% FPS** |
| Primary draws/frame | **32.067729**, 72,441 draws | **32.089923**, 71,015 draws | +0.022194 draws/frame |
| Primary device/draw | **0.236689 ms** | **0.242949 ms** | **+2.645%** |
| Whole flips / elapsed / FPS | 5,100 / 90.083 s / **56.614** | 3,884 / 70.065 s / **55.434** | **-2.085% FPS** |
| Whole draws/frame | **32.021765**, 163,311 draws | **32.071318**, 124,565 draws | +0.049553 draws/frame |
| Whole device/draw | **0.236359 ms** | **0.242363 ms** | **+2.540%** |
| Matched flips / elapsed / FPS | 3,398 / 60.064 s / **56.573** | 3,329 / 60.059 s / **55.429** | **-2.022% FPS** |
| Matched draws/frame | **32.060330**, 108,941 draws | **32.074797**, 106,777 draws | +0.014468 draws/frame |
| Matched device/draw | **0.236321 ms** | **0.242374 ms** | **+2.562%** |

**Primary raw components**, normalized by total flips and total draws, not averaged row rates:

| Component | P02 / corrected totals ms | P02 / corrected ms/frame | P02 / corrected ms/draw |
|---|---|---|---|
| gfx10 buffers | 33,858 / 33,632 | 14.988 / 15.197 | 0.467387 / 0.473590 |
| Nested building | 13,429 / 13,248 | 5.945 / 5.986 | 0.185378 / 0.186552 |
| Nested device | 17,146 / 17,253 | 7.590 / 7.796 | 0.236689 / 0.242949 |
| gfx10 flips | 2,747 / 2,634 | 1.216 / 1.190 | 0.037921 / 0.037091 |
| Present phase | 661 / 771 | 0.293 / 0.348 | 0.009125 / 0.010857 |
| Batch waits | 5,062 / 4,836 | 2.241 / 2.185 | 0.069878 / 0.068098 |
| sceAgcDriverSubmitDcb | 33,875 / 33,636 | 14.996 / 15.199 | 0.467622 / 0.473646 |
| sceAgcSetCxRegIndirectPatchAddRegisters | 1,087 / 1,070 | 0.4812 / 0.4835 | 0.015005 / 0.015067 |

Submit-call counts are 2,262 / 2,219; Cx-register call counts 342,798 / 336,281. These independent
snapshots need not equal graphics counts exactly. Nested components must not be added together.
Corrected primary batches: **2,213 target-shown + 26,556 alone**; GPU times **1,392 + 791 ms**,
waits **1,788 + 3,048 ms**. Zero new targets/draw buffers/kept uploads in these rows. Title logs
do not directly expose cache hits/creates; dedicated fixtures establish reuse, not title hit rates.

Corrected whole buffer/build/device/flip totals: **58,842/23,182/30,190/4,607 ms**;
ms/frame **15.150/5.969/7.773/1.186**, ms/draw **0.472380/0.186104/0.242363/0.036985**.
Matched corrected totals: **50,436/19,867/25,880/3,945 ms**; ms/frame
**15.150/5.968/7.774/1.185**, ms/draw **0.472349/0.186061/0.242374/0.036946**.
The corresponding matched base totals are **50,768/20,094/25,745/4,120 ms**; ms/frame
**14.941/5.913/7.577/1.212**, ms/draw **0.466014/0.184448/0.236321/0.037819**.

Primary medians: P02 **17.5/17.6/17.7/17.7 ms**, corrected **18.0/18.0/17.9/18.0 ms**;
p95 ranges **18.3–18.8 / 19.2–19.3 ms**, worst **23.8 / 24.1 ms**. Whole corrected median/p95/
worst ranges **17.7–18.0 / 19.0–19.3 / 25.0 ms**, versus base **17.4–17.7 / 18.3–18.8 / 24.3**.
Matched corrected ranges are **17.7–18.0 / 19.0–19.3 / 25.0**, base
**17.5–17.7 / 18.3–18.8 / 24.3 ms**. These are row distributions, not pooled percentiles.
Corrected primary graphics lines **944/991/1038/1085**, gfx10 **948/995/1042/1089**;
whole graphics lines **803/850/897/944/991/1038/1085**, matched omits 803. Baseline row references
remain recorded in the preceding pair section.

**Load/clocks:** corrected active harness CPU **7–8%**, versus base **8–9%**. Read-only active
GPU samples **1492–1612 MHz graphics**, **810 MHz memory**, **P5**, **14–16%**, **760 MiB**;
base **1530–1612 MHz**, 810 MHz/P5, 14–16%, 760 MiB. Windows nominal ProcessorFrequency 3366 MHz,
PercentProcessorPerformance **94–96 corrected / 96 base**; this is not per-core effective frequency.
Sampled CPU utility **7–13% corrected / 7–9% base**. No clock/power/priority change or added quiet
wait. These observations are disclosure, not a hardware explanation for the difference.

### Unproven — decisive disposition

**Recommend retaining corrected P03 and clearing its PS5 performance hold.** The corrected
candidate meets the explicit within-3% FPS target in primary, whole and matched-draw comparisons;
the residual device/draw difference is also below 3% in all three. Device/lifetime/independent-
sampling and baseline scene gates pass on corrected code. No further PS5 A/B loop or speculative
cache change is warranted by this grant's results; dropping the view cache is not recommended.

This is acceptance evidence for the bounded foundation, not a causal FPS-gain claim or 60-fps
proof. Backgrounds, input state and load differ; the CPU debug 677->123 ns result is not the title
measurement. Compared with the earlier matched pair the >5% device/draw concern narrowed, but
this run does not isolate that entire change to the last-hit path.

**Final corrected PS4 title regression remains owed before full merge acceptance**, as the lead
specified. Earlier PS4 tutorial runs used the pre-correction cache. Shared renderer pixel checks
are useful cross-console protection, not proof of both guest title paths or actual free combat.
Keep that single acceptance item explicit; do not reopen PS5 diagnosis or start P04 before the
lead's accepted-main disposition. The earlier surface-loss finding likewise remains for separate
P07 follow-up; non-recurrence here does not prove it fixed or establish prior quit ordering.

### Slips — corrected grant

None. Exactly the three authorized GPU workloads ran, within individual bounds. No retry, game
build/relink, source change, GPU0 workload, main/push/ledger edit or incidental surface fix.
Source image/manifest, external baseline pixels and preserved P02 host hashes were reverified
unchanged. The corrected host hash also remained unchanged after the title run. At **04:55:54**
all owned processes had exited and bus04 was 0 MiB/0%, graphics180/memory405 MHz, P8; no kill needed.
GPU work is complete and the grant is released; subsequent work is read-only analysis/reporting.

### Questions — corrected grant

No implementation question. Lead decision: retain this corrected foundation, finish the explicitly
owed corrected PS4 regression under its own grant, then merge/dispose and move to the next planned
implementation from accepted main. No additional PS5 comparison is proposed.

Final pre-commit check **05:01:54** again found no owned player/harness/compiler/Python process
and bus04 at 0 MiB/0%. CPU and GPU grants are released. Only this report is committed on the wave
branch with configured identity and no attribution footer.

## Final corrected PS4 checkpoint — one-run grant

Lead accepted the corrected PS5 within-3% gate without an isolated-gain claim. Authorizes only
one existing foreground neptunia-battle run, 360 seconds / 600-second tool bound, corrected
`fe7760e` host, label `p03-corrected-neptunia`. No build/CPU gate, relink, source change, retry or
concurrent workload. Clear inherited PSXRS/VK options; use unchanged isolated silent/no-focus
harness. Expected state is tutorial Basic Controls 1, page 1/5, not free combat. Select 260–350 s
only if captures confirm that checkpoint throughout; otherwise use a captured stable interval
of at least 120 frames and disclose the changed state/window. Stop on new fault/reset/device loss.

05:04:25 preflight: bus04 0 MiB/0%, no project/compiler/Python process. Host SHA-256
`de8468eef72d5ffb25f09d41d458323982de5b4af7ab0bec85eb28dff1c075ca`; preserved image
`09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5`; manifest
`2ba511e77c1783beeb5e9f5428cc3dfc61c484f4b32efe19385d22a8aca6295e`, all verified before launch.

### Built

Report only; existing `fe7760e` release host above. No build, source change or retry.

### Tests

Cleared all inherited PSXRS/VK options, no validation layer for this performance run,
`PYTHONDONTWRITEBYTECODE=1`. Exact sole foreground command (600-second tool bound):

```powershell
py scripts/play.py neptunia-battle --source D:\Projects\psxrs\target\accepted-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-x9-objects\target\release\psxrs-build.exe --seconds 360 --label p03-corrected-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Run `build/play/20261203-050459-p03-corrected-neptunia`, player PID **36564**: route complete
**210.7 s**, result **361.0 s, exit0**, normal quit, **test_run_used0**, unchanged image. Harness
and report finished within the enclosing bound. **14,806 total frames, 83 captures**; total
frames include startup/story. The unchanged silent/no-focus harness verified bus04 by log and
nvidia-smi and performed its normal availability checks. No concurrent build/CPU gate occurred.

### Verified

Inspected 1920x1080 `061-watch.png` (247.6 s), `063-watch.png` (257.9 s), `081-watch.png`
(349.4 s), plus sheet-1: **Basic Controls 1 / Normal Attack / page 1/5**, not free combat.
These bracket all selected complete rows. Same visible checkpoint and **293 draws/frame** in
all three runs, but no deterministic/pixel-identical scene match is claimed.

Compared the same nine progress rows ending near **260 through 340 s**, all after the actual
tutorial capture and totaling **1,350 frames**, well above 120. Read-only command:

```powershell
py scripts/play.py summary build/play/20261203-050459-p03-corrected-neptunia 260 349.999
```

The parser's upper endpoint is inclusive: this run has an exact 350.000 s stamp, unlike the
older runs' slightly later stamp. Using 349.999 preserves the same nine-row comparison rather
than accidentally including a tenth row. For transparency, inclusive 260–350 gives 1,500 flips /
100.264 s = 14.9605 fps; the nine-row result below is not an FPS-selected subset.

| Metric | P02 | Earlier P03 | Corrected P03 |
|---|---:|---:|---:|
| Flips / elapsed | 1,350 / 90.236 s | 1,349 / 90.303 s | **1,350 / 90.238 s** |
| FPS | 14.9608 | 14.9386 | **14.9604** |
| Draws/frame | 293 | 293 | **293** |
| Row medians, ms | 66.6–66.8 | 66.6–66.9 | **66.6–66.8** |
| Row p95 range / worst, ms | 68.2–69.2 / 81.0 | 70.2–73.6 / 83.9 | **68.7–70.5 / 83.7** |
| Submit, ms/frame | 45.268 | 40.157 | **39.724** |
| Programs, ms/frame | 2.928 | 3.053 | **2.983** |
| Reads, ms/frame | 17.738 | 17.916 | **17.559** |
| Batches phase, ms/frame | 14.095 | 9.867 | **10.052** |
| Device setup, ms/frame | 2.640 | 1.610 | **1.516** |
| Batch waits, ms/frame | 14.038 | 9.807 | **10.000** |

Corrected raw totals: **395,550 draws**, submits **53,627 ms**, programs **4,027 ms**, reads
**23,704 ms**, batches **13,570 ms**, device setups **2,046.0 ms**. Batch counts **12,150 EOP +
1,350 full**; GPU spans **5,850 + 5,775 ms**, waits **7,456 + 6,044 ms**. Device setup is
**0.005173 ms/draw**. Nested timers are not summed together. No new targets/draw buffers or
kept-stream uploads in this interval. Raw graphics references in player.out.txt:
**44065/44351/44637/44931/45367/45653/45939/46225/46667**. Percentiles are row ranges, not pooled.
Observed checkpoint CPU **14–15%**, GPU1 approximately **10–18%**, **1,064 MiB**.

Full-log scan: **zero** refusal/fault/stop/survey/quarantine/poison/device-loss/surface-loss lines.
No Display/nvlddmkm event during the grant. Host, image and manifest hashes were reverified equal
to the preflight hashes. At **05:12:09** all owned player/harness/Python/compiler processes were
gone and bus04 was **0 MiB/0%**; no process needed termination. **Grant released.**

### Unproven

The corrected PS4 checkpoint shows no throughput regression against P02/earlier P03; tails remain
broader than P02's recorded rows. Component reductions are useful evidence, not an isolated causal
FPS gain. This completes the explicitly owed corrected tutorial regression check, not free-combat,
physical-control or sustained 60-fps acceptance. Previous surface-loss uncertainty remains for P07.

### Slips

None. Exactly one authorized run, with no retry, build, source change or extra GPU workload.

### Questions

None. Recommend lead integration of corrected P03 on the accepted gates and this final checkpoint;
P04 awaits the lead's accepted-main base. No further diagnostic run is proposed.
