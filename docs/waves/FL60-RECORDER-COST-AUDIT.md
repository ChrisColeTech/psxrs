# W-FL60-RECORDER-COST-AUDIT — Windows X9 First Light, lift

Plan (`wave-fl60-recorder-cost-audit`, base `f14056ee`): this report only. Compare
`560c9116..322f2c18` to `d5787273` and nvme-13; trace queue and failure semantics, timing
coverage, and the output path through the harness. Rank risks and name falsifiers, minimum
gates and any blockers to a future diagnostic. CPU inspection only, no live work.

## Built

**Conditional go for one separately granted, supervised diagnostic. No new queue-policy
defect or mandatory Rust change found for that run.** Before allocation pin the combined
revision, effective switches and full-output capture; require the row and coverage checks
below. A run without those checks cannot distinguish backlog from missing observations.
Do not infer that a shorter wait is safe. There is an inherited poisoned-proof lock risk
outside the tested ordering (§1.1); resolve it before claiming poison robustness or
attempting concurrent fault injection.

Dec 14 2026. B = `560c9116`, C = `322f2c18` (code `ce0b4c21`, then report only),
L = `f14056ee`. Paths relative to C `crates/gpu/src/services`, R = `renderer`,
M = `measured/dispatch_cost`, D = `M/recorder_cost`, Rust suffixes omitted.
Ranks are investigation priorities, not measured probabilities. Gates are proposed.

### 1. Synchronization, failure and queue ordering

1. **Pre-publication poison can pin the very mutex the worker needs.** B and C
   `R/recorder_sent::sent` store `done.lock().map(...)` in a local. On success the
   closure drops the guard before the match. On poison, `Err(PoisonError<MutexGuard>)`
   still owns it; the wildcard arm does not move it out. If T still needs `publish`
   and the caller drains through T while holding that error, each can await the other.
   C's poison fixture releases the prefix and drains **before** calling `sent`, so
   the worker has already tried publication. No ordinary production source of poison
   before first publication identified; this is a conditional inherited hazard.
   **Falsifier/gate:** in an isolated bounded process force poison, query behind a
   blocked prefix, verify the mutex is available before releasing T, require return
   and preserved `wait` refusal. If confirmed, reduce the error to a flag and drop
   its guard before drain in a separate fix. Don't silently change failure policy.
2. **A ticket is neither a publication nor a success.** `command_thread::queue`
   still executes inline or calls `answer`, pushes FIFO, increments queued and frame
   counts and notifies under lock. T is that queued value; the worker can start and
   publish before the producer sets `Trace.ticket`, but no proof escapes enqueue
   until set. `serve` performs idle work before incrementing `ended`, then observes,
   records failure/drops, wakes, unlocks and calls the hook. Stop also advances ended
   for discarded jobs. `wait_until` still checks retained error before stop, even
   if Q was reached. **Gate:** compare B/off/on outcomes, first error/hook count,
   drops and frame wakes for prefix, T, idle and suffix failure/panic, including a
   failure after Q but before return-lock acquisition. A later ready hit still wins;
   a failed drain must never join. Existing failure cases don't force that last race.
3. **Watcher lifetime depends on the return lock.** `command_thread/observation`
   installs one watcher under the Q snapshot lock for ticketed pending work only.
   Successful reacquisition takes it before final `answer`, including failed/stopped
   returns. Busy callers cannot take it; inline never installs. Poison on the second
   lock or condvar reacquire bypasses `returned`: a watch can remain in a poisoned
   queue. No normal recovery via `Shared::lock`; this isn't a demonstrated stale
   join on a usable queue. A poisoned mutex itself doesn't wake sleepers.
   **Gate:** force two actual waiters plus stop/error and notifications under a
   deadline. Require owner cleanup on every usable return, busy isolation, next
   observer accepted, poison unmatched and no hung shutdown. Existing busy test
   simulates Queue mutations; poison test poisons an already stopped queue.
