# W-X9 / P01 — reconnect PS5 texture write-watch

## Brief and plan before code

Base `b4396a7`, branch `wave-x9-ps5-watch`, worktree
`D:\Projects\psxrs-x9-ps5-watch`. Implements docs/09 §5.1 only. The same agent continues the
accepted planning work. Exclusive heavy CPU slot granted; no GPU/device/window/title runs,
relinks, fresh game builds, detached launches or subagents. No quiet-machine wait.

1. Re-read the accepted P01 brief, READS watch protocol and the PS5 resource/check/alias path.
2. Wire `Sources::in_memory` to shared `watched_texture` once per use. Check full length before
   skips, retain Checked target/HTILE exclusion and own-new-target `apart`, propagate the returned
   stamp. Count/timestamp gfx10 texture reads only inside the full-read fallback.
3. Add actual PS5-caller regression coverage: 1,000 unchanged uses, first/last texel mutations,
   unknown/old-memory fallback, wrong kept length, mapping/protection changes, read failure and
   target/HTILE/own-target aliases. CPU fixtures must exercise production caller code; GPU image
   fixtures may be added but must not run without the next grant.
4. Mutation proof: temporarily restore the full-read call site with apply_patch, show the
   no-reread regression fails, then restore the fix. Never weaken the test.
5. Clear inherited PSXRS opt-ins; run focused CPU tests, fmt, clippy with warnings denied,
   workspace tests and Python script discovery with `PYTHONDONTWRITEBYTECODE=1`.
6. Review status/diff/log -10, commit only owned files using configured identity. No push/main or
   ledger changes. Report exact commands/counts, limitations and proposed GPU/Tetris commands.

## Expected files and ownership

- `crates/gpu/src/services/renderer/gfx10/resources.rs`; a focused sibling resource module if
  needed to retain the 200-line source limit.
- Focused CPU/device tests and their test-only fixtures/module declarations.
- Constants only if a new constant is actually needed.
- This wave document. Shared watch/tracker/transport/shader/runtime behavior remains out of scope.

## Correctness and review gates

The existing helper and tracker stay single-source. Unknown/changing/untracked memory reads in
full; an unchanged answer requires an eligible kept image of the complete range. Target and HTILE
aliases remain refused, including new targets of this draw. No invented gain or 60 fps claim.
Current Tetris evidence is historical 4,361 ms of texture reads / 251 active frames; this slice's
performance remains unknown until real verification. Deadline: first CPU slice about 30 minutes;
report a blocker rather than expanding scope. Release CPU grant only after owned commands exit.

## Results

### Built

The PS5 texture resource caller now uses shared `watched_texture` exactly once per guest texture
use. `resources.rs::Sources::texture` delegates its existing descriptor/target handling to the
focused `resource_textures.rs` module so the source stays below 200 lines. Its `in_memory` checks
the full padded layout against `within_limit` before cache lookup or watch, puts the existing
full-read/compare and both gfx10 read counters inside the fallback closure, and stores the returned
stamp in `TextureSpec`. The shared helper, tracker and PS4 path are unchanged.

`Checked::watch` still refuses to vouch for target/stencil/HTILE memory, forcing the existing named
read refusal; `build::apart` still checks the complete texture length against this draw's new
targets. Exact matching rendered targets retain their previous device-image binding path.

Files changed/added:

- Production: `crates/gpu/src/services/renderer/gfx10/resources.rs`, new
  `resource_textures.rs` beside it.
- Unit tests: new `gfx10/tests/resource_textures.rs`, existing `gfx10/tests/build.rs`.
- CPU integration: `crates/gpu/tests/gfx10_texture_watch_cpu.rs`, new test-only
  `tests/support/watch_cpu/{mod,constants,platform,renderer,cases}.rs`.
- Future device fixture: `crates/gpu/tests/gfx10_texture_watch_device.rs`; the existing
  `tests/support/gfx10_title.rs` gains an access-decorator constructor, keeping its old constructor
  behavior and opt-in guard.
