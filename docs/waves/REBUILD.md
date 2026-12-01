# W-REBUILD - the x87 starting state, then full builds of Neptunia and Tetris Forever

Wave agent doc (docs/04 sections 3-5). Branch `wave-rebuild`, worktree `D:\Projects\psxrs-x78`, base
`44e7100`. Sources, read-only: Neptunia x SK (`P:\Games\PS4\DUMPS\Senran Kagura Neptunia X Senran
Kagura Ninja Wars [CUSA29604]\CUSA29604`, the folder that package 28's manifest names, with no
update) and Tetris Forever (`E:\Games\PS5\PS5JBPINAS-PPSA25646_TetrisForever-A0107-V0107`).

## Plan

1. Start every guest thread's x87 state as a real process does, set in one place in the runner.
   Its own commit, with a test through the real runner that fails on the old code.
2. A full build of each title, one at a time, `--jobs 8`, Below Normal, detached, 90 minutes each at
   most, into `target\rebuild\neptunia` and `target\rebuild\tetris`, with a copy of the tool.
3. Read-only checks of both packages, and a comparison with the packages they follow.
4. A real `relink` on a copy of one of them, host only and with a changed runner, and the refusal of
   an old package. The copy is removed.
5. A short silent headless run of each, only if GPU 1 is free.

What would disprove the plan: a unit that does not compile, an unlifted jump target in code, or a
new package that `relink` refuses.

## Expected files

`crates/build/src/lift/`: `runner_transport_c.rs` and `runner.rs`; `tests/runner_threads.rs` (one
line) and the new `tests/runner_start.rs`. No change to `psxrs_cpu.h`, so no object changes.

## Results

### 1. The x87 state a guest thread starts with

`cpu_start` in `runner_transport_c.rs` now sets every `Cpu` the runner makes: all zero, MXCSR
`0x1f80` (as before), x87 control `0x37f` and tag `0xffff`. There are two places that make one:
`main`, whose `Cpu` the module initializers also use, and `cpu_create`, for every other thread
(`SPAWN`, `INVOKE`, `FUNCTION`). The exit hook and key destructors run on their thread's `Cpu`.
The Rust `Cpu`'s default already had these values. The translator's own tests make their own
`Cpu` and were not changed.

| Fact | Source | Status |
|---|---|---|
| control `0x37f`, empty registers | FreeBSD 9.0 `fpu.h` (`__INITIAL_FPUCW__`) and `fpu.c` (`fpuinit` saves the state and zeroes its registers) | reference-matched |
| the same control word on each guest thread | PS4: shadPS4Plus `core/thread.cpp` (`ORBIS_FPUCW`). PS5: AnyPS5 `Pthread/src/Thread.cpp` and rps5e `ps5cpu/src/win.rs` | reference-matched |
| a new thread does not get its parent's current control word | FreeBSD 9.0 `cpu_set_upcall` clears `PCB_FPUINITDONE`, so `fpudna` loads the initial state, then `pcb_initial_fpucw` if it differs. The references set `0x37f` | reference-matched |
| what the consoles' own kernels do | not measured. That they follow FreeBSD 9 here, and what sets their `pcb_initial_fpucw`, was not checked | **open** |

`tests/runner_start.rs` runs the real runner. The guest reads its state through the lifted
`fnstenv` and `fxsave`, in an initializer, in main, and on a spawned, an invoked and a called
thread, after main has changed its own control word. All five give control `0x37f`, status 0, tag
`0xffff` and the `fxsave` tag byte 0. In a scratch copy of `44e7100`, with its own target folder,
all five gave control 0, tag `0x5555` and tag byte `0xff`, and both tests failed. `fnstenv` works
out the tags of registers in use again, so the old tag word of 0 reads as `0x5555`.

**Relink:** neither version changes. No message changed (`PROTOCOL` 1). The generated code expects
nothing new of the runner, and `psxrs_cpu.h` and the dispatch table are the same, so kept objects
work with either runner (`CODE` 2). A relink links the new runner, as `image_key` covers it.

This commit (`fb50fae`) is what both full builds were made with. Two findings from it became
items 1b and 1c, added by the lead during the wave. Both are in the runner only, for a relink.

### 1b. The host's x87 precision on guest threads

**Cause.** Windows starts main with the host control word `0x37f`, and a `_beginthreadex` thread
with `0x27f` (53-bit precision). A small program built with the lift compiler showed both. Every
guest thread but main is made that way, and `lx_x87_enter` changes only the rounding bits. So
`long double` arithmetic on those threads was rounded to 53 bits. rps5e sets `0x37f` for this.

**Fix.** `cpu_start` also loads `0x37f` into the host's x87. It is called on the thread that will
run the guest, before any lifted code: by `main`, and by `guest_start` through `cpu_create` (spawned,
invoked and called threads, with their exit hook and key destructors). The runner's other threads
(reader, request service, watch, `scePthreadSelf` report) never run lifted code. Only `run_at` and
main's entry call `lx_dispatch` from the host.

**Can it change later?** The helpers' inline assembly has two `fldcw`, in `lx_x87_enter` and
`lx_x87_leave`, and no `fninit`. `lx_x87_enter` changes only the rounding bits, and
`lx_x87_leave` puts the old word back. `fesetround`, used in some helpers, sets rounding. The
repository has no `_controlfp` or `_fpreset` in the translator or the runner. The test reads the
word again after the arithmetic and after a host import, and it is still `0x37f`. What every
Windows or C library function does to it was not checked. It is set once per thread, so there is no
cost per call.

**Host code that runs there** is the runner's own C, the C library and Windows (requests, memory,
locks, traces). A search of the runner's C found no `float`, `double`, or `%f`, `%e` or `%g`
format. The helpers call `long double` library functions (`truncl`, `nearbyintl`, `floorl` and
others), as they already did on main, where the word was `0x37f`. The library's code was not read.
The Rust host is another process. x87 precision does not affect SSE code.

**Test** (`tests/runner_precision.rs`, the real runner and the lifted x87 helpers): `1 + 2^-59` is
not 1; 1/3 rounded down and up are one 64-bit unit apart; and the host's word is `0x37f` before and
after. It runs in an initializer, and before and after an import in main and in a spawned, an
invoked and a called thread. All 9 pass. On a scratch copy of `fb50fae` with its own target folder,
the test fails. Its check of the source text was removed there, as it fails first. The initializer
and main pass; the other 6 have `0x27f`, and the sum, the rounding and the word's value are wrong.

**Open:** the guest's own precision control is still ignored. In the C generated for each title,
7 `fldcw` sites, 6 that load an x87 environment and 1 `fxrstor` can change it (upper limits:
what they load was not looked at). No title's results were compared.
