# W-LIFT4 - Guest memory order, control flow, `fsin`, and what the lowerings cost

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift4`, worktree `D:\Projects\psxrs-x78`, base
`956df2b`. The last lifter wave before GTA VI's full recompile. No game is built or run.

## Plan

1. **Guest memory order.** Lift small loops and store sequences that depend on x86's order. Check each
   one's machine code under the lift's flags, and run it from two threads with a time bound. If the
   compiler breaks any of them, put every guest access behind one read and one write primitive, and
   choose the primitive by measurement among the designs that are correct. `pause` emits the host's
   pause. Its own commit.
2. **Control flow** against the host CPU: each conditional jump after the flag forms the titles use,
   `jrcxz`/`loop*` if used, `call`, `ret` and `ret imm16`.
3. **`fsin`/`fsincos`**: the host's instruction, compared with the host.
4. **Cost**: `c1fe5b5`, `2ff10b8` and this branch on one synthetic guest workload.

## Expected files

- `crates/translator/src/c_memory.rs` (the primitives) and the `c_*.rs` that access guest memory
- `crates/translator/src/lower_misc.rs` (`pause`), `x87.rs`, `c_x87_math.rs`
- `crates/translator/tests/memory_order.rs`, `tests/data/memory_order.c`, and the control-flow test
- `docs/waves/evidence/lift4-*`

## Results

### 1. Guest memory order: real, fixed

Cases, machine code and measurements: `evidence/lift4-memory-order-20261201.txt`.

- **The fault.** A thread that waits for a value to become zero never saw it: the compiler moved
  the load out of the loop, with or without `pause`. Three of 18 cases stuck. Waits for a nonzero
  value kept their load only because the range check's failure path writes `Cpu` fields that
  might alias the flag.
- **Masked stores** (`vmaskmovps/pd`, `vpmaskmovd/q`) read the whole operand and wrote it all back,
  which undid another thread's writes to the lanes they do not select. They now access only the
  selected lanes. The masked loads changed with them.
- **The fix.** `c_memory.rs` has the only plain loads and stores of guest memory: scalar, stack,
  string, vector, x87 and saved states. On x86 each is a volatile access of alignment 1. Volatile
  accesses keep their number and order, and an x86 plain move gives the rest of x86's order.
  An unaligned access is defined, and an aligned one of up to 16 bytes is one move. 32 bytes are
  two moves. Of the correct designs it is the cheapest, and it costs the same as the old
  `memcpy` on every loop measured.
- **Other hosts** get acquire loads and release stores when aligned, and fences when not (which
  x86 hosts do not need). The AArch64 machine code was read, not run. On the web, the ordering of
  unaligned accesses depends on how an engine treats a fence beside plain accesses. That is not
  proved. `lx_cas16` is still not atomic there, and an unaligned locked update is not supported.
- **Locked updates** now use `lock cmpxchg` itself, because `__atomic` requires an aligned address.
- The x87 arithmetic operand is read once. A NaN used to be read from memory a second time.
- `pause` emits the host's pause.
- **A regression caught by `form_compare`:** with the new load, the compiler swapped the operands
  of `vhaddps`'s addition, which changed which NaN came out. The horizontal adds and subtracts
  now run the instruction itself.

`bmi2_lowerings.rs` now expects `mwaitx` to emit `lx_pause()`, which is `_mm_pause()` on x86.
