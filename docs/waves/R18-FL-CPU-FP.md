# R18-FL-CPU-FP — specialize hot lifted floating-point helpers

## Brief

Existing branch/worktree, owner standing authority, First Light only; no agents or push.
Base implementation `74ae12db` plus diagnostic/report checkpoints. Goal: reduce proven
CPU floating-point helper overhead without changing x86 arithmetic or MXCSR behavior.
Read docs/00, docs/04, translator SIMD/MXCSR implementation and existing FP tests.

Evidence: the retained valid R18 draw-path trace's same 33-frame interval
0.578509–6.354813 s contains 881 one-millisecond leaf samples in `lx_fp32` on
guest worker `0x4cd4fb`, 211 in `lx_mul_ss`, 123 in `lx_round_mode`.
`lx_fp32` alone accounts for 26.697 sampled ms/frame, not a promised speedup.
The CPU image has remained unchanged since that trace.

Hypothesis: the generic scalar arithmetic helper survives as an out-of-line
operation switch despite callers supplying constant operations. Specializing it
through explicit inlining may remove repeated calls/dispatch and expose packed
operations. Falsifier: generated host code already specializes the helper, or
bounded microbenchmarks show no improvement. Inspect emitted code first.

Expected files: `crates/translator/src/c_simd.rs`, focused translator FP tests
and benchmark verification artifacts. No relaxed math, contraction, omitted
flags, title-specific lowering or CPU-image reuse after a translator change.
Compare both outputs and exception flags across existing rounding/denormal/NaN
fixtures; preserve `-ffp-contract=off`. Check code-size growth.

Heavy work remains sequential. Bounded CPU-only inspection/fixtures precede
the workspace gate and any actual First Light rebuild/run. Game builds remain
in the normal game location and dumps read-only.

## Built

Forced helper inlining was tried and rejected. The real hot chunk's object contains
an out-of-line `lx_fp32` operation switch, but inlining did not improve the bounded
probe: a direct loop was effectively unchanged, and a no-inline caller exercising
packed add/subtract/multiply took 133.4–134.4 ms before versus 142.4–143.9 ms after.
The change was reverted before any game rebuild. 62,208 input/operation/mode
cases had byte-identical outputs and MXCSR; existing arm64 flag tests also passed.

Implemented candidate `5ca52ef4`: four scalar helper calls become one native packed operation
for finite, nonzero normal float32 inputs on arm64. Keep the original path for
zeros, denormals, infinities and NaNs; preserve rounding and sticky flags, and
apply the existing signed FTZ rule to subnormal outputs. Only add/subtract/multiply/
divide packed lanes qualify. No contraction or relaxed arithmetic.
Files: `c_arm64_fp.rs`, emission registration, guarded `c_simd.rs` dispatch,
and focused bit/flag differential verification. The original unmodified
CPU header is retained as the comparison baseline in `build/r18-fl-cpu-fp/before.h`.

## Tests

Inlining probe and arm64 flags passed correctness but showed no timing benefit.
The packed candidate passes 62,208 baseline-header comparisons of complete
output words and MXCSR across scalar/packed forms, six operations, four rounding
modes, DAZ/FTZ combinations, normals, zeros, denormals, infinities and NaNs.
The maintained arm64 fixture additionally compares 128/256-bit packed operations
against sequential scalar lanes, including other lanes' sticky exceptions.
`lx_mul_ps128` disassembly contains `fmul.4s` behind the integer classification
guard, with the original scalar helper calls in the fallback.

Alternating bounded microbenchmark: baseline 141.5/141.6/142.8 ms, packed
42.5/44.5/41.5 ms for ten million packed add/subtract/multiply calls. Outputs and
flags agree. This is not an end-to-end speed claim. Artifacts are under
`build/r18-fl-cpu-fp/`; full gates are recorded below; real-image validation remains.

Translator tests, both workspace clippy targets and workspace behavior tests passed.
The workspace gate found only `c_simd.rs` at 202 wrapped lines; condensed its
existing FPSR comment and reran style successfully. Combined result: 5694 passed,
0 unresolved failures, 30 ignored. The helper parser initially treated a raw
`__attribute__` as a function name; using the existing `LX_ALWAYS_INLINE` macro
resolved it and the full translator suite passed.

Compiled the real hot `chunk_00086.c` against the candidate header at the image's
flags. Text grew from 2,772,604 to 2,773,968 bytes (+1,364, about 0.05%); the actual
chunk's multiply helper contains the guarded `fmul.4s` path. No game-source rewrite.

## Verified

The existing same-frame Time Profiler sample ranking, output/flag fixtures,
microbenchmark and actual hot-chunk compilation above. Checkpoint `5ca52ef4`.

