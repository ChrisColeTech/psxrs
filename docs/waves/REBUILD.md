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

**Two findings, not fixed here:**

- **The host's x87 precision is wrong on every guest thread but main.** A small program built with
  the lift compiler printed the host's control word: `0x37f` in `main`, and `0x27f` (53-bit
  precision) on a `_beginthreadex` thread, where `1 + 2^-59` gave 1. The runner makes its guest
  threads that way, and `lx_x87_enter` changes only the rounding bits, so from reading the code
  their `long double` arithmetic is rounded to 53 bits. rps5e sets `0x37f` on each thread for this
  reason. That this does not change results, as the brief had it, holds for the fix above but not
  for this. It was not shown in the real runner or in a title. Setting the host's word in
  `guest_start` would change only the runner, so a relink would be enough.
- **MXCSR starts at `0x1f80`, and the references use `0x9fc0`** (flush to zero, denormals are zero):
  shadPS4Plus `ORBIS_MXCSR`, and rps5e `GUEST_INITIAL_MXCSR`. FreeBSD 9.0 has `0x1f80`. It was so
  before this wave. It changes results, so it needs its own decision. This too is in the runner only.
