# W-TETRIS - PS5 bring-up on Tetris Forever

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `a2f6276` (in sync with `main` `71ea603`).

Source, read-only: `E:\Games\PS5\PS5JBPINAS-PPSA25646_TetrisForever-A0107-V0107` (folder;
PPSA25646, 01.007.000). It is the PS5 test title in place of GTA VI (owner, 2026-12-01: "we
still need to continue the ps5 path, but we dont need to spend 3-4 hours building a single
game").

## Goal of the first slice

1. A fresh static diff; the well-defined non-AGC missing functions implemented as one batch.
2. A lift build, with its times and sizes.
3. A traced run to the title's first libSceAgc / libSceAgcDriver call, or to a stop that is a
   subsystem, with the HLE-sized and loader-sized stops on the way fixed.
4. What the title's graphics need, so W-AGC and W-RDNA can be scoped into small slices.

What would disprove the approach: a stop before the first AGC call that is neither an HLE
function nor a loader rule (a subsystem, or a translator fault). It is named with evidence and
not worked around. No AGC function is written in this slice, and the translator, the generated
C's header, the lift runner and `crates/gpu` belong to other waves.

## Expected files

- `docs/waves/TETRIS.md`, and `docs/waves/evidence/tetris-*.txt`.
- `crates/os/src/ps5_*.rs` (and their submodules) with `crates/os/tests/ps5_*_queries.rs`;
  `crates/os/data/ps5_nid_names.tsv` for the title's new names.
- `crates/loader`, only if the run stops in it.
