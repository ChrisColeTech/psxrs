# W-CFG5 - every statically known direct-jump target is lifted

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `f210413` (main). Proposed by W-BRINGUP5 session 2
(docs/waves/BRINGUP5.md, "The first link and the first run").

Sources: GTA VI (PPSA38500, the folder under `E:\Games\PS5`), Neptunia x SK (CUSA29604) and
Burst Re:Newal (CUSA11712) under `P:\Games\PS4\DUMPS`. All read-only, analysis only.

## Goal

A direct `jmp` or `jcc` whose target is neither in its own function nor the start of another
goes to the dispatcher at run time, which has no case for it: a certain stop when reached. GTA
VI's first run ends at one (`0x1441c5942` to `0x1441c5944`). This slice finds why the loader
leaves such targets out, fixes the causes, and makes the build print how many remain. The GTA
VI recompile is a later slice: no game compile or run here.

## Plan

1. A scratch program outside the repository loads a title, decodes it as the build does and
   writes one row per function, instruction, translator table and unlifted direct jump. The
   "before" side is built from a `git archive` copy of the base, so the numbers are comparable.
2. Start from the real stop, then classify every missing target by cause, with counts.
3. Fix each cause, with loader tests that fail on the scratch copy. A target that is data or
   does not decode is not forced into code; it is counted apart, with its evidence.
4. The build prints the count of direct-jump targets left unlifted. It does not fail on it.
5. Before and after on the three titles; every lost row is explained; GTA VI's load time; the
   number of GTA VI units whose C changes.

## Hypotheses from reading (to be measured, not findings)

- `services/lift_demand.rs` clips a demand function to `[root, end)` and roots only call
  targets, so a jump out of that range has nowhere to go. `cross_jumps::split` is run on the
  strong functions only.
- `cross_jumps::split` roots only targets that were decoded.
- Neither explains the real stop (a target inside its function, later instructions present). If
  that function is strong, the cause is elsewhere, in `cfg`.

## Expected files

- `crates/loader/src/analysis/`, `crates/loader/src/services/lift*.rs`, loader tests.
- The count: a new file in `crates/build/src/lift/` or `crates/translator/src/`, a manifest
  field and the build's summary line, with a test.
- This doc and `docs/waves/evidence/cfg5-20261201.txt`.

## Limits

No game compile, no game run, nothing deleted from the object cache (the opt-in synthetic
build adds its own small objects to it), no HLE work.

## Results

Numbers, causes and how they were measured: `docs/waves/evidence/cfg5-20261201.txt`.

- **The run's stop is a switch, and main had fixed it.** `0x1441c5942` is `jmp rax`; the
  emitter sends a switch case without code through the direct-jump path, so it is traced as
  kind 4. Build 12's tool predates `table_bases.rs`. The "before" side has no unlifted row
  there.
- **Unlifted targets in code: GTA VI 1,108 -> 0, Burst 54 -> 0, Neptunia 239 -> 0.** Of GTA
  VI's, 686 are real switch cases, 275 real jumps of demand functions, 126 are not cases and
  22 not jumps (one address is in two groups). The last two kinds were removed, not lifted.
- **Found on the way: false code in strong functions.** An entry too many in a table sends
  discovery into the middle of instructions, and the emitter writes all of a function's
  instructions in address order. GTA VI had 2,540 such pairs in 184 functions, Burst 7; now
  none.
- **Decoded data is not code.** Burst's 14,129 and Neptunia's 9,837 unlifted demand jumps come
  from relocations to data. They are counted apart, and no root is added for them.

### Design

- The loader proves each table once and gives it to the translator
  (`LiftFunction::tables`, `DecodedFunction::with_tables`); the translator's own search runs
  only for functions built without them (its tests).
- Evidence for the number of entries, in order: a compare on the path that reached the jump; a
  compare on any path into the load in the whole function; the entries up to the next known
  table; the entries while they stay in the jump's unwind record and agree with the known
  instructions. The base is a `lea` that every definition reaching the load agrees on; only
  when a definition cannot be read (a spilled base) is the nearest `lea` below the jump used,
  as before.
