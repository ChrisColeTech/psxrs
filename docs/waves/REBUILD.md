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

### 1c. MXCSR `0x9fc0`, and the guard around every entry into the guest

**The value.** `cpu_start` sets MXCSR to `0x9fc0` (flush to zero, denormals are zero) for main and
every other guest thread. It was `0x1f80`. Evidence from the titles: `__fe_dfl_env` (NID
`CVoT4wFYleE`) is exported once by each title's own libc. Its first word and its MXCSR field (at
28), with no other bytes recorded, read from the existing packages' copies of the module, whose
hashes match their manifests:

| Title | Console | Where | x87 control | MXCSR |
|---|---|---|---|---|
| Neptunia (CUSA29604) | PS4 | `libc.prx` + `0xdc684` | `0x037f` | **`0x9fc0`** |
| Tetris Forever (PPSA25646) | PS5 | `libc.prx` + `0x15c5b8` | `0x037f` | **`0x9fc0`** |

That is each libc's default environment. That a thread starts with it is reference-matched:
shadPS4Plus `core/thread.cpp` for PS4; rps5e `ps5cpu/src/exec.rs` and AnyPS5 `Pthread/src/Thread.cpp`
for PS5. Only their thread start was read here: shadPS4Plus's main thread was not traced, so for a
PS4 main thread it is the reading of "the values used by Orbis". FreeBSD's `0x1f80` is the base
system's. No fiber or other guest context was found in `os`, `runtime`, `runtime_native` or
`build`. The Rust `Cpu`'s default is still `0x1f80` (`MXCSR_RESET`); the runner does not use it.

**The guard.** `enter_guest` (`runner_image_c.rs`) saves the host's MXCSR, runs `lx_dispatch` and
`lx_host_return`, and puts the saved value back, whatever happened in between. It is the host's
only way into the guest: `run_at` (initializers, every other thread's entry, its exit hook and key
destructors) and main's entry. It keeps its caller's value, so a nested entry would too, but the
runner has none: a callback during an import runs on another thread (`INVOKE`, `FUNCTION`).

It is needed because **two exits in the generated C do not put the host's MXCSR back** in a
function that uses floating point: an instruction that stops the run (`Lowered::Stop`, such as
`ud2`), and a resume point that the function does not have (`emit_resume.rs`). Each caller then
returns at `if(c->halted)return;`, so the guest's value reaches the runner. The second cannot
happen through `lx_return`, which sets only listed points. **Left for the next change that needs a
full build anyway.** They already lost the caller's MXCSR before this change (below).

**Host code between such an exit and the restore:** `lx_unsupported` (it only stores), then, on the
way out, `lx_return` and `lx_host_return`, which stop at `halted` before anything else. No lifted
frame calls an import there: every call is followed by `if(c->halted)return;` before its frame does
anything else. `lx_lost` and its report run only after `sync_state`, so with the host's value.
Two things can run with the guest's mode inside a function, as before: the instruction trace hook
(off unless the build asks for it) and the exception handler. Windows' value of MXCSR in the
handler was not checked. Both use only integer formats, and the runner's C has no floating point.

**Test** (`tests/runner_flush.rs`): the real runner with translated SSE code. A product with a
denormal result and a denormal operand are both 0 on spawned, invoked and called threads. Host code
reads its own MXCSR and a denormal product, in each of 5 imports (an initializer, main, and three
threads that run while main waits in its import), after the initializer, after main, and after 5
thread entries. Two of those end early: at a `ud2` two calls deep, and at a forced resume point.
Each thread's caller has `0x3f80`, so a fixed value would not pass. On scratch copies:

| Code | Result |
|---|---|
| `0x9fc0`, no guard | fails: after both early exits the host has `0x9fc0`, and its denormal product is 0 |
| `0x1f80`, no guard | fails: the results are the denormals (`0x80000` each), and after both early exits the caller's `0x3f80` is `0x1f80` |
| `0x9fc0`, with the guard | passes |

The key destructors and exit hook use the same `run_at`, but no test reads MXCSR after them.

**Do the lifted forms follow the mode?** The opt-in form comparison already used `0x9fc0`, so it
needed no new setting. It sets both bits in a fifth of its rounds (1,000 rounds a case); 133 or 134
of them have exactly `0x9fc0`, worked out from its rule, and others have it with another rounding
mode, or only half of it. Run again: 1,882 forms, 1,788 compared, 15,659 cases, **0 wrong**, and
36,068 jumps, 0 wrong. These include memory operands, conversions, compares and rounding. Not
covered: the 94 forms it does not compare; the MXCSR flags of the 30 forms named in
`form_compare/status.rs`; and the values of the 11 `vrcp*` and `vrsqrt*` among them (LIFT7). The C
for other targets was not run. The C fallbacks that x86 uses are covered where a compared form uses
them; which forms do was not listed. `stack_growth` passes too.

**Cost.** The guard is 6.9 ns for each entry from the host (1.25 to 8.13 ns for a small call, three
equal sets, in a small program and not the real runner). Calls between lifted functions do not pay
it. The nine `lift_cost` workloads, medians of 7 in turn, are within 0.3% at the two values, with
the same results (load 42% before, 48% after). They have no denormals to speak of, so this does not
say what denormals cost. `lx_mxcsr_enter` already loaded the guest's value.

**What it changes:** results. Denormals become 0, as inputs and as results. No title's results
were compared.

**Relink:** `PROTOCOL` and `CODE` stay for 1b and 1c: no message changed, and the generated code,
`psxrs_cpu.h` and the dispatch table are the same.

**Open, from 1b:** the guest's own precision control is still ignored. In the C generated for each title,
7 `fldcw` sites, 6 that load an x87 environment and 1 `fxrstor` can change it (upper limits:
what they load was not looked at). No title's results were compared.
