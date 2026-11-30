# W-BP - Build performance: a safe lift compile

Wave agent doc (docs/04 sections 3-5). Branch `wave-bp`, worktree `D:\Projects\psxrs-bp`, base
`f53cfe1`. Plan: docs/07-BUILD-PERFORMANCE-PLAN.md, fixes F1-F5 plus visible progress (F1 = G13,
added to this wave by the owner). Sources used read-only for verification: Senran Kagura Estival
Versus (`CUSA03235`, `P:\Games\PS4\DUMPS`) for G13, and the inFAMOUS Second Son folder
(`P:\Games\PS4\RECOMPS\inFAMOUS-Second-Son\CUSA00223`) for the real builds, because the merged
translator cannot lift Estival yet (17 unsupported records: `cdqe`, `lahf`/`sahf`, `iretd`, `lfence`,
`fprem1`; W-BRINGUP adds them) and the other DUMPS folders stop in relocation checks.

## Plan addendum: G13 (F1)

`crates/loader/src/services/lift_demand.rs`: first collect every demand root (the seeds' closure under
direct calls), then bound each demand function at the nearest following root, strong or demand (and the
enclosing FDE/symbol as before). No instruction can belong to two demand functions. Strong functions are
untouched.

## Goal

A lift build that cannot freeze the machine: a bounded number of compilers, admitted only when memory
allows, largest units first, stopping at the first error. The compilers live in a Windows job object
that kills them when `psxrs-build` dies, at Below Normal priority. Chunks are sized by bytes. Resumable
functions cost less to compile. Progress is printed line by line.

## Plan

1. **Job object (F3).** `crates/build/src/services/platform/job.rs`: at the start of a lift build,
   `psxrs-build` puts itself in a new job with `KILL_ON_JOB_CLOSE` and the Below Normal priority-class
   limit. Every clang it spawns inherits the job, so they stop when `psxrs-build` exits for any reason
   (including a kill by PID). A failure to create or join the job fails the build by name; nothing runs
   unconfined.
2. **Memory probe.** `services/platform/memory.rs`: the available physical memory and the remaining
   commit (`GlobalMemoryStatusEx`); the scheduler uses the smaller of the two.
3. **Scheduler (F2).** `crates/build/src/lift/schedule.rs`, pure apart from the probe passed in:
   - `--jobs N` on `build` (default: the core count; `PSXRS_JOBS` is the environment form);
   - units in descending source-size order;
   - a unit starts only when `available - sum(estimates in flight) >= estimate(unit) + reserve`
     (reserve 8 GiB; estimate from source bytes, measured in docs/07 §2.4); when nothing is in flight
     one unit always starts, so a build never deadlocks;
   - after the first error no new unit starts; the error returned is that first one.
