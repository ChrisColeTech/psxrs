# W-FL60-RECORDER-AUDIT — Windows X9, First Light, lift

Plan (base `1e0454f4`, `wave-fl60-recorder-audit`): this report is the only expected file.
Trace the pinned timing boundaries and completion contract, independently difference archived
09/10/13 counters, check the rack imagery against input landmarks, then rank competing causes,
their smallest discriminators and conditional remedies. Findings only; no live work or speed claim.

## Built

**Measure one recorder job timeline for both consumers before changing either wait.** The two
image-path keys expose nearly all the first interval. The label consumer has its own subsequent
LiveRead barrier: advancing just the label proof could put the same delay there. For the route,
use the Circle prompt as the last stable upstream anchor. The extra watch in 13 is already
too late for court timing, even though its picture looks clear.

Findings only, Dec 13 2026. Below, G = `560c9116:crates/gpu/src/services`, R = G/renderer,
E = G/executor, P = G/platform, M = G/measured/dispatch_cost; Rust suffixes omitted.
13 = city-nvme-13, 09 = city-court-09, 10 = city-cost-10. Separate instrumented bus 02
archives, mixed phases, independent counter cuts. Hashes identify rows, not unique variants,
packet adjacency or guest frames. Rankings are investigation priorities, not measured shares.

### 1. Before → device: who is waiting for whom?

13, groups 1–21. 918,737 direct returns, 62.474890 s own. Before 21.029590 s =
44.0412 ms unsent + 21.7011 ms send + **20,865.7768 ms device** + 98.0709 ms residual.
All 918,813 calls passed None; 902,626 skipped, 16,187 sent and completed. No errors.
M/before and R/live_reads::before_with time enqueue and drop of the returned proof separately
from `device().map(drop)`. The latter includes quiet, recorder drain, mutex acquisition and
guard drop. The direct cost row's separate `device_ns` is **not** this timer.

| Lane key | OK / Again | before calls / skips / sends | before-device ms | other device ms | images ms |
|---|---:|---:|---:|---:|---:|
| A a2fcc356 | 5754 / 66 | 5820 / 114 / 5706 | 13964.9254 | 26.263 | 2269.736 |
| B a8b68717 | 5754 / 1 | 5755 / 2254 / 3501 | 6877.3507 | 151.320 | 371.898 |
| C cfe61c5c | 3798 / 1 | 3798 / 0 / 3798 | 11.9182 | 0 | 0 |

A+B = **20,842.2761 ms**, leaving 23.5007 ms over 6,980 sends. Each has 11,508 lane
records, not that many barriers. R/compute_lane:151–165 takes `before(None)` **then**
`recorder.device()` for images/built images before `run_lane` can retry. R/compute_lane_run:
137–183 lands labels before the plain path's `before(None)` and only then records; the image
branch uses the guard already taken. Skipping the first drain can simply move it to the second.
The 10 parent-only check also finds 4,302 returns each, A/B before 13.8703/3.6032 s;
09 has no such split. Don't transfer 13's subdivision.

| 13 group | A sends / device ms | B sends / device ms | C proofs / ms | LiveRead batches / draws |
|---|---:|---:|---:|---:|
| 2 | 50 / 1269.45 | 50 / 264.16 | 0 | 100 / 600 |
| 7 | 590 / 440.72 | 590 / 1083.88 | 0 | 1180 / 7080 |
| 12 | 259 / 824.19 | 0 | 508 / 702.63 | 259 / 259 |
| 17 | 166 / 646.67 | 0 | 166 / 567.74 | 158 / 805 |
| 21 | 100 / 695.20 | 100 / 137.92 | 0 | 195 / 759 |

