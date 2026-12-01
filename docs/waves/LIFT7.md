# W-LIFT7 - MXCSR flags, then `longjmp` and C++ exceptions in lifted code

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift7`, worktree `D:\Projects\psxrs-x78`, base
`6adfded`. Sources, read-only and only to generate C: Tetris Forever and Neptunia x SK. No title is
built, linked or run, and no object cache changes. This doc was started after item 1's code, not
before it (a slip).

## Plan

1. `roundps` and its relatives: prove why MXCSR's flags are lost, fix it, and make the form
   comparison judge the flags. Its own commit.
2. The design for `longjmp` and unwinding, sent to the lead before it is built (approved, with
   conditions).
3. Build it: the guest's own libc and unwinder do the work, and the lifter makes the last transfer
   land. The loader decodes the landing pads.
4. Tests against the host CPU, with real clang-built C++ for the guest's ABI and a small guest-side
   unwinder (no libunwind source was found here), through the real runner and as two DLLs.
5. Measure the cost of a call and a return, and one real chunk of each title.
6. Say whether the two titles are ready to rebuild.

What would disprove the design: a measurable cost for ordinary calls, a valid return that the new
check stops, or a transfer that continues with the wrong state.

## The design

- Each pending call knows its guest slot S (where it pushed its return address) and its return
  address R. It returned normally only if `rip == R` and `rsp == S + 8`.
- If not, one shared slow path, `lx_return(c, S, R)`, looks at `rsp`. At or below S, the target is in
  the callee's activation: the guest continues at `rip` in place of the callee, and the check is
  made again. Above S, this frame is dead: it returns, and the next older call makes its own check.
- The target's own host frame is never needed, because its caller continues it with every register
  from `Cpu`. `rip` must be a function's start or a listed point (a landing pad, or the return
  address of a `setjmp` call). Anything else stops by name.
- The stack-range check is on the slow path only, so ordinary calls on another stack never meet it.

## W-L3's runtime unwinder stays unconnected, on purpose

`runtime::JumpContexts` and `runtime::unwind` replace the guest's libc, and they resume a function
by its owner. The titles' own libc and unwinder already do that work in lifted code. An owner does
not say which activation of a recursive function is meant, and it cannot reach another piece of a
split function. **Do not connect them.** The LSDA parser and the resume entry are used.

In production nothing set `resume_owner`. Only a test harness and W-L3's runtime code did, so the
label on every instruction of a resumable function was never used.

## Results

### 1. MXCSR flags (item 1)

Cause, each part shown by a small program outside the repository:

- `fesetround` clears every MXCSR flag when it changes the mode (`5fa2` to `3f80`). It also leaves
  the host's x87 rounding mode changed after the old mode is restored (`037f` to `0b7f`).
- `nearbyint` never sets the inexact flag. The instruction does, unless its immediate says not to.
- `feclearexcept` clears MXCSR flags too, so x87 arithmetic lost the flags of earlier SSE code.

**Why it was missed:** the form comparison counted inputs whose flags differed but never failed on
them. 62 forms differed. They are now judged for every form except 30, listed by name in
`form_compare/status.rs`. The list must match exactly, in both directions.

Now the instruction itself runs, on x86, for `round*` (all forms), `ucomis*` and `comis*`, the
conversions to integers, and the compares with the eight SSE predicates. x87 arithmetic no longer
touches MXCSR. A conversion that only reads memory (`cvttss2si eax, [rcx]`) now counts as
floating-point code, as it uses the guest's rounding mode.

The 30 forms that still differ, in flags:

| Forms | Cause | Values |
|---|---|---|
| 12 compares, predicates 8 to 31 | in C, so a host without AVX still works | match |
| 11 `vrcp*` and `vrsqrt*` | worked out with a division and a square root, which report more | the approximated lanes are not compared: Intel and AMD differ |
| 7 `vcvtph2ps` and `vcvtps2ph` | integer code, which reports nothing | match |

Tests, each run on a scratch copy of `6adfded` with its own target folder: the form comparison finds
55 wrong forms there and none here (1,882 forms, 15,659 cases). It tries all 16 round immediates,
each half of flush-to-zero alone, and flags that are already set. `stack_growth` has two new bodies,
`addps` then `roundps`, and `addps` then x87 arithmetic. All 18 of their cases fail on the old code
(`1f80` and `1f82`, where the CPU has `1fa2`). A first version ended with another `addps`, which set
the flags again. It passed on the old code, so it was changed.

The scalar loop in `lift_cost` is 3 to 4% slower: **likely** because `ucomisd` is now inline asm with
three `setcc`. **Not proved.** Both versions switch MXCSR equally often, so that is not it. The rest
is much faster (`roundps` by 99%, x87 arithmetic by 88%). **Open:** `vrcp*` and `vrsqrt*` are
approximate, and their values are not compared, so the CPU and the lifted code can give different
results.

### 2. `longjmp` and exceptions land correctly

Every number, command and limit: `evidence/lift7-unwinding-20261201.txt`.

- `call_compare`: **25 compared, 0 wrong, 2 reported** (`rbx` and carry, outside this wave).
- The new test (`build/src/lift/tests/unwinding`) runs C++ with clang's Itanium tables through the
  real runner: one image and two DLLs, each with whole functions and in pieces. Every case is the
  same as on the host CPU, alone and on eight guest threads at once. It covers throws across frames,
  cleanups in order, rethrow, a catch that throws again, a pad just after a call in an older frame,
  `longjmp` over 0, 1 and 40 frames, after a tail jump, ending in a jump, its MXCSR and x87 control
  words, and calls on another stack.
- **Not a title's unwinder.** It is a small one written for the test. Its last steps were then
  compared with Neptunia's `libc.prx`: the register restore (`278b8`) does the same, with an
  `fxrstor` when its context says so, and both `longjmp` forms end as the test's does. **No title's
  throw path was run.**
- Stops, each in one line with the thread, class, `rip`, `rsp`, and the slot, return address and
  address of both the call the guest left and the call that decided: past the host's own call
  (class 8), to or from another stack (9), and to a place that is not listed (10). Uncaught: the
  guest's own terminate.
- Four kinds of loop use the same host stack for any number of rounds.
- **Checks that can fail.** With the old check, or without the pads, the test fails. With only `rip`
  compared, it fails too, but nothing stops: three cases end with other values. That is why `rsp` is
  compared. clang does put a pad just after `call __cxa_throw`.

### 3. The records of removed functions

A first version trusted each unwind record's own range. In Neptunia's eboot, 18,770 of 47,385
records belong to functions that the linker removed. Each start is 0, relative to itself, so it is
the address of its own field, and its range and pads lie inside the unwind data and agree with each
other. 15,262 of those pads were decoded as code, which widened the loader's code range over data.
Measuring found it before it was committed.

`formats/eh_table.rs` now drops these records where records are read. It checks both signs on every
record: a start of 0, and no row in the header's search table. **In Tetris, Neptunia and Burst they
agree on every record**, and every header is usable (in order, executable, and every row leads to
its record). If a header is not usable, the start of 0 decides. No title needed that; unit tests
cover it. A pad must also be inside its function, or its whole LSDA is rejected (none was).

Pads are decoded last. They change no proven jump table, and what only they reach does not move the
end of the code. No function was lost, and no demand function or table changed, in any of the three.
Unlifted targets in code are still **0** in all three. Function ends and the two other users
(`evidence` section 6) read these records before, but today's three builds do not show an effect.
W-LIFT5's 12,549 functions with tables in Neptunia were 6,255. With the pads decoded, its search
also finds 4,570 `_Unwind_Resume` sites (10 before) and 370 of `__cxa_rethrow` (1 before).

### 4. Relink

`runner.c` needs nothing new: it is generated from the manifest and the entry, as in a full build.
The resume points are in the dispatch table, and relink keeps that table and its object.

| Version | Was | Now | Why |
|---|---|---|---|
| `CODE` | 1 | **2** | Every guest call checks that it came back, through `lx_return`, and the runner checks its own calls (`lx_host_return`). `Cpu` has four new fields. The header check alone would refuse older packages too. |
| `PROTOCOL` | 1 | 1 | No message between the host and the image changed. |

A package with `CODE` 1, or with no record, is refused by name and not changed. Such a package used
to be relinked; its test now expects the refusal. The relink fixture's table has a resume point, so
the tests show that such a build can be relinked, as one image and in parts.

### 5. Cost and size

- **Calls:** -2.3% to +1.1% in six workloads, in two quiet sets (load 8% and 14% after each). Only
  32-deep indirect calls were slower both times by more than 1%: +1.0% and +1.1%, about 0.12 ns a
  call. Why the deep cases moved was not looked into, so this does not say that direct calls got
  faster. The runner's own table and title code were not timed. The lead accepted the cost.
- **Size,** one old chunk of each against the same functions in the new C: Tetris **+1.4%** of
  `.text`, Neptunia **-33.9%**. 65 of Neptunia's 159 functions had a label on every instruction,
  which nothing used: the likely reason. One chunk is not a whole title.
- **Compile time** of the same pieces, 3 rounds in turn: Tetris 36.1 s to 27.8 s, Neptunia 126.5 s
  to 28.1 s. The load was **not steady** (39% to 77%), so do not rely on the exact percentages. A
  fourfold difference is not noise. Whole builds were not timed.
- **Every chunk changes** (154, 191 and 64 of them now), and the header is in each object's cache
  key, so each title needs a full build.

### 6. Limits

- Only the listed points can be continued at: landing pads, and the returns of `setjmp`, `_setjmp`
  and `sigsetjmp` calls made directly, through an import stub, or as `call [slot]`. A `setjmp` whose
  address is read, or that is reached by a jump, is counted and not listed: none in the three titles.
- An exception on a stack that the guest made, or a switch to another stack by changing `rsp` and
  returning, stops by name. Ordinary calls on another stack, and functions that switch `rsp` around
  a call, are not affected, and both are tested. A stack inside the thread's own stack cannot be
  told apart by range. The guest can then only go on at a function's start or a listed point.
- **Item 11:** a `setjmp` called with `rsp` lower than at the later call keeps more host stack each
  round (352 bytes; 320 in pieces). It can overflow in a long loop. None of Tetris's 12 `setjmp`
  calls has that shape; the other two titles have none.
- `fxrstor` in the titles' restore was not exercised: the test's context has no such state.
- An exception does not restore MXCSR or the x87 control word. The test's unwinder does not, and
  Neptunia's does only when its context says so.
- Code reached only at run time is listed only if the loader finds it. Otherwise it stops by name.
- GTA VI was not checked. Nothing was run as WebAssembly.

### 7. Side findings, not fixed

- **The runner starts every guest thread with an x87 control word of 0** (and no empty registers); a
  real process has `0x37f`. Nothing sets `Cpu.x87`. It was so before this wave.
- The loader does not prove the jump table clang makes for the test's unwinder, and a run stopped
  there by name. The test is built without jump tables.
- Opt-in dump tests that print or compare the number of records and LSDAs will see lower numbers.
