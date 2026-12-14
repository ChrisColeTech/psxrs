# W-FL60-COST-AUDIT — X9 Windows lift

Plan (base `7993442b`, `wave-fl60-cost-audit`): independently reconstruct the archived
city-cost-10 counter populations against host `9f2571a6`, align dock captures and control
clocks with city-court-09, then trace the largest resolve signatures to discriminating
measurements. Rank explanations and identify limits. CPU-only findings; this file alone.

## Built

Independent findings, 2026-12-13. **Count both successful exits before program loading;
reject the route match already at the rack; split label submission from descriptor work
inside resolve.** No correction implemented. Both archives are instrumented bus 02 lift.
Source references below are `.rs` at `9f2571a6`: G = `crates/gpu/src/services`, E, M, R,
P = G's `executor`, `measured`, `renderer`, `platform`; S = `crates/shader/src/model`,
L = `crates/build/src/cli/lift_run`. Cost = city-cost-10; court = city-court-09.

### 1. Packet surplus: explanations in investigation order

Cost groups 1–24, 16,447 DONE submits. M/packets:8–36 wraps the executor return in v1;
the old draw timer still counts only INDEX_2 8,970,657, OFFSET_2 0 and AUTO 395,705.
E/operation:96–112 and E/draws:44–85,106–155: direct instances are at least one;
indirect arguments update registers before zero count or instances suppress the call.
No errors or outside-OPEN returns. Thus **N = 9,366,362 + (6,025 − 428) + 177,883 =
9,549,842** expected calls. Renderer **R = 9,516,944**. N−R = **32,898** (0.3445% of N);
R−legacy = +150,582. Court's 37 groups have R−legacy = 12,252,522−11,598,661 =
+653,861 (35/36: +36,620/+40,462); no v1 there. Never transfer the cost correction.

| Cost IDs | Ends of interval | Host flips | N | R | N−R |
|---|---|---:|---:|---:|---:|
| 3 | flip → flip | 515 | 200,655 | 197,050 | 3,605 |
| 7–10 | flip → flip | 1,056 | 2,148,534 | 2,140,086 | 8,448 |
| 11–13 | flip → flip | 513 | 1,700,942 | 1,697,155 | 3,787 |
| 7–17 inclusive | flip → flip | 1,986 | 5,469,027 | 5,453,996 | 15,031 |
| 20–21 | flip → flip across submit reset | 313 | 957,444 | 955,379 | 2,065 |
| 22–24 | flip → submit | 276 | 1,079,410 | 1,077,643 | 1,767 |

Rows overlap. Signed N−R by ID for reproduction:
`−1 617 3605 4088 899 3164 2368 2216 2240 1624 1410 1190 1187 1019 485 618 674 658
1005 341 1724 607 552 608`. Sum signed integers; dropping the first negative gives 32,899.

1. **No eligible attachment — strong class, tentative first gate.** R/execution:11–36
   returns success on `shell == None`. R/request_draw:49–85 first calls R/targets:29–120.
   Colour mode 0 disables colour; mode 1 scans slots (`model/draw_state::color_target`
   requires nonzero base and format). `model/descriptors::depth_target` requires nonzero
   format and write base, then depth test/write, stencil or a clear must select it.
   Empty combined sizes return None. Neither a disabled colour path alone nor lack of
   pixel colour export suffices. Fixed repeats favour a pass-level gate: ID 3 exactly
   seven excess calls per flip, 7,8,9,10 each exactly eight, 12 seven, 16 and 23 six.
   In 3 even discarding **all** 1,021 surviving indirect calls leaves 2,584 direct
   excess under aligned cuts. Count no-target by opcode, colour mode and depth reason.
2. **Empty scissor — equally viable from counts.** With targets, missing viewport and
   unsupported polygon mode are errors. `model/pipeline_state::scissor` intersects
   screen, window, generic and optional viewport scissor, accounting for offsets;
   request_draw clamps right/bottom to the minimum attachment extent. Nonpositive width
   or height succeeds without Programs. Split empty on entry versus after clamp; sample
   rectangle, extent and ordinal. A recurring clipped pass could give the same multiples.
   No logged reason separates 1 and 2; do not infer a byte of guest state from the ratio.
