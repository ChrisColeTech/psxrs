# FLMAC-QUEUE — Mac lift, shared command queue, 2026-12-13

Plan at `aa71eb45` (`flmac-queue`), FLMAC-AUDIT Q.1–3 and FL60-AUDIT U:
check the landing and shutdown callers first. Reproduce active-frame miscount,
new idle selection after stop and locked queued-capture disposal with bounded CPU
controls before editing production. Keep active work counted through selected idle,
preserve failure and wake order, dispose detached jobs unlocked. Check actual worker
termination, intermediate and final counts, normal drain and repeated stop. Run
docs/14 sequential Mac gates (600 s each, validator enabled, opt-ins unset).
No historical stall attribution.

Expected files under `crates/gpu/src/services/`: `command_thread.rs`,
`command_thread/queue.rs`, `tests/command_thread.rs` and focused sibling tests.

## Built

Diagnosis: clearing the queue zeroed the active frame's count too; cancellation
looked like a normal dry queue; clearing closures ran their destructors in the
critical section. Debug and release controls below reproduce these independently
of any title.

Caller check: `build/src/cli/lift_run/graphics/host_calls.rs` installs the only
production `on_idle`. The active submit starts `land_as_done`, submits and delivers
its returned events inside the job. Idle calls `land_idle` then sends the returned
events. `gpu/src/services/executor/{deferred_carry,lander}.rs` distinguish full
landing from the by-event case with a serving lander. Neither an active job nor
an already selected idle is interrupted. `Graphics::settled` drains for normal
completion. `Graphics::close_window` instead publishes registry lifecycle stop
(`single_process/hooks.rs`, `graphics/close_stop.rs`), marks closing, cancels
the queue and joins before host close. This is not a request to flush canceled
work. No final idle contract found; even previously stop between jobs could
discard the rest without idle. Recorder and lender threads install no idle hook.

Correction: `Queue::discard` subtracts only queued frame flags, counts those
jobs ended and transfers the deque. Stop and first failure publish state and
wake waiters before dropping captures unlocked. The first failure's hook still
runs unlocked after disposal. Only a successful job on a live empty queue can
select idle under lock. The worker ends the active job after any selected idle;
unexpected join panic is now reported separately without replacing a job error.

## Tests

`tests/command_stop.rs` replaces the old 50 ms stop guess. Channels use 5 s
deadlines. A waiter announces inside the progress predicate under lock, so stop
must wake it before release. The test relays the actual worker's join result
through the handle stop joins. It samples counts before a second stop.

* `running_frame_survives_stop` and `stop_drops_queued_jobs_without_selecting_idle`:
  frame/plain × mixed successors/empty × success/error. Require active count
  1 or 0, no successors or new idle, no premature join, final zero, ended =
  queued, lifecycle rejection, or first error over stop and exactly one hook.
* `selected_idle_finishes_before_join_and_can_fail`: same matrix gated inside
  idle. Success records idle → simulated landing → event once; failure reports
  the callback error. Original negative control used empty successors here.
* `stop_disposes_unlocked` and `failure_disposes_unlocked`: isolated `try_lock`
  in a captured destructor with no competing locker. Both failed on base.
* Existing normal drain, FIFO, inline, frame pacing, first error, late hook and
  both executor landing modes passed before and after. Strengthened the normal
  idle test after the negative runs: the last frame stays running through a
  gated proof, and drain sees both jobs, simulated landing and event in order.

## Verified

Mac lift CPU only, `export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`, no
PSXRS opt-ins. Sequential Cargo PIDs, 600 s each, observed via
`PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3` subprocess waits. No timeout or
kill. `ps -p` found none of the eight PIDs afterward. Load is 1-minute host
load at launch. Formatting during development: `cargo fmt -p gpu` (exit 0).

```sh
cargo test --locked -p gpu --lib command_thread -- --test-threads=1
cargo test --release --locked -p gpu --lib command_thread -- --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

Before production edits: lines 1/2, PIDs 16929/17228, load 2.43/5.56,
exit 101 each, 9 pass/5 fail. Both saw forbidden idle and both locked drops.
Running and selected-idle frames showed 0 instead of 1; debug subtraction
panicked at `command_thread.rs:82`, worker join failed and queue poisoned.
Release joined successfully; repeated stop masked the final count. Moved the
snapshot before repeated stop and required join evidence already present on
return. Line 2 PID 17529, load 6.24, exit 101, 9 pass/5 fail: both frame
cases ended at 18446744073709551615.

| Corrected line | PID | Exit | Wall s | Load | Result |
|---|---:|---:|---:|---:|---|
| 1 | 17577 | 0 | 6.43 | 3.80 | 14 passed |
| 2 | 17597 | 0 | 15.88 | 4.06 | 14 passed |
| 3 | 17603 | 0 | 97.73 | 4.03 | lib 840 passed, 3 ignored; all suites green |
| 4 | 18284 | 0 | 13.50 | 11.28 | clean |
| 5 | 18287 | 0 | 16.46 | 9.44 | clean |

`git diff --check` passed. Windows CPU handoff: run lines 1 and 2 verbatim
with opt-ins unset; `services::command_thread::tests::stop::` narrows the
filter to the five new tests. Keep `command_thread` for the normal controls.

## Unproven

Windows execution, device behavior and historical stall exposure. No GPU,
game or dump use. These schedules establish queue defects, not the cause of K
or any other historical stall. Next: independent lead and Windows CPU checks.

## Slips

None.

## Questions

None.
