# W-ABI - code changes relink; only changed lifted C recompiles

Wave agent doc (docs/04 sections 3-5). Branch `wave-abi`, worktree `D:\Projects\psxrs-abi`, base
`6e29a310` (`gameplay-60fps`). Sources: Neptunia (CUSA29604) and Tetris Forever (PPSA25646), one
last full build each; GTA VI is built by the GTA agent after the merge. GPU: bus 04.

Owner, 2026-12-05: "code changes shouldnt require every game to be rebuilt. we need to figure out
why that is and separate code changes from game rebuilds."

## Why every game rebuilt (confirmed from the code)

1. `lift/cache.rs` `key()` hashed, per object, the compiler identity, the flags, **all of
   `psxrs_cpu.h`** and the source. `psxrs_cpu.h` is `c_header.rs` plus every `c_*.rs` helper
   (about 1,500 lines of inline C), so any edit to any helper, a new lowering's helper, or a
   comment missed the cache for every object of every title. The c_*.rs files changed in 30
   commits since 2026-11-28. `relink` (`relink/kept.rs`) refused any package whose kept header no
   longer began with the current one, so it could not help either.
2. The guest window's base and bound were compile-time constants in the game code:
   `LX_MEMORY_SIZE` under `LX_GUEST_FIXED` was a literal 256 GiB, so changing the bound (GTA VI
   needs the PS5 span) meant recompiling every unit.
3. `toolchain::identity` was the whole `clang --version` text, which names `InstalledDir` and the
   configuration file's path: the same compiler in another folder was another compiler. It did not
   cover the configuration file's contents, which do change the code.
4. Real lifter output changes (a new lowering) change a chunk's C: those chunks must recompile,
   and only those.

## The design

- **The ABI.** `psxrs_cpu.h` carries `LX_ABI_VERSION`; raising it (a `Cpu` layout change, a changed
  helper signature, a changed contract between the generated code and the runner) rebuilds every
  object. `relink::CODE` keeps its meaning for the runner contract.
- **Keys cover what an object uses, not the whole header** (`translator::c_items`). The header is
  split into its top-level items (functions, declarations, macros, enums, directives), each
  normalized to tokens: comments and whitespace do not exist for the key. An object's key is the
  compiler's normalized identity, the flags, the items its source names, the items those name, and
  so on (the closure), plus the items no name reaches (includes, pragmas, conditionals, static
  asserts, the ABI version), plus the source. A new or changed helper rebuilds only the chunks that
  use it.
- **Cold helpers are out of line** (`translator::c_runtime`): their bodies are compiled into
  `psxrs_runtime.c`, which is compiled at every link and relink and linked into `lift-image.exe` and
  each `lift-part`; the header has only their prototypes. Fixing one is a relink. Which helpers are
  out of line is measured (below), not guessed; the inline set stays what hot code needs inlined.
- **The guest window is a link-time value.** The lifted code reads `lx_guest_base` and
  `lx_guest_bound`, `extern const` hidden globals that `psxrs_runtime.c` defines from the package's
  manifest. Clang loads a constant global once per function and keeps it in a register (they cannot
  alias guest stores), so the code is as fast as with literals (measured below).
- **The guest space is per package** (`relinker` sets it by console in `runtime.guest`): PS4 a 256
  GiB window and bound; PS5 the 8.5 TiB span (the user range and the AMM window at 8 TiB) with a 1
  TiB mapped window, the rest of the span held reserved and inaccessible, so an access there faults
  by name. The host tracks the largest window (1 TiB).
- **`relink`** regenerates `runner.c` and `psxrs_runtime.c`, compiles any chunk whose key changed
  (only when an inline helper it uses changed), and links. Parts are linked again only when the
  runtime or a part's objects changed.
- **Identity** is the version, target and thread model lines plus a hash of the configuration
  file's contents; no install path.

## Measured costs

Cost workloads (`lift_cost`, W-LIFT4 harness), guest window at the fixed 1 TiB address, 5 rounds
interleaved, medians (2026-12-05, Core Ultra 9 285K, beside other agents' load):

| Bound as | memory | string | vector128 | vector256 | all nine |
|---|---|---|---|---|---|
| literal (before) | 104.4 | 83.0 | 86.4 | 93.9 | 8,556.7 |
| link-time global, the old two-compare range check | 153.7 (+47%) | 180.1 (+117%) | 146.0 (+69%) | 107.1 (+14%) | +3.3% |
| link-time global, one compare (`a > bound - n`) | 100.8 | 82.5 | 86.3 | 94.6 | **-0.2%** |

With a literal bound clang folded the check to one compare; with an unknown bound the check must be
written that way (`bound >= 4096` always holds for a package).

## Verification

- Unit tests: the splitter and closure; keys unchanged by a comment or whitespace in the header, a
  change to an out-of-line helper's body, or a runner file; changed by a changed inline helper only
  for an object that uses it; identity without the install path.
- The cost workloads inline vs out of line; the speed cost of the inline/out-of-line split.
- One last full build of Neptunia and Tetris (backed up as `-pre-abi` first); `neptunia-play` and
  `tetris-play` on bus 04 before and after, median and p95 frame time.
- The relink-only proof: a runtime-only change after the rebuild, picked up by `relink` with zero
  recompiles.

## Status

In progress.
