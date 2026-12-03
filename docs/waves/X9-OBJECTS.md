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
