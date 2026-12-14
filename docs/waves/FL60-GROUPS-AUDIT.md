# W-FL60-GROUPS-AUDIT — X9 Windows lift

Plan (base `2ccf6c59`, branch `wave-fl60-groups-audit`): findings in this file only.
Trace host `7022ad87e` counters and flip boundaries, reconcile court-09 groups 35/36 against
raw rows and clock-08 controls, then rank explanations and bound exposed costs without stacking
nested clocks. Specify discriminators and prospective changes. CPU-only archived evidence.

## Built

Independent audit, 2026-12-13. **Keep the pair as two specific completed-submit counters.
Reject it as a census of draws or as proof of equal work per guest flip.** The executor
can issue draws from two opcodes missing from the draw timer. The discrepancy persists across
drained boundaries. The first performance probe should split dispatch service from the
producer runs that leave the command thread waiting; measure stage lookup and bind backlog
on that same timeline. No correction implemented.

Source keys below, all `.rs` at **`7022ad87e`**: L = `crates/build/src/cli/lift_run`,
O = `crates/os/src`, G = `crates/gpu/src/services`; E, M, R, P = G's `executor`, `measured`,
`renderer`, `platform`. Scope: AGENTS, docs/04 §§1–5, docs/00 §§1–7, docs/01 §2 X9,
docs/02 §§2,4,6 (architecture), FL60-AUDIT:762–806, FL60-GROUP-CLOCK:61–91,202–288,
FL60-CLEAN-HOLD:62–104 and `git show d42f711f:docs/waves/FL60-ROUTE.md` (last two grants).
Both archives are instrumented Windows lift, bus 02. Clock-08 is a counter control only.

### A — coverage and denominator, ranked by explanatory weight

Court-09. D = measured `draw packets`, C = measured `dispatches`, R = renderer `draws`.
The last column is cumulative graphics submits minus cumulative measured submits from ID 1.

| ID closes on | Flip ordinals (lo,hi] | D | C | R | R−D | Pushes / finished in group | Cumulative gap |
|---|---|---:|---:|---:|---:|---:|---:|
| 34 flip | 7156–7238 | 192119 | 56006 | 251661 | +59542 | 981 / 980 | 11 |
| 35 flip | 7238–7298 | 224797 | 48763 | 261417 | +36620 | 739 / 741 | 9 |
| 36 submit | 7298–7366 | 224647 | 42117 | 265109 | +40462 | 809 / 817 | 1 |
| 37 flip | 7366–7455 | 137440 | 54588 | 192494 | +55054 | 1207 / 1199 | 9 |

1. **High — missing indirect draw coverage, established in source; exact volume inferred.**
   E/mod:151–178 recurses through INDIRECT_BUFFER; its child operations still pass
   E/pair:106–107. M/packets:8–35 times DRAW_INDEX_2, DRAW_INDEX_OFFSET_2 and DRAW_INDEX_AUTO.
   E/operation:96–112 also handles DRAW_INDIRECT and DRAW_INDEX_INDIRECT, which fall through
   to untimed `work()` in M/packets. E/draws:106–154 reads 16/20 bytes, updates registers,
   issues one draw unless count or instances is zero. Under one successful record per surviving
   draw, `R−D = recorded indirect − direct that did not record + net boundary/other-path error`.
   Thus **36,620 is a conditional lower bound** on recorded indirect draws in 35 under the
   drained path below, not a measured indirect packet count. The two-group gap is 77,082
   (14.64% of 526,526 R; D=449,444, C=90,880); 14.01% and 15.26% by group. Do not backfill D.
   Court IDs 8–37 all positive (+668,328); clock IDs 6–38 all positive (+953,306). Even
   flip-to-flip clock 33,34 give +47,739,+57,098. Test: split all five opcodes at execution,
   including nested buffers, zero indirect args, shell skips and errors; reconcile by submit.