4. **Progress.** One `@progress\t<stage>\t<done>\t<total>` line per stage step and per compiled unit on
   stderr (nxrs-build's machine format, `out.rs`).
5. **Byte-sized chunks (F4).** `translator::EmitOptions` gains a byte budget and a large-function
   threshold. A chunk closes before it would pass the budget; a function above the threshold gets a
   chunk of its own. The lift build uses 3,000,000 bytes and 300,000 bytes (nxrs's values).
6. **Resumable emission (F5).** Remove the per-instruction register-and-flags publish from resumable
   functions, keeping every label and resume case. Basis: every call already writes all registers, flags
   and RIP back to `Cpu` before it runs (`emit_flow.rs` `direct_call`/`indirect_call` → `sync_state`),
   and nonlocal transfers only begin inside a call (a throw or a `longjmp`). The resume entry reloads
   from `Cpu`, which the runtime filled. Kept only if measured faster and the L3 generated-C fixture
   still passes.

## Expected files

- `crates/build/src/services/{mod.rs, platform/mod.rs, platform/job.rs, platform/memory.rs}`
- `crates/build/src/lift/{schedule.rs, progress.rs, cache.rs, mod.rs, generate.rs, tests/schedule.rs}`
- `crates/build/src/cli/build.rs`, `crates/build/src/constants/words.rs`, `crates/build/Cargo.toml`
- `crates/translator/src/{emit.rs, emit_chunks.rs, lib.rs}`, translator tests
- `docs/waves/BP.md` (this document), evidence under `docs/waves/evidence/`

## Verification

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (build and
   translator crates, style test), release build.
2. Scheduler unit tests with a fake probe: never more than `jobs` in flight; the memory gate holds and
   one unit always runs; largest first; fail fast.
3. Chunking tests: no chunk over budget except single-function ones; large functions isolated; order and
   function set unchanged.
4. `PSXRS_LIFT_PROBE=1` translator fixtures (generated C, resumable, SIMD) and the build CLI's synthetic
   lift build and cache test.
5. Real Estival build, before (main's code) and after (this branch), both under the scratch job-object
   watchdog at Below Normal: compilers in flight, peak memory, the responsiveness probe's wake-up
   latency, wall time. Kill `psxrs-build` by PID mid-compile and count the surviving `clang-23`.
6. A single-chunk compile of a resumable libc chunk before and after F5 (docs/07 §2.4: 121 s at -O2).

## Limits

No change to any other worktree or to the native backend; W-BRINGUP's relocation-target seeding itself
stays theirs (only reproduced inside an opt-in test). No streaming generation (F8). The scheduler's
estimate is a model, not a measurement of each unit.

## Results

Evidence summary: `docs/waves/evidence/bp-20261130.txt`. All runs below ran inside the scratch
job-object harness (40 GB commit cap, watchdog at 6 GB available, kill on close).

### Real builds, inFAMOUS (2.33 M instructions), clean cache each

| | before (`f53cfe1`) | after (`wave-bp`) | after, `--jobs 8` |
|---|---|---|---|
| priority | Below Normal, set by the harness | Below Normal, set by `psxrs-build` itself | same |
| compilers in flight (max) | 24 | 24 | 8 |
| units | 709 (64 functions each) | 88 (3 MB budget) | 88 |
| wall | 299 s | 252 s | 376 s |
| clang CPU | 3,259 s | 2,769 s (−15 %) | 2,581 s |
| peak job memory | 2.95 GB | 5.3 GB | 2.37 GB |
| probe wake-up lateness, mean / worst | 0.53 / 1.5 ms | 0.62 / 2.2 ms | 0.66 / 1.9 ms |
| `@progress` lines | none | 89 (stages + one per unit) | same |
| strong functions / instructions | 45,194 / 2,334,215 | 45,194 / 2,334,215 | |
| demand instructions | 1,995 | 1,728 (overlap removed) | |
| C bytes / largest unit | 259.0 MB / 3.06 MB | 251.6 MB / 3.00 MB | |
| output | 227,599,360 B | 216,340,480 B | identical SHA-256 to the 24-job run |

Both images run headlessly (`psxrs-build lift-run`) to the same place: 663 import calls,
`boundary:main-after-runtime-init:0x63b9c0:callsite=0x93908a`, zero leaks; the two 665-line traces are
byte-identical, the X4 parity numbers (docs/05). Chunking, F5 and G13 change the C, not what it does.

For the Normal-priority "before" the owner actually ran, the probe measured 21.5 ms mean lateness
(max 49 ms) against 1.1 ms idle (docs/07 §2.3). The 3 MB units need more memory each (5.3 GB for 24 of
them against 2.95 GB for 24 small ones); the scheduler's estimate admits them against free memory.

### Killing `psxrs-build` mid-compile

- after: 24 `clang-23` running → **0 three seconds after** `taskkill /PID` of `psxrs-build`.
- before, outside any job: 23 → 6 still running 3 s later (the small units then finished; on the
  bringup C set the orphans ran ~20 minutes, docs/07 §1.1 item 5).

### F5, resumable emission

The same 40 largest resumable inFAMOUS functions, compiled as one unit, single clang, -O2:
**before 8.92 MB, 378 s, 892 MB → after 3.24 MB, 166 s, 401 MB** (2.3× faster, 2.2× less memory). All
161 resumable functions: 11.7 MB → 4.4 MB of C. The L3 fixture (`PSXRS_LIFT_PROBE=1`
`resumable_generated_c`) still crosses frames, transfers and resumes; `core.rs` now asserts the state is
published at the call and not after each instruction.

### G13 (F1): fixed in this wave

Opt-in `lift_demand_dump` test on Estival with W-BRINGUP's relocation-target seeding reproduced in the
test (17,272 demand functions, the same count the bringup build emitted): demand instructions
**7,838,465 before → 125,749 after, equal to the unique addresses (ratio 1.00)**; `eboot.bin` alone
7,678,607 → 113,993. At the bringup build's measured ~101 bytes of C per demand instruction that is
~13 MB of demand C instead of 796 MB, so the Estival total comes back to about 200 MB (187 MB strong +
~13 MB). The C itself could not be generated here (the merged translator stops on Estival, above). The
ledger row stays for the lead; this wave marks it fixed.

### Tests

- `lift/tests/schedule.rs` (7): jobs cap, memory gate with reserve, one-unit progress when memory is
  short, largest first with indexes kept, fail fast, progress counts, probe failure.
- `services/tests/lift_demand.rs` (4): 64 roots 15 bytes apart over one run emit each instruction once;
  strong-root bound; call targets bound their caller; strong roots excluded. Opt-in dump test above.
- `translator/tests/chunking.rs` (4): byte budget, big function alone, over-budget function alone,
  zero budget keeps count grouping.
- `build/tests/build_options_tests.rs` (4): `--jobs` and `PSXRS_JOBS` validation, unknown options,
  valid options reach the build.
- `core.rs` resumable test updated for F5 (see above).