3. **Different cuts — real, poor explanation for the persistent sum.** G/submission:153–180
   serializes before opening measurement; M/mod publishes whole submits on guard drop.
   L/graphics_rate resets rate, takes G/phases (separate atomic time/count swaps), then
   DONE. Phases-before to measures-after spans 159.5–286.7 µs including formatting.
   A push can cut an open submit, or DONE can gain a whole submit between takes.
   Graphics−DONE ranges −5…+4, sums zero; IDs 5/6 have Programs−R +189/−189,
   reads−R +47/−47, pipelines−R +1/−1; 20/21 +204/−204, +75/−75, 0/0.
   These cancel; N−R does not. On normal queued nonblank flips L/graphics/host_calls
   samples after G/host → R/pictures → recorder.device drains binds and recorder, before
   callback/next job. Present counts match flips in every group. **All 12 consecutive
   flip-to-flip intervals** (3 and 7–17) are positive, totaling 18,636; including
   4–6 and 18–21, group 2's flip close → group 21's flip close gives **30,515**.
   These are conditional drained comparisons, not guest-frame IDs. Log open submit ID,
   last published and last recorded token at both takes. A time bracket alone cannot
   bound packet carry.
4. **Lost, delayed or extra recording after shell — low.** E/submission:29–54 drains
   guest reads, not all recording. R/binds:84–119 queues through R/recorder:83–120;
   R/execution_here also records inline-built and stored requests. Hand-offs 9,516,532
   (412 fewer than R) are not an eligibility counter. The recorder waits back to 640
   queued/running draw jobs after enqueue (G/command_thread:124–151); not a bound on
   unpublished work. P/render/flight → add:13–44 counts a returned recording scope,
   even an inner error, not prechecks or execution. Reads and pipelines both total R;
   Programs = R+1 (also R/compute_wave_store:37). Batch draw sums equal R in each
   flip-to-flip ID above. No support for thousands disappearing downstream.
   Add same-submit `entered = no_target + empty + shell + failed_before_shell`, split
   shell outcomes by handoff/local/error. At drained cuts require one successful add per
   accepted token; count failed, duplicate and pending separately. Include nested buffers
   and outside-OPEN. Keep all existing denominators.

### 2. Dock: rank causes by when they can act

Cost/court order throughout. Commands through nine match. `read_us` first active → next
neutral in seconds; Δcalls from the same two pad lines; CSV counts are interval ends in
that pad Unix window, not samples of simulated distance.

| Press | Cost | Court | Δcalls and CSV ends, cost/court |
|---|---|---|---:|
| 6 forward | 109.304→121.397 | 140.170→152.377 | 206/207 |
| 7 Circle 133,0 | 137.824→151.776 | 163.708→177.715 | 111/114 |
| 8 Circle 185,0 | 164.143→169.142 | 189.882→194.931 | 48/48 |
| 9 Circle 128,0 | 212.972→223.042 | 234.937→244.915 | 75/92 |

1. **Different rack encounter before either reset.** Matched by phase, not file number:
   044/047 before seven, 049/052 at the green rack (different pose/light), 050/053
   settled and 052/055 before eight. Mean absolute RGB difference at 160×90 is 2.1,
   12.5, 2.5 and 5.4 respectively; earlier transient differences are not evidence of
   a different destination. First strong sustained split: **053/056** neon burst at
   the rack with the rack framed lower in cost, **054/057** cost facing rack glowing
   with red perimeter, court turned right without it. Capture exchanges relative to
   eighth reply: +0.546…1.408/+0.564…1.419 and +2.493…3.378/+2.511…3.448 s.
   Mean R−G in leftmost five resized columns at the second pair 46.1/3.1, then
   65.4/13.0 and 86.1/0.5 in 055/058 and 056/059. Compare pose and perimeter at
   the second automatic after-shot; 48 calls each does not certify the same encounter.
2. **Reset/attack phase differs even at equal elapsed time.** Court already has the
   warning in 059, then cost 057; both go dark at 058/061 (~16 s after eight).
   At +22.467/+22.273 replies 059/062 cost has red right edge (mean right-five R−G
   75.4/1.4). At +27.507/+27.304 only court 063 has the warning; at +32.512/+32.128
   cost 061 has it while court 064 is dark with a streaking figure. At +37.541/+37.471
   cost 062 shows a **near officer**, court 065 a bright light ahead. Therefore neither
   “first warning at 065” nor “lit dock after reset” locates the same phase. Compare
   the sequence of fade, Georgetown banner, officer distance and warning clearance.
3. **Extra neutral exposure before nine compounds it.** Neutral after eight to active
   nine: 43.830/40.007 s, 628/591 call increments. Eighth QPC reply → ninth request
   48.83929/45.02935 s. At +42.558/+42.493, 063/066 already differ (magenta torso
   and red edge versus visible distant officer). Cost 064 +47.605 is washed out;
   automatic 065 has the warning. Court 067 +45.019 still shows officer, red edge
   but no warning; 068 after press has it. Matching the delay alone cannot fix #2.
