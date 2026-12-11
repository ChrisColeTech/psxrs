# R18-CI-CLOCK — verify clock policy independently of scheduler latency

## Brief

Base `9db78f88`, `macos`, sole-agent `/Users/chris/Projects/psxrs` checkout.
Own runner CPU tests and necessary CPU source/documentation only. No ledger edit,
commit, push, GPU/game run or dump build. Read AGENTS.md, docs/04, docs/00,
docs/01 CPU/lift verification rows, runner CPU source and M7 Host load report.

CI 48693379385: Windows and both launchers pass. Mac's real-clock test reports
215 µs median lateness against an absolute <200 µs assertion. Its spin is monotonic,
clock/wall 100721/100722 µs, CPU 3904 µs, 239 naps; alternating sites take no naps;
short waits take 357 naps, CPU/wall 3745/100235 µs.

The implementation requests a 20 µs nanosleep then rereads Mach time. Sleep requests
do not bound scheduler wakeup latency. M7's "at most a nap late" wording confused
requested sleep length with observed scheduling. No evidence warrants changing the
nap duration or clock product semantics.

Plan: compile the actual CPU text against deterministic clock/sleep/site inputs.
Verify exact spin threshold, gap reset, alternating/new sites, repeated short waits,
requested nap duration and fresh post-sleep return even after a delayed wake.
Replace the scheduler-dependent assertion with these stronger policy checks while
retaining real-clock direction/rate, CPU-saving, alternating-site and timed-wait
integration coverage. Validate the replacement with deliberate broken variants.
Correct the misleading source comment, not the runtime behavior.

Gates: relevant tests and bounded repeats, full build crate CPU suite, fmt, host
and Windows-target clippy, style. Report immediately; lead handles actual CI.

## Built

Fixed the test's scheduler-dependent oracle, not the requested nap duration or
product clock semantics. Added `runner_clock.rs`, which compiles the actual runner
CPU text with controlled clock, sleep and call-site inputs. It checks:

- Exactly 32 qualifying repeated reads before a 20,000 ns sleep request;
  run reset and another complete threshold after a nap.
- A gap of exactly 48 ticks resets the run; new sites reset it; alternating
  sites never nap; repeated short waits accumulate across their two sites.
- A deliberately delayed wake (6000 ticks, 250 µs at the modeled 24 MHz)
  is included in the returned counter. Interrupted sleep returns observed time,
  not a fabricated full nap. A guest deadline loop terminates on the fresh clock.

The real-clock integration still checks monotonicity, uptime rate, nap occurrence,
CPU savings and alternating/short-wait behavior. Its 200 timed waits additionally
check no early completion against an independent Mach-time sample. Median lateness
is still measured and printed, but is not asserted against an OS scheduling bound.

`run_cpu` exposes execution status for negative controls and uses distinct scratch
namespaces for each variant. The production CPU file changes only its misleading
"up to one nap late" documentation; generated runtime CPU text is unchanged.

## Tests

All required CPU-only gates passed:

- `cargo test -p cli --locked runner_cpu -- --nocapture`: 4 passed.
- Ten bounded runs of `cargo test -p cli --locked --bin psxrs-build runner_cpu
  -- --nocapture --test-threads=4`: 10/10 passed, 40 test executions, 30 s bound
  per run. Real median lateness was 6–8 µs, early completions zero.
- `cargo test -p cli --locked`: 159 passed, 0 failed, 0 ignored, including style.
  GPU opt-in unset; no GPU/window test execution is claimed.
- `cargo fmt --all --check`: passed.
- `cargo clippy -p cli --all-targets --locked -- -D warnings`: passed.
- Same clippy command with `--target x86_64-pc-windows-msvc`: passed.

Meaningful negative controls compile and run the same deterministic harness against
three deliberately broken CPU strings: threshold 32→64, requested nap 20→200 µs,
and removal of the post-nap clock reread. Each exits 1 with its specific expected
failure (`nap threshold`, `nap request`, `fresh post-nap clock`). Compilation failure
or an unrelated crash cannot satisfy these checks. No repository source is mutated
by the negative controls.

Full build crate output is retained in the session temp directory as
`r18-ci-clock-cli-tests.log`. The CI failure is lead-supplied evidence, not a claimed
local reproduction. Cross-target clippy is not Windows runtime testing; the C
runner harness executes locally with Apple clang and is skipped without it.

## Verified

Production `lx_tsc` rereads `mach_absolute_time` after `nanosleep`. Local macOS
`nanosleep(2)` DESCRIPTION explicitly permits longer actual sleep due to system
latencies/timer resolution and early interruption by signals. Thus a 20 µs request
cannot establish the old <200 µs median wakeup guarantee; M7's historical measured
8–11 µs is not a scheduling contract. CI's remaining clock and CPU-saving values
were consistent with correct operation.

The replacement validates actual policy even with wakeup latency beyond the old
bound, and demonstrably rejects broken policy/deadline behavior. Four scoped files
were handed to the lead on base `9db78f88`. The lead reviewed the diff and
independently passed the full build crate suite, formatting, host/Windows-target
clippy and diff checks before committing. No gameplay or GPU work was performed.

## Unproven

Post-fix actual CI and scheduling latency under arbitrary host load. Lead to rerun,
commit/push and verify all four CI jobs; no claim that local results establish that.

## Slips

None.

## Questions

None.