2. **Real edge noise, weak primary cause — whole-submit publication versus stage completion.**
   G/submission:153–180 holds executor, renderer and queue before opening TLS; M/mod:66–76,
   153–175 merges on drop under DONE. At most one such serialized submit can be open at
   an instant; its entire D/C goes to the next take if still open. G/phases:93–113 swaps
   per-phase time and count separately. L/graphics_rate:145–194 resets RATE first, then
   takes phases and later measures. End-relative brackets in µs:

   | Edge | Phases | Measures (includes formatting) |
   |---|---:|---:|
   | 34 | 16.0–16.6 | 66.6–155.7 |
   | 35 | 12.6–13.2 | 59.1–161.8 |
   | 36 | 14.0–15.2 | 62.9–162.8 |

   On queued nonblank present, G/host:140–170 → R/pictures:16–26 → R/recorder:158–163
   and recorder_asks:24–33 drain binds and recorder before showing. L/graphics/host_calls:30–49
   takes the flip sample synchronously in that job before callback or next job. Hence 34→35
   is particularly strong: no open command submit expected at either swap. Pending **future**
   jobs do not contribute to either numerator. In 36 a producer push can trigger mid-job.
   Pooling cancels the internal swap, not the outer one; extending through 37 for diagnosis
   gives **+132,136** over 35–37 between flip resets, including +95,516 over 36–37. No
   cancellation of the anomaly. Don't treat the bracket width as a bound on submit size.

   Control: clock 35/36 programs minus R **+246/−246**; dispatch program uses minus C
   **+159/−158** (M/reuse has its own swap). Across all closed groups those two residuals
   total +13/+2 clock, +13/0 court; R−D totals +946,795 and +653,861 respectively.
   Court 34–37 both residuals zero each. These are scale checks, not maxima for D carry.
   Another check: CSV through 7366 has 28,004 submits, same as DONE at 36; RATE has 28,005.
   Row 7366 ends at 360796.378 ms, next at 360917.105; group reset at relative
   360851.118 ms. The ordinal slice totals 2419.104 ms programs against truncated 2419.
   With the same start snapshot and serial flip order, less than 0.94 ms extra program
   time fits (68 rows rounded to 0.001 ms), implausible for 40,462 extra normal shells
   at ~9 µs each. This is conditional, not a clock join or hard packet limit. Log the
   open submit ID and partial D/C plus last published and recorded IDs at each swap.

3. **High for opposite sign — direct packets can stop short of a record; unlikely replay.**
   R/execution:11–36 and request_draw:49–85 return early without targets or with empty
   clipped scissor. P/render/add:13–44 counts the recording scope even on an inner error,
   not failures before entry. Court 2–7 net −14,467; clock 2–5 −6,511. Skips increase
   the indirect requirement for positive gaps. In 35 and 36 separately, programs, reads,
   hand-offs, looks, binds, pipelines, draws and sum of draws in `batches ended by` all
   equal R. Normal R/recorder:83–120 → P/render/flight:57–73 adds once; retries or
   extra records after shell creation are poor explanations. Test one stable draw token
   from opcode through skip reason or successful add; reject duplicates and failed scopes.

4. **Low for a second unmetered stream; good evidence for direct dispatch specifically.**
   G/submission `run_words` lacks a measured submit, but O/gnm_submit:86–119 sends
   defaults (preamble plus `crates/os/data/gnm_sequences.tsv` hardware_350 register/state
   packets); O/gnm_submit_extra:151–196 sends ring **work via submit**, then only offset
   WRITE_DATA via execute (O/gnm_compute:45). G/host_ahead:13–18 runs the same buffers.
   DISPATCH_INDIRECT explicitly errors; direct count matches R/compute_codes program
   uses 48,763 and 42,117. M/level:30–55 keeps D and C coarse; M/open:94–110 counts
   returned spans, not success, workgroups, cut halves or stores. A zero `measured dropped`
   line concerns other lists (M/lines), not coverage. Test outside-OPEN calls by stream
   and dispatch outcome, dimensions and path. Keep the old pair versioned alongside
   expanded counters; the 5% rule on D/C alone cannot police changes in indirect mix.

5. **High denominator risk, no mechanism to create R−D — host flip ≠ guest completion.**
   Court import heartbeats 350132/360138 ms report thread 1 sceGnmSubmitAndFlipCommandBuffers
   63/67 and sceGnmDingDong 720/708. Count a symbol once per heartbeat (repeated rankings);
   these independent windows cannot be assigned to 60/68. O/gnm_submit_extra:115–149
   checks slot, patches, runs, then submits VideoOut. O/video_out_flip:75–169 accepts
   or rejects, queues EOP after present callback, permits earlier CPU queueing, completes
   subject to pacing. L/graphics/host_calls counts present return even on error before
   callback; PS5 rendered-only path is separate. G/host can skip Present on blank or count
   two phases on fallback. Court and clock `limit` and `present` each equal counted flips
   in every group, consistent with normal surfaces. L/frame_rows:121–143 separately locks
   later; CSV 7474/6616 rows versus 7455/6614 closed ordinals leaves 19/2 tail rows.
   No guest IDs. Tag accepted requests, source, buffer, enqueue sequence, command cut,
   returned result, callback and paced completion; join ordered IDs to RATE and CSV.
   Reject missing, repeated, failed or crossing work before interpreting per-flip ratios.

