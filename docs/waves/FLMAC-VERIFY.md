# FLMAC-VERIFY — combined macOS lift host, CPU only

## Plan

Detached `28c98ed4664592fa35af3cc546bea60688ecc369` in
`/Users/chris/Projects/psxrs-flmac-verify`. Evidence only in this file.
Docs/14:207–216, sequential, 600 s each. Use the Mac validator, no GPU or
dump opt-ins. Record gate PIDs, exits and any first blocker; stop on failure.

1. `cargo fmt --all --check`
2. `cargo check --workspace --all-targets --locked`
3. `cargo clippy --workspace --all-targets --locked -- -D warnings`
4. `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --workspace --locked`
5. `cargo build --release --locked -p cli --bin psxrs-build`

Trace frames-ahead cancellation, CLI close and worker completion through
the Mac window lifetime. Check the exact tree against FLMAC-CLOSE's
pending/ready/error contract. Separate CPU evidence from runtime unknowns.

## Gate results

All gates exited 0 in order; all listed Cargo PIDs verified gone. Each
invocation set `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val` and checked
that no other `PSXRS_*`, `VK_*` or `CARGO_TARGET_DIR` overrides were set.

| Gate above | PID | Load 1/5/15 | Result |
|---|---:|---|---|
| 1 fmt | 69499 | 6.39/4.43/4.33 | clean |
| 2 check | 69505 | 5.12/4.28/4.28 | 17.40 s |
| 3 clippy | 70438 | 16.17/7.07/5.29 | 18.35 s, no denied lint |
| 4 tests | 71204 | 15.25/8.04/5.72 | 630 summaries: 9067 passed, 0 failed, 41 ignored |
| 5 release | 75289 | 17.00/17.80/11.09 | 23.03 s |

Cargo separately warned during check, clippy and test about unused `runtime`
in `crates/translator/Cargo.toml:9` (`cargo::unused_dependencies`). No build
blocker. Release `target/release/psxrs-build` SHA-256
`0a42849d8229a22c09f75c1f7a3e0ea0e7e43d2472738ca9884bb3999f4734c9`.
No device, window, game or dump verification.

## Integration findings

**1. Premature Mac window destruction remains in this SHA.** The Mac front
directory is unchanged from `59a73c12`. In `crates/front/src/services/platform/`
`macos/message_loop.rs:37–45,75–99`, `true` exits the pump. On a pending
host it returns `elapsed < 20 s`: exits while early and fails to time out
once overdue. `next_event(...)?` also bypasses detach on error.
`macos/window.rs:49–51` closes the window on either return. Errors reported
by `close_ready` itself abort. Windows `closing.rs:36–49` correctly keeps
pumping while pending and names `close_waiting_on()` on timeout.

The new CLI contract makes this concrete even **after** a successful detach:
`crates/build/src/cli/play/run/host.rs:20–47` cancels pacing and closes the
panel, waits for panel stop, starts `play/closing.rs` once, checks its result,
then waits for `lift-run` to finish and joins it. `play/run.rs:88–121` appends
the final result before normal worker completion. Detach errors propagate;
a runtime panic is reported separately. The Mac loop can abandon any pending
stage, risking a live surface or missing the final log. A shell exit alone
does not prove completion.

**FLMAC-CLOSE compatibility:** `git diff 59a73c12 57ed938a -- crates/front/src/services/platform/macos`
piped to `git apply --check --verbose` passed for all three paths; nothing
applied. The fix's pending pump and ready-only return fit the expanded
`close_ready()` contract without a textual conflict. Its generic detach
timeout can misidentify a still-running runtime worker. Use the new
`close_waiting_on()` on pending timeout, retaining fail-stop. The combined
SHA does not contain or exercise the fix.

**2. Mac hook cancellation is not connected.** `lift/title_hooks/table.rs:54–55`
defaults frames ahead on for Mac, off for Windows. In `cli/lift_run/`
`frames_ahead/particles.rs:36–44,60–74,85–106`, the default manager join
polls the previous target and optional particle wait mode 1 polls a label.
Both now check `Guest::stopped`, but `single_process.rs:115–130` supplies
`|| false`. A readable label below target can therefore keep either loop
alive after its producer stops. Default particle wait mode 2 instead calls
`graphics.settled()`; `gpu/src/services/command_thread.rs:148–180` wakes
drain waiters on stop, drops queued work and joins the running job. This
does not complete an unwritten label or interrupt an already blocked read.

`single_process.rs:81` registers the lifecycle stop. `graphics.rs:73–80`
invokes it before closing device access, stopping the queue and detaching.
`graphics/close_stop.rs:62–88` only cancels slots on Windows. The Windows
`lift_protocol/slot_hooks.rs:36,66–72` also returns an explicit stop answer
instead of resuming guest code. Mac `services/platform/lift_image/serve.rs:70–82`
returns a Boolean; `lift/runner_macos_c/transport.rs:35–36` forwards it.
Simply wiring `Registry::lifecycle_stopped()` to the poll could still
fall through to guest instructions on false (`translator/src/emit_hook.rs:41–44`).
Provide an explicit Mac stop path that neither resumes nor falls through;
check image compatibility before changing the callback contract. With the
corrected pump a stuck runtime would hit the bounded shutdown deadline.
This is a reachable risk, not evidence that a particular run stalled here.

**3. Host-requested end can be logged as a guest failure.** On the Mac
continuing path, an import returning `LIFECYCLE_STOP` is excluded by
`lift_protocol/faults.rs:76–78`, but `single_process.rs:194–198` still
returns no value. `runner_macos_c/transport.rs:16–17,55–56` sets halted
and marks a host-ended main. `entry.rs:21,68,91` suppresses its self-halt
report but still returns 1 for a halted continuing main. With no prior
recorded fault `backend_run.rs:49–55` maps that to `lift guest halted
(exit 1)`. The joined worker can now reliably append that error to
`lift-run.log`; `scripts/play_result.py:13–25` and `play_progress.py:20–32`
count it as a fault. Preserve a positive host-end reason across the boundary;
do not suppress all nonzero exits during close. `single_process.rs:103`
stops the registry unconditionally after return, so that final flag is
insufficient. This is source-path analysis, not a reproduced game failure.

## Coverage and next CPU checks

Workspace output confirmed the delayed runtime, final-log preservation,
close-stage attribution and ordinary previous-target join tests passed.
`play/tests/run_close.rs` drives the CLI host without a window, not the
Mac pump. `lift_protocol/tests/slot_hooks.rs:195–237` tests cancellation
behind `cfg(windows)`; it does not exercise `single_process`.

Recommend integrating FLMAC-CLOSE first and testing a fake panel → detach →
live runtime → joined sequence plus timeout stage attribution. Add a Mac
CPU fixture with a never-advancing label, request lifecycle stop after
entry, require bounded exit without changing the label or executing guest
fallback. Extend `lift/tests/runner_main_end.rs` through exit classification
and final log for clean host stop, independent guest halt and prior fault.
Keep verification of the exact detached SHA separate from those changes.
