# W-FLWIN: inFAMOUS First Light on Windows

Worktree `D:\Projects\psxrs-flwin`, branch `wave-flwin`, from `gameplay-60fps` at `cc9c005a`.
Title CUSA00575 (`D:\Projects\psxrs\games\FirstLight`), `lift` backend, two-process lift peer,
Vulkan on an RTX 5090 (bus 02 for correctness runs, bus 04 for speed runs). Host: Core Ultra 9
285K, 2x RTX 5090, Windows 10.

Owner's goal (2026-12-11): no crash, no stutter, as near 60 fps as this machine gets, a correct
picture. The deliverable is `firstlight-play` reaching controllable gameplay with those four
properties, not a diagnosis.

References, read-only (docs/00 §2: GPL-2 ones are studied and reimplemented, never copied; a
value taken from one is `reference-matched` with file:line): `D:\Projects\PS4Recomp` (GPL-2),
`D:\Projects\rps5e` (GPL-2), `D:\Projects\rpcsx` (GPL-2), `D:\Projects\Kyty` (MIT).

## Plan, by blocker

Each item: the evidence that names it, the fix, the test, the run that verifies it. An item is
entered in "Results" below with its commit when it lands.

### A. Crash and guest stop (first)

A1. **The stop at about 6.3 s**: `draw command buffer 6 ... PM4 packet at word 2343: guest
memory: a draw reads 0x21dfe000 bytes at 0x848022000` (`renderer/stages.rs::within_limit`, a
read over the 256 MiB limit). First step: the whole message and the draw's registers from a
run with `PSXRS_DIAG_DRAW_TRACE`, to name which read it is (index bytes, a V#, a T#, a table).
Hypothesis: the range is derived from index data that is stale or not the draw's (the lead's
brief); disproved if the index bytes in guest memory at the draw are sane and the arithmetic
is right. The fix follows what the read turns out to be. Reference for the extent of a V# and
of an index buffer: PS4Recomp `3rdparty/gcn-recompiler/src/shader_recompiler/ir/passes/
resource_patching_pass.cpp:310-317, 425-428, 459-467` (already recorded in
`renderer/vertex_range.rs`), and each reference's draw-index packet handling (lines recorded
with the fix).

A2. **The access violation about 7.6 s in, no log.** A stack with cdb attached by PID to the
harness-started player (`sxd av`, second-chance `kn`), in the lift peer and in the host.
Compare the Windows-only paths (two-process peer, F6 in-image sync, GuestView section mirrors,
page-protection write watch) with the Mac's single-process path where the stack points.

A3. **`wave_f64` crashes** (`PSXRS_VULKAN=1 PSXRS_GPU_BUS=02 cargo test -p gpu --test
wave_f64`): a stack for it too; program `a8b68717` (exposure) takes the wave model on
`v_cvt_f64_i32`. Fix the crash; then translate `v_cvt_f64_i32` on the lane path if the title
still needs the wave model only for it (docs/20 §8.2). References: rps5e
`crates/ps5shader/src/translate/float.rs`, rpcsx `rpcsx/gpu/lib/gcn-shader/shaders/rdna.glsl`,
Kyty `source/emulator/src/Graphics/ShaderParse.cpp` (lines recorded with the fix).

A4. Whatever stops the route after these, in the order the runs show it: `firstlight-smoke`
(60 s), `firstlight-title` (120 s), then `firstlight-play` (660 s).

### B. Stutter

Only once the route runs. `py scripts/play.py stalls <run> <from> <to>` and the frame rows
name the multi-second stalls; `PSXRS_DIAG_RETIRES`, `PSXRS_DIAG_PASSES` and the measured
timers name their cause (shader and pipeline compiles on first use, wave settles, write-watch
first passes). Candidates from the references: a pipeline and module cache kept across runs
and compiled off the command thread (rpcsx `rpcsx/gpu/Cache.cpp`, PS4Recomp's shader cache;
lines recorded with the fix).

### C. Frame rate

On bus 04 alone (`firstlight-bench`, then the play route), with CPU load recorded. The Mac
lane's split of the pier's frame (docs/20 §15.1: packet runs, wave settles, device time) is
the starting list; this machine's own split decides the order. docs/20 §8.1 (deferred image
write-back) and §8.4 (packet-run cost) are the known candidates.

### D. Picture

The four GFX-FL fixes are in the base. What the Windows contact sheets still show wrong is
listed here from the first clean route, then traced with `PSXRS_DIAG_PASS_DUMP`. Known open
from the Mac lane: pale upright bands (GFX-FL "still open"), one bright-pink frame in a camera
turn, a compute dispatch's samples not reading `FORCE_DEGAMMA`. Not redone: what docs/20 §6
ruled out (the lighting dispatch, the presenter, an unbound texture).

## Expected files

`crates/gpu/src/services/renderer/*` (the draw's reads), `crates/gpu/src/services/platform/*`
(wave model, section views), `crates/shader/src/{lane,wave,translate}` (the f64 opcode),
`crates/os` (Windows-only sync or memory gaps), tests beside each, this document.

## Verification

Per fix a unit test that fails before and passes after; device tests opt-in. Gates at each
commit: `cargo fmt -p <crate> -- --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace` (with `PSXRS_SPIRV_VAL`), `cargo test -p cli --test style`.
Real runs from `D:\Projects\psxrs` with this worktree's host relinked into
`games\FirstLight`: frames, fps mean, frame-time median/p95/p99, stalls, how the run ended, and
the picture as read from the contact sheets.

## Results

(entered as work lands)
