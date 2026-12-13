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

## Proposed device gate — separate grant required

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
