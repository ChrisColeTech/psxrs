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
Initial allocation withheld GPU/window/game commands pending a specific grant.
The lead subsequently granted the commands below, 120 s per invocation, including
the negative control and restored confirmation. No real dumps owned for runs.
Owner override received 2026-12-10: the owner's game no longer blocks agent GPU
work; agent-owned workloads remain sequential and concurrent load is recorded.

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
The store fixture requires a named refusal before writeback. Both fixtures passed
on both ICDs, and both failed with the original resolver on MoltenVK.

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
email. Only allocated source/tests/wave report edited. Implementation checkpoint
`c105afa5`; final source is byte-identical to that checkpoint after the temporary
negative-control patch was restored.

Device runs on 2026-12-10, 16:25–16:26, sequential. Every command used
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`, `PSXRS_VULKAN=1`, explicit ICD and
`--test-threads=1`. CPU precompilation preceded the runs. Cargo still rebuilt some
dependencies when the environment changed; the whole invocation remained under
120 s. These are correctness results, not performance measurements.

| ICD / case | Cargo PID / test PID | Result |
|---|---|---|
| MoltenVK / `lane_stencil` | 19417 / 19541 | 2 passed, 0 failed; actual device checks |
| MoltenVK / `stencil_views` | 19554 / 19556 | 3 passed, 0 failed (one device, two pure aspect checks) |
| MoltenVK / `lane_path_images` | 19562 / 19579 | 6 passed, 0 failed; actual device checks |
| KosmicKrisp / `lane_stencil` | 19588 / 19590 | 2 passed, 0 failed; actual device checks |
| KosmicKrisp / `stencil_views` | 19611 / 19613 | 3 passed, 0 failed (one device, two pure aspect checks) |
| KosmicKrisp / `lane_path_images` | 19623 / 19625 | 6 passed, 0 failed; actual device checks |
| MoltenVK / original resolver negative control | 19723 / 19798 | expected exit 101: 0 passed, 2 failed |
| MoltenVK / restored fixed confirmation | 19915 / 19989 | exit 0: 2 passed, 0 failed |

The negative control used only an editor patch restoring the original resolution:
the sampled byte was **17 instead of 59**, and the stencil store was **not refused**.
No fixture assertion or binding was weakened. The fixed read test also checked
depth remained 0.5 while stencil changed from 59 to 91 on the next draw/dispatch.
No selected test skipped or was ignored during these granted GPU runs.

Each log under `build/r18-stencil/` names its ICD/filter (for example
`MoltenVK-lane_stencil.log`, `libkosmickrisp-lane_path_images.log`), with separate
`MoltenVK-negative-control.log` and `MoltenVK-restored-confirmation.log`.
Logs retain the pre-launch process/load snapshot, owned Cargo/test/compiler PIDs,
test output and exit confirmation. All tracked owned PIDs were gone before the
next invocation; no kill was needed. No timeout, hang or device-loss diagnostic
occurred. Driver math-mode logs identify MoltenVK and KosmicKrisp (driver 28).

The earlier availability check saw NFSMWRecomp PID 3004 (~703% CPU); after the owner
override, the actual test-launch snapshots no longer showed that process. Recorded
one-minute load averages ranged 4.25–8.27. No quiet-machine wait or speed inference
was made. No window/game run or screenshot was performed.

## Unproven

The synthetic device stencil path is proven on both ICDs. Live artifact impact,
both-title gameplay and performance remain unproven: no game grant or dump run.
This does not fix or prove the separate copied-buffer alias issue. Windows-target
clippy is not Windows execution/CI proof.

## Slips

None.

## Questions

No blocking implementation question. The following granted commands completed:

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

Each was repeated with `libkosmickrisp_icd.json`; the MoltenVK `lane_stencil`
negative control and fixed confirmation used the same command. All GPU/CPU heavy
work for this wave is finished; allocation is relinquished for lead review/gates.

### Proposed next allocation: WP0 baseline, not launched

Use a fresh lead-created worktree from the accepted merge. Build into that
worktree's normal `games/` paths so its player data, caches and logs remain local.
Read the existing external base/patch dumps in place; never copy or edit them.
Do not assume an old copied executable is the accepted host: record executable
and image hashes, manifest title/patch identity and cache state.

Commands from the future worktree, sequential heavy grants (host build 1800 s;
each game build 7200 s termination limit, not a time estimate):

```sh
cargo build --release --locked -p cli --bin psxrs-build
target/release/psxrs-build build \
  /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --outdir games/FirstLight -o FirstLight --jobs 8 --machine
target/release/psxrs-build build \
  /Users/chris/games/inFAMOUS-Second-Son/CUSA00223 \
  --outdir games/SecondSon -o SecondSon --jobs 8 --machine
```

If the lead supplies valid existing worktree-local images, inspect their manifest,
hashes and compatibility first and omit unnecessary game builds. Never replace
the owner's game outputs or use a writable dump as an output directory.

Sequential game grants (MoltenVK explicitly, 780 s First Light; 600 s Second Son):

```sh
VK_DRIVER_FILES="$HOME/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json" \
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-walk \
  --exe target/release/psxrs-build --source games/FirstLight/FirstLight_data \
  --label wp0-fl-merged
VK_DRIVER_FILES="$HOME/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json" \
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py secondson-load \
  --exe target/release/psxrs-build --source games/SecondSon/SecondSon_data \
  --label wp0-ss-merged
```

Keep reports, frames, in-process captures, logs, fault/fallback inventory and
concurrent owner-game/load observations. Identify actual scene state before using
timed pier windows; Second Son's load route proves only billboard reachability.
A short combined thread/GPU trace needs the locally available template and exact
attachment command in its own grant. It is not included in the commands above.
