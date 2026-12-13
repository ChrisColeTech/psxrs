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

## Pair 1 — predeclared before A1 (`cb7bf6f5`)

Only A1 then conditionally B1 per docs/14. A is the verified retained
`4822b15a` production-equivalent host copied with `cp -p` to
`build/flmac-kept-a/psxrs-build` before B build. Run A first; inspect
quit/G40, faults, setup, PIDs and restoration before proceeding. B is
the one authorized release build in `target/release`, same lockfile.
Use a new APFS clone of the original cache per arm, atomic directory
exchange only while owned, swap back on every exit. Preserve each used
clone separately. Check original inode and hash of sorted relative
paths, NUL and binary file SHA-256s before and after.

Use cuts and exclusions above, nearest ranks on complete intervals.
Report both capture-inclusive and clean cuts; no tail trimming. For
each cut show every intersecting ~10 s progress group separately (mixed
context, not exact frame attribution), texture ns/use and ms/flip,
draws, queue, waits, GPU coverage/gaps and p-state. Compare load and
sample player RSS every ~5 s, plus private memory/CPU and late trend;
do not pair later divergent scenes. One pair cannot establish repeatability.

### A1 stopped — no B build or B1 launch

**Unexpected MoltenVK cache serialization fault before quit.** A1 is
diagnostic only. The candidate was never loaded. No comparison or speed
claim. `build/play/20261213-040305-flmac-kept-a1`, command above with
`HOST=$PWD/build/flmac-kept-a/psxrs-build`, `LABEL=flmac-kept-a1`.

* `8e16722f..4822b15a` no crates/scripts/config/lock change; from there
  to `cb7bf6f5` only kept-hit renderer files, tests and docs (no stage
  reads). Cargo/rustc 1.100.1, aarch64-apple-darwin, LLVM 23.1.5;
  embedded `/rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf` matches.
  A min OS 14.4, SDK 27.2, Cargo release profile `15182739893021133516`,
  rustflags `[]`, `Cargo.lock` SHA-256
  `e814b4f2e7ee771ea6a16358900482036047e5f9bad23e1af4e1f1b4999ede8c`.
  Both executable copies before/after and actual lift host in
  `game/lift-run.log:1` match `7b41e337…0696`. Image `9d43da74…20d0`,
  manifest `f91cd39a…8d45` unchanged. Patched ICD `ca22418e…`,
  driver `4b720b6d…`, concurrent dispatch and render chain confirmed.
* APFS `clonefile` → `build/flmac-kept-a1` inode 33437378, exchanged
  with source `cache` by `renamex_np(RENAME_SWAP)` under exclusive
  lock, exchanged back in cleanup. Original inode **33322475** restored.
  Original, clone, active seed and restored tree SHA-256 all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Validated starting record lengths, version, names, payloads, kind
  3–5 keys; kinds 5322/2/1531/1268/430. Original `pipelines.bin`
  `cfacb28a2885301054765d0f1653dbfa2f326b4cfd050f5b53532d41af532628`.
  Used clone retained separately, not a seed for another arm.
* Observer **3467 exit 0**, harness **3468 exit 1**, verified child
  **3469 exit 0**. Launch load 4.28/4.45/4.65; Chrome, WindowServer,
  OpenCode and screen sharing active. Harness 16–34%, 30/31/31/32/31%
  at +344.8/355.0/365.0/375.2/385.2. Read-only seed/analysis PIDs
  3428/3701/3705/3715 exit 0.

### Reuse, stop and shutdown

* `player.out.txt:368,956,958`: 70,920,416 bytes loaded in **117,095 ms**;
  5,324 modules read, 1,269 graphics and 430 wave pipelines queued in
  117,345 ms. Warm files did not mean a ready bank at intro.
  `renderer/device.rs:114–116` waits for the driver cache before queuing.
  First new graphics key +40.625 precedes preload, consistent with the
  extra entry. By +119 s, 38 dispatch builds / 3,681.7 ms. Flip 462
  12,771.143 ms, 142 creates. Capture 001 received explicit no-frame
  (`game/run.log:114`), harness recovery succeeded +32.16 after 4.5 s;
  no manual retry. No conditional sample triggered.
