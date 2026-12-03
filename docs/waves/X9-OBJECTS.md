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