4. **Earlier input/clock drift plausible, missing ninth command unlikely.** After six,
   neutral until seven lasts 16.427/11.331 s (272/187 calls); seven runs three fewer
   calls and the next neutral gap is 128/126. Check arrival and guest neutral edges
   against the same prompts. Nine has active `0x2000`, left 128,0, centered right in
   both; logged observations are sparse. The automatic before capture returned only
   ~12/10 ms before request. Status frames bracket 065 by 4832→4845 and 067 by
   6445→6458; `captured_frame_id` is null. Never assign either image an exact flip.
5. **Late pipeline work can affect travel, cannot cause #1–3.** No CSV module or
   pipeline creations from active six through the pre-nine gap in either. Cost row
   4892 ends 218374.771 ms, interval 2130.082 ms, ten pipelines, `pipelines_ms`
   4.144. Ten wave creations logged at Unix ms 1797219554639…1797219556565
   fall in that interval and sum to 1937.2 ms; avoid adding clocks. Court's
   ninth pad window max 238.393 ms, no builds. Cost is still dockside in 073 versus
   aerial court 073. Compare only a pre-qualified entry with creation events flagged.

**Prospective operator guard** (one prior success, not a validated tolerance): anchor
on eighth QPC reply and confirmed guest release. Reject the sustained rack mismatch
above for a strict replay. Require court 064→065→066 order (dark transition, lit straight
dock/banner, then clear path with officer down-dock, boat right, Escape Docks, no warning
or body flash). Use a fresh watch near +42.5 s, not an old lit frame. Target automatic
before exchange +44.10…45.02 and request ~+45.03 s; reject if the cue is absent or late.
`d42f711f:scripts/play_watch.py:48–74` captures then sends automatically: **gate before
appending**, not on that automatic shot. Use the latter as a retrospective veto; if
it fails, no further route input. Keep strict missed-status/4 s stop, no retries.
Confirm guest edges, aerial then grounded objective separately. This is human landmark
review, not a harness picture check or a claim that one timing guarantees passage.

### 3. Resolve: two different cost shapes

24 mixed groups. Direct own 66.7212106 s; resolve **23.7749323 s** (Lane 23.7706882,
Wave 0.0042441). M/dispatch_cost/scopes:38–79 removes completed children, tracking
and nested parts. R/compute_lane_run:67–end wraps input work through return, including
retries and unclassified glue; R/compute_wave_images:155 also scopes non-image work.
Last path wins. Before 19.2842852 s, record 10.8101144 s, prepare 5.7110179 s and
settles are not additional resolve. No device duration or recoverable fraction follows.

| Lane key | Returns | Resolve s | Mean µs (group range) | Again | Records | Direct / copied-or-kept |
|---|---:|---:|---:|---:|---:|---:|
| cfe61c5c | 3,947 | 7.519386 | 1,905.09 (998–3,561) | 1 | 3,947 | 0 / 11,841 |
| 5b1e2375 | 396,201 | 4.214525 | 10.64 (10.56–11.05) | 75 | 396,201 | 0 / 3,169,608 |
| 929b8015 | 167,741 | 2.324918 | 13.86 (12.75–16.38) | 1 | 167,741 | 0 / 1,677,410 |

First two = **49.35%** of resolve, but 6.588 of cfe's 7.519 s is in 5–13, before
press seven. In 21–24 they contribute only 0.371 + 0.528 of 3.810 s; overflow alone
0.593 s. Across 14–24 overflow loses 1.446419 s of resolve identities (6.08% of all
resolve); absence from named rows does not imply zero. Keys are hashes, not unique
modules. Placements are not bytes. Ranked hypotheses and smallest falsifiers:

1. **cfe: waiting for label submission inside resolve.** Three placements per record
   on average, zero image ns, zero nested settles, only 22.702 ms before, 83.824 ms
   record versus 7.519 s resolve. R/compute_lane_labels:24–61 checks padded ranges
   ±256 bytes. For known stores and a non-store reach, E/deferred_value:43–86
   `queue_words` can call `done.sent()` before P/wave_queued `label_ahead`.
   R/recorder_sent:36–41 can drain the recorder here, **before** `before(None)`.
   FPS2-FL:246–249 saw 55/60 remaining land_reached wait samples in recorder send
   on another host; precedent only. Count hits and split `land_reached` own into
   queue scan/lock, `sent` ready vs drain, label recording and fallback. Zero hits
   or little drain time rejects it. If confirmed trace batch serial and prior record
   backlog; improve readiness, never skip the queue-order proof.
2. **5b: repeated table words and descriptor construction.** Eight placements per
   record, no image ns, stable per-call cost across 19 groups. S1:57 and
   `crates/gpu/tests/lane_lowering.rs:97` identify a table V# formatted 16-bit store.
   S/dispatch_store_formats reads words 1,3; dispatch_bindings reads 0…2 for buffers;
   dispatch_lane builds another DrawValues and a per-call BTreeMap, then fetched
   loads, words, descriptors and bound ranges. Deduplication there does not span
   earlier passes. Count requested vs distinct dword addresses by pass and exclusive
   `store_formats`, `buffer_memory`, `lane_inputs` time. If repeated, reuse traversal
   or validated same-attempt reads only with unchanged visibility and failure order.
   Keep narrow store semantics. Its 3.327 s record is a separate investigation.
