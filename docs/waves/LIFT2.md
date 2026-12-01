# W-LIFT2 - Suspected mistranslations, and the one-unit compile

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift2`, worktree `D:\Projects\psxrs-x78`, base
`699ef8d`. Both items land before GTA VI's next full recompile.

## Plan

1. **Mistranslations** (`crates/translator`). Four suspicions from reading the code: the high half of
   the one-operand byte `mul`/`imul`; the missing zero-extension of rAX and rDX by the 32-bit
   `mul`/`div`/`idiv`; a `div`/`idiv` quotient that does not fit, truncated at 16, 32 and 64 bits; the
   operand order of the three-operand register `vmovss`/`vmovsd`. One opt-in test runs the same code
   bytes on the host CPU and as lifted C and compares registers (all 64 bits, all 256 vector bits),
   CF and OF, and the fault (its address and the registers at it). It runs on the unchanged translator
   first. A suspicion it does not confirm is not changed. Scope: `integer.rs` `multiply`/`divide` and
   `simd_core.rs` `move_instruction`, nothing else.
2. **The one-unit compile** (`crates/build`). Read build 12's status file, the scheduler's admission
   test and the memory probe; reproduce on a small set of units under a `Win32_Process.Create` launch;
   fix the cause with a test, or give the launch command to use instead. No GTA VI compile;
   `psxrs-bringup5\target` is not touched.

## Expected files

- `crates/translator/src/{integer.rs, simd_core.rs}`
- `crates/translator/tests/{host_compare.rs, data/host_compare.c, byte_division.rs}`
- item 2: `crates/build/src/lift/schedule.rs`, `crates/build/src/services/platform/` and their tests,
  as the cause requires

## Verification

`cargo fmt --all --check`, workspace clippy `-D warnings`, `cargo test --workspace` before each commit;
`PSXRS_LIFT_PROBE=1 cargo test -p translator` for item 1; the same kind of launch before and after for
item 2.

## Results

### Item 1: the mistranslations

Evidence: `docs/waves/evidence/lift2-host-compare-20261201.txt`. On the old code (a scratch copy of
`699ef8d`) 32 of the 52 cases differ from the host; after the change none does.

| Suspicion | Verdict | Fix |
|---|---|---|
| One-operand byte `mul`/`imul`: high half in DL | real | AX takes the whole product (`integer.rs::write_pair`) |
| 32-bit `div`/`idiv`/`mul` (and `imul`) do not zero-extend | real | the same helper writes rAX and rDX whole |
| 16/32/64-bit quotient overflow truncated | real | checked before and after the division, so -2^127 / -1 never reaches C's undefined division; all widths share one path |
| Three-operand `vmovss`/`vmovsd` operand order | real | `simd_core.rs::scalar_merge`; the scalar is read before the destination is written |

Found by the related cases, and fixed:

- Signed one-operand `imul` set CF and OF from "the high half is not zero"; it is "the high half is
  not the low half's sign". A negative product that fits sets neither.
- A divide error returned without publishing the registers (the byte form too), so a stop showed
  the registers of an earlier sync. It now publishes them like every other unsupported stop.
- SSE2 `movsd` (not VEX) ran as the string `movsd`: iced gives both the same mnemonic, and
  `lower_string.rs::is_string` took both, so `move_instruction`'s `movsd` was never reached. Only
  the routing of `movsd` changed, outside the two named files.

**Not fixed:** `is_string` takes the SSE2 `cmpsd` by the same mnemonic clash. Its vector lowering is
outside this item's functions and was not checked. It should be settled before the GTA VI recompile.

Tests: `translator/tests/host_compare.rs` (2; the second is opt-in) with `tests/data/host_compare.c`.
Both fail on the old code. `byte_division.rs`'s text check now leaves out the one register store
that publishes rDX at the error; it still refuses any other use of rDX. Neptunia's site counts are
in the evidence. GTA VI was not counted.

### Item 2: the one-unit compile

Evidence: `docs/waves/evidence/lift2-one-unit-20261201.txt`.

**The log does not show 217 compiles in turn.** It shows one compiler at each of its 94 samples,
about 35 s apart, and a process tree whose memory stays within 7 MB for the last hour. Many compiles
in turn would move that figure. It fits one long compile, with the other units finished earlier.
There is no sample between t=183 and t=341 s, and the peak in the log by then is 2.4 GB above the
tree at 341 s, so a parallel burst there is possible but not recorded.

**The launch is not the cause in any run here.** A process started by `Win32_Process.Create` sees
the same cores, priority, free memory and commit as one started from an agent's shell, and is in no
job. Under that launch the new tool built Burst Re:Newal with all 8 of its `--jobs 8` slots in use
from t=12 to t=253 s. The scheduler, the memory gate and the job object are unchanged. The old tool
was not run this way, and no run used `--jobs 22`.

**The likely cause, fixed: the dispatch table.** `functions.c` is one function with a `switch` case
per guest function. At 22.5 MB it is GTA VI's largest source, so it starts first. LLVM's block
placement pass is quadratic in a function's blocks: each doubling of the table takes about four
times as long (25 to 30 s at 40,000 cases; GTA VI has about 365,000). `lift/toolchain.rs::flags` now
adds `-mllvm -disable-block-placement` for `functions.c` alone, and the flags are part of its cache
key, so no other unit's key changes. `runner.rs`, which writes the table, was left alone because
another wave may own it.

- Synthetic 40,000 cases: 25-30 s before, 5 s after. 365,000 cases: 460 s after. Burst's real table:
  39.4 s before, 14.9 s after. A dispatch is no slower (37-39 ns against 41 ns).
- The compile is still worse than linear, so the table stays a long unit. Splitting the `switch`
  (in `runner.rs`) would fix that.

**Not proved:** that the lone compiler of build 12 was the table. The log does not name it. Burst's
own one-compiler tail (80 s) was `chunk_00049.c`, resumable code, not the table; GTA VI could have
such a unit too. Build 12's object times in `psxrs-bringup5\target\psxrs-lift-cache` would settle
it; this wave did not read that folder. The evidence file's section 6 has the memory comparison.

**Launch:** keep `Win32_Process.Create`; it keeps a build outside a tool call's process tree, and
nothing here calls for another command. To name the long unit next time, a watchdog should log the
source file of each running `clang.exe`, not only a count.

Tests: `lift/tests/toolchain.rs` (2: the flags per unit; opt-in, the table's compile time against
the ordinary flags). Neither can run on the old code, which has no `flags` function; the old flags'
times are the comparison the second one makes.

**The opt-in test no longer measures the wall clock (G18, 2026-12-01).** It failed once in a gate
with other builds running (3.94 s against 6.47 s). **That failure was not reproduced:** under an
even load (12 at a time, 24 runs each) the old and the new test always passed. That it was the
load is likely, but not proven.

- **Without timing:** clang's time report (`-ftime-report`) names the passes that ran. Block
  placement must be in the ordinary compile's, and not in the table flags'. This clang (23.1.5)
  gives no statistics to count instead. That alone does not show a faster compile, because
  another pass could take the time.
- **So the whole compile is still compared, with the same factor of two,** but by clang's own
  processor time in that report. The two compiles take turns, and the best of three counts for
  each. Measured: 2.2 s against 6.7 s. In one ordinary compile, the pass alone took 4.9 of 6.8 s.
- **Why that is fair:** the table's compile took 2.7 and 2.8 s of wall time alone. When it was
  started right after 40 others, it took 23.8 s (on 24 threads, at Below Normal), but its
  processor time was 2.1 s, against 2.0 and 2.2 s alone. Processor time can still grow when
  threads share a core or the clock drops, which is what the turns and the best of three are for.
- **It still fails when it should:** with other, harmless table flags (in a scratch copy), it
  fails, because the pass is in the second report. The processor time check itself was not made
  to fail.

Side findings: units are ordered by source size, but resumable code compiles far slower per byte,
so a slow unit can start late and leave a one-compiler tail (Burst: 80 s of 367 s).
