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
