# W-LIFT6, first slice - A fixed amount of host stack for jumps between lifted functions

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift6`, worktree `D:\Projects\psxrs-x78`, base
`5c7d699`. Sources, read-only and only to generate C: Tetris Forever and Neptunia x SK. No title is
built or run, and no object cache changes.

## Plan

1. List every place where control passes to another lifted function without returning, and what it
   compiles to today.
2. Make each one a tail call that clang must emit or refuse to compile. A header macro, `LX_TAIL`,
   holds `musttail`, and the emitter and every dispatcher write `LX_TAIL return f(c);`. All of them
   have the signature `void(Cpu*)`. `lx_host_import` does not, but it returns to its caller and
   never dispatches, so an ordinary call to it uses a fixed amount of stack. It does not change.
3. A host without `musttail` gets a defined result. WebAssembly without its tail-call feature
   keeps the ordinary call, as a documented limit; with the feature, it has the guarantee.
4. Prove it: `stack_growth` with a fixed bound up to 1,000,000 rounds, on every kind of transfer;
   the real generated runner; a build split into DLLs; and a check of the machine code.
5. Measure run time, compile time and code size, and compile one real chunk of each title.

What would disprove the approach: a transfer that clang refuses to compile, a loop whose stack use
depends on its rounds, or a changed guest or host MXCSR.

## Expected files

- `crates/translator/src/`: `c_header.rs`, `emit_flow.rs`, `emit_table.rs`
- `crates/build/src/lift/`: `runner.rs`, `runner_image_c.rs`, and tests for the real runner and for
  the split image
- `crates/translator/tests/`: `stack_growth`, and the tests that read the emitted text
- `docs/waves/evidence/lift6-host-stack-20261201.txt`

Added by the lead during the wave: the alignment of a guest thread's `Cpu`, as its own commit on
`5c7d699` (`e520b62`: `runner_transport_c.rs` and `tests/runner_threads.rs`).

## Results

Every number, command and limit: `evidence/lift6-host-stack-20261201.txt`.

### 1. Host stack use no longer depends on the number of rounds, on x86-64

Every transfer is now `LX_TAIL return f(c);`, with `musttail`. clang makes it a jump or refuses to
compile. This covers both emitters and every dispatcher on the path: `lx_dispatch` (functions and
its default), `lx_dynamic_dispatch` (import stubs) and the tests' own table. The trace hook
returns before the jump. In split images the jump goes through the import thunk, which is a jump
too. No trampoline is needed, as every function on the path has the same signature. The exception
is `lx_host_import`, which returns and never dispatches, so it did not change.

The MXCSR code did not change. Nothing points to its slots after `lx_mxcsr_leave`, and
`musttail` does not need LLVM to prove that, which is why the old code stayed a call.

**Inlined copies.** When clang inlines a function into its direct guest caller, the copy's
transfer must come back to that caller, so it is a call. It uses one frame for that guest call,
not one a round. Neptunia's chunk has 142 of these and none with inlining off. `stack_growth`
tests the shape.

### 2. Proof

63 loops use the same host stack at 10, 1,000 and 1,000,000 rounds, 384 bytes at most. Except for
x87 state, which is not compared, they end in the host CPU's state, including MXCSR at two
settings. The host's own MXCSR is checked at every dispatch. On the old code, all 40 of the MXCSR
cases that existed then pass the 2,048-byte bound within 29 dispatches. The real runner and its
dispatchers use no more stack after 2,999,999 dispatches than at the first one, as one image and
as two DLLs. The old ones pass 4,096 bytes. The opt-in check finds no transfer compiled to a call
in 133 functions, and finds some when they are written as before.

### 3. Cost, and what must be rebuilt

- Run time: integer loops are the same within noise. The floating-point loops timed are 30 to 52%
  faster. `lift_cost` has no transfers, so its code did not change.
- The two chunks compiled take about as long as before, and their code is within 48 bytes. One is
  Tetris's loop body at `0x14033d1e9`: its 11 transfers share one jump, where the old code had a
  call. In Neptunia's, all 105 functions with transfers have a tail jump.
- **Both titles can be rebuilt with this, but neither has been.** 120 of Tetris's 159 chunks and
  157 of Neptunia's 189 change. The header is in every object's cache key, so **every** chunk and
  the table compile again. Only one chunk of each has been compiled, and Tetris's table. Nothing
  ran.

### 4. Limits

- WebAssembly has the guarantee only with `-mtail-call`. Without it, a long loop can still overflow.
  Both were compiled (with definitions its header lacks), neither was run. The aarch64 lane does
  not compile, as before.
- The guest's own calls still use the host stack, one frame each, as they must. So can a `push`
  and `ret` used as a jump: a `ret` returns to its C caller.
- Title loops, other titles' tables and link times were not measured.

### 5. What it means for exceptions and `longjmp`

Easier: only pending calls have host frames now. Jumps no longer leave frames on the host stack
for a nonlocal jump to pass through. Not solved, as before: a function that has
jumped away cannot be resumed, so a `catch` or `setjmp` in one piece of a split function cannot be
resumed in another piece by `resume_owner`. The resume path must find the pending caller, and
then dispatch to the right piece. An inlined copy still checks `resume_owner` in its caller.

### 6. Side finding, not fixed

`roundps` loses MXCSR flags at the default setting (0x1f80 against the CPU's 0x1fa2), before and
after this change. `fesetround` is the likely cause, not proved.
