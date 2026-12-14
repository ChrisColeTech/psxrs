# W-FL60-CLEAN-HOLD — Windows X9 lift, CPU only

Plan from `6ea9a709`: opt in through one operator command in
`scripts/play_watch.py` and narrow Python siblings. Restrict to
supervised restore watch with group timing. Check neutral progress
and queue before and after a pre-shot, dispatch one exact 28 s
request, observe active and neutral status with QPC bounds while
retaining the watchdog and suppressing captures. Require fresh
advancement before the post-shot. Reject ambiguity or interruption.
Mock success and failures in scripts tests. Ledger gate only:
`py -B -m unittest discover -s scripts`, bytecode disabled, 1200 s.
No live work, score or guest attribution.

## Built

`c5314bf2` on `wave-fl60-clean-hold`, `D:\Projects\psxrs-fl60-save`.
Diagnosis: normal watch `press` requests one before and three
after captures, then resumes periodic captures even while timed
input remains active. Roof-07 (`47c10dda`) sampled the crossing
with captures 196–203. That is not a capture-free hold.

### Operator contract

For a separately granted Windows lift `fl60-restore-probe` watch,
one new line in `commands.txt`, **one of**:

```text
clean-hold LUp~28
clean-hold Circle+LUp~28
```

No second clean hold, chained input, extra queued line or queued
`end`. Inspect the position and independent evidence before issuing
the command. Do not append anything until `clean_hold=complete`.
After completion the operator still checks progress, neutral,
ownership and queue and issues the ordinary separate `end` by +870
or earlier. Never append after stop. These are operator requirements,
not a new grant or an automatic end timer.

* `play_lift.py` passes the actual scenario and effective child
  environment to `play_steps.py`. Requires the snapshot-required
  restore probe, bus 02, `PSXRS_DIAG_PAD_READS=1`,
  `PSXRS_DIAG_GROUP_CLOCK=1`, measured `PSXRS_LIFT_PROGRESS=1`
  or `2`, no plain override. Strict `PSXRS_FL60_SUPERVISE=1`
  Guard required, not discovery. No route encoded.
* `play_watch.py` detects the reserved command before processing a
  batch. `play_clean_hold.py` requires the entire previously consumed
  prefix to match acknowledged timed presses, past nominal expiry
  measured conservatively from acknowledgement. `pending` retains
  expired names for cleanup; it must equal the accounted set. No
  prior untimed press, rewritten history or unaccounted input.
  Recheck queue, guard owner/thread/latch, player handle, watcher
  PID/liveness, deadline and watch state around exchanges and at
  the sampled request before pipe dispatch. A queue change aborts;
  it is never interpreted as the next action inside the hold.
* Before starting, reserve 8 s for preparation, 4 s before +830
  for the press call and 40 s from dispatch before the earlier
  of +870 and the run limit. Recheck before pre-shot (7 s remaining
  preparation budget) and at dispatch. Thus initial acceptance is
  strictly before +818 and dispatch before +826 even on a 900 s
  watch. Keep >6 s for post-shot/end throughout. This command may
  fail earlier than the ordinary deadline; it does not extend it.
* Require two running neutral statuses with advancing accepted
  presents, capture `clean_before`, repeat the neutral progress
  check, issue exactly one `press` and verify the exact reply
  (`pressed left stick y 0` or `pressed Circle+left stick y 0`).
  Windows front schedules its own delayed release from the request,
  not the receipt of the ack (`services/platform/pipe.rs:147–169`).
  No second dispatch, synthetic release or hold extension.
* The operator call stays synchronous. Only existing `QuietRun.check`
  status polling runs inside the timed observation, with 0.25 s
  sleeps, normal first-miss handling and the independent 4 s guard.
  No generic after shots or periodic watch shots. Require exact
  active button set, left (128,0), right (128,128), both triggers
  zero. Neutral means empty buttons, both sticks (128,128), both
  triggers zero. After active→neutral require another neutral status
  with higher presents before `clean_after`. Restart periodic shot
  spacing from completion. Ordinary `press`, `end`, deadline and
  cleanup paths retain their behavior. A deadline `End` inside
  this operation is a failed interruption, not completed watch.

### Evidence and refusal

`play_hold_evidence.py` validates the existing per-control request
and reply QPC samples, frequency, raw brackets and ordering. Reject
elapsed disagreement ≥100 ms against coarse monotonic (sanity
check only), stale processing ≥0.9 s, non-capture exchanges or
successive poll/request gaps ≥1 s. Capture calls can take longer;
they break the poll-gap chain and are outside the active interval.
The watchdog remains armed during them. No substitute clock.

`steps.jsonl` keeps the original `ctl` records and adds `clean_hold`
notes. `status` records effective input, accepted presents and
`qpc_ns` enclosing the exchange with one tick rounded up plus
1 ns outward per endpoint. `pressed` identifies the timed request.
`neutral` includes `press_qpc_ns`, `active_samples`, `qpc_hz`
and `release_qpc_ns` from the **last active status request lower
bound** to the **first neutral status reply upper bound**. Use
the lower bound for conservative release exclusions. Reject no
active sample, unexpected inputs, a neutral upper bound before
press lower +28 s, last active lower before press upper +27 s,
observation past press upper +29 s or a release bracket wider
than 1 s. A neutral note by itself is not completion. `complete`
requires the extra advancing neutral check and successful post-shot.

## Tests

31 new mocked cases, no pre-change run for the new command.
`test_play_clean_hold.py` exercises actual watch/step/control,
status parsing, guard and capture paths with simulated time,
pipe, owner and captures:

* Neon watch through separate `end`: one press, only statuses
  between it and post, over 100 polls, QPC interval contains the
  simulated release, fresh advancing neutral and retained cleanup.
* Walk after expired setup press, retained cleanup and refusal
  of a second hold. Disabled ordinary press still has three after
  shots and normal `end`, no new timing fields.
* Missing first active status trips once, one quit and no later
  pipe call. Frozen presents and interrupted deadline fail closed.

`test_play_hold_reject.py` covers wrong mode, environment, watch
step, missing clock and guard, inactive or latched supervision,
invalid/combined commands, history changes, overlap, queue and
pending mutations, ownership loss, timing margins, forced deadline,
bad acknowledgement, invalid request clock or changed frequency,
non-neutral recheck, stale or stationary status, unexpected button,
missing active sample, early/late neutral, no advance and reactivation.

## Verified

Dec 13 2026 UTC−05, serial Windows CPU-only ledger gate, 1200 s
each. Shell→launcher PIDs, machine CPU start/end samples:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py -B -m unittest discover -s scripts
```

* 49820→66656, 21:22:30–23:02, 2→4%, exit 1, 246 tests,
  one error. Mock held the 1 s setup press for 28 s, so the
  real neutral gate refused. Fixed the fake to use requested
  durations unless deliberately overriding, retained the gate.
* 71296→66760, 21:25:33–26:05, 7→4%, exit 0, **251 passed**
  in 31.786 s including five additional interruption checks.
  Both launcher PIDs gone. Code whitespace check clean.

## Unproven

No live run, hardware or package work. Host status brackets
cannot prove continuous input between polls, guest pad delivery,
route, displacement, group alignment or guest flip identity.
Independent guest pad evidence, group-clock and wall validation,
operator ownership and visual checks remain necessary. The
command neither predicts resets nor times dispatch to a target
phase. No score. Any future attempt needs a new grant.

## Slips

None.

## Questions

None.