4. **Snapshot versus emptiness.** C keeps the two locks: capture `(Q=queued,C0=ended)`,
   release, then wait while healthy and `ended<Q`; read R0 under the return lock.
   Jobs >Q can delay reacquisition or fail but don't extend Q. `wait_ahead` still
   uses frames, not ordinals; the recorder's 640 draw limit doesn't bound all jobs.
   Inline gets no ticket and skips the wait after snapshot. **Gate:** retain the
   fixture T=2/Q=3 with job 4 blocked until return on both paths; also complete 4
   before return, require R0>Q without extra `later_jobs`, and check inline nested
   sends, frame waits and the ordinary unobserved `drain` against B.
5. **Early exits and proof order.** `R/live_reads::before_with` skips unneeded work,
   drops the send result before acquisition and keeps only its trace. Send quiet or
   enqueue failure prevents acquisition; `R/recorder::acquire` still stops at quiet,
   timed drain, then device lock. `Sent::publish` stores even `Some(None)` before
   timestamping under lock. Ready skips drain; miss/poison returns drain result,
   no device wait or recheck. `completion::Both` short-circuits in order.
   `executor/deferred_value::queue_words` still collects before proving, writes low
   then high and relooks up serial; missing proof refuses before the proof loop.
   **Gate:** compare ordered calls, returned errors, words and queued flags for
   skip, failed enqueue, failed second quiet, failed drain/lock, child one/two
   failure, missing proof after a valid entry and refused high word. No duplicate
   landing or changed `wait`/`is_done`. CPU mutex fixtures bypass real device send.

### 2. Attribution and coverage

1. **Joined can mean zero explained time.** `D/drain::split` needs a successful
   covering return, ticket, start and ordered publication, not watched T/Q ends.
   Already complete Q can give `joined=1` and `unknown_ns=drain_ns` (tested).
   Busy can also join partially. A later job already running at snapshot lacks
   a start; only subsequent complete jobs count. **Gate:** per source/key/group
   report `joined/drains`, `target_ends` and `snapshot_ends` over joins, busy,
   already-ended, snapshot-done, unmatched and unknown separately. Show
   `(drain_ns−unmatched_ns−unknown_ns)/drain_ns` and the same explained numerator
   over parent ns; zero denominator = unavailable. Reject a dominance claim if
   allocating unresolved time to the runner-up could reverse it.
2. **What T/Q clocks can falsify.** `D/drain`, `R/recorder_sent` and `observe_end`
   clip start→publication to the caller window; prefix includes scheduling before
   worker start, service includes device lock and any retirement. Publication→T end
   includes cleanup/idle when observed. Later spans start under dequeue lock and
   end after idle, through Q only; return starts at observed Q end **before** final
   bookkeeping and wake. It isn't pure wake latency. C0 is sampled after entering
   the probe, not at the ready check. `ahead=max(T−1−C0,0)`, pending suffix =
   `max(Q−max(C0,T),0)`. **Gate:** force T ended with a running suffix, Q=T,
   publication inside the check→snapshot gap and post-Q contention. Require no
   fabricated ends or suffix time, ordered clocks and exact clipping. Q>T alone
   can't establish overshoot; small later time with large unknown can't refute it.
3. **One outer proof is not one job.** `M/resolve::sent` brackets reached Land
   proofs; `D::proof` counts direct `Both`, `Probe::new` counts reached recorder
   children. Repeated means subsequent measured queries on the trace, including
   across takes. Non-recorder work remains residual. `no_recorder` includes failed
   first children; `missing_done` is outside `sent_calls`. Neither detects all
   refusal kinds. **Gate:** nested Both with mixed owners, repeated clones across
   groups, first/second failures and a ready empty result. Compare expected ordered
   children and outer errors. Without exclusions require `ready+miss=calls` and
   `miss=drains` for sent; never force `calls=parents` there. Poison flags and
   cumulative `dropped_seen` are overlapping observations, not unique events.