3. **Static plan work repeated even on hits.** R/compute_lane_for `known_dwords`
   calls S/dispatch_store_formats `constant_reach` scanning IR values; S/dispatch_fetched
   `fetched_loads` runs from both buffer_memory and fetched_for; S/fetch_plan `needed`
   allocates and walks a values-sized bitmap even for empty roots. Ranges rescan
   accesses/bindings. Time these separately with IR size, roots and allocations;
   compare 929b's ten placements as a control. Precompute immutable reach, dependency
   order and binding indices per compiled variant if hot; retain dynamic lengths,
   formats, alias and padded-range checks. Fixed work alone poorly explains cfe variance.
4. **Other ordering costs masquerading as CPU work.** E/deferred:104–153,192–198
   orders guest reads via device_before and landed; P/wave_flight:119 onward can
   lock and check writes. `sections_for` fallback lands pending overlaps. Measure
   read count, pending depth, lock acquisition and overlap decisions plus thread CPU
   vs elapsed. `through` wraps `done.wait()` in uncounted BatchWaits (still a phase);
   wave settles are children too (5b 619 / 12.720 ms). Do not rebill either or assume
   the separate recording flight-lock scope covers guest reads. Narrow only proven
   false overlaps, preserve writes, interrupts and error reporting.
5. **Specialization churn or cut replay — low for these keys.** R/compute_lane retries
   two descriptor comparisons in run_lane; compilation itself is outside that scope.
   Only 437 Again globally. Both keys have one record per return in aggregate and
   high resolve persists without retries (cfe ID 13: 165 calls, zero Again, 587.614 ms).
   Separate first/retry cost and cut count; no basis for bypassing specialization.

First probe: reserve both names across bounded merges, keep normal overlap, subdivide
resolve exclusively into preflight through lengths, inputs, range/ordering, land and
remainder, with `sent` nested under land. Count all outcomes; sample finer clocks on
the frequent key with explicit coverage. Check subdivision against parent and switch-off
perturbation. Reject changes merely shifting waits between land, before and retirement.

## Tests

None run or added; findings-only brief. Proposed discriminators are unexecuted.

## Verified

Read AGENTS, docs/04, docs/00, docs/01 X9, docs/02 §2.5, `git show` ledger
`a86bb6b4`, GROUPS-AUDIT `3ed513da`, ROUTE `2e14ab3a`, DISPATCH-COST and host
sources `9f2571a6`. `git status --short --branch`, `git rev-parse HEAD` confirmed
clean `wave-fl60-cost-audit` at `7993442b957279a63442ec0a8e735b87a0e72bd7`.
Read `D:\Projects\psxrs-fl60-save\build\play\20261213-223536-city-cost-10` and
`20261213-214655-city-court-09`; `result.json` both 2/2, requested end, exit 0.
SHA-256 prefixes cost/court: player.out.txt `f7962e02d62bc711`/`4586f78435aafbcc`,
steps.jsonl `d93a61101e6751f6`/`7037176e7a197622`, frames.csv
`0edfbca5188f5da4`/`650247705a495c7b`. Inspected both sheets, raw game captures
and `target\city-cost-10\comparison.jpg` (`1bd2596783fd59c9`).

PowerShell `$env:PYTHONDONTWRITEBYTECODE='1'`, in-memory `py -B -` reductions
(exit 0): split player text at `lift progress group begin: `, match footer IDs and
flip differences, six v1 opcodes, sum 1,205 path rows including overflow once to
each total; own equals eleven parts plus residual, invalid 0, legacy own matches.
Use signed group differences. CSV: add `#start_unix_ms` to `#end_ms`, count ends
in (first active, next neutral] via pad `unix_ms` (millisecond precision); 5,172/7,474
rows vs 5,101/7,455 closed flips, exclude tails from group sums. QPC control
`perf_ns` differences, check request/reply tick brackets at 10 MHz. PIL RGB resize
160×90 default; perimeter and differences descriptive only. Cross-check warning
at native resolution: count L≥225 in x=[730,1190), y=[234,259); >2,400 in cost
057/061/065 and court 059/063/068, just 10 in court 067.

## Unproven

Exact gate shares, first simulation divergence, causal damage/reset state, a repeatable
successful entry, guest frame identity and individual resolve subcosts remain open.
Next: same-submit gate census and label-send split; require a separately authorized
matched route for any comparison. No live run, build, dump or process operation.

## Slips

None.

## Questions

None.
