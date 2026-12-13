# FLMAC-KEPT-HIT — single recorder texture lookup

## Plan before code

`psxrs-flmac-verify`, `flmac-kept-hit`, `4822b15a` (traced production
source, no stage-read changes). `4f1afc80:docs/waves/FLMAC-STEADY.md`
found 277/47 weighted ms per flip under `Textures::image`, 151 samples
during recorder-envelope gaps. Not a saving estimate.

* Restrict the shortcut to one already-kept texture at or below the
  byte limit. Release completed uploads first, then count and apply the
  existing identity-checked hit once. No new or batch shortcut. Compare
  against the old single-via-batch path, including a failed release,
  stale/replaced entries, eviction, stamp, use order and ownership.
* Files: `crates/gpu/src/services/platform/render/{textures,texture_room,
  texture_batch}.rs` as needed and focused test siblings. Use test-only
  accounting for eligibility, vector allocations and lock acquisitions.
  Separate CPU evidence from device-only obligations and live hit rates.
* CPU gates per docs/14, sequential 600 s each, no GPU or dump opt-ins.
  Reject on semantic differences. Require a later matched same-base
  timing grant before any gameplay claim.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib kept_texture
cargo test --locked -p gpu --lib texture_room
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

## CPU result

`Textures::image` admits only `TextureBytes::Kept` with `bytes <= limit`.
`single_use` runs `uploads.release_done()` before incrementing uses; a
failure returns that error before measurement, locking or cloning. A
decline leaves the entire operation, including release, to `images`.
On success the same kept-image function as the batch measures `Same`
once, updates stamp and LRU only on matching `Arc` identity, and returns
the draw's own image even on eviction/replacement. `Held<I = Image>`
allows CPU identity tests without constructing Vulkan objects. No cache
size change: `make_room` could take its lock but never enter its loop
on this branch. Over-budget includes a lone oversized survivor.

`tests/kept_texture.rs` uses CPU `Arc` payloads and the production
admission, reuse and lock helpers against a reproduction of the old
single kept branch. Five eligible uses: current, stale after equal-content
replacement, replacement with stamp then without, and an evicted lookup.

| Operation | Original CPU reference | Candidate CPU helpers |
|---|---:|---:|
| Successful releases / use increments | 5 / 5 | 5 / 5 |
| Comparison sites / source bytes | 5 / 80 | 5 / 80 |
| Nonempty batch `found` vector allocations | 5 | 0 |
| Cache-map lock acquisitions | 10 | 5 |

Returned identity, ownership after drop, stamp, use and oldest-entry
history agree. Injected release errors below/at limit left use and
operation counts unchanged. Above limit the callback was not consumed.
`tests/texture_room.rs` includes source cost, exact fit and saturated
cost. No pre-existing correctness failure claimed. Thread-local counters
are `cfg(test)` only. They count a specific nonempty `Vec::with_capacity`
site, not all allocator traffic; no assumption about `collect` reuse.
The CPU oracle is not a device measurement or a gameplay hit rate.

Commands above, in order, no Vulkan or dump environment:

* 1153 exit 0, load 4.74/3.70/3.72: `kept_texture` 4 passed; two CPU
  bodies, two device guards returned. 1182 exit 0 selected zero because
  `texture_room.rs` is module `room`; not credited. Added the budget
  boundary test; 1188 exit 0, load 3.79/3.65/3.71, `texture_room` 1/1.
* 1223 exit 0, load 3.69/3.64/3.70: 143 Cargo summaries, 7,730 passed,
  0 failed, 43 ignored (library 814/0/3). Includes repeated test modules
  and guarded returns, **no device execution**.
* 2902 fmt exit 1, corrected test wrapping/import order; 2906 fmt and
  2917 Clippy exit 0. `git diff --check` clean. Pre-existing docs/14
  grant edit belongs to the lead.

## Device gate — approved and completed at `ce570876`

One foreground Cargo invocation plus its test child per ICD on M2 Ultra,
serial, 600 s each. In order, set `ICD` to each absolute path:

1. `/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json`
2. `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json`
3. `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/libkosmickrisp_icd.json`

```sh
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val \
  VK_LAYER_PATH=/Users/chris/VulkanSDK/macOS/share/vulkan/explicit_layer.d \
  VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation \
  cargo test --locked -p gpu --lib services::platform::render::textures::tests:: \
  -- --nocapture --test-threads=1
```

Require four actual device tests per ICD, driver/layer verification,
PIDs, load, exits, no validation errors. `kept_texture_device` compares
`images(&[...])` with `image` for current, replaced and evicted lookups:
one vector/two locks vs zero/one, identical image and comparison bytes,
one stamp/use transition when current. Check new, batch and over-budget
fallback, including refreshing A before evicting C. Existing draw tests
cover red output, changed bytes, stale lookups and refused last-owner
draws both over and under budget. A real asynchronous fence failure is
not injected on Mac; the CPU test covers propagation. Stop on failed
gate, hang, loss, reset or freeze; verify PIDs gone, no retry.

### Device results, 2026-12-13

