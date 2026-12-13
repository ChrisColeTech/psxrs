# FLMAC-LIFECYCLE — Mac single-process lift

## Plan

`flmac-integration` at `4b362f959e32a6440fdc90a5736bca3d52484cc6`. Wire
the registry stop into the label waits, stop cancelled callbacks before
guest continuation, and distinguish explicit host termination of main from
a guest halt. Preserve prior failures through the backend and worker log.
Check image compatibility before changing the callback contract.

Scope: `crates/build/src` Mac `cli/lift_run/{single_process,backend_run}.rs`,
`services/platform/lift_image/serve.rs`, `lift/runner_macos_c/{transport,entry}.rs`
and focused Mac helpers/tests. Exercise blocked joins, cancellation, halt
and fault precedence, worker completion and final log with CPU fakes.

Docs/14:207–221, sequential 600 s per command, Mac validator throughout:
CLI binary tests, front + CLI, fmt check, workspace Clippy, workspace tests,
release host. Record PIDs and results. No device, window or game work.

## Implementation

* `cli/lift_run/single_process.rs` and `single_process/hooks.rs` use the
  run's own registry for the particle label polls. The existing graphics
  close path stops that registry before dropping queued jobs. Check before
  entering a hook, before nested guest calls and again after the hook,
  including when the inner hook returned false. A stopped wait does not
  write its label. The no-patch case retains normal fallthrough while live.
* `services/platform/lift_image/serve.rs` maps the Mac-only hook answers
  to 0 (original code), 1 (resume) and −1 (stop). Generated
  `lift/runner_macos_c/transport.rs` checks lifecycle on both sides of the
  callback. Cancellation enters `lx_ending` in C: non-main threads stop
  there and main returns halted. The existing translator checks `c->halted`
  before either continuation (`translator/src/emit_hook.rs:41–44`). A
  nested guest halt already present is not overwritten as a host end.
* Generated `entry.rs` distinguishes an explicit host end of main (runner
  return −1) from a genuine halt (1), ordinary return (0) and startup
  boundary success. A reported guest thread halt takes precedence over
  host end. An initializer halt prevents entering another initializer or
  main. `DONE` retains the guest CPU state; it is not the backend verdict.
* `single_process.rs` snapshots the registry stop **before** unconditional
  teardown and preserves the signed result and first fault, including an
  invalid import index. `cli/lift_run/backend_run.rs` gives a recorded
  failure precedence even over 0 or −1. Only lifecycle v2 plus an observed
  stop can accept −1. Exit 1 remains an error even while closing. The
  ordinary boundary/report checks still apply. No change to shared Windows
  hooks, CLI worker, Mac front, or process exit policy.

## Compatibility and rebuild

The C table layout and function signatures stay unchanged, but a legacy
`lx_hook` treats **every** nonzero result as resume. The new generated
runner exports `lx_runner_lifecycle_v2`. Before prepare, the Mac loader
helper `services/platform/lift_image/lifecycle.rs` takes a temporary
`RTLD_NOLOAD` reference, checks entry identity and symbol presence, then
balances the extra reference. No entry invocation for detection. A runner
exporting `lx_hook` without the marker is refused by path with a rebuild
instruction. Import-only images without either symbol retain legacy behavior;
they get neither the new hook nor a clean −1 interpretation.

**Rebuild and relink First Light's Mac lift image with this runner and
refresh the manifest hash before use.** A host-only replacement or disabling
frames ahead cannot upgrade an old hook runner. Existing translated hook
sites already test the halt flag. The release gate built the host only.
No game image was produced or run.

## CPU evidence

All calls sequential in the granted worktree, 600 s each, with
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`, other PSXRS/VK opt-ins and
external target directory unset. Cargo PIDs below all verified gone.

| Final gate | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p cli --bin psxrs-build` | 76755 | 2.47/3.56/5.88 | 0, 157 passed |
| `cargo test --locked -p front -p cli` | 76999 | 2.70/3.58/5.86 | 0, 241 passed, 26 summaries |
| `cargo fmt --all --check` | 77576 | 4.40/3.72/5.57 | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 77579 | 4.31/3.75/5.54 | 0 |
| `cargo test --workspace --locked` | 77596 | 3.95/3.69/5.50 | 0, 9079 passed, 0 failed, 41 ignored, 630 summaries |
| `cargo build --release --locked -p cli --bin psxrs-build` | 80077 | 7.73/6.32/6.38 | 0, 3.99 s |

Release host SHA-256
`477151affe23739e9fdb3ada780e028fb557c7b24d1c9df725892214b67a0980`.
Cargo still reports the existing unused `runtime` dependency in
`crates/translator/Cargo.toml:9` during workspace Clippy and tests.

Earlier iterations under the same bounds:

* 75850 CLI binary exit 101 (154 passed, one fixture compile failure:
  missing `lx_load` and entry placeholder substitution). Corrected harness;
  76058 same command with `runner_macos_c::entry::lifecycle_tests` filter
  exit 0, one passed. 76121 CLI binary exit 0, 157 passed.
* 76339 front + CLI exit 101, 182 passed before `lift_fault` failed.
  An initial null-host capability probe was unsafe for import-only guests:
  `waiting_main` called through the null host and had no normal exit code.
  Removed that probe entirely, added symbol-only detection and trap fixtures.
  The original `lift_fault` now passes unmodified.
* 77356 fmt exit 1 (wrapping and import order), 77373 fmt exit 0 after
  corrections. 77377 Clippy exit 101 (two unwraps in a test helper);
  moved fallible slice handling to `Option`, then final fmt/Clippy above.

Seven added CPU regressions, not present on the original tree:

1. Real `Frames` and graphics close without a device, synthetic guest memory:
   observe repeated polls of a permanent zero below target 5, close, require
   cancellation and join the worker within the test's bounded receive path.
2. Stop during either Boolean answer yields cancellation; subsequent work
   is skipped and the disabled patch still distinguishes a stop.
3. Actual Rust C callback maps false/true/cancel to 0/1/−1.
4. Three tiny Apple clang dylibs with trapping run entries verify legacy
   rejection, v2 acceptance and import-only compatibility without invocation.
5. Apple clang compiles the actual hook, main entry, reporting and ending
   code around fake dispatch. Eight cases cover cancellation, host import
   end, resume, fallback, boundary, independent main halt during shutdown,
   nested halt and prior worker halt. No guest continuation on cancellation.
6. Backend checks ordinary return, explicit stop with/without lifecycle,
   independent halt and startup failure.
7. Prior fault text wins for −1, 0 and 1.

The existing CLI tests also passed: `run_close` requires a live runtime to
keep close pending after detach, then joins it; `finish_log` preserves the
opening and appends the terminal success/error, retaining the guest error
on write failure. `lift_fault` runs the actual CLI with a synthetic Mac
guest and requires process exit 1 and the exact earlier thread-2 import
error, not main's released wait. All five FLMAC-CLOSE tests passed.
These are complementary CPU checks, not a windowed end-to-end quit.

## Limits

The fix covers hook cancellation and runner termination, not an arbitrary
guest loop without hooks/imports, a blocked driver call, or A2's capture
stall. A real rebuilt image's close order, final lift log and process exit
remain unverified. No GPU, dump or game grant used.
