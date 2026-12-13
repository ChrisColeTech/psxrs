# FLMAC-FENCE — shared fence wait, Mac lift, 2026-12-13

Plan: separate `flmac-fence` from `macos` `aa71eb45`, FLMAC-AUDIT S.1 /
FL60-AUDIT Z. Exercise the outer wait and poll decisions with CPU-only
owner/proxy generations, deterministic observation and bounded rescue. Prove
the stale wait resolves a newer pending proxy before correcting the order.
Keep state locked through current waits, preserve failure priority, serial
validation, polling, reset exclusion and retries. Run docs/14 sequential
600 s gates. No title attribution.

Expected scope under `crates/gpu/src/services/platform/resources/`:
`completion.rs`, `fence_state.rs` if needed, and focused sibling tests.

## Built

Diagnosis: on the eager path `Done::wait` reached `Fence::proxy` with the
owner's state locked before `State::wait` checked the requested serial.
With completed=1, sent=2 and proxy 2 Pending, both a direct wait for 1 and
a joined member referencing owner:1 entered the wait for assignment of 2.
The inner state tests passed even on this path.

Correction in `completion.rs:118–121`: resolve `self.proxy()` inside the
existing `State::wait` closure. Only an outstanding valid generation calls
it. `fence_state.rs` already enforces failure → completion → serial check.
The shared lock helper retains the same guard and poison mapping. No unlock
or new lock order: state still excludes reset through assignment and actual
wait; `joined_to` only needs the proxy lock. Polling keeps its non-waiting
snapshot. For a current wait the `State::waited` interval now includes any
proxy assignment delay; a stale wait adds nothing. `Commands::wait_sent`
normally checks handoff first; direct `Done` waits need not.

## Tests

`tests/fence_wait.rs` runs actual `Done`, `Fence::arm`, `joining`, `joined_to`,
recursive `Proxy::Other`, `wait`, `is_done` and `outcome`. Test-only CPU owners
substitute device operations; accessing Vulkan from one panics. A sender inside
the pending resolver and the waiting thread's return use the same channel.
The first event determines the result, not elapsed time. Pending entry or
deadline triggers rescue via `joined_to(None)`; 5 s per receive, join after
return. An old return leaves the new proxy unnamed. Counts distinguish proxy
resolution from device wait and poll.

Five failures with eager resolution, all passing after:

* `old_ticket_returns_before_assignment_but_current_excludes_reset`: stale
  ticket entered pending 2. Now no resolution, device access or charged wait;
  current poll pending, rearm refused, current wait holds state until named.
* `joined_member_uses_old_owner_serial_after_rearm`: recursive wait also
  entered pending 2. Member now completes via owner:1; owner:2 still waits.
* `zero_future_and_failed_owner_do_not_resolve_pending`: eager zero entered
  pending 2. Healthy wait(0) succeeds, poll(0) fails; future 3 gives SERIAL
  and failed poll. Failed owner rejects even completed 1 with FAILED.
* `joined_poll_retries_then_proves_both_without_wait`: pending then signalled
  proves both. Eager member resolved once after proof; now zero.
* `joined_wait_propagates_first_error_and_refuses_retry`: injected error
  reaches caller, failures stick on both, no reset or device retry. Eager
  owner resolved twice, now once.

`tests/fence_controls.rs` passed before (release) and after (both profiles):
`current_member_waits_for_last_fence_assignment` verifies pending poll, actual
current wait, mutex exclusion and one owner wait; `apart_poll_pending_then_wait_owns_the_device_query`
checks own-fence polling and wait; `old_member_poll_cannot_upgrade_a_failed_owner_to_success`
checks readiness vs failed proof and failed-before-completed across owners.

## Verified

Mac lift CPU only, `export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`,
opt-ins unset. Sequential 600 s per Cargo command, subprocess supervision
with `PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3`. Cargo PIDs below;
`ps -p` confirmed all seven gone. Load = one-minute average at launch.
`cargo fmt -p gpu` during editing and `git diff --check` exited 0.

```sh
cargo test --locked -p gpu --lib fence -- --test-threads=1
cargo test --release --locked -p gpu --lib fence -- --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

| Line | PID | Load | Exit | Result |
|---|---:|---:|---:|---|
| 1 eager | 19521 | 2.30 | 101 | 16 passed, 5 failed before adding three controls |
| 2 eager | 19843 | 3.69 | 101 | 19 passed, same 5 failed |
| 1 fixed | 20141 | 6.01 | 0 | 24 passed, 5.12 s wall |
| 2 fixed | 20146 | 6.17 | 0 | 24 passed, 15.43 s |
| 3 fixed | 20152 | 6.82 | 0 | 8142 passed, 0 failed, 43 ignored, 99.86 s |
| 4 fixed | 20825 | 16.10 | 0 | clean, 13.80 s |
| 5 fixed | 20841 | 16.45 | 0 | clean, 17.10 s |

Windows CPU rerun: lines 1 and 2 verbatim, 600 s each with opt-ins unset.
For just the eight new cases replace `fence` with
`services::platform::resources::completion::fence_tests::` in both commands.

## Unproven

No Windows execution, device readback, GPU, game or dump run. The CPU fixture
forces joining even where the normal driver uses apart. The demonstrated
delay does not establish a title deadlock, historical stall cause, or speedup.
Next: independent lead and Windows CPU reruns.

## Slips

None.

## Questions

None.
