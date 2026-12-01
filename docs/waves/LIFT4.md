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

Item 4 changed the masked moves again: on x86 they are now the instruction itself.

Items 2 to 4, with every number, site count and limit: `evidence/lift4-flow-cost-20261201.txt`.

### 2. Control flow

- 36,068 conditional jumps after the titles' flag-setting forms, short and near, `jrcxz`, the
  loops, and 15 call, return and tail-jump cases: none wrong.
- **`ret imm16` dropped its immediate**, so `rsp` was wrong after it. GTA VI has 15 sites in proven
  code. Fixed in `lower.rs` and `emit.rs`.
- Indirect far jumps and calls now stop at their address, as `retf` does.
- **Reported, in `emit_flow.rs`, not changed:** after a call, the caller does not see `rbx`, `rbp`
  or `r12` to `r15` changed by its callee, or the callee's flags. `call_compare` prints both. Only
  code that breaks the calling convention can be affected.

### 3. `fsin` and `fsincos`

Both run the host's instruction and match it. `fsincos` did leave the old angle in ST1.
`extension_coverage.rs` checked its old text and now checks the corrected order. An AMD CPU may
differ from this one in the last bits, most near multiples of pi.

### 4. Cost

- Guest memory order costs nothing on the mixed loops. Compile time shows no change beyond its
  spread, and the mixed loops' code is 2% smaller than after W-LIFT3.
- **W-LIFT3 made `fst` to memory about 226 times slower and `fsqrt` 12 times.** Both are fixed.
  This wave made masked loads 5.5 times slower, and they are fixed too.
- **Locked updates cost 5 to 12 times what they did**, because they are now atomic. This wave's
  `cmpxchg` change added 2 ns, cause not found. Not fixed.
- `haddps` from memory went from 0.8 to 2.2 ns. The horizontal adds and subtracts have 124,311
  sites in GTA VI. A shuffle and one add took the same time. Not fixed.

### `psubusb` and `psubusw`

Asked for by the lead for Tetris Forever. They are in their own commit, `f1aa82a`, which does not
need item 1. 12 forms were added to `form_compare`, and none is wrong.

### Not proved

- Nothing here ran in a game, and no title's code was searched for a loop that could hang.
- The order cases show faults that were there. They do not prove that no other shape is broken.
  The design covers every access because volatile accesses keep their number and order.
- The runner's and the host libraries' own accesses to guest memory are not covered.
