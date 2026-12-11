# W-CI-MAC: the macos job of ci.yml passes again

Branch `ci`, from `macos` 917b201c. Worktree `/Users/chris/Projects/psxrs-ci`. No game, no dump,
no GPU run.

## The failure

Run 48795618366, job `macos`, commit 0327d3fa: `cargo fmt --all --check` exits 1 after 50 s.
Because it is the first of three gates, clippy and the tests have not run on the hosted runner
since the last green run ("test(build): verify clock nap policy independently of scheduler
latency").

Toolchain: the runner prints `rustc 1.100.1 (20ddd0171 2026-11-25)`; this machine has the same
`rustc 1.100.1 (20ddd0171 2026-11-25)` and `rustfmt 1.11.0-stable (20ddd01716 2026-11-25)`, so a
local run answers for the runner's formatter and lints.

## Plan

1. Reproduce `cargo fmt --all --check` locally and list the files.
2. `cargo fmt --all` (the one bulk rewrite docs/04 §4 allows), then the style test
   (`cargo test --release --locked -p cli --test style`) to see that no file passed 200 / 250
   lines or 100 columns. A file over a limit is split by hand, never exempted.
3. `cargo clippy --workspace --all-targets -- -D warnings` under the heavy-work lock; fix each
   warning in source, no `#[allow]`.
4. `PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo test --workspace --no-fail-fast` under
   the lock, with `PSXRS_VULKAN` unset as on the runner; fix the product for each failure.

Expected files: the four that the format check names (below); others only if clippy or a test
names them.

## Found: format (step 1)

`cargo fmt --all --check` at 917b201c: exit 1, 46 diff hunks, four files (one of them is also
reached through two `#[path]` includes from `crates/gpu/tests`, which is why it is printed three
times):

| File | Last commit | What differs |
|---|---|---|
| `crates/gpu/src/services/platform/resources/free_ranges.rs` | 706c40d3 | a `Self { free, size }` literal and others spread over lines that fit in 100 columns |
| `crates/gpu/src/services/renderer/tests/kept_streams_age.rs` | cc9c8724 | one `assert!` over 100 columns on one line |
| `crates/translator/src/lib.rs` | 18eae7e2 | two hunks |
| `crates/translator/tests/gfx_tag_access.rs` | 18eae7e2 | one hunk |

All three commits are from 2026-12-11 between 06:15 and 06:57 -0500, which matches the first
failing push.

## Done

**Format.** `cargo fmt --all` rewrote exactly those four files (10 insertions, 7 deletions; no
other change). Sizes after: 87, 100, 107 and 64 lines, all under the limits. Commit 5b78dfaf.

**Clippy and tests.** Neither had a failure hidden behind the format gate: both exit 0 at
5b78dfaf with no source change. So the wave's only code change is the formatting.

## Verified (2026-12-11, this Mac, rustc 1.100.1, at 5b78dfaf)

Clippy, the tests and the style test ran under the shared heavy-work lock, with another wave's
GPU and build work on the machine. `PSXRS_VULKAN` was unset, as on the runner.

| Command | Exit | Tail |
|---|---|---|
| `cargo fmt --all --check` | 0 | no output |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | ``Finished `dev` profile [unoptimized + debuginfo] target(s) in 18.46s`` |
| `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --workspace --no-fail-fast` | 0 | 609 `test result: ok` lines; 6606 passed, 0 failed, 41 ignored |
| `cargo test --release --locked -p cli --test style` | 0 | `test result: ok. 2 passed; 0 failed; 0 ignored` |

## Side findings (not changed)

- Cargo prints `warning: unused dependency \`runtime\`` for `crates/translator/Cargo.toml` line 9
  during clippy. It is a manifest warning from cargo, not a rustc or clippy lint, so
  `-D warnings` does not turn it into an error and the gate passes. The line dates from 7a7933f8
  (W-X6); no `.rs` file in `crates/translator` names `runtime::`. Left alone: out of scope, and
  the lead should decide whether the dependency is kept for build order.

## Unproven

- The hosted run itself. The toolchain is identical, so the format and clippy results carry
  over. The test result can still differ on the runner: it has no GPU, a different macOS
  (26.7.3, image macos-26-arm64 20261207) and Xcode, fewer cores, and a cold `target/`. Tests
  that call `xcrun`, `codesign` and `sips` (`crates/translator/tests/arm64_*`,
  `crates/relinker/tests/arm64_probe`, `crates/build` bundle and lift tests) depend on the
  runner's Xcode; they were already there at the last green run (a59e9a20). 68 commits and 293
  files under `crates/` have landed since that run without a hosted clippy or test run.
- Next step: the lead merges `ci` into `macos`, pushes, and reads the hosted `macos` job. A
  failure there that does not reproduce here is a runner difference and needs that job's log.
