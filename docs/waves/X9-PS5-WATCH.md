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

## Granted device/title continuation — 2026-12-02

Lead accepted CPU commit `4d7f230` for this verification slice and granted this agent exclusive
heavy CPU and sole GPU workload ownership, **GPU1 / PCI 00000000:04:00.0 only**. All other agents
are paused. Execute the two focused device commands above sequentially (180 s each), then only
if both pass build the release host and run the two 240 s Tetris checks (360 s enclosing commands).
No detached launches, GPU0, relink, game build or additional device suites. Stop on device loss or
driver reset without retry. An assertion failure requires a report/renewal before another GPU run.

Initial preflight: bus04 0% / 0 MiB and no listed process; bus02 desktop applications present.
No matching project/game/compiler/Python process was found by the preflight query. Total CPU
sample 12%; no quiet-machine wait. Verified the validation JSON and DLL exist at the path above.
Results and final cleanup follow below; earlier CPU-only statements describe the preceding grant.

### Built

No product or test code changed in this continuation. Executed the granted commands on `4d7f230`;
only this report is appended. Both device modes passed, then the release host built successfully
in **34.17 s** (21:08:19 start). No game build, relink, package edit or extra GPU suite.

### Tests — actual device results

Validation manifest: `VkLayer_khronos_validation.json`, API **1.4.363**, beside the verified DLL.
Both commands used the exact environment/argv above, on the RTX 5090 at **PCI bus04/device00**:

| Invocation | Local start | Result |
|---|---|---|
| `cargo test -p gpu --test gfx10_texture_watch_device -- --nocapture --test-threads=1`, `PSXRS_VULKAN=1` | 21:06:50.872 | **1 passed**, 17.28 s execution; 2.15 s compile |
| Same, separate process with `PSXRS_WATCH_CHECK=1` | 21:07:37.686 | **1 passed**, 16.96 s execution |

The executed assertions prove: one initial 65,536-byte texture read, then **1,000 draws with no
additional texture-byte read** in skip mode; 1,000 fallback reads in checking mode; **1,001 watch
calls** in either. Both gfx10 fallback counters match. All 128×128 pixels match after initial
upload, the reuse sequence, and each first/last-texel mutation. A cached texture overlapping the
draw's new target is refused, and the previous completed frame remains unchanged. Watch-disagreement
assertions passed in both modes. This is now actual device evidence, not the CPU image double.

**Validation was not clean:** each invocation emitted **one**
`VUID-VkImageViewCreateInfo-image-04441`, for a view of the transfer-only presenter image.
This is the preexisting message recorded throughout BATCH/READS, not a newly observed kind.
No other validation message, device loss or reset appeared. No `00067` was reported in these
headless tests (they do not exercise a windowed swapchain). No retry or correction was needed.
After each invocation the process query found no test/cargo/player process and bus04 was 0 MiB.
CPU cleanup samples were 3% and 13%; these are boundary samples, not in-test averages.

### Verified — bounded Tetris runs

Commands were exactly the two `play.py` commands above, with **360000 ms** foreground tool bounds,
cleared inherited PSXRS/VK variables, and `PYTHONDONTWRITEBYTECODE=1`. Khronos validation was enabled
for the focused device tests, **not** these performance runs. The same new host and preserved
read-only package/image served both modes. Local run roots under this worktree's `build/play/`:

- **Check:** `20261202-210916-p01-tetris-check`, player PID **6164** (control-pipe identity).
  Route complete **138.1 s**. Player quit normally at the cap; `result.json`: **240.8 s, exit 0**,
  `test_run_used 0`, image unchanged. The post-player report generation exceeded the enclosing
  360 s limit; result/log/captures were already valid. No game rerun. At 21:15:33 no owned project/
  Python process remained and bus04 was empty. Counters were recovered by read-only summary.
- **Skip:** `20261202-211553-p01-tetris-skip`, player PID **15472**. Route complete **126.4 s**.
  `result.json`: **240.6 s, exit 0**, `test_run_used 0`, image unchanged. Report generation completed
  inside the enclosing bound. Its default `[300,590]` window lies outside the run: the report's
  aggregate 52.7 and empty-window 0.00 are **not** active-gameplay results.

Active comparisons use five whole progress rows each, selected by these exact read-only commands:

```powershell
py scripts/play.py summary build/play/20261202-210916-p01-tetris-check 180 230
py scripts/play.py summary build/play/20261202-211553-p01-tetris-skip 170 220
```

