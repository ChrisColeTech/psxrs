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

### 2. The two full builds

One tool for both: release `psxrs-build` at `fb50fae`, copied to `target\rebuild\tool` (SHA-256
`27cf3c3a...6ece1a`). `build <source> --backend lift --outdir target\rebuild\<title> --jobs 8
--priority below`, one at a time, each from a scheduled task (`conhost --headless`, so no window;
both tasks are deleted). `CARGO_TARGET_DIR` was `target\rebuild`, so the object cache (593 MB) is
there. Beside them this wave ran no compiler, only hashing, `llvm-readobj` and searches at times.
Other agents' processes were not recorded. Each source was there before, at
every sample and after. Every 10 s the load, free memory and compilers were sampled. A game
(Neptunia run 37, not touched) was open throughout; the load was never above 85% in a sample.

| | Neptunia x SK | Tetris Forever |
|---|---|---|
| started, 2026-12-01 | 13:49:47 | 13:58:38 |
| **time (watcher)** | **516 s (8 min 36 s)** | **501 s (8 min 21 s)** |
| load, translate, generate (ms) | 10,211; 2,943; 5,599 | 8,621; 3,353; 5,251 |
| **compile (ms)** | **496,210** | **481,944** |
| link; total (ms) | 918; 516,147 | 942; 500,355 |
| functions; instructions | 39,212; 2,712,337 | 38,463; 3,062,451 |
| chunks; objects | 191; 192 | 154; 155 |
| cache hits; misses | 0; 192 | 0; 155 |
| **unlifted targets in code** | **0** | **0** |
| in decoded data | 12,995 (13,533 sites) | 0 |
| ends reached only if a call returns | 871 | 0 |
| `lift-image.exe` (bytes) | 307,422,208 | 288,037,376 |
| its SHA-256 | `a03eab4d...b86baec` | `6787234c...970eae6` |
| package (bytes) | 1,057,528,778 | 997,468,620 |
| sampled load, % | 29 to 62, average 51 | 35 to 67, average 48 |
| sampled peak, all processes | 2,262 MB (from about 75 s in) | 2,491 MB |
| free memory, at least | 95 GB | 96 GB |

- **Slowest units** (a unit's time is its compiler's start to its object's last write; only units
  seen in a sample count: 176 of 192 and 143 of 155). Neptunia: `chunk_00167` 43.8 s, `00126`
  40.4 s, `00068` 39.9 s, `00122` 38.9 s. Tetris: **`chunk_00030` 180 s, `chunk_00055` 92 s**, then
  `00054` 48.6 s and `00009` 48.0 s. Tetris's old build had one compiler that ran for about 20
  minutes, of an unknown unit; whether it is one of these was not looked into.
- Neptunia's first memory samples, which counted only `clang.exe` and not the compiler it starts,
  are not used. The second sampler counted the whole tree, and so did Tetris's.
- **A failed compile** would have lost its source with the staging folder. The sources were
  copied for each build, and the copies were deleted after it succeeded.

**Old builds.** These ran together, so these times **do not show what the new code gained**:

| | Package 28 | Tetris build 2 |
|---|---|---|
| time | 1,801 s: compile 1,781 s | 1,901 s: compile 1,882 s |
| jobs; cache | 8; 0 hits | 8; 0 hits |
| when | 09:56:11 to 10:26:13 | 09:57:56 to 10:29:38 |
| load | 38 to 52% before it; during it, a second `psxrs-build` and 16 compilers, its own included | 10 to 78%, average 62% |

Sources: `evidence/x6-neptunia-runs28-33-20261201.txt` lines 6 to 15, and TETRIS.md section 2. Nearly
all of the change is in compiling. The new lifter probably helps (LIFT7's chunk timings, at a
load that was not steady), and the other build's load probably does too. How much each does is
not known. **For planning:** both took 8 to 9 minutes at `--jobs 8` on this machine, at these loads.

### 3. The packages against the ones before them

Not run. The modules, imports (3,402 and 1,578), exports (5,551 and 2,926), runtime modules and
entries (`0x1404de750`, `0x140000070`) are the same as in package 28 and in `tetris-lift-2`. Each
package's file hashes match its manifest. Each `link` record has `PROTOCOL` 1, `CODE` 2, its entry
and an addend for each import. `relink`'s read-only check (`PSXRS_RELINK_CHECK`, which works out
every object's key again from its source, and checks the header and the table) accepts both: 192
and 155 objects, no parts, recorded. They took 9.1 and 8.0 s in a debug build.

| Difference | Neptunia | Tetris | Why |
|---|---|---|---|
| instructions | +283,250 | +58,784 | probably LIFT7's landing pads (37,966 and 12,200 listed); not traced. Also in `proven_only_instructions`: +283,246 and +58,784 |
| functions | +4 (from the excluded ones) | +6 | not traced |
| removed unwind records | 6,381 | 0 | LIFT7 drops them |
| `setjmp` calls | 0 | 12 | LIFT7 lists them |
| `data_sites`; `data_targets` | +3,696; +3,444 | 0 | not traced; none is in code |
| `call_sites` | 871 (new field) | 0 | counted apart since `0533954` |
| chunks | +2 | -5 | the generated C changed |
| header, image, host hashes | changed | changed | `psxrs_cpu.h`, the generated C and the host changed |
| image size | -25% | -15% | below |