## Live image (2026-12-10, resumed session)

Rebuild finished from the preserved cache: `@result ok`, 92 cache hits, 24 misses.
Candidate `lift-image.dylib` SHA-256
`3aed7a2b2fd531f452cd3809be76e5d92f0c8856acb9f4a2e877b0a42720cc33`
(277,818,064 bytes). Baseline image hash is unchanged and different. Host remains
`3cffb1d96c2ddf2f32e84e1108ce1a6df97731ed01cfc515baf78c8ac5467cf8`.
Owned build PID 25613, load at start about 2.3. Log
`build/r18-fl-cpu-fp/resume-build.log`.

Route `build/play/20261210-211351-r18-fl-cpu-packed`: lift/arm64, MoltenVK,
505.1 s, 49/49 steps, socket quit, player exit 0. Harness/player/watcher
27776/27780/27775 exited; supervisor reason none, owned processes gone.
Harness verdict failed on the inherited mutex-unlock refusals. Image unchanged
after the run. Machine load on the 320–400 s pier window was 16–18% (mean 16.8%);
process CPU about 208%. Official frames: 500 whole frames, median/p95
**160.062/168.281 ms, 6.269 fps** (459 frames away from captures, same median).
This is the same class as the pre-candidate 164.992/174.380 ms pier. It is not a
matched-load speed claim and not a 60 fps result.

Pier captures 010, 012, 016 and 019 still show pink-white hair streaks, strong
sun wash, and white rims on the boat. World, jacket, HUD and minimap textures
are present in those shots. Capture 006 is black; the harness logged a slow-frame
capture timeout there, so it is not a missing-texture verdict. No device-fault
stop.

## Lane-defer host (2026-12-10 night)

Uncommitted host on top of `a59e9a20`. Release binary SHA-256
`68768bf8ce0a107474779b221c1ffd9fa2a78737e18484ca8d0067d677e3313f`
(15,286,712 bytes, mtime 2026-12-10 22:12). Guest image was not rebuilt.
A lane dispatch that stores no non-target image is submitted and not waited
for; views stay alive until the wave run retires. Stores still settle and
`take_stored` still copies them back. Device fixture
`lane_image_defer::a_deferred_image_lane_sees_the_drawn_color_without_waiting`
passed on MoltenVK, along with the stencil, logical-part and lane write-back
tests. The wave-model image path was not changed.

Route `build/play/20261210-221518-r18-fl-lane-defer`: 49/49, player exit 0,
harness exit 1 on the same mutex. Official 320–400 s: 242 frames, median/p95
**327.364/365.175 ms, 3.048 fps**, harness load mean 45.9. Need for Speed
Most Wanted was at about 500% CPU for that window, so the wall clock is not
this host's speed. Exclusive counters in that window: packet runs 53.8/frame
and 146 ms, wave settles **10.5/frame and 21.4 ms**. The quiet pier above was
9.9 settles/frame and 28.1 ms. The settle count did not fall. Capture
`016-pier.png` is still pink hair and a blown sun, and it is not black.
Full account, research findings and the unfinished fixes:
`docs/20-MACOS-HANDOFF.md`.

## Unproven

That the packed candidate changed game speed or any visible fault. The
lane-defer host did not either: settle count held at about 10 per frame, and
the picture did not change. Correct graphics, audible audio, unrestricted
progression and about 60 fps remain open. On the quiet pier, exclusive
`Span::Packets` was about 3.7 s per 10 s (~59 ms/frame) and `Span::WaveSettles`
about 1.8 s (~28 ms/frame). Historical GPU union of about 41 ms/frame is still
above 16.7 ms and was not remeasured on these hosts.

## Slips

First rebuild wrapper made the build a session leader; its own `setpgid(0, 0)`
then failed with EPERM before compilation. PID 15138 exited. Relaunched without
creating a session, allowing the build's existing process-group confinement;
timeout cleanup checks that the owned PID is its group leader before signaling.
Owner requested session wrap on 2026-12-10. Rebuild was still compiling, so owned
group 15155 received SIGTERM; build exited -15 at 92/116 compile progress.
Wrapper 15153 and all 16 recorded compiler descendants exited. No SIGKILL needed.
Partial normal-path artifacts are preserved; **rebuild required before testing the
candidate**. Existing image and retained baseline both hash
`0d0ea6f656c4f568c517b0bcae7d063d9ba892194ff0cce234a35b1a73dce4a2`.
Logs: `game-build.log`, `game-build-group.log`, `wrap-owned-before.json`,
`wrap-cleanup.json`. No new live run was started after the wrap instruction.

## Questions

None; standing authority.