### B — priorities on this instrumented workload

Use **one** ledger of elapsed command-submit ms (M/open `enter/leave/close`, M/lines).
Nested timers and phases lose their children; tracking is separate. G/phases global times
instead retain nested work except tracking and include other threads. Values rounded.

| Closed-submit accounting | 35 | 36 | Combined |
|---|---:|---:|---:|
| Dispatch own | 3189.3 | 3081.5 | 6270.8 |
| Wave settle own | 1560.5 | 1859.1 | 3419.6 |
| Remaining timers | 846.4 | 781.9 | 1628.3 |
| Phase own, all | 4163.4 | 4029.3 | 8192.7 |
| Tracking + untimed | 28.0 | 28.1 | 56.1 |
| Total | 9787.6 | 9779.9 | 19567.5 |

Rate spans 10023.9345 + 10044.7109 = 20068.6454 ms. Submit sum is ~97.5% of that scale,
including waits; it excludes lock acquisition. Under aligned serial accounting, subtracting
299 printed flip ms leaves ~202 ms for other gaps, **not** a measured idle budget (open
submit, queue handoff, logging, rounding). No positive recoverable lower bound. The ranks
below are investigation order; zero to the stated scope is a screening range for removing
that work alone with other costs fixed, not a forecast. Global proxies cannot be piled
onto the table. Preserve packet order, memory visibility, lifetime and error propagation.

1. **Dispatch host service or hidden synchronous work — high.** 6270.8 ms, 32.0%,
   ~69 µs/direct. 90,802/90,880 dispatch program uses kept; misses alone unconvincing.
   R/compute:36–100 rebuilds binary/register state; compute_state:83–112 tries lane,
   wave, checked; compute_lane_run:67–166 resolves tables, ranges, formats, specializations
   and possible cuts despite code reuse. Own time can include uninstrumented blocking.
   Sample by program/path and separate descriptor resolution, `Again`, record/copy,
   synchronous waits and queue/lock delay with thread CPU versus elapsed. If repeated
   setup dominates, reuse immutable binding plans and scratch, revalidate dynamic words,
   ranges and write dependencies. If blocked, pursue the named dependency instead.
   `PSXRS_DIAG_LANE_TIMES=1` forces solo runs; unsuitable for estimating normal overlap.

2. **Producer runs surfacing at retirement — high, coupled to #1.** 392 settles,
   3419.6 ms own (~8.72 ms each). Dispatch + settle together **9690.4 ms (49.5%)**.
   `batch times` wave 2064/2175 runs, GPU 3255/3367 ms, waited 1581/1830 ms.
   G/batch_times and P/wave_stream_retire:75–181 charge retired runs, including oldest,
   to independent counters; settle also processes status, owners and write notifications.
   Neither 6622 GPU nor 3411 waited is additional. Close snapshot says recorded-only,
   execution/queue unknown, stale runs 185:186; cannot name a hot shader from it.
   Use P/wave_retire_causes (`PSXRS_DIAG_RETIRES=1`) with thread, run IDs, submit/start/end,
   consumer address and last producer. Separate late submit/queue delay from busy producer
   and false range overlap. Optimize dominant producer/copies or issue ready runs earlier
   if delayed; narrow only proven false hazards. Reject a wait merely relocated to a draw,
   label or later reclaim.

3. **Repeated draw-stage lookup — high service, uncertain exposure.** Programs 2384/2419
   ms (~4803 inclusive proxy inside the phase budget, not another timer). Ordinal CSV
   slices show 4/4 modules and 1/2 pipeline creations; 122 rows with neither still total
   4540.326 program ms. R/stages:69–166 already caches second passes but still checks
   sources, fetch, first key, image tables and untyped formats; R/compute_wave_store
   can also charge Programs. Sample hit/miss and exclusive time by substep, including
   nested waits. If hot, reuse validated first-key material or descriptor traversal,
   retaining fetch, register, format and watch invalidation. Check whether less producer
   work simply increases downstream stalls. Treat the three late builds as tail events.

