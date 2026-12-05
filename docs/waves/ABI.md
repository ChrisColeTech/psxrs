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
  asserts), plus `translator::ABI_VERSION` and the source. A new or changed helper rebuilds only
  the chunks that use it. Items made by macros that paste names (`##`: the fp_fast and FMA
  families, the portable accessors) have no name a source can reach, so every key includes them:
  editing those generators rebuilds every title (conservative, never unsound).
- **Cold helpers are out of line** (`translator::c_runtime`): their bodies are compiled into
  `psxrs_runtime.c`, which is compiled at every link and relink and linked into `lift-image.exe` and
  each `lift-part`; the header has only their prototypes. Fixing one is a relink. Which helpers are
  out of line is measured (below), not guessed; the inline set stays what hot code needs inlined.
- **The guest window is a link-time value.** The lifted code reads `lx_guest_base` and
  `lx_guest_bound`, `extern const` hidden globals defined from the package's manifest by its
  `runner.c` (in the image) and by `psxrs_runtime.c` built with `LX_PART` (in each part). An
  absolute symbol was tried first: COFF symbol values are 32-bit (a `.set` to 1 TiB linked as 0)
  and llvm-mingw's linker has no `--defsym`. Clang loads a constant global once per function and keeps it in a register (they cannot
  alias guest stores), so the code is as fast as with literals (measured below).
- **The guest space is per package** (`relinker` sets it by console in `runtime.guest`): PS4 a 256
  GiB window and bound; PS5 the 8.5 TiB span (the user range and the AMM window at 8 TiB) with a 1
  TiB mapped window, the rest of the span held reserved and inaccessible, so an access there faults
  by name. The host tracks the largest window (1 TiB).
- **`relink`** regenerates `psxrs_cpu.h`, `runner.c` and `psxrs_runtime.c`, compiles any chunk
  whose key changed (only when an inline helper it uses changed; with every core), and links.
  Parts are linked again, each from its same chunks (`lift-part-NN.rsp`), only when the runtime or
  a part's objects changed. Declarations live in `psxrs_functions.h`, so the header itself is the
  same for every package. A full `build` re-lifts in about 20 s and then hits the cache for every
  unchanged key, so even a lifter change recompiles only the chunks whose C changed.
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

### Inline or out of line

The same harness, one instruction a loop (`lift_forms`, 50 forms) and the nine mixed workloads,
the old all-inline header with literals (A) against the package header and `psxrs_runtime.c`
with link-time values (B), interleaved, medians:

| Out of line | vcvtph2ps | rcpss | dpps | fst m32 | fadd m32 | fadd st | x87 workload |
|---|---|---|---|---|---|---|---|
| first try (54 helpers: all x87 but the stack bookkeeping, half floats, approximations, dot products) | 2.1 → 9.7 ns | 0.6 → 8.9 | 6.7 → 19.2 | 3.1 → 6.7 | 37.9 → 55.3 | 30.8 → 32.5 | +45% |
| second (x87 arithmetic out) | 2.1 → 2.2 | 0.6 → 0.6 | 6.7 → 6.7 | 3.1 → 3.1 | 37.9 → 43.4 | 30.9 → 37.5 | +12% |
| **kept (34)** | 2.1 → 2.1 | same | same | same | same | 30.9 → 31.2 | **-0.3%** |

A helper whose arguments fold to constants (register numbers, widths, an x87 `long double`
passed in memory out of line) loses that folding as a call, so it stays inline. Out of line
(`translator::OUT_OF_LINE`): the x87 transcendentals and `fsqrt`/`fscale`/`fxtract`/`fprem`
(`fsqrt` 10.7 → 11.7 ns: a call on an instruction the titles use 5 times), saved FPU states
(`fnstenv`/`fxsave` and their loads), every crypto helper (no title uses them), `pcmpstr`, the
segment-register reads, and the portable paths x86 never takes. All nine workloads: 8,561 →
8,540 ns (-0.25%); every other form within noise except `vpmaskmovd` stores, 1.70 → 1.94 ns.
Census of the generated C: Neptunia and Tetris each have about 3,000 x87 register-stack calls and
12 `pcmpstr` sites; no crypto site.

## Verification

**Tests** (default run, seconds): `translator` `c_items`/`c_runtime` unit tests (comments,
spaces and new helpers reach no key; a changed inline helper changes only its users' items; an
out-of-line body edit leaves the header and every key the same and changes the runtime; every
listed helper is a function of the header; conditionals kept around runtime bodies);
`lift/tests/cache_keys.rs` (W-ABI's guard: a header comment or spacing, an out-of-line body, the
runner, the runtime's values and the compiler's install folder change no object key; an inline
helper changes only its users'; an included configuration file's flags do);
`lift/tests/runtime.rs` (per-package window, span, values and reservation in `runner.c`; the
parts' values in the runtime). Opt-in (`PSXRS_LIFT_PROBE`, real clang): all 103 `lift::` probes
pass, including `relink_abi.rs` (a header comment is a relink with 0 compiles; a lost object is
compiled alone and, with parts, the parts are linked again; the program runs) and the split-link,
unwinding and dispatch probes with the parts' runtime.

**Builds** (one last full build each, `-pre-abi` backups first, Below Normal, detached): Neptunia
3 min 10 s (183 objects, all misses), Tetris 4 min 28 s (146). Both packages: `code` 3, protocol 3
(gameplay-60fps `7763f57f` merged first). Neptunia's manifest has the PS4 space (256 GiB), Tetris's
the PS5 one (1 TiB window, 8.5 TiB span).

**Speed** (bus 04, normal priority, the base host `1893d6aa` on the `-pre-abi` packages against
this branch's host on the rebuilt ones; frame intervals in the scenario window):

| Run | before median / p95 / mean fps | after median / p95 / mean fps |
|---|---|---|
| neptunia-play, 300-600 s (combat) | 16.63 / 17.36 ms / 59.5 | 16.63 / 17.34 ms / 59.2 |
| tetris-play, 170 s to the end (~310 s) | 16.85 / 17.51 ms / 50.4 | 16.63 / 17.39 ms / 59.9 |

Both routes completed every step, exit 0, no fault or refusal; the sheets show Neptunia's combat
and Tetris's board rendered. Tetris's lower "before" mean is one stall row (260 s: 26 ms median),
not a steady difference. Concurrent load: the GTA agent's runs and builds on bus 02.

**Relink-only proof.** With the rebuilt packages, `lx_f32_to_f16` (vcvtps2ph; no site in either
title) was moved out of line (`OUT_OF_LINE`, one line), the host rebuilt, and `psxrs-build relink`
run on both: `objects compiled again: 0`, the image linked from the kept 183 and 146 objects in
about 10 s each, `lx_f32_to_f16` now a symbol of each `lift-image.exe` and in each
`psxrs_runtime.c`. The change was then reverted and relinked again: 0 compiles, and both images
came back byte for byte to the measured ones (`30ce17c3...`, `116b18db...`).

## Unproven

- A part (`lift-part`) title was linked only in the probes, not a real one: GTA VI is the first
  (the GTA agent builds it after the merge).
- The PS5 span past the 1 TiB window is reserved but no title has touched it yet (GTA VI's AMM).
- Macro-made helper families (fp_fast, FMA) are in every key: an edit there still rebuilds
  everything.

## Status

Report: merge-ready.
