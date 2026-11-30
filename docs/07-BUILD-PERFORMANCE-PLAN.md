# 07 - Build performance plan

Why the owner's build loop freezes the machine, where its time and memory go, and the waves that fix it.
Research only: nothing here changed code. Measured on 2026-11-30 against `main` at `c89ddd5` and against
the live `wave-bringup` worktree (its uncommitted state at that time). Raw logs, the job-object runner and
the samplers used are listed in §7. **[V]** = verified by a measurement or by reading the code at the
cited line; **[I]** = inferred from verified facts, with the reasoning stated.

The loop under study (owner, 2026-11-30):

```
cargo test -p translator 2>&1 | Select-String "test result" | Select-Object -First 8
cargo build --workspace --release 2>&1 | Select-Object -Last 2
target\release\psxrs-build.exe build "P:\Games\PS4\DUMPS\Senran Kagura Estival Versus [CUSA03235]\CUSA03235" --backend lift --outdir target\bringup-lift-estival 2>&1 | Select-Object -Last 12
```

## 0. The machine, as measured

| Fact | Value | Source |
|---|---|---|
| CPU | Core Ultra 9 285K, 24 cores / 24 threads (8 P + 16 E) | `Win32_Processor` [V] |
| Physical RAM | **128 GB** (130,424 MB visible), not 32 GB | `Win32_PhysicalMemory`, `Win32_OperatingSystem` [V] |
| Page file | 19 GB on `C:`; commit limit 146 GB | `Win32_PageFileUsage` [V] |
| Commit with no build running | ~59–61 GB (other sessions' tools: one `opencode` holds 16 GB) | sampler, 11:23 [V] |
| Free disk | `D:` 1 TB, `P:` 53 GB, `C:` 300 GB | `Get-PSDrive` [V] |

The brief said 32 GB; this host reports 128 GB. §1 gives the cause for both sizes, because the memory
verdict depends on it.

## 1. Diagnosis

### 1.1 The cause: an unbounded, normal-priority compile fan-out over a C set that grew 5×

1. **24 clang processes at once, always, at Normal priority, with no memory gate.** [V]
   `crates/build/src/lift/cache.rs:34` sets `workers = available_parallelism()` (24 here), and each
   worker runs `clang -O2` (`toolchain.rs:6`, `cache.rs:104-111`) until the queue is empty. There is no
   `--jobs` flag, no memory check, no priority change, and no job object. Measured on the bringup build
   (started 11:20:40): 24 `clang-23` processes at 100 % total CPU for the whole compile phase
   (`bringup_sys.csv`). Each compile is two processes: the llvm-mingw `clang.exe` wrapper plus `clang-23`.
2. **The machine has no CPU left for anything else.** [V] During that phase a Normal-priority probe's
   10 ms sleep woke on average 21.5 ms late (max 49 ms), against 1.1 ms late at idle (§2.3). A Below-Normal `clang` started at 11:20:15 received **no CPU at all for over three
   minutes** once the 24 Normal clangs started (its job's CPU time stayed at 57.9 s from t≈60 s to
   t=263 s, `tr439.csv`), and a Below-Normal cargo build likewise stalled. Everything the owner does at
   Normal priority (terminal, browser, editor) competes on equal terms with 24 compilers.
3. **The C set is 5.3× larger in the bringup tree than in the merged code.** [V] The 10:49 bringup output
   (before the relocated-root change) is 187 MB of C, 28,255 functions, 442 chunks; the 11:01 and 11:20
   runs emit **983 MB**, 45,527 functions, 712 chunks. The 17,272 added demand functions account for
   796 MB (median 5.4 KB, max 265 KB each). Cause: the uncommitted `relocated_code_roots`
   (`psxrs-bringup: crates/loader/src/analysis/roots.rs`, called from `services/lift.rs`) seeds a demand
   root at every relocation target inside an executable segment, and
   `crates/loader/src/services/lift_demand.rs:23-25` gives each demand root **every decoded instruction
   up to the next strong root** — other demand roots do not bound it. Dense roots therefore duplicate the
   same code quadratically. Example, `chunk_00490.c` (14.6 MB): 64 functions starting every 0xF bytes
   from `0x14067d67f`, all ending at `0x14067e903`, each ~250 KB, decoding data as code
   (`xor dh,[rdi]; pop rdi; jae …`). The largest chunk went from 3.0 MB to 14.6 MB; the 90th percentile
   from 0.70 MB to 4.7 MB.
4. **Heavy chunks are slow and land together.** [V] The queue is FIFO in chunk (address) order
   (`cache.rs:32`), and chunks hold a fixed 64 functions regardless of size (`generate.rs:27`), so the
   heaviest chunks (demand region 490–711; libc resumable chunks 431–440) start together. Under 24-way
   load, `chunk_00490.c` took about 20 minutes wall (11:02:46 → ~11:22) and peaked at 2.1 GB.
5. **Killing `psxrs-build` leaves its compilers running and throws their work away.** [V] At 11:09,
   `psxrs-build` PID 6644 was gone (killed by PID; its stage directory was left behind) while 16
   `clang-23` children kept running for up to ~20 more minutes at Normal priority. Their objects went into
   the abandoned stage; the cache copy happens in the parent after each clang exits (`cache.rs:119-125`),
   so none were cached, and the 11:20 rerun recompiled the same chunks 490–550 from scratch
   (`bringup_pids.csv`). `publish.rs:12-15` only removes a stage with the *current* PID, so
   `.bringup-lift-estival.psxrs-stage-6644` (≈1 GB of C plus objects) stays on disk. A failing compile
   does not stop the queue either: every worker keeps going until the queue is empty (`cache.rs:38-50`).
   The pattern repeated: the 11:20 run (PID 16144) was also stopped, at 11:52 after 31 minutes, with
   683 of 713 objects built, 9.8 CPU-hours of clang spent and nothing published; its stage is the second
   one left on disk. The bringup C set has not finished a build once in the measurement window.

### 1.2 Memory: why it freezes on 32 GB, and when it freezes on 128 GB

- **One build on this host does not exhaust RAM.** [V] Peak total `clang-23` private memory during the
  24-way phase was 23.5 GB (single process max 2.1 GB); `psxrs-build` itself peaked at 2.4 GB commit
  (it holds the whole decoded program and all chunk strings, `emit.rs:39-71`, `generate.rs:41-55`).
  System commit peaked at 84 GB; available memory never fell below 61 GB.
- **On a 32 GB machine a single build is a hard freeze.** [I] 24 concurrent heavy chunks at 0.9–2.1 GB
  each is 22–50 GB of commit plus the 2.4 GB parent, which is more than all of RAM, so the system pages
  continuously. Wide chunks of the merged code (≤3 MB) peak lower (0.1–0.66 GB measured, §2.4), so the
  merged code alone fits; the bringup C set does not.
- **On 128 GB it freezes when heavy runs stack.** [I] The starting point is ~60 GB already committed by
  other tools. A rerun on top of orphans (16 × ~1–2 GB, observed), a second session's build, and a
  24-rustc cargo build are each another 20–50 GB. Two of those together pass the 128 GB of RAM, and the
  19 GB page file leaves little headroom before commit runs out. This is consistent with "freezes"
  that happen on some runs and not others. Not reproduced (doing so would freeze the machine).
- **Disk and GPU are not the cause.** [V] During compile: at most 0.7 % disk time and 12.6 MB/s writes
  (`bringup_sys.csv`). The build path spawns only clang and touches no GPU API (`lift/mod.rs`,
  `cache.rs`, `toolchain.rs`).

### 1.3 The piping

- **`Select-Object -First N` kills the producer.** [V] In PowerShell 7.5.1 a native writer piped into
  `Select-Object -First 2` was stopped after two lines; its final file write never happened. `translator`
  has 11 test targets on `main` (lib, the `lift-probe` bin, 8 integration tests, doc-tests; 12 in the
  bringup tree), so `-First 8` stops `cargo test` before the last three or four report. The owner sees
  "8 results, all ok" while some tests never ran. This hides results; it does not freeze anything.
- **`Select-Object -Last N` shows nothing until the end.** [V by behaviour] It keeps a 12-line ring
  buffer (no memory cost) and prints only when the producer exits. `psxrs-build` prints nothing until
  the build finishes anyway (`cli/build.rs:53-75`), so a 20–60 minute build looks dead. This is why
  builds get killed by PID mid-run, which causes §1.1 item 5.

## 2. Where the time and memory go

### 2.1 `cargo test -p translator`

Every heavy translator test is opt-in (`PSXRS_LIFT_PROBE`, `PSXRS_L2_BENCH`, `PSXRS_L2_CENSUS`,
`PSXRS_G7_CONTEXT`). Measured on `main` with a fresh target directory [V]: **clean 11 s wall, 66 CPU-s,
2.9 GB peak**; after touching `emit.rs`, **2 s, 1.9 GB**. 11 `test result` lines (21 tests run, 8 targets
report 0 tests). Not a freeze source.

### 2.2 `cargo build --workspace --release`

The workspace is ~30 k lines across 13 crates, plus 82 external packages (largest: `iced-x86`,
`windows-sys`, `rsa`/`num-bigint-dig`, `ash`, `rspirv`). `[profile.release] debug = 1`, default
`codegen-units = 16`, no LTO (`Cargo.toml:31-32`). Measured on `main`, fresh target directory, idle
machine [V]: **clean 20 s wall, 220 CPU-s, 4.1 GB peak, up to 30 concurrent processes**; after touching
`translator/src/emit.rs`, **6 s, 0.5 GB**. A 20-second burst; not a freeze source, and the cargo profile is
not worth tuning for speed (F10 drops to housekeeping).

### 2.3 `psxrs-build build --backend lift`

| Stage | Merged code (10:49 output, all cache hits) | Bringup tree (11:20 run, mostly misses) |
|---|---|---|
| load (loader + relinker) | 4.4 s | similar [I] |
| translate | 1.3 s | similar [I] |
| generate (emit + write C) | 2.3 s; 187 MB, 442 chunks | 983 MB, 712 chunks |
| compile | 0.16 s (443 hits) | 558 hits, ~155 misses; stopped after 31 min with 683/713 objects: 124 clang units, 35,161 CPU-s (9.8 CPU-h), the slowest units 900–970 CPU-s each, peaks 1.5–2.1 GB |
| link | 0.57 s; 164 MB exe | never reached |
| total | 8.9 s all cached | >31 min, unfinished |

Reference: merged X4-LIFT's clean inFAMOUS build was 330 s for 2.33 M instructions; cached 17.7 s
(docs/waves/X4-LIFT.md).

During the compile phase [V]: 24 `clang-23` processes in 393 of 396 samples, total CPU 100 %. A
Normal-priority probe (a 10 ms sleep ×50, `latency.py`) woke **1.1 ms late at idle** and **21.5 ms late
under the build** (max 49 ms): about 20× worse scheduling latency for everything else on the desktop.

### 2.4 Per-chunk clang cost (single clang, measured in a job object)

| Unit | Bytes | -O2 | -O1 | -O0 |
|---|---|---|---|---|
| `chunk_00200.c`, typical | 0.64 MB | 8.5 s / 115 MB | 11.5 s / 142 MB | — |
| `chunk_00399.c`, holds the largest function (705 KB) | 1.82 MB | 19.5 s / 300 MB | 16.5 s / 312 MB | — |
| `chunk_00439.c`, libc resumable functions | 3.00 MB | **121 s** / 534 MB | 92 s / 661 MB | **2.0 s** / 216 MB |
| `chunk_00490.c`, bringup demand duplicates | 14.6 MB | ~20 min wall under 24-way load / 2.1 GB | — | — |

The memory figure is the job's peak committed memory. These runs had other clangs competing, so times
are upper bounds, but the ratios hold:

- `-O1` is **not** a large lever for psxrs's code: it was within ±30 % of `-O2` in both directions.
  nxrs uses `-O1` because it measured fewer instructions in the output, not for compile speed.
- **Resumable functions cost ~40 s per MB of C**, against ~11–13 s/MB for ordinary code. That comes from
  how they are emitted: every instruction gets a label, a `case` in the resume `switch`, and a
  16-register-plus-flags `publish` (`translator/src/emit_resume.rs:16-46`, `emit.rs:105-112,137-146`).
  The result is a CFG with one entry edge per instruction. The 225 resumable functions are 7.4 % of the
  merged C.
- Rough total for the merged code: ~0.8 CPU-hours of clang; for the bringup set ~5–10× that, because
  most of the added bytes sit in very large, label-heavy functions. [I]

### 2.5 Summary

| Step | Wall | CPU | Peak memory | Freeze source? |
|---|---|---|---|---|
| `cargo test -p translator` | 11 s clean, 2 s incremental | 66 CPU-s | 2.9 GB | no |
| `cargo build --workspace --release` | 20 s clean, 6 s incremental | 220 CPU-s | 4.1 GB | no |
| `psxrs-build` lift, merged C set (187 MB) | 8.9 s cached; a clean build is minutes (inFAMOUS: 330 s) | ~0.8 CPU-h of clang [I] | 0.1–0.7 GB per clang × 24 | CPU starvation for minutes; RAM on 32 GB only if units are heavy |
| `psxrs-build` lift, bringup C set (983 MB) | >31 min, unfinished | >9.8 CPU-h | 23.5 GB of clang + 2.4 GB parent; 2.1 GB per unit | **yes**: 24 Normal-priority compilers for 30+ min; on 32 GB, RAM; on 128 GB, RAM once runs stack |

## 3. Fixes, ranked by effect

| # | Fix | Where | Effect (expected) | Risk | Verify |
|---|---|---|---|---|---|
| F1 | **Stop the demand-function duplication**: bound each demand function by every known root (strong *and* demand, sorted), or emit a dense root run as extra entry labels into one function. Reject relocation targets that decode to invalid or privileged code at the root before they become roots | `crates/loader/src/services/lift_demand.rs:23-25`, `analysis/bounds.rs` (`demand_end`), the bringup's `relocated_code_roots` | C set 983 MB → ~200 MB (5×); the largest chunk ≤3 MB; clang CPU ~5–10× lower. This removes the heavy units entirely | Medium: a root bounded too early truncates a function. The X4-LIFT oracle counts (strong totals unchanged) and G7's partition guard it | manifest: `demand_instructions` ≤ 1.05 × unique demand addresses; total C bytes; the 0xF-stride run in `0x14067d67f..0x14067e903` emitted once |
| F2 | **A bounded, memory-aware compile scheduler**: `jobs = min(--jobs / PSXRS_JOBS, cores − 2)`. Before starting a unit, require `available RAM − Σ(estimated peaks of running units) ≥ estimate(unit) + 8 GB reserve`, with the estimate from source bytes (≈200 MB per MB of C, ×2 for resumable, from §2.4). Largest units first. Stop scheduling on the first error | `crates/build/src/lift/cache.rs` (scheduler), memory query in `crates/build/src/services/platform/` | A freeze becomes impossible by construction on 32 GB or 128 GB; the tail shrinks because heavy units start first (nxrs `cc.rs:833-905` sorts largest-first) | Low; it can be slower when RAM is tight, which is the point | a synthetic test: 50 fake units with a fake memory probe, asserting the cap is never exceeded; a real run logging peak commit ≤ limit |
| F3 | **Run every child in a Job Object** with `KILL_ON_JOB_CLOSE` and the `BELOW_NORMAL` priority class (an option `--priority normal` restores it) | new `crates/build/src/services/platform/job.rs` (unsafe only there, per docs/00 §2); used by `cache.rs` and `toolchain.rs` | Orphans become impossible (killing `psxrs-build` kills its compilers); the desktop and other sessions stay responsive (§1.1 item 2 shows Normal-priority work starves Below-Normal, not the reverse) | Low | kill `psxrs-build` by PID mid-compile: zero `clang-23` survive (`Get-Process`); latency probe ≤ 2 ms late during a build |
| F4 | **Byte-budgeted chunks**: partition by estimated C bytes (nxrs `translator/src/aot/discover.rs:291` `partition`: 3 MB per chunk, a >300 KB function gets its own file) instead of 64 functions | `crates/build/src/lift/generate.rs:27`, `translator::emit_chunks` | No more 14 MB units; even per-unit memory (fits F2's estimate); better load balance | Low; chunk numbering changes once (one full cache miss) | max chunk bytes ≤ budget in the manifest; unchanged executable behaviour (X4 parity trace) |
| F5 | **Cheaper resumable emission**: resume only at call-return sites and landing pads (where a guest throw or `longjmp` can land), not at every instruction; publish registers only before calls | `crates/translator/src/emit_resume.rs`, `emit.rs:105-112,137-146`; L3 semantics | Resumable chunks from ~40 s/MB to near the ordinary ~12 s/MB; a smaller exe | Medium: semantic. L3's generated-C fixture (`tests/resumable_generated_c.rs`) and the four-source EH census must stay green | `PSXRS_LIFT_PROBE=1 cargo test -p translator --test resumable_generated_c`; `chunk_00439` compile time at -O2 |
| F6 | **Progress and a clean kill**: print `compiled n/m (Ns)` every ten units to stderr, like nxrs `cc.rs:887-893`; remove a dead PID's stage on start | `cache.rs`, `publish.rs:12` | The owner sees it is alive, so nobody kills it mid-run; no stale gigabytes on disk | None | run output; no `.psxrs-stage-*` left after a killed run plus a rerun |
| F7 | **Cache hygiene**: write the cache entry from the worker itself (already the case) *and* hard-link rather than copy between the cache and the stage; prune the cache by age or size | `cache.rs:100-125,128-141` | Fewer GB copied per build (stage objects 171 MB plus a cache copy); a bounded `target/psxrs-lift-cache` | Low | cache size stays under its cap across N builds |
| F8 | **Stream generation**: write each chunk as it is emitted, and start compiling while later chunks are still being generated | `generate.rs:41-55` (holds every chunk string, plus a `clone()` per chunk), `translator::emit_chunks` | Parent peak 2.4 GB → <1 GB; overlaps the ~2 s generate stage. Small next to F1–F4 | Low | `psxrs-build` peak commit from a job-object run |
| F9 | **Optimisation level per unit**: keep `-O2` (measured `-O1` gives no compile-time win, §2.4). Allow a per-unit `-O1` only if F5 does not land and resumable units still dominate | `toolchain.rs:6`; the cache key already includes the flags | Small | Runtime speed of lifted code (L1/L2 benchmarks) | L1/L2 benchmarks unchanged |
| F10 | Cargo profile: leave it. The clean release build is 20 s and incremental 6 s (§2.2); `codegen-units`, LTO and `debug` are not where the time goes | — | none needed | — | — |

Not recommended: a lower optimisation level for all units (measured no gain); capping clang at the core
count alone, which is what happens today (24), so it does not cure memory or responsiveness without F2
and F3.

What nxrs already does that psxrs lacks (`D:\Projects\RecompLauncherEngine\src\cli\src\cc.rs`): a
`--jobs` option (default the CPU count; also no memory gate); largest-first order; byte-budgeted chunks
with big functions isolated; a compiler-crash retry (`cc.rs:748-800`); progress lines; stale-object
removal. psxrs already has the content-keyed object cache. nxrs has no job object or priority lowering
either, so F2 and F3 are new in both.

## 4. Wave plan (docs/04)

Each step proves one thing and merges alone. One worktree per wave; heavy real builds are run by one
wave at a time, under the new caps once W-BP1 lands.

| Wave | Builds | Proves (verification lines) | Depends on |
|---|---|---|---|
| **W-BRINGUP row (F1)** | ledger issue row **G13**, carried by W-BRINGUP before it merges: demand functions bounded by every root; no duplicate instructions across demand functions | estival manifest: C bytes and demand instructions back to ≤1.1× unique addresses; the 0xF run emitted once; strong totals unchanged | — |
| **W-BP1 safe compile (F2, F3, F6)** | job-object children (kill-on-close, Below Normal), a `--jobs N` / `PSXRS_JOBS` cap, the memory-gated, largest-first scheduler, fail-fast, progress lines, dead-stage cleanup | (1) unit tests of the scheduler with a fake memory probe: the cap is never exceeded; (2) a real estival build: peak commit logged ≤ the configured reserve, latency probe ≤ 2 ms late during compile; (3) kill `psxrs-build` by PID mid-compile → zero surviving `clang-23`; (4) rerun after the kill → cache hits for every finished unit; output hash equal to an uninterrupted build | — |
| **W-BP2 chunking (F4, F7)** | a byte-budget partition, hard-linked cache, cache pruning | max chunk ≤ budget; clean and cached estival timings recorded against this doc's numbers; executable behaviour unchanged (X4 parity trace equal) | W-BP1 |
| **W-BP3 resumable emission (F5)** | resume points at call returns and landing pads only | L3 generated-C fixture and EH census green; `chunk_00439`-equivalent units compile ≥3× faster; X5 real trace unchanged | W-BP2 |
| **W-BP4 streaming (F8)** | streaming generation, compile overlapping generation | parent peak commit <1 GB; generate+compile wall time recorded | W-BP2 |

Evidence for each lands in `docs/waves/evidence/` per docs/00 §5 (command, host, totals, verdict).

## 5. Safe commands until W-BP1 lands

```powershell
# 0. Never start a build while another one runs (another session's included):
Get-Process clang-23,rustc -ErrorAction SilentlyContinue | Measure-Object | Select-Object Count

# 1. Tests: let every target report (no -First; Select-String streams line by line)
cargo test -p translator -j 16 2>&1 | Select-String "test result|FAILED|panicked"

# 2. Workspace build: capped jobs, live output
cargo build --workspace --release -j 16

# 3. Game build: Below Normal and 16 cores. Clang children inherit both, so the desktop stays usable.
#    No pipe: psxrs-build prints its summary at the end anyway, and -Last hides that it is alive.
$p = Start-Process target\release\psxrs-build.exe -NoNewWindow -PassThru -ArgumentList @(
  'build', '"P:\Games\PS4\DUMPS\Senran Kagura Estival Versus [CUSA03235]\CUSA03235"',
  '--backend', 'lift', '--outdir', 'target\bringup-lift-estival')
$p.PriorityClass = 'BelowNormal'; $p.ProcessorAffinity = 0xFFFF; $p.WaitForExit(); $p.ExitCode
```

- Set the priority and affinity right after starting: `psxrs-build` spends ~6 s loading before it starts
  any clang, and children inherit Below Normal and the affinity mask from the parent at creation.
  Verified [V]: a grandchild started this way reported priority class `0x4000` (Below Normal) and
  affinity `0xffff`, and the exit code came through. The trade-off: under another heavy Normal-priority
  load a Below-Normal build gets almost no CPU (§1.1 item 2), so run one build at a time.
- Check that it is alive instead of killing it: `Get-Process clang-23 | Measure-Object` (24, or 16
  with the mask) and the object count in `target\.bringup-lift-estival.psxrs-stage-<pid>\objects`.
- **To stop a build, stop the whole tree**: Ctrl+C in its console, or `taskkill /PID <pid> /T /F`.
  Never `Stop-Process` on `psxrs-build` alone: its compilers keep running (§1.1 item 5). Never kill
  by image name.
- Affinity may not lower memory: `available_parallelism` may still report 24, so 24 clangs start [I].
- Delete the abandoned stages when no build runs: `target\.bringup-lift-estival.psxrs-stage-6644` and
  `-16144` in the bringup worktree (each ~1 GB plus objects). On a 32 GB machine, do not build the bringup
  tree's C set at all until F1 lands.

## 6. Open points

- The owner's stated 32 GB versus the 128 GB this host reports: if the freezes happen on a different
  machine, §1.2's 32 GB line applies there in full.
- `main`'s `target\release\psxrs-build.exe` (built 2026-11-29 18:11) predates the X4-LIFT assembly
  and refuses the estival lift build ("loader code extents are not assembled…"); rebuild it before
  using it for measurements. No real build of the merged C set was run here at full parallelism; the
  merged-code compile figures come from the 10:49 cached manifest, single-chunk runs and X4-LIFT.
- F1 belongs to W-BRINGUP's uncommitted change; the lead decides whether it rides that wave (recommended)
  or blocks its merge.

## 7. Evidence (scratch, not committed)

All in the session scratch folder `…\scratchpad\perf\`: `jobrun.py` (job-object runner: commit cap,
Below Normal priority, affinity, kill on close, a watchdog that terminates the job when available RAM
falls below 6 GB), `sample.ps1` (system memory, CPU, disk, per-clang totals), `pids.ps1` (per-clang PID,
chunk, CPU, peak), `latency.py` (responsiveness probe); logs `orphans.csv`, `bringup_sys.csv`,
`bringup_pids.csv`, `bringup_latency.csv`, `idle_latency.csv`, `m_O*.csv`, `m439_O*.csv`, `tr439.csv`,
`cargo_release.csv`, `cargo_rel_incr.csv`, `cargo_test_clean.csv`, `cargo_test_incr.csv`. The bringup
measurements are passive observation of that wave's own build (its process was not touched); the
single-chunk compiles used copies of its generated C.