4. **Bind/record backlog exposed at drains — high.** Bind-waits 1677/1503 ms (~3180
   proxy); dispatch-caused 120/136 drains for 197113/224593 handed draws took
   1376.0/1311.4 ms (~84.5% of wait). R/execution:136–161 drains before compute;
   P/lent_memory:137–147 wraps that wait as a phase, excluded from dispatch own.
   M/bind_drains counts draws since last drain, not outstanding depth. Programs and
   bind waits together proxy ~7983 of 8192.7 phase ms; hand-offs 101/107 nearly fill
   the balance, not an exact partition. Looks 4535, reads 4192, binds 3625, buffers
   4272 ms run through staged workers/recorder (R/binds:84–140, recorder:83–120).
   Sample queue depth and last unfinished job per stage at drain entry, worker service
   versus recorder backpressure. Reuse validated descriptor reads if lookup-bound;
   batch recorder handoffs if queue-bound. Keep drain before possible writes. Count
   worker improvements only where the command wait actually contracts.

5. **More overlap or presentation as first lever — lower.** 32,545 full batches carry
   516,840 draws; P/render/flight:83–117 already sends ahead on batch or memory fullness.
   Batch-waits 505/545 ms are a recorder-side exposure candidate **within** downstream
   stalls, not 1050 extra command ms. Present split queue-present 102.9/107.6 ms within
   ~299 flip ms; limit 0/0, measured memory waits 0.9/0.8 ms. L/graphics/queue `AHEAD=1`
   limits frames, not jobs. Trace queue empty intervals, frame ages, full reason and slot
   reclaim against GPU gaps. If repeated capacity stalls reach drains, tune the limiting
   batch resource with bounded owner retention. More frame depth helps only verified
   starvation; reject growing backlog or latency without less exposed idle.

## Tests

None requested or run. Discriminators above are proposals only.

## Verified

Read-only source and archive arithmetic, Windows PowerShell. `git status -sb`,
`git rev-parse HEAD` (`2ccf6c59c86e165a52879324c6696b755d0a870d`), `git show` with
the route pin above and `git show 7022ad87e:<path>` for the cited files;
`git grep -nE 'DRAW_INDIRECT|measured::submit|present_then|Span::WaveSettles|Phase::BindWaits' 7022ad87e -- crates`.
Archive root `D:\Projects\psxrs-fl60-save\build\play`, directories
`20261213-214655-city-court-09`, `20261213-213341-city-clock-08`. `player.out.txt`
SHA-256 respectively `4586f78435aafbcc17b923cf3de5c65acc1f14972d6d03eb3cef0e3179e85240`,
`c6cccdc114a745bf97c2b605ab62b182a7f1e22de375b30bad1e83208dd6bfa2`.

Reproduction recipe for the in-memory reductions (exit 0): `$env:PYTHONDONTWRITEBYTECODE='1'`,
PowerShell here-string piped to `py -B -`, stdlib `pathlib,re,csv,hashlib`. Split decoded
player text on `lift progress group begin: `, discard preamble, retain order, parse footer
`(\w+)=(\w+)` after `group end: ` to newline. Check successive IDs, end→since, hi→lo,
hi−lo versus graphics flips, adjacency after first, single `measured timers,` per group.
Take count immediately preceding each named field on the cited line, ms following it;
sum signed differences, including group 1 for prefix diagnostics only. Read `frames.csv`
via `csv.DictReader(path.open().readlines()[1:])`, slices `[7238:7298]`, `[7298:7366]`,
sum columns as floats; for no-build rows require both `modules` and `pipelines` zero.
CSV is a cross-check, not the reset clock.

37/38 groups respectively. At 10 MHz intersect `100*qpc_ticks − [qpc_after_ns,
qpc_before_ns] ±202` ns across all footers: court [362229267440898,362229267441402],
clock [361435091149598,361435091150002]. Raw Unix-minus-wall-bracket intersections
singletons 1797216416724371800 / 1797215622548080500 ns. Court `steps.jsonl` neutral
note: 103 active samples; press upper +2 s = 362568014813301, release lower −1 s =
362592975180999 ns. Group 35 since + lower origin and 36 measures-after + upper origin
clear these by 2.035100197 and 2.856458797 s. This locates the samples only.
One exploratory log filter lacked `cut`; repeated with PowerShell substring selection.

## Unproven

No exact indirect total, open-submit contents, guest frame ownership, continuous movement,
equivalent workload, comparative result or speed claim. No new run or capture. First close
the opcode/submit/flip accounting, then sample the dispatch-to-retirement chain without
serializing it. No build, package, PID or GPU operations.

## Slips

None.

## Questions

None.
