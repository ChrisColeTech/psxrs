# R18-CI-CONFIG-FIXTURES — separate absent-file and malformed-field fixtures

## Brief

Base `5638991a`, branch `macos`, sole-agent main checkout
`/Users/chris/Projects/psxrs`. Scope: this report and
`crates/config/tests/ini_tests.rs` only. No commit, push, ledger edit or gameplay.
Docs/04's sole-agent main-tree exception applies.

Lead reports Windows passed CI run 48691516024; Mac exposed a separate fixture race.
`path(name)` combines PID and name, so the absent-file test and malformed missing-field
case both used `path("missing")` within the same parallel test process. The latter
can write its incomplete INI before the former loads what should be absent.

Use distinct semantic fixture names. Preserve parallel execution, cleanup and all
assertions; do not change product fallback behavior or add redundant tests.
Verify config suite, fmt, config host/Windows clippy, and bounded repeated
`ini_tests` runs with parallel test threads. Report immediately for lead acceptance.

## Built

Renamed the absent-file fixture to `absent-file` and the malformed missing-field
fixture to `missing-fullscreen`. Their paths are now distinct within the same
process. Product behavior, assertions and parallel test execution are unchanged.
Only the scoped test file and this report changed in the agent allocation.

## Tests

Passed:
- `cargo test -p config --locked`: 9 tests, 0 failures.
- Twenty bounded runs of `cargo test -p config --locked --test ini_tests --
  --test-threads=6`: 20/20 passed, 120 test executions. Each run bounded to 15 s.
- `cargo fmt --all --check`.
- `cargo clippy -p config --all-targets --locked -- -D warnings`.
- Same clippy command with `--target x86_64-pc-windows-msvc`.

The observed Mac CI failure is lead-supplied evidence, not a claimed local
before-fix reproduction. Cross-target clippy is not a Windows runtime test.

## Verified

The two colliding uses now resolve to different filenames; the repeated parallel
suite passes without serialization or weakened assertions.
The lead reviewed the diff and independently reran all 9 config tests, formatting,
host/Windows-target clippy and diff checks successfully before committing.

## Unproven

Actual CI result after fixture isolation.

## Slips

None.

## Questions

None.
