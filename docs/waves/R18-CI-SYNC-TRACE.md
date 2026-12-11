# R18-CI-SYNC-TRACE — allocation-free disabled tracing

## Brief

Base supplied by lead: `6cfbc103`, branch `macos`, sole-agent main-tree allocation
at `/Users/chris/Projects/psxrs`. Deliver a production fix for the Windows bound
import allocation regression, then report immediately. No commit, push, ledger
edit, GPU/game run or resumed gameplay work.

Read docs/04, registry construction/answering, sync tracing and `bound_imports.rs`.
Lead reports Windows CI run 48688797046 (`3ab2941e`) failed the existing allocation
test: one allocation instead of zero. The first `LazyLock` access reads the
environment; Windows allocates even for a missing variable. Mac passing does not
disprove that failure.

Snapshot diagnostic configuration in `Registry::default`, clone it with the
registry, and pass it to tracing. Disabled calls must neither initialize global
state nor query the environment. Preserve enabled trace formatting and selection.
Keep the cold allocation measurement; no artificial warm-up or name-first workaround.

Allowed files: `registry.rs`, `registry/sync_trace.rs`, meaningful relevant tests,
and this report. Initial status includes an existing modification to
`docs/14-MACOS-LEDGER.md`; leave it untouched.

Required sequential CPU gates: targeted `bound_imports`, full `cargo test -p os
--locked`, fmt, OS all-target clippy on host and Windows cross-target, source style.
The lead will rerun, commit/push and verify actual Windows CI.

## Built

Added a cloneable diagnostic `Config` field to `Registry`. Its default reads and
parses `PSXRS_DIAG_SYNC_THREAD` during registry construction. `answer` passes the
snapshot to `enter`, which performs only the stored thread comparison when tracing
is disabled. Removed the process-global `LazyLock`; clones copy the snapshot
without reading the environment again.

Enabled tracing retains its thread/name filters, argument inspection and entry/
return formatting. The existing allocation fixture now names its measured import
`scePthreadMutexLock`, covering the diagnostic's synchronization-name filter.
Its cold measurement, zero-allocation assertion and lookup allocation assertion
are unchanged; no warm-up or environment mutation was introduced.

Only the two production files, `bound_imports.rs` and this report were edited.
Agent changes were handed to the lead on base `6cfbc103`.

## Tests

All required gates passed on this Mac, CPU-only:

- `cargo test -p os --locked --test bound_imports`: 2 passed, 0 failed.
  The performance benchmark remains opt-in; its test returns without timing when
  `PSXRS_LIFT_BENCH` is unset. The cold allocation regression assertion executed.
- `cargo test -p os --locked`: 527 passed, 0 failed, 0 ignored.
- `cargo fmt --all --check`: passed.
- `cargo clippy -p os --all-targets --locked -- -D warnings`: passed.
- `cargo clippy -p os --all-targets --locked --target x86_64-pc-windows-msvc
  -- -D warnings`: passed.
- `cargo test -p cli --locked --test style`: 2 passed, including wrapped line limits.

Test commands unset `PSXRS_VULKAN`, `PSXRS_DIAG_SYNC_THREAD` and
`PSXRS_LIFT_BENCH`; clippy/style unset the GPU opt-in. No artificial first-call
warm-up. Full OS output is retained in the session temp directory as
`r18-ci-sync-trace-os-tests.log`.

The before-fix Windows failure is lead-supplied CI evidence, not a locally
reproduced Mac failure. No Windows runtime test was claimed from cross-target clippy.

## Verified

Disabled first-call path has no environment lookup or lazy initialization;
the strengthened allocation assertion passes locally. Derived registry cloning
copies the diagnostic configuration along with the existing fields.
No GPU/game run was performed. Lead reviewed the diff and independently reran
the full OS tests, format check and both OS clippy targets successfully before
committing the fix. Actual Windows CI remains the runtime acceptance check.

## Unproven

Actual Windows runtime/CI result after the change, especially the cold allocation
assertion; it must be checked on the pushed fix rather than inferred from Mac gates.

## Slips

None.

## Questions

None.