* `player.out.txt:3478`, between translations stamped +453.723 and
  +454.279: **`[mvk-error] VK_INCOMPLETE: Error writing pipeline cache
  data: Failed to write 4 bytes to output stream! Wrote 0`**. Observer
  latched stop +454.653 observer s and interrupted the harness once.
  `result.json`: `KeyboardInterrupt`, 114/136 steps, 70 captures, 444
  metrics, 8,968 flips, 1,685 statuses, zero skipped draws. Its 15 fault
  rows are **14 `VK_ERROR_FEATURE_NOT_PRESENT` primitive-restart warnings**
  plus the recovered no-frame error; the driver line is separate. No
  observed loss, reset or freeze.
* Quit 1845 (`:3501–3505`, `DONE` splits reply), backend lift status 0,
  no leaked mappings/handlers/TLS. Last status +454.21 flips/submits/
  accepted 8967/19025/8967. Worker stop and surface destroyed +455.149
  spawn s; `game/run.log:2006–2008` socket quit 454.00 → acknowledged
  detach 454.99 → shell closed 455.00. **G40 true**, report and independent
  replay, no cleanup errors. Player gone +455.921, harness done +513.207
  observer s; all PIDs gone and GPU lock absent independently checked.
* Final 1,366 graphics workers, zero draw builds, 316 wave handouts,
  44 dispatch builds / 4,025.2 ms. Final 274 translations / 156 ms,
  1,840 creates vs 251/1,828 in CSV through last flip; don't assign the
  remaining work to movement. Clone final kinds 5596/2/1613/1366/436.
  `:3515` saved 73,946,261 bytes; wrapper length, SHA-256 and Vulkan
  header match checks passed. Clone file SHA-256
  `f7a3ecd4f875827378a397d0fc2ce2060d9ad5337378a7c660b11c6a209e3f2f`.

### Pre-stop A1 cuts

Sheet 3/4 and guest pad reads: forward +353.351–365.352 past officer,
booth and light. Circle + forward +368.316–371.322, dash toward shed,
steer +372.826–373.954, clears shed. CSV shift +2.280792 s. Booth
+354.7679–361.2795, burst +369.7468–373.4941. Both zero counted
creates/translations. Two boundary intervals excluded per cut, all
<100 ms. Clean rows additionally exclude 8/6 intervals touching 032/036.

| Cut | n | FPS | mean / p50 / p95 / p99=max ms | >100 ms |
|---|---:|---:|---|---:|
| 031–033 inclusive | 92 | 14.223 | 70.307 / 71.487 / 76.949 / 82.903 | 0 |
| 031–033 clean | 84 | 14.151 | 70.669 / 72.150 / 76.949 / 82.903 | 0 |
| 035–037 inclusive | 35 | 9.647 | 103.656 / 90.820 / 209.181 / 225.022 | 7 |
| 035–037 clean | 29 | 9.568 | 104.511 / 89.449 / 209.181 / 225.022 | 5 |

All intersecting progress groups, **mixed**. Times per flip unless
specified, texture phase divided by texture uses, not eligible hits.

| Spawn s | 351.801–361.831 | 361.832–371.865 | 371.866–381.913 |
|---|---:|---:|---:|
| Cut / flips | booth / 142 | burst / 117 | burst / 107 |
| Draws / texture uses per flip | 3119 / 11393 | 3660 / 13987 | 3873 / 17556 |
| Textures ns/use / ms per flip | 979 / 11.155 | 1003 / 14.026 | 972 / 17.065 |
| Command / bind wait / batch wait ms | 68.36 / 11.37 / 11.30 | 83.44 / 11.13 / 11.22 | 91.35 / 8.87 / 10.57 |
| Submissions / queue calls | 53.46 / 39.75 | 58.33 / 46.25 | 62.39 / 50.20 |
| GPU covered / gaps / before full ms | 32.06 / 38.32 / 27.11 | 34.70 / 49.60 / 35.94 | 37.54 / 57.34 / 43.38 |
| Active / mean state of 15 | 100% / 7.0 | 96% / 7.5 | 98% / 7.3 |