4. **TLS and exclusion holes.** `measured/mod::OPEN` belongs to the caller;
   `M/scopes::active` requires depth = direct depth + 1. Worker publishes cells,
   not packet charges. `Group::begin` saves a nested direct parent. `Probe::close`
   skips the entire slice, including outcome counters, if `inside+classified`
   changes; remaining parent own time goes to residual. Loss of active scope can
   drop a mark. `in_proof` is a bool, not a same-frame recursive proof stack;
   ordinary Both children don't re-enter `resolve::sent`. **Gate:** combine nested
   direct and settle with outer proof, sibling after return and unrelated worker
   query. Require correct parent restoration, exclusions, no cross-thread charge
   and zero invalid. Check same-frame re-entry before adding another proof wrapper.
   The accounting fixture nests a settle, not a direct packet inside a proof.
5. **Prior workload identifies windows, not causes.** `d5787273` §§1–2 and
   `2c5cbf0a:docs/waves/FL60-ROUTE.md`: nvme-13 had 918,737 returns in 21 mixed
   groups. Before-device 20,865.7768 ms / 16,187 sends; lane `a2fcc356` +
   `a8b68717` account for 20,842.2761 ms. `cfe61c5c` had all 3,798 sent proofs
   (6,987.5957 ms), but only 11.9182 ms subsequent before-device in aggregate.
   **Gate:** test prefix vs target vs observed later spans separately for these
   keys, by phase, including quiet, lock, ready cost, residual and the next image
   acquisition/LiveRead. Equal counts don't pair events. Last attempted path folds
   retries; no serial→ticket→handoff log, job type, empty-batch flag or CPU/GPU
   split. A shift to the next barrier falsifies a saving. No matched gameplay hold.

### 3. Live readiness

1. **Require an intact capture.** `crates/build/src/cli/lift_run/graphics_rate`
   starts measurement under progress (use `PSXRS_LIFT_PROGRESS=1`, no plain
   override); require `PSXRS_DIAG_DISPATCH_COST=1`, `PSXRS_DIAG_RECORDER_COST=1`
   and group clock `PSXRS_DIAG_GROUP_CLOCK=1` in recorded effective environment.
   `group::finish` prefixes each row `lift progress measured `, then appends the
   footer; `stderr().write_all` is synchronous and its error ignored. C and L
   `scripts/play_lift` merge stderr/stdout into binary `player.out.txt`, not a
   control reply. `play_supervise.Guard` reads new bytes with **256-byte overlap**,
   not a line cap; `failed=0` alone doesn't match FATAL. `play_progress` iterates
   lines but doesn't decode these rows; `play_result` truncates fault examples
   only. **Gate:** use full raw lines, retain fragments until newline, reject
   corrupt/interleaved groups and missing footers. Verify a long row and split
   footer survive the intended offline reader. No guard relaxation.
2. **Bound the increment, not the whole log.** `M/rows`, `D/fields`, constants:
   64 named (program,path) pairs plus at most five missing and five overflow
   rows, one total, two sources = **150 extra lines/take**. 53 u128 fields.
   With longest path `NoStores`, 16 hex digits, device and CRLF allowance,
   one-digit values use 771 bytes, 12 digits each 1,354, all 39 digits at most
   2,785. Thus ≤417,750 additional bytes/take, ≤37,597,500 for 90 ten-second
   takes. At 13's 863 detail rows + 21 totals per source: 1,768 lines, ≤4,923,880
   bytes. These are format bounds, not observed writes or a bound on other output.
   **Gate:** reserve headroom for baseline plus increment, measure actual max row,
   group bytes, cadence, measures bracket and presentation gaps around writes.
   The bracket includes take/format work but not final stderr write.
