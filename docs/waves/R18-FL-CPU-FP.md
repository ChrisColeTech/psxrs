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

## Unproven

Live image correctness, game-speed benefit and full-game behavior of the packed
candidate. The current executable game image remains the pre-candidate baseline.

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