**Why Neptunia's image is smaller:** `.text` is 82.4 MB less (385.7 to 303.3) and `.rdata` 18.1 MB
less (20.2 to 2.1). Together they are the 100.4 MB, apart from small changes elsewhere. The
generated C is 1% larger and the objects 30% smaller. A label on every instruction of a
resumable function, with a jump table for it, would fit both, and LIFT7 removed them: **likely,
not proved**. Tetris's sections were not compared.

### 4. Relink on real titles

Full copies, `neptunia-relinked` and `tetris-relinked`, with every file hashed before and after
each step. The first host tool is `fb50fae` with one word changed in `doctor`'s output, built from
a scratch copy. The second is `88aa158` (items 1b and 1c), kept at `target\rebuild\tool-relink`.

| Relink | Neptunia | Tetris | What changed |
|---|---|---|---|
| host only | 0.71 s | 0.61 s | `manifest.json`, `psxrs-lift-run.exe`; the image "already holds this runner" |
| new runner | 1.61 s | 1.51 s | those, `runner.c` and `lift-image.exe` (linked from the 192 and 155 kept objects) |

Every other file kept its hash: all the objects, chunk sources, the table, the header and the
modules. The two original packages did not change, and no leftover file was found. Both
relinked packages' manifests name their images (SHA-256 `68e728cd...2310c` and `7fb6f32f...0983d`)
with `PROTOCOL` 1 and `CODE` 2, and each `runner.c` has `0x9fc0`, `enter_guest` and the host's
word. **These are the recommended packages**, and they have not been run. They keep the
`fb50fae` builds' code. The unmodified packages stay beside them, to compare the starting values.

A copy of package 28 was refused with exit code 1 (`Cannot relink ...: what its generated code
expects of the runner changed since it was built. Build the game in full once ...`). None of its 398
files changed, and the copy was deleted. The read-only check refuses `tetris-lift-2` the same way.

### 5. Headless runs: skipped, because GPU 1 was not free

**Neither title was run, from any of the four packages.** From the first check at 14:19:21 to the
last at 14:29:25 (the brief's 10 minutes), Neptunia run 37's player (PID 4840088, maybe the owner's)
had GPU 1 open. It was not touched. The host tool from main and the rehearsal on a small package
were not made, as only the runs needed them. Main's `PROTOCOL` is 1, and so is each package's, so
main's host should accept them: read from the source, not tried.

**When GPU 1 is free:** build a host tool from main in its own folder. Rehearse on a small package
that the guest ends with its `lift-run`. Then, the relinked packages first, run `lift-run <package>
--test-run <new full-path folder>` with `PSXRS_X5_CONTINUE=1`, without the folder variables
(`PSXRS_RUN_DIR`, `_METRICS`, `_SAVE_DIR`, `_DATA_DIR`), started with `CREATE_NO_WINDOW`, for at
most 5 minutes. End it at once if its silent line is not on stderr before the guest starts. If a
relinked package behaves differently from its unmodified build, run both.

### 6. Findings for later

| Finding | Evidence | Needs |
|---|---|---|
| `Lowered::Stop` and an unknown resume point return without putting the host's MXCSR back (1c) | shown by the test without the guard | a full build: fix at the next one; the guard covers it |
| the guest's x87 precision control is ignored (1b) | read in the code | `lx_x87_enter` is in the header, so a full build |
| the Rust `Cpu` default still has MXCSR `0x1f80` | read in the code | its own decision; the runner does not use it |
| Tetris `chunk_00030` takes 180 s to compile and `chunk_00055` 92 s; no other sampled unit took over 49 s | section 2 | a look at the functions in them |
| a failed build removes its staging folder, so the source that failed is lost | `lift/mod.rs` | its own change |
| what the consoles' kernels set for a new thread | not measured (1) | a console |

### 7. Gates and commits

| Commit | What | Workspace tests; lift probes |
|---|---|---|
| `fb50fae` | x87 starting state (both full builds) | 1,117 passed; 60 of 60 |
| `4bb4d8d` | host x87 precision | 1,118 passed; 61 of 61 |
| `88aa158` | MXCSR `0x9fc0` and the guard (both relinks) | 1,119 passed; 62 of 62 |
| `0e3c7eb` | main (`9ab62b7`) merged, after both builds and relinks | 1,144 passed; 62 of 62 |

Each gate also had `cargo fmt --all --check` and workspace clippy with `-D warnings`, with no
failures. The header did not change, so the translator's other opt-in tests were not needed. Its
form comparison and `stack_growth` ran for 1c. Later commits here change only this document.