- This document. No constants in production, shared tracker, transport, shader, runtime or ledger
  changes; no P02 work.

**CPU fixture boundary:** it compiles the actual production PS5 resource binding module, shared
`texture_reads`/`texture_watch`, request types, descriptors/layouts, Checked wrapper, counters and
KeptTexture accessors by path. Its opaque `Image` is inert; its scratch allocator and transport-read
adapters are test doubles. No Vulkan handle is fabricated and no driver is loaded. Thus its
1,000-use result proves the caller's skip/fallback and stamp behavior, **not** real image lifetime
or rendered pixels. The five library tests additionally use the real read/pool adapters. The
separate device fixture covers the complete AGC→PS5 builder→real image cache→presenter path.

### Tests

Every command ran in `D:\Projects\psxrs-x9-ps5-watch`, foreground and supervised. Before command
groups, inherited PSXRS opt-ins were cleared with this environment-only prefix:

```powershell
foreach ($name in @([Environment]::GetEnvironmentVariables('Process').Keys)) {
    if ($name -like 'PSXRS_*') {
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
}
```

| Command | Result |
|---|---|
| `cargo test -p gpu --test gfx10_texture_watch_cpu -- --test-threads=1` | 25 passed, 0 failed; includes 8 new caller cases and existing included helper cases |
| After clearing opt-ins, `$env:PSXRS_WATCH_CHECK='1'; cargo test -p gpu --test gfx10_texture_watch_cpu -- --test-threads=1` | 25 passed; checking mode reads all 1,001 uses instead of skipping |
| `cargo test -p gpu --lib ps5_ -- --test-threads=1` | Final 5 passed: stamp/order, unknown/error, full range limit, old target/stencil/HTILE exclusion, own-new-target full-length exclusion |
| `cargo fmt --all` then `cargo fmt --all --check` | pass; final check exit 0 |
| `cargo clippy --all-targets -- -D warnings` | final exit 0 |
| `cargo test --workspace --quiet` | final **2,125 reported passing results**, 0 failed, exit 0; style gate included |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p 'test_*.py'` | **44 passed**, 24.159 s, exit 0; scripts unchanged |
| `git diff --check` | exit 0 |

Workspace totals were summed from every `test result` line in the command's captured output.
They include existing opt-in tests returning early and duplicate source tests included by test
harnesses; they are not a count of unique behaviors or GPU executions. An earlier full gate passed
2,124 before adding the final own-new-target CPU fixture; the final gate above supersedes it.

Meaningful new cases:

- One fresh read followed by 1,000 stable uses: **1 total underlying texture read**, 1,001 watches;
  checking mode: 1,001 reads. The original bytes and returned stamps are retained.
- Guest writes to the first and last texel are seen on the next use; each forces a full read.
- Remap modeled by changed layout with unchanged epoch and zeroed bytes: zeroes are read. A
  later protection change plus read failure retains a named whole-range error. These test the
  caller's response to the tracker contract, not Windows tracking itself.
- Unknown watch (old/untracked image), no kept stamp and wrong kept length read in full; no
  partial or wrongly sized cached content escapes.
- Cached textures overlapping an old target or HTILE cannot skip Checked. Additional library
  tests cover stencil and an oversized range before even cache lookup. Own-new-target CPU test
  starts the texture outside the target but overlaps with its tail, requiring the full length.
- The device fixture (compiled, **GPU path not run**) asserts 1,000 stable full-path draws,
  actual fallback-counter deltas, exact pixels after first/last-texel mutations, and refusal of
  a cached texture overlapping a new target, leaving the prior completed frame unchanged.

**Mutation proof (actually run):** apply_patch temporarily replaced the production PS5
`watched_texture(...)` call by `read(kept(&key))?` and `stamp = None`, restoring the old behavior.

```powershell
cargo test -p gpu --test gfx10_texture_watch_cpu ps5_1000_unchanged_uses_do_not_reread -- --exact services::renderer::cases::ps5_1000_unchanged_uses_do_not_reread --nocapture
```

Exit **101**, one executed test failed: `PS5 skipped uses must not call the full-read fallback`,
left **1001**, right **1**. The temporary mutation produced the expected unused-import warning.
The helper call was restored with apply_patch; the unchanged test then passed with the full
25-case fixture and final gates. No mutation remains and no assertion was weakened.

The first CPU integration compile failed because including `src/constants.rs` directly resolves
its nested modules differently; a small test constants module, matching the repository's existing
device-fixture pattern, fixed that. One initial library filter `resource_textures` selected zero
tests (module is named `texture`); it is not counted as verification. The corrected `ps5_` filter
executed all five final cases.

### Verified

Production caller behavior and the CPU tests above; no speed measurement. All commands completed.
A final Win32 process query found no process executable under this worktree and no matching
compiler/test/Python command line referring to it. No process needed killing. A post-gate CPU
sample reported 6% total load; it is not a during-test performance measurement. No quiet wait.

### Unproven and proposed next grant

No GPU/window/title run, package relink, title build or release host build was launched. Device
image lifetime/pixels, real Windows write-watch coverage through this PS5 route and Tetris speed
remain unproven. No new 60 fps claim. The CPU grant is released after the commit/report; P02 waits
for P01 review, separately granted GPU acceptance and an accepted-base worktree.

**Proposed focused device grant, not executed:** sole workload across both cards, PCI bus04,
this wave owns cargo/test child PIDs, 180 s command bound, no automatic retry. Confirm bus04 is
available and the device line names it; verify the validation layer is available before launch.
Clear opt-ins as above, then:

```powershell
$env:PSXRS_VULKAN='1'
$env:VK_LAYER_PATH='D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'
cargo test -p gpu --test gfx10_texture_watch_device -- --nocapture --test-threads=1
# Only after the first command succeeds, a separate invocation in checking mode:
$env:PSXRS_WATCH_CHECK='1'
cargo test -p gpu --test gfx10_texture_watch_device -- --nocapture --test-threads=1
```

Require one actually executed device case per invocation, exact pixels and counts, zero watch
disagreements and no new validation error. Stop/release only after owned processes exit. Clear
device opt-ins again before any ordinary CPU gate.

**Proposed bounded Tetris checks, not executed:** first build only this worktree's release host
under a CPU grant (`cargo build --release -p cli --bin psxrs-build`). No package relink or game
rebuild. The preserved package/image below is read-only. Then, under the separately granted sole
bus04 workload, use the existing quiet harness with a **240 s player cap**, at most 30 s shutdown,
and a 360 s enclosing foreground command bound. Check then skip, sequentially:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-ps5-watch\target\release\psxrs-build.exe --seconds 240 --label p01-tetris-check --env PSXRS_WATCH_CHECK=1 --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs\target\accepted-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-x9-ps5-watch\target\release\psxrs-build.exe --seconds 240 --label p01-tetris-skip --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
```

The existing CLI has **no frame-count stop option**. Supervise the active falling-piece checkpoint,
record accepted-frame status there, and close after at least 120 additional active frames using
the existing PID-owned control commands from a supervising call:

```powershell
py scripts/quiet_play.py --send <owned-player-pid> status
py scripts/quiet_play.py --close <owned-player-pid>
```

The 240 s cap is a hard stop even if the route has not reached active play; that is failed/incomplete
verification, not permission to count menus or extend indefinitely. Exclude game-over. Confirm
zero disagreements in check mode before the skip run, then reduced actual texture reads with no
fault/refusal/render regression. Inspect captures and preserved-image hash, normal exit and owned
PIDs. These short checks accept P01 only; controlled sustained X9 acceptance remains docs/09 §7.

### Slips

None. Edits used one-file apply_patch calls and cargo fmt. The compiler/filter iterations and
deliberate mutation failure are recorded above. No GPU self-allocation, detached work, main/push,
ledger or unrelated implementation changes.

### Questions

None blocking CPU review. Next lead decision is the explicit focused GPU grant, then the bounded
Tetris grant if device checks pass. Keep gains unknown until those runs.