| Active interval | Check 180–230 s | Skip 170–220 s |
|---|---|---|
| Completed flips / whole-row elapsed | **1,293 / 50.1 s = 25.82 fps** | **2,848 / 50.1 s = 56.90 fps** |
| Row frame medians (precise log values) | 37.6, 37.7, 37.9, 39.3, 39.2 ms | 17.4, 17.5, 17.5, 17.5, 17.5 ms |
| Row p95 range | 40.9–42.3 ms | 18.3–18.5 ms |
| Worst frame in these rows | 50.8 ms | 24.1 ms |
| Texture full-read/compare fallback uses | **22,065** | **2,848** |
| Texture fallback bytes (sum of rounded MB rows) | **134,657.8 MB** | **5.5 MB** |
| Texture fallback time (sum of ms rows) | **23,518 ms** | **10 ms** |
| Actual skipped texture uses in this interval | 0 (checking) | **45,774** |
| CPU load samples | 7% | 7–8% |
| Observed active GPU1 load / memory | about 10–14% / 760 MiB | about 14–16% / 760 MiB |
| Refusal/fault/stop lines, interval and whole run | **0 / 0** | **0 / 0** |

Traceability for texture totals: check `player.out.txt` gfx10-read rows **916,963,1010,1057,1104**;
skip **869,916,963,1010,1057**. Skip watch cumulative skipped count changes from **69,188** before
the window to **114,962** after it. These are read skips, not omitted draws. PS4-only submit/
measured counters still report zero on PS5; that is missing counter coverage, not zero work.

Visual/state checks (opened, 1920×1080): check `073-watch.png` at 183.9 s shows a falling green
piece, TIME 00:00:36; `082-watch.png` at 229.5 s shows a falling orange piece, TIME 00:01:15.
Skip `067-watch.png` at 172.6 s shows a falling blue piece, TIME 00:00:44; `076-watch.png` at
218.2 s shows a falling orange piece, TIME 00:01:29. Its final `080-watch.png` at 238.7 s is
still active, TIME 00:01:50. No menu/game-over frame is counted in the selected windows. Both
are the same early Score Attack phase, shifted for the different route duration; piece sequences,
background and precise game clocks differ, so this is **not deterministic same-board A/B**.
The comparison is check versus skip on the same candidate, not a rebuilt old-main comparison.
It exceeds the required 120 active frames in both modes, but neither is sustained controlled play.

**Write-watch evidence (last emitted progress row, cumulative, not an invented shutdown total):**

| Counter | Check | Skip |
|---|---|---|
| Texture uses | 71,046 | 145,159 |
| Nothing cached yet | 45 | 45 |
| Changed, same bytes | 6,212 | 10,903 |
| Changed, genuinely different bytes | **1,037** | **905** |
| Unchanged checked equal | **63,752** | 0 |
| Unchanged skipped | 0 | **133,306** |
| Checked disagreements | **0** | 0 (unchanged uses are not checked in skip mode) |
| Unknown-watch responses | **0** | **0** |

The real changed-byte events occur during bring-up/menu transitions; these selected active rows
have no new different-byte events. Changed reports still enter fallback during active play.
**Unknown fallback was not exercised by either real title run.** Its previous CPU caller fixture
and real-adapter tests remain the evidence for that contract; these runs cannot satisfy a demand
for an observed unknown title response. No artificial untracked-memory mode or new run was added.

**Integrity:** SHA-256 before the runs and after both completed was identical:

| File | SHA-256 |
|---|---|
| Preserved `tetris-slots/lift-image.exe` | `986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c` |
| Preserved `tetris-slots/manifest.json` | `ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd` |
| This worktree's release `psxrs-build.exe` | `5c8fe8518b618b3dda1bbc772019d54ee11efe91b2f287247b9c2fe8e75ab789` |

Cleanup at 21:22:12: bus04 **0 MiB/0%**, no player/guest/test/compiler process; the concurrently
invoked read-only summary was the sole matching Python launcher (PID15440). After it returned,
the final 21:22:57 process query found no matching project/compiler/Python process. Both known
player PIDs were absent. No kill was needed. System event queries from 21:06:50 through cleanup
found no Display/nvlddmkm event. Bus02 retained desktop applications; no workload was launched
there. No whole-machine quiet wait. Both CPU/GPU grants are released after this report commit.

### Unproven

P01 now has real device correctness and a substantial short active-play improvement; **56.90 fps
does not close 60 fps/X9**. Physical controls, long active play, audio verification, unknown-watch
fallback in a real title, broader PS5 games and Neptunia regression evidence remain outside these
runs. The known 04441 validation defect remains. Report generation timeout is a harness issue,
not hidden as a clean full-harness result. Do not sum texture savings with nested timers.

### Slips

None in resource/source ownership. Check-run report generation hit the authorized timeout after
clean player exit; preserved artifacts were summarized without a rerun, as instructed. All four
GPU invocations were authorized and sequential. No new assertion failed and no retry occurred.

### Questions

No implementation question. Lead acceptance should retain the explicit unknown-fallback title
coverage gap and the 04441 debt, then decide P01 merge and the accepted-base P02 continuation.