1. **Exposed earlier recording, strongest.** A/B send equally in 2–7 (2,920 each), yet
   dominance reverses. In 9–17 both return 2,105 times, B sends only 26, all in group 13, while A
   sends 2,105 times. `LiveReads` consumes unsent spans on first hit, retains host-write
   protection and is replenished by guest-bound draws. Thus order and intervening draws matter
   more than key frequency. R/recorder:100–158 queues the send behind prior work; its 640
   limit is draw jobs after enqueue, not total jobs. At device entry record ended, queued,
   running job type, target send ordinal and time until that job starts. Little outstanding
   work rejects this. If large, profile only intervening draws (record, upload, pipeline and
   batch close); reuse validated immutable preparation or overlap independent CPU setup
   with recording. Don't move guest/image reads across a write or release views early.
2. **Downstream pressure inside the worker.** P/render/flight:79–174 can send full batches
   while recording earlier draws, reserve a slot, hand off, then retire ready slots or wait
   for the oldest. 13 reports 466,998 full closes (7,444,550 draws), 466,997 timed, 14,168 ms
   waited versus 9,145 timed LiveRead batches, 1,124 ms GPU and only 33 ms waited. Group 12
   alone: full waited 970 ms, LiveRead 0 displayed. These are different clocks and retirement
   reasons, not a subtraction or proof of overlap. Intersect worker intervals with slot-full,
   handoff receipt, fence wait, reset and release; distinguish prior jobs from target service.
   If dominant, reclaim already-complete resources earlier or reduce proven allocation/reset
   work, preserving retention, error and fence-generation checks. No blind queue deepening.
3. **Redundant send or small-tail overhead.** 16,187 sends versus 9,145 LiveRead closes
   (45,253 draws). No open batch returns `latest` after checks; other paths can also finish
   LiveRead (R/execution_here). Ordinary sends don't consume the `unsent` set (R/execution:
   95–110). Count open/empty, last draw covered by a successful prior send, actual batch
   close reason and target service time. The difference isn't an exact empty count. If many
   are already covered, reuse a proven ordered watermark with identical failure checks;
   for images consider a single ordered send-and-acquire boundary instead of reacquisition.
   Keep the required device state and host `read_at` until finish. Cheap empty jobs won't
   explain waiting for their predecessors.
4. **Repeated bind quiet or device mutex, lower.** R/execution::dispatch drains binds;
   R/compute:75–84 takes `binds.now` and holds state; R/recorder_asks::quiet drains the
   stages again in both send and device. First quiet plus enqueue costs just 21.7011 ms
   collectively. Group 21 reports 200 dispatch bind drains / 9.8 ms despite 833 ms in A+B
   device. Time second quiet by stage, recorder drain, lock and drop separately. If hot with
   unchanged producer epochs, share a checked quiescence proof; if post-drain lock is long,
   identify its holder before narrowing scope. Never omit the first guest-read drain.
5. **Wake delay or rare startup work.** Group 2 A alone averages 25.39 ms/send vs 0.75
   in 7; don't extrapolate startup to walking. Compare target-ended→caller-resumed and
   thread CPU vs elapsed, histogram by group, join exceptional events including builds.
   If wake churn dominates, notify on relevant threshold crossings while retaining all
   stop/failure wakes. A short wake tail rejects it.

Prior negatives: FPS2-FL §§1,3, lines 275–280 left store narrowing off; waits migrated to
labels. WAIT-FL §1 reverted overlapping bind drains when image device acquisition absorbed
them. Both are prior workloads, not Windows attribution. An image-aware change must reduce
exposed work through actual image use and the next ordering boundary.

### 2. Resolve → sent: exact target versus drain snapshot

All 3,798 proof calls in C, **6,987.5957 ms** of its 7,123.0844 ms resolve; zero sent
errors. Groups 8 / 9–17 / 18: 51 / 3,646 / 101 calls, 244.92 / 6,448.19 / 294.49 ms.
No proof time in 19–21 or spill. 10 had 3,947 C returns, 7.519386 s resolve, 22.702 ms
before, without proof detail. This confirms the location proposed in FL60-COST-AUDIT §3,
not how many calls blocked. In 13 C's 3,798 before sends and proofs match **by group**;
counts alone cannot join a label to a particular dispatch.

