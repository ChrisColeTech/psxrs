# R18-STENCIL — default lane stencil-plane aliases

## Brief

Base `c7ad59a1`, branch `r18-stencil`, dedicated worktree
`/Users/chris/Projects/psxrs-r18-stencil`. Implements docs/18 WP1's stencil
resolution item. Copied-buffer aliases belong to a separate wave.

Goal: a default lane dispatch sampling a depth target's separate stencil address
reads the device stencil aspect, with the held surface keyed by the depth target
and the original T# retained for view selection. Preserve shared depth/stencil
lifetime and named refusal of unsupported stores.

Hypothesis: `compute_lane_images.rs` excludes stencil aliases by requiring the
resolved address to equal the T# address. A fixture through actual lane resolution,
with device stencil 59 and different guest-plane bytes, fails before and passes
after the fix. Falsifier: the assigned baseline already resolves that fixture
correctly; then report the changed premise instead of making a redundant edit.

Expected files:

- `crates/gpu/src/services/renderer/compute_lane_images.rs`
- `crates/gpu/src/services/platform/render/tests/lane_stencil.rs` (new)
- `crates/gpu/src/services/platform/render/tests/lane_stencil_program.rs` (new)
- `crates/gpu/src/services/platform/mod.rs` (full-library test registration)
- `crates/gpu/src/services/platform/render/mod.rs` (test request reuse)
- This wave report.

Read-first context: AGENTS.md, docs/00, docs/04, docs/18 WP1/WP0, W1 and
L1-GFX7 evidence. No visible artifact is attributed to this gap without a run.

## Allocation and verification plan

Sole heavy CPU allocation: targeted tests, format check, workspace clippy for Mac
and Windows target, validator-enabled workspace tests, release build if needed.
Check installed tools/targets first. GPU/window/game commands remain ungranted:
propose exact sequential fixture commands for both ICDs, a 120 s per-invocation
timeout, and owned-PID lifecycle before running. No real dumps owned for runs.

Add meaningful resolver and device coverage, including a negative control against
the old resolution. Existing `stencil_views` and `lane_path_images` protect the
view/device path but do not alone prove default lane resolution. Preserve logs
for lead review. Lead independently reruns changed-crate gates.

## Built

The lane resolver retains the resolved target address instead of requiring it to
equal the T# address. It keys the held image by that target, keeps the original T#
for stencil-aspect selection, and refuses stores through a stencil alias. Ordinary
target/non-target behavior and lifetime management use the existing surface path.

New fixtures compile through `compile_lane` and `lane_inputs`, call production
`lane_images`, and execute its bindings through the device surface/dispatch path.
The read fixture samples depth and stencil together, with guest bytes 17 versus
device stencil 59, then clears to 91 and repeats to exercise returned ownership.
The store fixture requires a named refusal before writeback. Device execution is
pending a grant, so these assertions are not yet claimed passing.

The fixture is registered in the full library only: integration tests embed a
reduced renderer and cannot host this resolver. Existing platform draw requests
are reused by widening their test-only module visibility to their parent.

## Tests

- Tool check: both Rust targets installed (`aarch64-apple-darwin`,
  `x86_64-pc-windows-msvc`); `/opt/homebrew/bin/spirv-val` present; both ICD JSONs
  present. No `PSXRS_VULKAN`, dump, audio or lift-probe opt-ins inherited.
- `cargo test -p gpu --locked`, with Vulkan unset and validator set: passed.
  Device tests returning early are not device proof. Initial test placement caused
  reduced integration-module import errors; relocating the fixture fixed them.
- Targeted `cargo test -p gpu --locked --lib lane_stencil -- --nocapture
  --test-threads=1`, Vulkan unset: two fixture compile/input paths passed; device
  portions explicitly skipped.
- Workspace clippy, all targets, locked, `-D warnings`: passed on Mac and Windows
  target. The existing Cargo manifest warning about translator's unused `runtime`
  dependency remains; no Rust/clippy diagnostic.
- Initial reuse by including the request module twice failed `duplicate_mod`;
  test-only parent visibility and one shared module fixed it.
- Validator-enabled `cargo test --workspace --locked --no-fail-fast`: **5669
  passed, 0 failed, 30 ignored**, across 582 result groups (includes doc-test
  groups and opt-in tests returning early). Log:
  `build/r18-stencil/workspace-tests.log`.
- Final `cargo fmt --all --check` and `git diff --check`: clean. Both workspace
  clippy commands rerun after fixture wiring was finalized, exit 0; logs
  `build/r18-stencil/clippy-macos.log` and `clippy-windows-target.log`.

## Verified

Base/branch verified; configured author is ChrisColeTech with the existing Chris
email. Only allocated source/tests/wave report edited. No GPU/window/game run yet.

## Unproven

Device behavior and live graphics impact pending verification; no game grant.

## Slips

None.

## Questions

GPU grant requested, sequentially for each of:

```sh
VK_DRIVER_FILES="$HOME/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json" \
PSXRS_VULKAN=1 cargo test -p gpu --locked --lib lane_stencil \
  -- --nocapture --test-threads=1
VK_DRIVER_FILES="$HOME/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json" \
PSXRS_VULKAN=1 cargo test -p gpu --locked --lib stencil_views \
  -- --nocapture --test-threads=1
VK_DRIVER_FILES="$HOME/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json" \
PSXRS_VULKAN=1 cargo test -p gpu --locked --test lane_path_images \
  -- --nocapture --test-threads=1
```

Repeat each with `libkosmickrisp_icd.json`; 120 s per invocation after CPU
precompilation. Also request one MoltenVK `lane_stencil` negative-control run with
the original resolver temporarily restored by patch. Keep each output log and
owned Cargo/test PIDs; verify their exit before the next run. On timeout, hang or
device loss stop only owned PIDs and report; no automatic device-loss retry.
No windows, captures or real dumps involved.
