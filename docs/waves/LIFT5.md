# W-LIFT5 - Does any title depend on the two call faults?

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift5`, worktree `D:\Projects\psxrs-x78`, base
`d12b7ba`. Sources, read-only: Tetris Forever, Neptunia x SK, Burst Re:Newal, GTA VI. No title is
built or run, and no object cache changes.

## The faults (W-LIFT4 item 2)

After a call, the lifted caller keeps its own `rbx`, `rbp` and `r12` to `r15`, and its own flags. It
does not see its callee's changes to them.

## Plan

1. An opt-in search, `crates/translator/tests/call_search/`, over the extents a build translates.
   It loads and decodes only. One title at a time, GTA VI last.
   - **Registers.** Follow every path from each entry: call targets, unwind starts, relocated and
     `lea` addresses, symbols, demand roots in code, and roots reached by a tail jump. Each register
     and stack slot holds an entry value, a stack address or something else. At each exit, the six
     registers, `rsp` and the return address must be the entry's. Callees are assumed to preserve
     the registers, because each is searched itself. Jumps into another lifted function are
     followed unless everything is restored, so a split function is still searched whole.
   - **Flags.** From the return of every call, and from every entry, follow each path until every
     status flag is written, and report the first read. The direction flag is searched by its
     writers.
   - What the search cannot decide is listed on its own and never counted as safe.
2. Read the disassembly of each hit, and say who reaches it. Say whether W-L3's `setjmp` covers it.
3. Decide: no code change if nothing reachable depends on a fault. Otherwise fix it by measurement
   with `lift_cost`, and extend `call_compare` to every register and flag.
4. Say whether the Tetris Forever and Neptunia builds are affected.

What would disprove "no title depends on it": one reachable function that returns with one of the
six registers changed, or one reachable read of a flag that a callee leaves.

## Expected files

- `crates/translator/tests/call_search/` (the search and its own fast tests)
- `docs/waves/evidence/lift5-call-search-20261201.txt`
- Only if a title depends on a fault: `emit_flow.rs`, `emit.rs`, `tests/call_compare.rs` and its C

Added by the lead during the wave: the fall-through fix and its correction (`targets.rs`,
`emit.rs`, `lower*.rs`, the build's unlifted count, `tests/function_ends.rs`), and
`tests/stack_growth.rs`.

## Results

Every number, address and limit: `evidence/lift5-call-search-20261201.txt`.

### 1. The two call faults: no dependency found, so calls are emitted as before

- **Registers.** Every function found to return with one of the six changed, or to load `rsp`, was
  read. In ordinary code all were false alarms, except GTA VI's `439b0d0` and `439d020`, which
  are **undecided**. They look like `439c9d0`, which is a false alarm. Two interpreters and one
  emulated CPU restore everything in shared epilogues; not every handler's stack use was read.
- **Flags.** Burst has the only two reads after a call (`lahf`), and the carry they save is
  never used. An unwinder function in its `libc.prx` saves the flags it starts with; what reads
  them later was not traced. No title sets the direction flag.
- **`longjmp` and the unwinder** in each `libc.prx` do change the registers, but they return to
  another place. Reloading registers would not fix that (item 4). W-L3's support is not connected.
- **Not decided:** flags at indirect jumps, unproven jump tables, stores through unknown pointers,
  and demand roots in data. The evidence lists them all. No dependency found is not a proof.
- The Tetris Forever and Neptunia builds need no rebuild for these two faults, on this evidence.

### 2. A third fault, fixed: a function that runs into the next

The emitted code returned to its caller and never ran the next function. Nine of the new 24-case
comparison were wrong; now none is. It affects **4 places in Tetris Forever**, the tops of its
emulated CPU's loops, **281 in GTA VI**, mostly in its two interpreters, and none found in Neptunia
or Burst. **Tetris Forever must be rebuilt for this** (4 of 159 chunks against `d12b7ba`).
Neptunia's next build recompiles 27 of 189 chunks, but the search found nothing live that
needs it.

The first commit took `ud2` and the other traps as able to continue. That could not run wrongly,
but it changed 150 of Tetris Forever's chunks and hid real unlifted targets. Measuring the
generated C found it, after the commit had been sent. `Lowered::Stop` now marks code that always
ends the function, and `function_ends.rs` checks the rule against the emitted text. Ends reached
only if a call returns have their own line in the build's summary.

### 3. Host stack use: measured, not fixed

When lifted functions dispatch to each other round a loop, floating point can make it use more
host stack every round: 224 bytes a round in the test piece, with no limit. Its cause there is
the MXCSR slots, whose addresses are taken. All four of Tetris Forever's emulated CPU loops use
floating point, so this could overflow now that they keep going. It was not measured in a title.
The next wave.

### 4. `longjmp` and exceptions: shown, not fixed

A lifted `longjmp` returns to its C caller (a reported `call_compare` case). The unwinder's jump
should do the same, from reading its code. The evidence has the call sites, what direct calls reach
from each title's start, and what W-L3 has and lacks. In Neptunia, 8 of 113 throw sites are
reached that way. The wave after the next.

### Side findings, not fixed

Computed jumps with no proven table: Tetris Forever `15ee46` and `15f407`, and GTA VI `1a6fcb7`.
If a target is not lifted, the run stops there.