R/compute_lane_labels checks known stores and non-store reach with padding and ±256 bytes.
E/deferred_value:43–86 snapshots overlapping unqueued entries under lock, drops it, then
M/resolve::sent times only `done.sent()` per eligible entry (one or two words), before
`label_ahead`, serial relookup and marking. E/deferred:51–78 may combine the earlier wave
proof with the batch; G/completion::Both calls both in order. A proof made at submission
defaults to immediate `sent`. R/recorder_sent:36–41 checks **outer** Option presence
(even `Some(None)` is published); otherwise, including lock error, it drains. No device
`wait()` or re-read there. `Sent::wait` and `is_done` are different contracts.

**Three distinct milestones:** ordered reservation/handoff (P/resources/command_handoff:
99–152; P/queue::reserve, submit_reserved, settled), successful worker publication after
`RenderDevice::send` returns, and eventual device completion. A reservation orders later
work but does not certify driver success. The recorder can publish after retirement work,
or return an existing proof. Never treat an armed fence, raw reservation or dropped job as
successful publication.

1. **Necessary prefix backlog.** C's proof averages 1.840 ms, its subsequent before-device
   only 3.14 µs/send. Group 12: 508 proofs / 702.63 ms then 508 sends / 1.8753 ms device.
   This is consistent with the proof clearing a common backlog. Count ready vs miss and
   time miss→target start→publication. If prefix dominates, improve the same recorder work
   as §1. An exact ticket cannot remove work ahead of its own send.
2. **Drain overshoot, best narrow experiment.** G/command_thread::drain snapshots `queued`
   at drain entry and waits for `ended >= snapshot`, not for emptiness. Jobs after the
   label send but **already enqueued** then can extend it; later arrivals cannot lengthen
   its predicate. Capture target ordinal T assigned under enqueue lock, drain snapshot Q,
   ended at check and return, publication, T-ended and Q-ended times. Q=T or Q already
   ended eliminates suffix service; Q>T alone proves no elapsed loss. Measure only the
   waiter-overlapping T-ended→Q-ended interval, separately from wake delay. At LiveRead
   the send is fresh and binds already quiet, so expect little suffix there; a deferred
   label can be older. If material,
   wait through T with existing queue progress, explicit published-result check and normal
   failure/stop handling. First check whether the following LiveRead drain needs Q anyway.
3. **Target service after ordering.** P/render/flight::send calls `retire_ready` and
   exchanges slots after `send_ahead`, before publishing. Split target start→open check→
   handoff→retirement→publication; empty sends have no new reservation. If the last span
   dominates, streamline ready retirement or preparation, not the proof. Moving publication
   before a possible error would change semantics.
4. **Ready-path contention, composed proof or rescheduling.** C has zero image and nested
   settle time; scan, word update and marking are outside this clock (other land ~60.57 ms).
   Count owner variants, each child, ready-lock time, fallback, on-thread and wake tail.
   If ready checks dominate, cache only monotonic successful publication for that exact
   generation with failure visibility. Retain both proofs and deferred guest completion.
5. **Conservative reach exposes proof early.** A padded-only overlap could force an earlier
   proof than a true word read; three copied-or-kept placements per C record on average
   don't locate bytes. Classify exact, padding, ±256-only, aliased store and repeated
   serial; log actual binding/copy extent. Only narrow with a validated full read footprint.
   Keep unknown/store/clock/refusal fallback, low/high words, transfer barriers, host landing
   once in packet order and interrupts. No evidence yet for dropping any reach.