- The last two kinds are inference from the layout, not a proof by the code. They are used
  only when the earlier kinds lead to no new code.
- `cfg_limits::overruns`: a table that runs past the start of another is cut there and the
  analysis starts again without the code behind its extra entries. Every repeat shortens a
  table, so it ends.
- The search between the load and the jump was raised from 16 to 128 instructions, on code
  with one way in. `a_table_beyond_the_history_is_not_guessed` asserted that 20 were too many,
  which was the reason for missing code; it now asserts it for 140, and 20 and 100 are proven.

### Tests

15 fail on the old code (a scratch copy; the only adaptations are a `split` wrapper with the
old signature, a `resolve` that does what `load_lift_program` did, and one `in_code` assertion
left out): 2 in `services/tests/lift_roots.rs`, 1 in `cross_jump_tests.rs`, 5 in
`table_extent_tests.rs`, 1 in `table_history_tests.rs`, 6 in `table_proof_tests.rs`. Guards
that pass on both: the string outside the code, no unwind record, two bases, the search limit.
`translator/tests/jump_table_given.rs` and `build/src/lift/tests/unlifted.rs` test new
interfaces and have no old side. `cli_tests.rs` asserts the printed line in the opt-in
synthetic build.

### Open

- GTA VI's load takes 121.8 s against 94.8 s: the overruns make the analysis run twice. Cutting
  only the affected functions would save it; not done here.
- The tables this slice left unread were checked in the second slice (below).
- Indirect jumps that no table is proven for still go to the dispatcher; the build does not
  count them, because their targets are not known.
- Nothing was compiled or run. That the stop is gone, and what comes after it, is for the
  recompile: all 2,234 units miss the cache (main's `f4e1a03` changed the shared header).

## Second slice: every table before the recompile (2026-12-01)

Numbers, method and limits: the second half of `docs/waves/evidence/cfg5-20261201.txt`.

- **One wrong table, fixed: `0x14842f1ba` had 12 entries instead of 13.** Case 12 was not
  lifted, so it would have stopped the game. `bound` used an older compare on the selector
  before the nearer one that guards the table. The nearest compare now counts
  (`table_bounds.rs`). No other table changed on the three titles.
- **Every old table is accounted for** (same, changed or gone), including the ones the old
  translator never emitted (66 on GTA VI, 5 on Burst, 1 on Neptunia). All 11 gone ones were
  not switches. For 31 of GTA VI's 70 longer ones, the old count's origin was not traced; the
  new count is from layout.
- **GTA VI's 110 unread jumps: 83 right, 1 wrong (the one above), 26 not decidable.**
  Neptunia's changed base is right.
- **Inferred from layout: 703 tables on GTA VI, 13 on Burst, 39 on Neptunia.** The code
  supports the count on 20 of GTA VI's 30 sampled, and does not decide it on 10. None
  contradicts it. A separate checker agrees on 161 of the 703; the other 542 were not all read.
- **Unlifted targets in code and overlapping pairs: still 0 on all three titles.**

Test: `the_nearest_compare_bounds_the_selector_not_an_older_one` (`table_proof_tests.rs`)
proves 2 entries instead of 5 on the old code.

### Open

- For the 542 inferred tables the checker does not settle, the count is from layout, and only
  the ones named in the evidence file were read. A count is too short only if another table's
  code loads an address inside this table, and too long only if an unfound table lies between
  it and the next one and its entries, read from the wrong base, look like code.
- A count still comes from one path (the first with a bound), not from all of them. The
  checker found no other table where that is wrong, but it follows no loop and stops at 400
  paths (429 of GTA VI's tables reach that).
- A missing case goes to the dispatcher and stops by address, as the first run did, so one
  would be found by name, at the cost of another compile.
