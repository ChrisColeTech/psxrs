# W-BP - Build performance: a safe lift compile

Wave agent doc (docs/04 sections 3-5). Branch `wave-bp`, worktree `D:\Projects\psxrs-bp`, base
`f53cfe1`. Plan: docs/07-BUILD-PERFORMANCE-PLAN.md, fixes F2-F5 plus visible progress. Source used
read-only for verification: Senran Kagura Estival Versus (`CUSA03235`) from `P:\Games\PS4\DUMPS`.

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

No change to the demand-function duplication (G13, W-BRINGUP's), to any other worktree, or to the
native backend. No streaming generation (F8). The scheduler's estimate is a model, not a measurement of
each unit.

## Results

*(Written as the work lands.)*