Smallest common probe: bounded opt-in aggregates keyed by group, program, attempt and send
reason; join label serial → recorder ticket → ordered submission separately. Record coverage,
unmatched samples, queue drops and residuals; split caller wall exclusively, intersect worker
spans rather than adding them. `Queue::drop_jobs` advances ended; require `answer()` and
actual success, preserve inline jobs, poison, panic, stop and later failure reporting.
Compare through subsequent before, image access, wave send, retirement and present. FPS2-FL
lines 246–268 found 55/60 residual samples in recorder send, no pier gain at the lower level;
WAIT-FL §§2–3 reverted displaced waits. Reject a local reduction paid back downstream.

### 3. Rack divergence and a controllable alternative

09 / 10 / 13 in that order. Identical eight-command prefix. Guest active→neutral or
neutral→next active (`read_us` seconds / Δcalls); CSV interval-end counts independently
equal these call deltas from six through eight. No pipeline creations there.

| Interval | 09 | 10 | 13 |
|---|---:|---:|---:|
| after final aim → six | 21.974 / 432 | 23.527 / 494 | 27.426 / 526 |
| six LUp~12 | 12.207 / 207 | 12.094 / 206 | 12.067 / 200 |
| neutral → seven | 11.331 / 187 | 16.427 / 272 | 14.697 / 249 |
| seven Circle+L0.04/1~14 | 14.008 / 114 | 13.951 / 111 | 14.004 / 114 |
| neutral → eight | 12.167 / 126 | 12.367 / 128 | **15.711 / 167** |
| eight Circle+L0.45/1~5 | 5.048 / 48 | 4.998 / 48 | 5.034 / 48 |

1. **Extra exposure before eight in 13.** QPC relative to seven reply: court automatic
   before 055 +25.195…26.122, request +26.161; cost 052 +25.298…26.240, +26.277;
   13 058 +28.811…29.701, +29.709. **13 watch 056** (+21.209…22.147) is the last
   matching decision slot. Status frames 6175→6178→6181 at +24.630/24.909/25.187.
   Extra 057 (+26.245…27.153) still looks clear but begins after court's request phase.
   058 already shows red border and bright torso, bracketed by 6220→6228. Only ~8 ms
   reply to request. The capture exchange bounds observation, not impact time.
2. **Attack phase differs even without extra watch.** 09/10/13 first settled watches
   053/050/055: 13 already has shoulder sparks, then clear 056/057. At 054/051/056
   (~+22) court has hand sparks, cost and 13 look clear. A spark alone isn't a veto.
   Automatic 055/052/058 left-edge R−G 4.8/7.7/65.8; second after 057/054/060
   3.1/46.1/13.9. 13 is washed out with warning, not simply redder: warning-region
   bright counts 0/10/2648. Cost diverges despite near-court timing. Require pose,
   perimeter, turn and warning sequence; don't use a colour threshold as a control.
3. **Earlier phase drift.** First actionable timing difference precedes six; seven replies
   are 23.556/28.523/26.762 s after six. Anchor on neutral left-stick prompt then neutral
   Circle prompt, not launch seconds. Compare prompt-relative pad edges and displacement
   at the same boat, cooler and rack. Equal 114 calls in 09/13 don't align the encounter.
4. **Geometry or loss of control before release.** 13 051 passes the boat, 053
   (+6.039…6.961) shows coolers, clear boards and distant rack; 054 (+11.127…12.050)
   is already at the end facing canoes, before the 14 s release. 045→046 on six shows
   persistent flashlight framing. Neither full hold proves continuous travel. Reject
   stalled foreground, forced turns, prompt lock, hit recovery, fade/reset and aerial
   sequences. Missing eight is weak: exact acknowledgements and guest 185,0 + Circle
   in all three. Nine and its later builds cannot explain a pre-eight split.