**12/12 passed**, one invocation above per ICD, serial on M2 Ultra.
`ps` verified each child's parent, command and test filter while running.
Cargo reported a successful child result each time (4 passed, 0 failed,
0 ignored, 813 filtered). `ps -p` returned no rows for each pair before
advancing or closing. No validation error, failed gate, hang, device
loss, reset, freeze or retry. Times are libtest elapsed, not benchmarks.

| ICD | Load 1/5/15 | Cargo / test PID | Exits | Tests | Seconds |
|---|---|---|---|---|---:|
| Patched MoltenVK | 4.75/6.18/5.22 | 3243 / 3273 | 0 / 0 | 4/4 | 1.42 |
| SDK MoltenVK | 4.91/6.10/5.22 | 3286 / 3287 | 0 / 0 | 4/4 | 0.22 |
| KosmicKrisp | 4.76/6.00/5.20 | 3304 / 3305 | 0 / 0 | 4/4 | 0.63 |

Live `lsof -nP -p <child> -Fn` showed the following loaded libraries
(SHA-256 prefixes). Each child also mapped the SDK's
`/Users/chris/VulkanSDK/macOS/lib/libVkLayer_khronos_validation.dylib`
(`c4d93ad34b5e164f`, manifest `VK_LAYER_KHRONOS_validation` 1.4.363).

* 3273: `/Users/chris/Projects/psxrs-issref/build/moltenvk/lib/libMoltenVK.dylib`
  (`4b720b6dd7509069`); driver reported `1.4.2 psxrs`, concurrent
  dispatch and chain render on, queue family 0, Apple M2 Ultra.
* 3287: `/Users/chris/VulkanSDK/macOS/lib/libMoltenVK.dylib`
  (`13f4411183d002a1`); both MoltenVK runs reported safe math.
* 3305: `/Users/chris/VulkanSDK/macOS/lib/libvulkan_kosmickrisp.dylib`
  (`45fd5cb16d4f5e77`); driver 28, NoContraction.

Same `gpu-6aa671b96d142fd7` test executable throughout, SHA-256
`abd3ede4068a2b55b3955b7453bb78aa89f18f46019c2207a5a5fc0705737d8d`
after first and last gates. `PSXRS_VULKAN=1` takes the device path in
`requests::device`; context creation must succeed. All three runs
reported actual draw pipeline creation. The four tests exercised:

* `a_kept_texture_is_never_made_again_and_a_changed_one_is`: kept and
  equal new bytes reuse the image, changed bytes replace it, red readback.
* `a_refused_draw_holding_the_last_reference`: both budget cases,
  last-owner release on refusal, subsequent successful red draw.
* `an_eviction_or_a_replacement_after_the_lookup`: stale draws keep
  their original image without undoing eviction/replacement, red readback.
* `kept_texture_single_and_batch_use_the_looked_up_image`: actual
  `images` vs `image` on current, replaced and evicted lookups per
  driver. Each eligible single took **one lock and zero `found` vectors**
  vs two and one, with matching identity, comparison size/count and
  expected use/stamp transitions. New, over-limit LRU and repeated batch
  fallback assertions passed. This does not measure live hit frequency.

Patched MoltenVK printed one `[mvk-info]` physical-device destruction
line with **256 MB of GPU memory still allocated** during the last test.
No validation or driver error accompanied it. The line does not establish
which fixture owned the memory or whether it persisted. No leak-free
claim; check memory trend separately in any granted timing arms.

## Proposed timing after device acceptance

Use **two release hosts** built with identical toolchain, lockfile and
flags from `4822b15a` A and only this delta B. Separate build outputs;
preserve the traced host. Verify binary hashes and production diff; no
stage-read change. Same `FirstLightClock` lift image `9d43da74…`,
manifest `f91cd39a…`, patched ICD and normal history. Require separately
authorized, hash-identical starting warm cache snapshots per arm,
including module store and pipeline wrapper. Verify actual boot reuse
and per-cut builds. No comparison with the profiled run as A.

Four individually granted unprofiled arms A1/B1/A2/B2, labels
`flmac-kept-{a1,b1,a2,b2}` respectively, `$HOST` the selected absolute
binary. Same GPU lock, bounded clock-stop observer and safety rules,
720 s + 60 s cleanup each, no automatic retry:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$HOST" --label "$LABEL" --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' \
  --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_GPU_PSTATE=1 \
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_MAC_CAPTURE=1
```

Align each CSV to its own spawn. Primary 031–033 booth, secondary
035–037 burst only with matched sheets and guest pad reads. Whole flips
from first reply to last request, exclude capture overlaps, report
exclusions and inclusive tails too. Require ≥30 moving primary intervals,
no counted builds there, similar draw counts/load/clock. Compare elapsed
FPS, mean, p50/95/99, >100 ms and neighboring renderer texture time per
use/flip, waits and gaps separately. Require both paired improvements
beyond A variation in wall and target cost, no shifted waits, worse
tails, graphics/input regressions, new warnings, skipped draws or G40
failure. Otherwise reject or report inconclusive. Existing phase totals
are not eligible-hit counts; live incidence would need a separate
diagnostic arm, never test instrumentation in the timing binary.