Player CPU means in booth/burst 422/428% (6/3 metrics). `ps` RSS
90 samples in MiB, ~5 s apart: +100/200/300/355/375/400/450 s
4634/6780/6936/6957/7112/7659/8908 (last sampled peak). Mean RSS
340–380/380–440/440–stop 6986/7796/8750. Separate `private_mb`
physical footprint means 9936/10971/12119, peak 12384 at +449.5.
Growth during new scenery/builds, no steady late plateau or evidence
isolating a leak. This was **A**, not the kept-hit candidate.

### Next decision

Investigate the existing cache-save diagnostic before a new timing grant.
`renderer/device.rs::save_while_made` checks every 5 s. `platform/
pipeline_cache.rs::save` reads the shared handle while builders can also
read it. Patched `MVKPipeline.mm:2693–2736,2866` locks each call but
`markDirty` resets `_dataSize`; a change between size query and fill
could leave a zero-sized serializer buffer. Ash 0.38 `device.rs:2253`
and `prelude.rs:37–64` retry `INCOMPLETE` internally. Consistent with
`FAULT-FL` and later valid save, not proof of the race or a disk failure.
First test size→mutation→fill and repeated incomplete handling with a
bounded CPU fixture; avoid serializing play-time compilation on a guess.
Require a fresh matched pair grant, same original seed and comparable
preload readiness. No B1, A2 or B2 attempted.

## B1 only — subsequent docs/14 grant at `75570583`, 2026-12-13

**Booth texture phase −10.1% per use; capture-free wall −1.16%.**
The target moved more than the frame. Burst wall also fell, but its
p95 rose 1.045 ms. Directional evidence only: one pair, A1 interrupted
after the cuts, different startup timing and no repeatability control.

### Build, identity and ownership