**Next supervised scout, choose one objective in advance.** Prefer the earlier automatic
timing experiment over stretching the existing holds. From a human-confirmed Circle prompt
(09 046, 10 043, 13 048 watches; next automatic shot retrospective), preserve seven.
Use its QPC reply,
not an operator stopwatch started after reviewing captures. Confirm settled rack, upright
pose, right-hand boards/net bin and no warning on the ~+22 watch. Target automatic before
start ~+25.2 and request ~+26.16, allowing poll and capture latency. If implementing a
timed gate later, authorize just one pending action after human review, recheck live gates
and expire on a missed window; no queued pair or catch-up. Current `2c5cbf0a` play_watch
captures then sends automatically; decide **before append**. A late or hit automatic image
vetoes further input. Retain sustained after-shot and fresh pre-nine reset/straight-dock
checks of FL60-COST-AUDIT §2; never infer success from a lit reset.

For a pre-rack-only scout instead, stop after one ordinary shorter angled neon press
from that prompt (~7 s candidate, verify guest release, no eight). Check successive
boat→cooler→open boards displacement and neutral coast; reject if already blocked.
To seek a longer walk, first scout reduced forward deflection from the earlier left-stick
prompt, verify actual analog response and increasing parallax past the officer **before**
the flashlight takeover. If fixed gait or forced camera, discard. Neither is a clean
28 s leg. `play_clean_hold` allows only LUp or Circle+LUp ~28, once, alone, capture-free
inside; don't repurpose it for an angled/partial input. Require separately demonstrated
uninterrupted travel and strict QPC-contained groups before considering a long hold.

Future grant only: keep isolated restore and pins, bus 02, owner exclusion, awake,
ownership/window and health checks, early PrintWindow, strict first-miss/4 s stop,
fresh exact queue/acks, live clock, neutral connected guest and three advancing neutral
statuses before append. Preserve 900/990 s bounds, hold before +810 only if separately
qualified, separate healthy `end` by +870; no append after stop, retry, save or picture
automation. No combining legs or credit for obstruction, menus or cinematics.

## Tests

None added or run. Report-only scope. All proposed probes and route changes are unexecuted.

## Verified

Read AGENTS, docs/04, docs/00, docs/01 X9, docs/02 §2.5, FL60-COST-AUDIT, FPS2-FL,
WAIT-FL negatives, `git show 0e4e45d5:docs/05-LEDGER.md`, `2c5cbf0a:docs/waves/FL60-ROUTE.md`
and pinned source above. `git status -sb` clean initially; `git show -s --oneline HEAD`
confirmed `1e0454f4`. PowerShell `$env:PYTHONDONTWRITEBYTECODE='1'`, `py -B -` in memory,
exit 0. `D:\Projects\psxrs-fl60-save\build\play\20261213-` suffixes and SHA-256 prefixes:

| suffix | player.out.txt | steps.jsonl | frames.csv | result.json | closed groups / CSV rows |
|---|---|---|---|---|---:|
| 214655-city-court-09 | 4586f78435aa | 7037176e7a19 | 650247705a49 | fe2a50fefafa | 37 / 7474 |
| 223536-city-cost-10 | f7962e02d62b | d93a61101e67 | 0edfbca5188f | 1b6474bb7dc6 | 24 / 5172 |
| 233549-city-nvme-13 | d704c3565af3 | 2b09184410b8 | 725aceeb55b5 | 0751aaec11a6 | 21 / 6418 |

All archived quit exit 0. Split group begin/end IDs, sum integer path fields including
overflow once against 13 totals (863 detail rows per level), exclusive own, before and
resolve identities including residual, invalid zero. Exclude unclosed tails. Count CSV ends
in (pad start, next edge] using Unix ms; use `perf_ns` differences for control exchanges.
Inspected raw captures and `target/city-nvme-13/rack.jpg` `b033096095383479` (09/13/10
columns). Offline RGB 160×90 left five columns; native L≥225 in [730,1190)×[234,259).

## Unproven

No measured wait split, ticket overshoot, avoidable fraction, first simulated hit, validated
timing tolerance or continuous long route. Next: paired job/proof probe and separately
authorized prompt-relative scout. No storage, throughput or speed inference.

## Slips

None.

## Questions

None.
