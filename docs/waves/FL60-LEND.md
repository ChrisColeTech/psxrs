# W-FL60-LEND — X9 GPU lender verification

Windows, `wave-fl60-lend` from `27752a38`, 2026-12-13. Shared CPU tests
(neither lift nor native gameplay). Scope: this document and
`crates/gpu/src/services/platform/tests/lent_memory.rs` and
`lent_memory_staged.rs`. Studio owns CommandThread and audit U.

## Plan and negative controls

* Audit I: a worker can publish between enqueue and `wait_ahead`. Check
  the exact mapped refusal if returned at handoff, always on repeated
  drains. Control publication with channels and observe the actual worker
  failure before probing the early answer. Keep ungated handoffs too.
* Hold a successful second while a later first fails. Check both threads
  are drained, dropped successors never read, the failed first has no
  second, and a failed second prevents later seconds (not necessarily
  firsts). Keep memory alive through teardown even on assertion failure.
* Require first one to run while second zero is held, then check FIFO,
  worker names, read counts and no access after drain. Bound waits;
  a missing signal, wrong error, successful failed drain or unexpected
  stage must fail. Stop on actual late access or error loss.
* Run the allocated locked GPU library filters parallel and serial (600 s
  each), focused repeats and GPU formatting. No device or title work.

## Diagnosis and correction

The Mac failure in [audit I](FL60-AUDIT.md) (49103314984) was an
unconditional success assertion on the refusing handoff. In
`platform/lent_memory.rs:110–132` both enqueue/wait pairs let the worker
run before the caller checks the queue. `command_thread.rs:79–88,153–163`
records before the hook and checks the answer even below capacity. Early
delivery of the same error is valid. A green run does not rule it out.

The three refusal tests now run both ungated and with the refusal held.
With the gate closed the refusing handoff and a successor must succeed.
For a held second, draining the head and checking the successor's first
log before release also forces the inner wait to have succeeded. After
publication the hook and a fresh `wait_ahead(AHEAD)` on the real failing
thread must report the exact mapped `Guest` message. A subsequent handoff
to the failed head must refuse immediately. Two drains before and two
after subsequent attempts must preserve the same error.

* Single: only the preceding read runs. First-stage refusal: no second
  entry and zero reads. Second-stage refusal: both earlier reads complete;
  only second zero appears. A healthy first thread may accept another
  nonreading first, but forwarding to the failed second must fail and
  publish the same cause on the first. Successors cannot replace it.
* Overlap: enqueue job one only after second zero reports entry. First
  one logs and releases second zero. Verify FIFO on both named workers,
  twelve reads and none late. Single-worker drain and Drop now read
  submission indices rather than assigning them in execution order.
* New mixed failure: hold second zero before its read, observe the next
  first's recorded refusal, then start a scoped drain. Require no answer
  over a 100 ms negative probe, release, and require the exact error.
  The draining thread marks memory gone immediately on return; check two
  reads, none late, and a clean tail drain. The start signal precedes the
  call, so the negative probe alone cannot prove entry into the wait.
  Channel waits have 5 s bounds; Drop joins before final read counters.

**Schedule limit:** the published check forces the error side of the
actual queue operation and the next handoff, not a suspension inside
the original `lend_staged` between push and wait. Neither pair exposes
that hook. Ungated calls check either legal outcome; no claim that a
particular run won either race. No production seam added or required
for these contract checks.

## Windows CPU evidence

No GPU opt-in. CPU load samples 85% during initial build and 10% during
an intermediate serial check. Test times below are libtest times.

* Initial `cargo test --locked -p gpu --lib -- lent_memory`: 6 passed,
  exit 0; no local reproduction of the historical failure.
* Temporary test-only negative controls: submit indices 1 and 0 swapped
  and inject `no looks (wrong cause)` instead of `no looks`.
  `cargo test --locked -p gpu --lib -- lent_memory::tests::jobs_read lent_memory::tests::staged::a_failed_first_stage`
  failed both as intended (shell exit 1): `[1, 0, 2, 3, 4]` versus
  `[0, 1, 2, 3, 4]` and exact guest error mismatch despite matching
  substring. Removed both mutations before final gates.
* `cargo test --locked -p gpu --lib -- lent_memory command_thread`:
  17 passed in 0.11 s; same command with `--test-threads=1`: 17 passed
  in 0.43 s. Both exit 0, 600 s bounds, 0 failed/ignored, 822 filtered.
  Each selected 7 lender, 8 command-thread and 2 deferred idle tests.
* `cargo test --locked -p gpu --lib -- lent_memory` alternating default
  and `--test-threads=1`, ten each (120 s aggregate bound): 20 exits
  0, 7 passed each, 140 total, 0 failed/ignored. No late access or
  error loss observed. `cargo fmt -p gpu --check` and `git diff --check`
  exit 0 after formatting corrections.

Next: independent lead rerun and Windows/macOS CI. These shared tests
do not establish title behavior, device safety or Studio's stop policy.
