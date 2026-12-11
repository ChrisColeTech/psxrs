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
