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