* One 600 s CPU grant, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build`.
  PID 3844 exit 0, 14.75 s, load 3.43/4.20/4.66. Compiled gpu and cli.
  `4822b15a..75570583` production delta as above, no changes under
  crates/scripts/config/lock since `ce570876`. Same Cargo, rustc (also
  embedded hash), aarch64, release profile, SDK, minimum OS, empty
  rustflags and lockfile as A. Cargo dependency fingerprints differ
  for gpu and os; no os source diff. No stage-read change.
* `build/play/20261213-041757-flmac-kept-b1`, pair-1 command above with
  `HOST=$PWD/target/release/psxrs-build`, `LABEL=flmac-kept-b1`.
  B SHA-256 before/after and actual `game/lift-run.log:1`
  `228e856f1957037f3a247d68ef3b4ea155d541444c3d19d271b69f613d8b8b1c`.
  Original A copy, A1 saved wrapper, image, manifest, patched ICD and
  driver hashes match A1 records. Same scenario, source, steps and
  diagnostics (per-run CSV). Patched MoltenVK 1.4.2 psxrs, concurrent
  dispatch and chain render on. No instrumentation or harness changes.
* Verified original `638a9299…b536` tree and all 8,553 records, cloned
  via APFS `clonefile` into `build/flmac-kept-b1` inode 33447590.
  Clone and active seed matched the full A1 starting digest. Swapped
  original back in cleanup, rechecked inode **33322475**, full tree
  digest and `cfacb28a…2628` wrapper. Both used clones retained apart.
* Observer **3913 exit 0**, harness **3917 exit 1**, verified player
  **3918 exit 0**. Launch load 3.77/4.31/4.66; Chrome, WindowServer,
  OpenCode and Terminal active. Harness 15–33%; 32/30/30/28% at
  +345.4/355.6/365.8/376.2 s. No safety event, conditional sample,
  capture recovery or relaunch. Player gone +493.996, harness finished
  +560.983 observer s. Exclusive lock released; independent PID and
  lock checks clear. Read-only Python PIDs 3838/4096/4098/4099/4122/
  4130/4133 exit 0. PIL unavailable on one offline check (exit 1);
  verified flat PNGs with standard-library CRC, inflate and unfilter.

### Cache acceptance and close

* `player.out.txt:368,681–682`: same 70,920,416 bytes accepted in
  63,956 ms (A1 117,095); 5,324 modules read, 1,268 graphics and 430
  wave pipelines queued in 64,206 ms. Both arms finished preload well
  before movement, not before intro. 38 dispatch creates / 1,328.4 ms
  by +66 s; none further through +375. First new graphics key +378.019.
  Do not attribute startup, capture or route differences to the hit path.
* `:3718–3724`: 6,805 records given, 110 misses, 182 kept. 1,298 worker
  builds, zero draw builds/outstanding waits. 430 bank builds at boot,
  345 given to dispatch, 47 dispatch creates / 2,262.1 ms. 1,775 creates,
  110 translations / 72 ms; CSV has 108 translations, two logged after
  backend status. Final kinds 5432/2/1563/1298/439, lengths, payloads,
  filenames, versions and kind 3–5 keys verified.
* **Zero `VK_INCOMPLETE` on B1.** No cache-save error. Final 72,585,328
  bytes match save line and wrapper length, original driver and Vulkan
  header/UUID, payload SHA-256
  `f919a89bdc18f3f8ecca63b025b2cc08059e72bfe6cd14cf1cfc9c632709b2e1`;
  wrapper file `0f4829adbd9ea9217453f440bbc099d69acc94ba5564e7da4eb88554275c2e7b`.
  A1's single cache line remains recorded, not a B1 result.
* 493.7 s, 136/136 steps, 484 metrics, 94 inputs, 88 in-process
  1920×1080 PNGs, 796 control records, 1,828 statuses. Last status
  +492.29 flips/submits/accepted 9643/21174/9643, final flip 9649
  +492.923. `:3709–3715` quit 2012 all four events, `DONE` at
  `14018de50` from `140480f97` kind 4, lift status 0, 68,397,938 calls,
  zero leaked mappings/handlers/TLS. Worker stop and surface destroyed
  +493.178 spawn s; `game/run.log:2211–2213` socket quit 492.68 →
  detach acknowledged 493.03 → shell closed 493.04. **Mac G40 true**
  in report and `play_close.summary`, no step or cleanup error.
* Harness failed solely on **14 MoltenVK `VK_ERROR_FEATURE_NOT_PRESENT`
  primitive-restart warnings**. Zero skipped draws; existing binary64
  and integer-mask lane fallbacks. Report audio verdict false (device 2,
  14 underruns). Whole-run p95/99 97.542/144.028 ms; 449/18/4/1
  intervals >100/250/500/1000 ms. Worst flip 465, 10,207.543 ms,
  142 creates. Flat black 001 and 087, white 042; 041 neon → 043
  aerial, later Salmon Lake and Market District rooftops, 086 healing
  warning → 088 dark Georgetown. Transition intent unproven; no
  whole-route or later-scene comparison.

### Only the matched pre-stop landmarks

Sheets 3–4 show the officer, booth/light, prompt, neon and shed approach
in both. B1 guest forward +347.862–359.864; Circle + forward
+362.826–365.899, steering +367.273–368.450. CSV shift +1.812546 s.
B1 031–033 +349.2585–355.8054 and 035–037 +364.2521–367.9702.
Two straddling intervals excluded per cut (<100 ms), then 8/5 touching
032/036 for clean rows. Both arms zero counted creates/translations
in both cuts and intersecting groups. Slow intervals retained.

| Cut | n A→B | FPS A→B | B mean / p50 / p95 / p99=max ms | >100 A→B |
|---|---:|---:|---|---:|
| Booth inclusive | 92→94 | 14.223→14.471 | 69.106 / 70.079 / 76.219 / 78.993 | 0→0 |
| Booth clean | 84→86 | 14.151→14.317 | 69.846 / 70.542 / 76.219 / 78.993 | 0→0 |
| Burst inclusive | 35→36 | 9.647→9.931 | 100.692 / 86.175 / 210.226 / 222.222 | 7→6 |
| Burst clean | 29→31 | 9.568→9.875 | 101.262 / 85.801 / 210.226 / 222.222 | 5→4 |

Clean booth mean −0.823 ms, p95/99 −0.730/−3.910 ms. Burst mean
−3.250 ms, p95/99 +1.045/−2.800 ms; small samples, p99 is the maximum.
Exact-cut batch waits 11.43→11.68 and 10.41→9.92 ms. CSV texture
**reads** (0.0165→0.0165 and 0.0619→0.0511 ms) aren't recorder lookups.

All **mixed** B1 progress groups intersecting those cuts (`player.out.txt`
`:2395,2474,2569` onward). Times per flip unless noted. A1 rows above.

| Spawn s | 347.432–357.438 | 357.439–367.439 | 367.439–377.473 |
|---|---:|---:|---:|
| Cut / flips | booth / 142 | burst / 114 | burst / 108 |
| Draws / texture uses per flip | 3117 / 11424 | 3727 / 14377 | 3848 / 17439 |
| Textures ns/use / ms per flip | 880 / 10.056 | 930 / 13.377 | 855 / 14.907 |
| Δ vs A1 ns/use / ms per flip | −99 / −1.099 | −72 / −0.648 | −117 / −2.158 |
| Command / bind wait / batch wait ms | 68.15 / 11.32 / 11.51 | 85.53 / 11.08 / 10.70 | 90.35 / 8.65 / 12.15 |
| Submissions / queue calls | 52.96 / 39.51 | 59.71 / 47.59 | 61.78 / 50.08 |
| GPU covered / gaps / before full ms | 32.14 / 38.07 / 26.87 | 35.66 / 51.76 / 36.08 | 37.43 / 55.20 / 43.54 |
| Active / mean state of 15 | 100% / 7.3 | 96% / 7.4 | 98% / 6.9 |

Booth groups are closest: 142 flips each, draws/flip within 0.1%,
texture uses within 0.3%. Texture phase 1,584 ms / 1,617,837 uses →
1,428 / 1,622,262. Watch skips 145,639/146,339 → 145,634/146,327
(counter deltas, ~99.5% of watched accesses). Those produce kept
bytes, but submission-local reuse bypasses the watch, and `Phase::Textures`
doesn't test cache budget. Neither is an eligible-hit count. Command
wall fell only 0.21 ms; covered +0.08, gaps −0.24, before full −0.24
ms. No additive savings. Burst groups overlap the actual cut by
2.118/1.628 s in A vs 3.186/0.532 in B: lower phase ns/use in both,
but gaps +2.16/−2.14 ms and batch waits −0.52/+1.58 ms. No consistent
gap reduction; no inference that the entire burst gain is the shortcut.

Player CPU in booth/burst 426/440% (6/3 samples; A 422/428%).
B1 `ps` RSS 98 samples, MiB at +100/200/300/350/365/375/400/450/490
3648/6483/6723/6744/6801/6894/7729/8832/9279. Peak 9286 at +475.1.
Mean 340–380/380–440/440–455/455–end 6789/7875/8831/9138 MiB;
separate physical footprint means 9778/11234/12163/12462, peak
12972 at +493. Growth with new scenery, nearly flat RSS last 15 s;
not a leak test. No timing acceptance from one partial pair. If
continued, require separately granted matched repeats before claiming
a wall gain; don't broaden this optimization from these data.
