# FLMAC-SPECIALIZATION — Mac lift, CPU-only lane reuse

## Plan

`flmac-specialization`, `abc3bb8f` from `29d38555`. Six warm lane
refusals involved type 8 vs compiled 9. A fallback is not itself proof
of a stale module. Test fresh vs cached selection before changing reuse.

* In `crates/gpu/src/services/renderer/compute_lane{,_for,_run}.rs` and
  focused tests, isolate the production CPU lookup and pre-device checks.
  Use fixed gfx7 code with a direct T# at s0 and s4, 9→8→9, reverse order,
  address-only, indirect, truncated and unsupported controls. Check the
  module, binding validation, SPIR-V and downstream pipeline identity.
* Only correct demonstrated stale reuse. Preserve the planning bound,
  refusals and wave fallback. Inspect `compute_state.rs` and
  `platform/wave_bank.rs`; only touch them if required.
* Docs/14:211–222, sequential 600 s each, Mac validator throughout, no
  device or dump opt-ins: `cargo test --locked -p gpu --lib compute_lane`
  before and after any correction, `cargo test --locked -p gpu`,
  `cargo fmt --all --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`.
  Record PIDs, results, limits and proposed device checks here.

## Evidence before correction

The first focused gate used the original `(Key, LaneFor)` identity. I
extracted `LaneState::module` and `compute_lane_run::descriptors` so the
tests use the production cache, compiler and pre-binding decision without
creating a device. The fixtures exercise `DispatchModule::lane_inputs`
with the real buffer bindings and guest descriptors, stopping before
device resource creation. They use floating-point loads without samplers
or image stores. The tests advance the last successful selection after
binding; they do not claim a recorded dispatch.

`83058` reproduced five failures out of seven:

* With the same code, `[64,1,1]` group and `14 << 1` resources, fresh
  9 (Plane) and 8 (Line) compiled and validated. Both direct T# s0
  (output s8) and s4 (output s0) reused Plane for type 8 and refused at
  binding 1: `the module wasn't compiled for this T#'s type, 8 (it was for
  Plane, Some(9))`. The reverse transition reused Line for 9. The four-word
  `r128` T# had the same defect. A cached unsupported type 14 poisoned a
  later valid 9. The indirect table and address-only controls passed.
* A first attempt to include direct types only in the post-plan table
  comparison passed the original seven (`83113`). Adding a one-coordinate
  program exposed another failure (`83167`): a 2D plan and the real Plane
  both refused the missing second coordinate. The next Line, valid fresh,
  inherited `image_load: reads Vgpr(2), which nothing has written`. A
  failed plan has no module from which to discover the path. The correction
  therefore needs to precede **both positive and negative** typed lookups.

## Correction and boundaries

* `compute_lane_for.rs` extracts only direct T# user-word spans in fixed
  program order from the planning module. On a refused plan it uses
  `shader::dispatch_reads` once to name direct inputs to the unassumed
  compile. Only named direct image paths participate; no inferred type
  for an unresolved path. Four/eight-word spans are checked as a whole.
* `compute_lane.rs` keeps those spans by the existing code/group/resources
  key. The 2D plan remains shared. Before any typed lookup, project only
  word 3 bits 31:28 from each current span, with missing distinct from type
  zero. Add that vector to `Numbered` alongside `Key` and `LaneFor`. The
  same identity is hashed for `LaneRun.key`; no addresses or texture bytes
  are keyed. `or_insert_with_key` avoids the old second specialization clone.
* `compute_lane_run.rs` keeps the descriptor check order and `Again` /
  `Refused` results. When checking texel numbers, order and degamma, the
  held descriptor fields have already compared equal. Indirect types use
  the existing table mechanism. No extra planning iteration, relaxed
  validation, new fallback, global `compute_state::Key` or pipeline cache
  format change.
* The CPU regression is in renderer **module selection**. `wave_lane.rs`
  also needs distinct local pipeline keys even with equal binding kinds;
  the new module hash supplies that distinction. The persistent `WaveBank`
  already uses actual SPIR-V bytes and binding kinds. It cannot correct a
  refusal before `lane_inputs` completes. Neither `compute_state.rs` nor
  `platform/wave_bank.rs` needed editing.

## Verification

All commands sequential, 600 s per invocation, with
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val` and no other PSXRS/VK opt-ins.
All listed PIDs verified gone.

| Command | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib compute_lane` original key | 83058 | 2.15/2.12/2.93 | 101, 2 passed / 5 failed |
| Same, post-plan attempt | 83113 | 1.91/1.92/2.68 | 0, 7 passed |
| Same, added controls | 83167 | 2.99/2.35/2.75 | 101, 10 passed / 1 failed |
| Same, pre-lookup key | 83234 | 2.39/2.14/2.50 | 0, 11 passed |
| Same, use successful plan for path discovery | 83334 | 2.23/2.06/2.33 | 0, 11 passed |
| Same, final span assertions | 83404 | 2.50/2.20/2.35 | 0, 11 passed, 773 filtered |
| `cargo test --locked -p gpu` | 83427 | 2.25/2.16/2.33 | 0, 7289 passed, 0 failed, 41 ignored, 143 summaries |
| `cargo fmt --all --check` | 84110 → 84114 | 19.28/8.65/4.86 → 10.27/7.76/4.72 | 1 wrapping/import order, corrected by patch, then 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 84129 | 7.09/7.22/4.63 | 0 |

`tests/compute_lane.rs` and `tests/compute_lane_checks.rs` verify 9→8→9
at s0, s4, via an `s_load_dwordx8` table, and short s4; 8→9→8 at s4.
Each sequence ends with exactly one plan and two variants. Reused results
equal fresh shape, bound words, pipeline key and SPIR-V at every step.
The two types have different SPIR-V and keys; return to the original type
recovers both. `spirv-val --target-env vulkan1.3 -` succeeded on all 15
fresh sequence outputs and the one-coordinate Line. Address-only changes
rebind without growing the cache. Truncated direct/short/table data is
refused after warming, short upper words are zero, type 14 remains refused
including on repeated attempts, and valid input recovers after refusal.
The existing WaveBank codec regression passed. GPU opt-in bodies did not run.

## Next grant proposal — not run

First add a focused opt-in `compute_lane` device fixture in the same test
scope. Use one persistent `LaneState`, `WaveRunner` and device for each
9→8→9 sequence, direct s0 and s4. Bind one-row textures with distinct
input patterns and compare all 64 lanes against known texels plus output
guards after settlement. Require lane success (no wave fallback), correct
1D/2D views, return to the initial key and no third final pipeline. Include
the indirect and moved-address controls. The existing `lane_path_images`
suite is useful for parity but creates a new runner per call and cannot
on its own prove reuse.

After review and CPU gates, propose one foreground invocation of each
below per ICD in order: patched MoltenVK, SDK MoltenVK, SDK KosmicKrisp,
M2 Ultra, 600 s each, Cargo and its test child only. Verify selected
library, opt-in, body counts, load, PIDs and exits; stop on failure or
safety event, no automatic retry.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu --lib \
  compute_lane::tests::device -- --test-threads=1
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu \
  --test lane_path_images -- --test-threads=1
```

First Light's six logged refusals, actual rendered output, the cost of
the added lookup and any frame-time benefit remain unverified. No GPU,
game, release build or dump use in this wave.
