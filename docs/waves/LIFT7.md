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
