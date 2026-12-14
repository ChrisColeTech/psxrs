# W-FL60-WATCH-CLOSE — Windows X9 harness

Plan from `8bdf337f` on `wave-fl60-watch-close`: reproduce the
bench-04 ambiguity with a deterministic CPU child double, distinguish
the deadline callback, live poll, kill attempt and observed exit,
and check duplicate cleanup against the owned handle. Keep failed
attempts visible even on exit 0. Scope: `scripts/play_deadline.py`,
`play_lift.py`, `play_shell.py`, focused `test_play_deadline*.py`
and this report. Keep timer, supervision, waits and scenario intact.
CPU fixtures and lead's Python discovery gate only (180 s).

## Built

`45c2c8f7`. **A live poll followed by a kill call does not establish
how the process exited.** The attempt still fails the run, including
when a waiter observes exit 0.

### Diagnosis

Read `17f6251a:docs/waves/FL60-ROUTE.md` against the retained
`build/play/20261213-192908-city-bench-04` Windows lift evidence.
Rechecked SHA-256 prefixes `0b909398` player output, `ef95337c`
steps and `1ff4273c` result. Spawn unix 1797208149.127296, last
status +899.95, eleven cleanup release replies +900.22–900.51.
Quit acknowledged. Close requested +900.548, detached +900.589,
DestroyWindow true +900.713. These are window events, not a process
exit time. Result at 902.8 s: 2/2 steps, player 0, sole error
`independent deadline ended the player`, harness 1. **Preserve failure.**

At the base, `Deadline.expire` set `forced` after polling live and
before `kill()`. `Deadline.close` could also invoke `expire` after
cancel/join. Thus even the source of the attempt was ambiguous.
In Windows CPython 3.12.5, `Popen.kill` aliases `terminate`: it
returns if `returncode` is known, otherwise calls TerminateProcess
with 1. On access denied it can also discover a completed exit via
GetExitCodeProcess. A concurrent wait can collect a natural 0 after
the timer's poll. The CPU fixture establishes this possible ordering,
not which ordering occurred in bench-04.

The old close fallback issued a second kill when exit notification
lagged a returned first call. The metadata shell also passed four
arguments to three-argument `cleanup_actions`, failing before event
close; a shell `Run` has `sock_dir`, not lift's `game` attribute.

### Correction and interpretation

* `play_deadline.py` records actual callback time, timer poll,
  attempts and errors. A short lock claims an attempt and protects
  the report snapshot; no poll, kill, wait or join under the lock.
  An outstanding or returned call is not reissued. A later cleanup
  path can retry an explicit kill error against the same owned handle.
  Its earlier failure remains. Windows quit-timeout termination uses
  this same claim. POSIX terminate remains distinct from hard kill.
* `play_lift.py` and `play_shell.py` share the cleanup loop, use the
  run's control endpoint and record the final poll before verdict.
  Every attempt and deadline error enters `cleanup_errors`, which
  `play_result.finish` carries into `failure_reasons`. Neither exit
  zero nor a successful report can erase it.
* In `result.json`, `deadline.timer_fired_s` is callback entry in
  monotonic seconds relative to start, null if not observed.
  `timer_poll` is `live`, `exit N`, `error` or null. Each `attempts`
  entry gives `source` (`timer`, `quit timeout`, `close`), `at_s`,
  `state` (`pending`, `returned`, `error`) and `finished_s` when
  available. `returned` means only that the Python call returned.
  `exit_checked_s` dates the final observation, **not** death;
  top-level `exit_code` is the observed code or null. Errors include
  operation/type and at most 300 characters per deadline error.
  A callback still running after the bounded join fails cleanup;
  pending records are copied, not mutated later in the saved result.
* Same spawn-relative timer and 2 s grace, 1 s join, 2 s fallback
  wait, 5 s quit pipe and 30 s player waits. First missed status /
  4 s presentation supervision, steps and scenario duration unchanged.

## Tests

`scripts/test_play_deadline_close.py` adds ten CPU cases. Before
implementation the first three regression probes gave two failures
and one error: wrong causal message, two kills, shell arity error.
The latter left a locked empty fixture event file, removed after
the test process exited.

1. Inject timer callback into lift's quit wait. After a live poll
   release a real stdin-blocked Python child, wait for natural 0,
   then call its real `kill`. One attempt, quit 0, failed result,
   harness verdict 1. No timing guess or sleep.
2. Timer finds an already exited child: no attempt, no failure.
3. Real child blocked on stdin while input cleanup waits: hard timer
   ends only that child and cleanup observes a nonzero exit.
4. Delayed notification: one kill and bounded wait, not two kills.
5. Blocked callback beyond join: pending snapshot, wait timeout and
   no duplicate call; release and join the test worker.
6. Explicit kill error: fallback permitted, both attempts and error
   retained even after zero.
7. Cancelled timer with live child: source `close`, no timer stamp.
8. Cancellation and final-poll errors: join still attempted, bounded
   diagnostics and unknown exit.
9. Windows quit timeout racing timer: only one handle operation.
10. Shell natural close: actual shared cleanup, no lift directory,
    no attempt and clean result fields.

## Verified

Dec 13 2026 UTC−05, `D:\Projects\psxrs-fl60-save`, Windows Python
3.12.5. `$env:PYTHONDONTWRITEBYTECODE='1'`, outer 180 s each.
PowerShell → py PIDs. No game, build, GPU or window run.

| `py -B -m unittest discover -s scripts -p` pattern | PIDs | Exit / result |
|---|---|---|
| `test_play_deadline_close.py` | 81288→67616 | 1, baseline 2 failures / 1 error |
| `test_play_deadline_close.py` | 84884→13604 | 0, initial three passed |
| `test_play_deadline*.py` with `-v` | 73628→13540 | 1, 19 passed; fixture event mock returned a truthy object instead of None, corrected |
| `test_play_deadline*.py` | 84056→83512 | 0, 20 passed |
| `test_play_*.py` | 76012→74960 | 0, 172 passed in 2.519 s, 19:55:28–31 |

Staged code whitespace check clean.

## Unproven

No historical process-exit timestamp, live retest or proof of the
bench-04 interleaving. For a future separately granted 900 s scout,
stop scheduling inputs well ahead of the end, verify neutral controls,
live PID, fresh advancing status and an empty queue, then explicitly
submit watch `end` by +870 s. This reserves 30 s for cleanup without
moving a deadline. Do not append after a stop or if checks fail.

## Slips

None.

## Questions

None.
