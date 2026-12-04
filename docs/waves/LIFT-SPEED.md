# LIFT-SPEED — why Neptunia's lifted code is slow, and what to change (plan, 2026-12-04)

Lead's brief: lane 1's ranking (`docs/waves/X9-PRESENT.md` at `61039edd`, run
`psxrs-x9-present\build\play\20261204-084015-rank-nep`, thread-1 sampler on) shows Neptunia's
combat frame is serial: about **14.2 ms of the game's own code on thread 1** (lifted 45%, runner
8%, outside 1% of a 26.4 ms frame), then about 11.9 ms waiting for its submitted buffer. Even with
the GPU path at 0 the frame is about 14.2 ms, so the lifted code itself must get faster. This is
the evidence and a ranked plan. Nothing here is built yet. Read only, apart from compiling single
extracted functions to assembly in a scratch folder (no package, no product change).

## 1. Where the time is (the sampler, combat windows 250–470 s, 22 windows)

Thread 1, 1 ms sampling, about 7,400 samples a window: HLE 45% (almost all
`sceKernelWaitEqueue`, the wait for the GPU), lifted 45%, runner 8.5%, outside 1%.

**Lifted functions** (sum of the per-window top-20 lists, 72.6 k lifted samples in all):

| Function | Samples | Share of lifted |
|---|---:|---:|
| `f_14072c9d0` | 6,190 | 8.5% |
| `f_14071ba80` | 4,317 | 5.9% |
| `f_1405f8d20` | 4,203 | 5.8% |
| `f_14071c940` | 4,051 | 5.6% |
| `f_14071b7c0` | 3,776 | 5.2% |
| `f_14072d5d0` | 2,254 | 3.1% |
| `f_14088b3b0` | 2,169 | 3.0% |
| `f_142042442` | 1,317 | 1.8% |
| `f_1407147c0` | 1,231 | 1.7% |
| `f_14088bff0` | 1,143 | 1.6% |
| next 10 listed | about 3,500 | about 5% |

**The profile is moderately flat:** the top 10 functions are about 47% of lifted time, and the
rest is spread below the lists' cut. So per-function hand fixes don't pay; the cost is in how
every instruction is lifted. Speeding up the translator's output helps all of it.

**Runner** (about 14 k samples, 8.5% of the thread):

| Runner function | Samples | Share of runner | What it is |
|---|---:|---:|---|
| `lx_trace_dispatch` | 3,466 | 25% | called on **every** dynamic dispatch, in another translation unit (no inlining); it only checks a trace switch |
| `lx_materialize` | 1,919 | 14% | flags built from the lazy record, out of line in the runner |
| `lx_dispatch` | 1,757 | 13% | `switch(c->rip)` over 45,374 functions: a sparse switch, compiled as a compare tree (about 16 compares) |
| `lx_host_import` | 1,122 | 8% | import entry: in-image answers checked in turn, then `host_call` |

## 2. What the generated C does per x86 instruction

Read in `target/packages/neptunia-slots/generated` (chunk C) and `psxrs_cpu.h` (the runtime
header the translator emits), and confirmed by compiling hot functions alone to assembly with the
package's own flags (`-O2 -fno-vectorize -fno-slp-vectorize`, no `-march`, from
`crates/build/src/lift/toolchain.rs:12`). Each C statement is one x86 instruction.

**Example: `f_14071c940`** (5.6% of lifted time, a table scan with no calls). Its inner loop is
about 8 x86 instructions on the common path: two adds, a compare and branch, a load, an `xor`, a
`test` against memory, a branch. Compiled, **the loop is 182 host instructions** (static, both
paths), with 18 stack spills. Per guest instruction it pays for:

1. **Flags, eagerly.** `lx_flags` records each operation's operands, but first runs
   `f->old = lx_materialize(f)`: it materializes the *previous* operation's flags (parity table,
   carry, overflow, auxiliary) on every flag-writing instruction. "Lazy" flags are in effect eager,
   and the chain can't be dropped: every exit and every call stores `c->rflags =
   lx_materialize(&F)`, so the parity and overflow of the last operation stay live through loops.
   About 25–30% of the statements in the hot functions are `lx_flags`/`lx_cond`
   (`f_14072c9d0`: 49 + 20 of 228 lines; `f_14088b3b0`: 152 + 75 of 730). In
   `f_14071b7c0` the compiler gave up inlining it: 7 out-of-line `lx_materialize` calls.
2. **Every memory access is bounds-checked against `c->memory_size` and offset by
   `c->memory_base`, both loaded from the `Cpu` struct.** The accesses go through `may_alias`,
   `volatile` pointers, so after any guest store the compiler can't keep `memory_base` or
   `memory_size` in a register and reloads them (`movq 144(%r9)` in the loop). The failure branch
   stores into `c` too.
3. **Every guest call** (`emit_flow.rs::sync_state`/`direct_call`) stores all 16 registers into
   `c`, materializes the flags, runs `lx_mxcsr_leave` (`_mm_getcsr` + `_mm_setcsr`), sets `c->rip`,
   calls, checks `rip`/`rsp`, reloads 10 registers and runs `lx_mxcsr_enter` (`getcsr` +
   `setcsr`) again. `f_1405f8d20` makes 25 such calls, `f_14088b3b0` 37. `LDMXCSR` is a slow,
   partly serializing instruction; four MXCSR accesses a call are paid on every call of every
   function that uses floating point.
4. **Vector registers live in `c->ymm` in memory**: every SSE/AVX operation is `memcpy` in,
   per-lane C code, `memcpy` out (`lx_vec_get`/`lx_vec_put`), compiled with vectorization off
   and for baseline x86-64 (SSE2), so a guest `vaddps` or `vxorps` is many host instructions.
   `f_14071b7c0` (5.2% of lifted time): 107 lines of C → **1,529 host instructions**.
5. **Dynamic dispatch** (indirect calls and jumps) goes through `lx_dispatch`: a call into
   `lx_trace_dispatch` (another unit), then the 45,374-case sparse switch.

**What each costs, from the same loop compiled with one change at a time** (static loop
instructions; a guide to size, not a timing):

| Variant of `f_14071c940` | Loop instructions |
|---|---:|
| as shipped (`-O2`, no `-march`) | 182 |
| `-O3 -march=x86-64-v3` | 124 |
| guest base and size as constants (fixed reservation) | 164 |
| guest accesses not `volatile` | 182 (no repeated load in this loop) |
| `lx_flags` skips the materialize when all six flags are rewritten | 194 (only `add`/`sub` qualify; logic ops keep AF) |
| **truly lazy flags** (no materialize at each flag op) | **64** |

The flags are the largest single cost in this loop: about **2.8×** of its instructions.

## 3. What rps5e and KytyPS5 do differently (facts only)

Both run the guest's x86-64 **natively** in one process. There is no per-instruction translation
cost, and guest registers, flags and vectors are the host's own. rps5e's imports cost about
40–75 ns (`R/AGENTS.md:73`, docs/12 §1); KytyPS5 runs Tetris at 60 fps on this machine (docs/12
§7). Their cost sits at imports and syscalls, not in the game's code. psxrs's equivalent is the
run-in-place backend (`relinker` + `runtime_native`, docs/09 N01 / R3), which docs/01 §0 made
secondary to C-lift. docs/02's L0 step set the C-lift decision rule as **"lifted native within
2× of in place on the hot set"**. The loop above is about 8× by static count (182 host instructions
for an 8-instruction guest loop). That rule has not been measured on a title since; this plan
measures it again (§5, E2).

## 4. Ranked improvements

Expected gains are on the lifted 11.9 ms and the runner 2.1 ms a frame. They are inferred [I]
from the static counts and the sample shares; each has a measurement step.

| # | Change | Where | Expected | Size |
|---|---|---|---|---|
| **1** | **Flag liveness in the translator.** Per function, a backward pass over the CFG: emit flag computation only where a later instruction reads that flag before it is rewritten; fuse `cmp`/`test` + `jcc`/`setcc`/`cmovcc` into direct C conditions (`if (a < b)`); keep the lazy record only where flags cross a block edge live. Flags are dead across `call`/`ret` by the SysV ABI: don't materialize at calls and returns, keeping an opt-in exact mode (`PSXRS_LIFT_EXACT_FLAGS`) for any title that needs it | `crates/translator/src/{flags.rs, condition.rs, lower_alu.rs, lower_bits.rs, emit.rs, emit_flow.rs}`, `c_header.rs` (`lx_flags`, `lx_cond`) | **largest**: about 2.8× fewer instructions in flag-heavy loops; [I] 30–45% of lifted time | L |
| **2** | **Guest memory at a fixed host address.** Reserve the guest window (and F3's placeholder) at a fixed base, so `memory_base` and `memory_size` are immediates: one compare, an `lea`, no reloads. Rsp-relative stack accesses (thread-private) become non-`volatile`, so the compiler can merge and forward them | `lift/runner_image_c.rs` + `runner_c/views.rs` (fixed `VirtualAlloc2` base), `crates/translator/src/{c_memory.rs, operand.rs}`, `c_header.rs` | [I] 10–15% of lifted time | M |
| **3** | **MXCSR once per thread, not per call.** The guest's MXCSR is loaded when a guest thread enters and when a host import returns; lifted functions stop calling `lx_mxcsr_enter`/`leave` on every call and exit. `ldmxcsr`/`stmxcsr` in guest code update `c->mxcsr` and the live register | `emit_flow.rs` (sync/reload), `emit.rs` (prologue), `simd.rs:21-25`, runner `enter_guest`/`host_call` | [I] 5–10% of lifted time in call-heavy code (4 MXCSR accesses a call) | S–M |
| **4** | **Cheaper calls.** Write back only the registers the callee can read and reload only those it can change (SysV: the callee-saved set stays in locals), plus translator inlining of small leaf functions with no dispatch | `emit_flow.rs::{direct_call, sync_state}`, a call-site register summary in `targets.rs` | [I] 5–15% in call-heavy functions | L |
| **5** | **Vector registers in locals with native operations.** XMM/YMM as `__m128`/`__m256` locals, like the GPRs; each SSE/AVX operation as the host intrinsic; compile with `-march=x86-64-v3` (Jaguar's AVX/F16C/BMI1 are a subset; the host has AVX2) | `simd*.rs`, `c_simd.rs`, `c_fp_fast.rs`, `c_header.rs`, toolchain flags | [I] large in vector code (1,529 instructions for 107 lines in `f_14071b7c0`); 10–20% of lifted time | L |
| **6** | **Dispatch.** Drop the per-dispatch `lx_trace_dispatch` call (test the trace switch inline, or only when the image is built with tracing), and do docs/09 P08b: musttail direct edges to known starts and a page-indexed target table with exact RIP check instead of the 45 k-case switch | `lift/runner.rs:22`, `runner_c.rs:52`, `crates/translator/src/emit_table.rs` | the runner's 25% + 13% of 8.5%: about **0.8 ms a frame** | S (trace) + M (P08b) |
| **7** | **Compiler flags.** `-O3 -march=x86-64-v3`, vectorization on for the header's helpers | `lift/toolchain.rs:12` (object cache key changes: a full chunk rebuild) | [I] 10–30% (182 → 124 loop instructions) | S |

**Expected position** [I]: 1 + 2 + 3 + 7 take the lifted 11.9 ms to roughly 5–7 ms, and 6 takes
the runner 2.1 ms to about 1.3 ms. Thread 1's own work becomes about 6–8 ms. With lane 1's
interpreter cuts, the serial frame (guest work, then the wait) approaches 16.7 ms. 4 and 5 are
for what remains.

**Correctness for each.** Every change keeps the per-function equivalence the translator already
tests:
- 1 needs the flag-liveness pass to be exact for every reader: `jcc`, `setcc`, `cmovcc`,
  `adc`/`sbb`/`rcl`/`rcr`, `pushf`, `lahf`, and the `into`-style ones. A block's live-out flags
  must include those read by any successor.
- 2 keeps the out-of-range halt by name.
- 3 keeps MXCSR exceptions sticky (the status bits are read back into `c->mxcsr` at host imports
  and at `stmxcsr`).
- 4 keeps the `rip`/`rsp` return check (docs/09 §6.4).

## 5. Quick experiments (cheap, and they confirm a gain before the large items)

- **E1, compiler flags only:** `toolchain.rs` `FLAGS` → `-O3 -march=x86-64-v3` (vectorize on),
  relink the Neptunia package (every chunk recompiles; the object cache is keyed by flags), and
  one `neptunia-play` sampler run. Compare thread 1's lifted samples per frame with rank-nep (45%
  of 26.4 ms). CPU: a full chunk rebuild; GPU: one run. **Confirms item 7 cheaply**, and gives a
  first number for how far codegen alone moves.
- **E2, the L0 measurement docs/02 asked for:** time the ten hottest functions (§1) lifted
  against run-in-place on recorded inputs. Native runs them on the guest's own memory snapshot;
  the lift runs the generated C on the same snapshot. CPU only, a harness in `scripts/` or an
  opt-in test. This decides whether items 1–5 can reach the 2× rule, or whether the native backend
  (R3) is the route for the game's code.
- **E3, flags alone:** generate one hot function with item 1's liveness by hand-editing a copy of
  its C in scratch, and time both versions over a recorded input. This is the cheapest
  confirmation of the largest item before writing the pass.

### E3 result (2026-12-04, CPU, scratch harness)

`f_14071c940` as generated, against the same function with flag liveness applied by hand: every
compare-and-branch as a C condition, no flags materialized at its returns, the rest unchanged.
Built with llvm-mingw clang, timed with `QueryPerformanceCounter`, best of 5 rounds.
- **Input:** synthetic, shaped like the function's use: a table of N entries, one in eight
  passing the mask test, none ending the scan early. It was not recorded from the title; that
  needs a run.
- **Check:** before timing, both versions ran 49 seeds and left the same 16 registers, the same
  return `rip` and the same stored result. They differ only in `rflags`, which is the point.

| Entries | Package flags (`-O2`, baseline x86-64): generated / liveness | `-O3 -march=x86-64-v3`: generated / liveness |
|---|---|---|
| 8 | 67.4 / 32.4 ns (**2.1×**) | — |
| 64 | 375.1 / 101.2 ns (**3.7×**) | 226.6 / 104.0 ns (2.2×) |
| 512 | 2,837.5 / 682.2 ns (**4.2×**) | 1,679.1 / 699.5 ns (2.4×) |

In this loop, flag liveness alone is a **3.7–4.2×** speed-up at the package's flags. `-O3
-march=x86-64-v3` alone is 1.7× on the generated code and nothing more once the flags are gone:
the compiler's gain was mostly in the flag code. This supports item 1 as the largest change.

### E1 result (2026-12-04, bus 02, run `build\play\20261204-091740-e1-o3`)

The Neptunia package built again with `FLAGS = -O3 -march=x86-64-v3` (`target\packages\neptunia-v3`,
5 min 47 s at Below Normal; items 3 and 6 not in it), one `neptunia-play` run with
`PSXRS_LIFT_SAMPLE=1`: the route passed (part3), exit 0. Thread 1 in the combat windows
250–470 s (21 ten-second rows; per frame = the row's share of thread 1 times its frames' length;
the same script on both runs):

| | rank-nep (`-O2`, lane 1's host) | e1-o3 |
|---|---|---|
| Frame | 34.9 ms | 27.8 ms |
| Lifted | 15.2 ms | **12.1 ms (−20%)** |
| Runner | 2.9 ms | 2.3 ms |
| Own work (lifted + runner + outside) | 19.0 ms | **14.7 ms (−23%)** |

The hosts differ (lane 1's branch against this one), so the frame time is not a pure
comparison; the lifted and runner time per frame is the game's own code and is. `-march=x86-64-v3`
needs AVX2, BMI2 and FMA on the machine that runs the package (any Intel since Haswell, AMD since
Excavator). The build runs where it is played, so this holds unless a package is copied to an
older CPU.

## 6. Built (2026-12-04, branch `wave-audit-exec`)

- **Item 6, the dispatch trace inline** (`02cec7b6`): the table tests `lx_dispatch_trace` (no
  longer static) and calls `lx_trace_dispatch` only when tracing is not off. Probes that hook the
  trace store 3 for off (`runner::EVERY_DISPATCH`) so they still count every dispatch.
- **Item 3, MXCSR once per thread** (`a2fe317a`): `enter_guest` loads the guest's MXCSR and puts
  the caller's back; `lx_host_import` puts the host's back around the import. Lifted functions no
  longer save, load and restore it at entry, at every call and at every exit. `ldmxcsr`/`fxrstor`
  load the hardware; `stmxcsr`/`fxsave` and the fenv helper fold its flags into `c->mxcsr` first.
  Harnesses call lifted code through `lx_guest_call`, as the runner does. form_compare then found
  one form (`vaddps`, both operands NaN) the compiler had answered with the second operand's NaN:
  add and multiply were commutative to it. They are now the instruction itself (inline asm).
- **Item 1, flag liveness** (`862370d5`, `flag_live.rs`, `flag_scan.rs`): a backward pass per
  function. A flag-setting instruction whose earlier flags nobody reads records only its own
  (`lx_flags_new`); one whose own flags nobody reads records nothing (`lx_flags_none`). Code the
  pass does not understand, records under a condition and every exit except calls and returns read
  every flag. **Calls and returns follow the SysV ABI** (psABI 3.2.1: the status flags have no role
  in the calling sequence and are not preserved across calls): they publish `F.old` and a call
  leaves no flag defined. Before, a call published every flag and the caller kept its own record
  after the call, so the ABI mode changes only what a guest could see by reading flags across a
  call, which compiled code does not do. `PSXRS_LIFT_EXACT_FLAGS=1` at build time gives the exact
  mode (every call and return publishes every flag, as before); call_compare and stack_growth,
  which compare the host's flags after calls and returns, use it. form_compare, compare_flags and
  the executed tests pass in the ABI mode.
- **f_14071c940 from the real build** (`neptunia-live`, items 1/3/6, `-O3 -march=x86-64-v3`), in
  the E3 harness against the hand version: 32.9/31.5, 110.1/104.2, 744.1/698.9 ns for 8/64/512
  entries: **within 6% of the hand-written liveness**, where the generated code was 2.2× slower.
  Its 15 flag records: 7 `new`, 8 `none`.
- **Neptunia correctness and numbers** (bus 02, run `build\play\20261204-094011-live-136`,
  package `neptunia-live`: items 1, 3, 6 and E1's flags, ABI mode, `PSXRS_LIFT_SAMPLE=1`): route
  passed through part 3 into combat, exit 0, no anomaly, combat rendered (sheets). Thread 1, the
  same 21 combat rows as §5:

| | rank-nep (`-O2`) | e1-o3 (flags only) | live-136 (items 1/3/6 + flags) |
|---|---|---|---|
| Frame | 34.9 ms | 27.8 ms | **18.9 ms** |
| Lifted | 15.2 ms | 12.1 ms | **4.8 ms** |
| Runner | 2.9 ms | 2.3 ms | **1.5 ms** |
| Own work | 19.0 ms | 14.7 ms | **7.3 ms** |

  The goal was thread 1's own work at about 7 ms a frame in combat.
- **Tetris regression check** (bus 02, run `build\play\20261204-095516-tetris-live`, package
  `tetris-live`, the same build): route passed into play, 65 s of verified active play at 60 fps,
  every lateral, rotation and landing probe answered, 0 faults, no game over, exit 0. The scenario
  reports "inconclusive: active state lost" at 210 s: its placement drops every piece in one
  column, and the sheets show the board still playing. No hang or crash.
- **CPU requirement (lead's decision, accepted):** lifted code is built for `x86-64-v3` (AVX, AVX2,
  BMI1, BMI2, F16C, FMA, LZCNT, MOVBE: Intel Haswell or AMD Excavator and later). The manifest
  records it (`"cpu": "x86-64-v3"`, `toolchain::CPU_LEVEL`), and `lift-run` and `play` check this
  CPU before starting the image (`lift/cpu_level.rs`): a package copied to an older CPU stops
  with a message naming the missing features and asking for a new build, instead of crashing. A
  manifest without the field (built before) is baseline x86-64 and is not checked.
- **Item 2, the guest window at a fixed address** (`b1f84a9a`): packages are compiled with
  `-DLX_GUEST_FIXED=0x10000000000ull` (1 TiB up, in `toolchain::FLAGS`); the runtime header's
  `LX_MEMORY_BASE(c)`/`LX_MEMORY_SIZE(c)` are then constants, so a guest access adds and checks
  constants instead of loading `Cpu`'s fields again after every store. The runner reserves the
  window there (and the views' placeholder), and prints why if it can't. Harnesses with their own
  buffer leave the define out and keep the fields. In the E3 harness `f_14071c940` went from 110
  to 31 ns (64 entries) and 746 to 165 ns (512): with no reload in its loop the compiler
  vectorizes the scan. Neptunia (bus 02, `build\play\20261204-112237-fixed-2`): route passed into
  combat, exit 0, no anomaly, combat rendered; thread 1 in the same 21 combat rows **lifted 4.8
  → 3.7 ms, runner 1.5 → 1.3 ms, own work 7.3 → 6.2 ms** a frame. The `volatile` half of the
  item (thread-private stack accesses) is not done. Tetris (`build\play\20261204-113642-tetris-fixed`,
  the package's own host): route passed into play, 70 s of verified active play, every probe
  answered, 0 faults; game over at 213 s, when the scenario's one-column placement topped out
  the board (sheet 8).
- **Not run:** a Neptunia title run of the exact mode. The tests that compare flags across calls
  use it; one run costs a full build and about 9 minutes on bus 02.

**Recommended order:** E1 (cheap, one run) and E3 (scratch) now; then item 6's trace fix (S),
item 3 (S–M), item 1 (L) and item 2 (M); E2 before committing to 4 and 5.