3. **Observer can change the workload even off.** Every queue gains a watch slot,
   two serve checks and ticket-return plumbing; `Sent` gains an optional pointer,
   device calls use `acquire`, dispatch rows gain storage. Off avoids trace
   allocation and observer clocks, not all branches. On allocates a trace for
   **every** recorder send, clocks under locks, and finishes, merges and clears
   two 53-counter sets per direct packet even with no probe. At least 1,696 B
   of counters per Costs; spare reuse saves allocation, not writes. Packet merge
   follows `packets::timed`; submit merge and log I/O also escape direct own.
   **Gate:** under future authorization compare B vs C both off, dispatch-only
   vs both on in C, same load, cache and phase. Check submit wall, frame tails,
   host CPU, allocation/retention, ready/miss mix and group overhead as well as
   direct own. Reject quantitative transfer if perturbation rivals the effect.
4. **Reconcile before ranking.** `Submit::drop` merges whole submits; takes reset
   DONE, outside swaps are independent. Verify matching begin/end IDs from 1,
   `measured=true`, `play_group_join.Bridge` ordering/QPC and containment for
   phase claims. Reject missing submit data, unexplained outside calls, any invalid,
   duplicate/missing field, key or source. For each source sum every integer field
   across detail including missing/spill exactly once to total. Require direct
   ok+error and own vs legacy, own = parts + residual, Before and Resolve partitions
   including residual (sent already removed from Land). Then per key and total:

   ```
   device (parents,parent_ns) = dispatch-before (sent,device_ns)
   sent   (parents,parent_ns) = dispatch-resolve (sent_calls,sent_ns)
   parent_ns = quiet_ns + lock_ns + ready_ns + miss_check_ns + drain_ns + residual_ns
   drain_ns = prefix_ns + service_ns + publication_to_end_ns + later_ns
            + return_ns + unknown_ns + unmatched_ns
   ```

   Device calls should equal parents; absent exclusions, drains + quiet_errors =
   calls and quiet_errors + drain_errors + lock_errors = device_errors. Check
   transient failure flags separately. Don't add subdivisions back to parent or
   equate the separate dispatch-cost device part with Before.device.
5. **Run eligibility is narrower than performance evidence.** Pin exact integrated
   code and harness, confirm CPU checks on that revision, both source totals,
   nonzero reached calls and intact first groups before accepting data. Keep the
   lead's separate bus 02 grant, strict first missed status/4 s presentation stop,
   ownership and health gates. **Falsifier:** broken chronology, changed route,
   spill hiding the target or poor coverage makes the affected comparison
   inconclusive even on exit 0. Report exposure only; require matched controllable
   windows and independent validation before any wait change or throughput claim.

## Tests

No execution here. C `FL60-RECORDER-COST` reports 15 focused passes, full GPU
7,913 passed / 45 ignored, fmt, Clippy and style clean. `14cff685:docs/05-LEDGER.md`
records lead hash checks and 15/15 repeat. No pre-change failing baseline.
Reviewed `R/tests/recorder_cost` (prefix/suffix, ready composition, inline),
`_errors` (drops, poison, short circuits, absent trace), `_accounting` (running T,
two submits/spill/reset, switch witness and five child processes), observation
busy fixture, executor label refusal and two synthetic interval tests. They check
arithmetic and controlled schedules, not live coverage or overhead.

## Verified

`git show -s --format="%h %D" HEAD` confirmed L and branch. Read AGENTS, docs/04
§5, docs/00, docs/01 X9, allocation above, `git show --stat --oneline
560c9116..322f2c18`, code diff and pinned sources/reports cited above. In-memory
`py -B -`, `PYTHONDONTWRITEBYTECODE=1`, successful field count and size arithmetic;
C/L group writer SHA-256 prefix `06a51f89`, play_progress `b8c72472` match.
Supervision and launch files differ; checked the relevant L reads and redirection.
Historical archive values from the prior audit, no artifact access.

## Unproven

Combined-host parity, concurrent poison behavior, actual perturbation, useful
coverage and avoidable wait. First discriminator: per-key explained drain share
and unresolved budget across both consumers on a separately granted capture.

## Slips

None.

## Questions

None.
