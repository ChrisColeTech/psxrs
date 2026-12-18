# W-FLMAC-DRIVER-SPLIT — committed to first Active

## Built

Plan at `4f02ed02`. Studio lift R1/O only, original moving intervals
and joint clock bounds from [post-encode](FLMAC-POST-ENCODE.md).
Before arithmetic, check driver, scheduled and dependency records
against installed producer rules, process, queue, buffer, generation,
cardinality, coverage and order. No proximity or guessed joins.
Stop at missing evidence; only split where supported, retaining
unknowns, partials and residual against 186622831 / 177321803 ns.
Independently audit the identification and personally rescan both
traces. Record falsifiers, minimum missing evidence and priority.

**Decision:** the recorded driver interval is identifiable. It covers
2.763/2.701 ms per moving flip of the incoming buffer's committed gap.
Its end and the separate scheduled marker both sometimes follow first
Active. Neither is a universal start prerequisite. No dependency-ready
timestamp recovered. Stop there; prioritize the previously identified
other-family CPU preparation study next, subject to separate review.

## Tests

Read-only, guarded absolute Python, ≤120 s per analysis. No live,
capture, build, seed, queue, scheduling or implementation work.

Studio lead: `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`,
115 s alarm, `xcrun xctrace export <retained recorder.trace> --xpath
'/trace-toc/run[@number="1"]/data/table[…]` to memory or pipe only.
Predicate `@schema="metal-…"` or 1-based table ordinal verified from
each TOC. Per-child bounds 11–106 s. PIDs and launch loads:

|Parent + children|1/5/15|Work|
|---|---|---|
|94089 + 94093/95/96|4.79/3.07/2.88|driver and chain schemas|
|94109 + 94117–21/23–25|4.29/3.25/2.96|frame assignment and full driver chain cardinality, order|
|94156 + 94163; 94168 + 94172|4.08/3.49/3.08; 4.57/3.63/3.13|kdebug table discovery, XML schema|
|94181 + 94183/88; 94182 + 94184|4.37/3.74/3.20|initial event reads|
|94196 + 94197–98|5.39/4.68/3.65|raw command lifecycle fields|
|94209 + 94210/12–14|4.66/4.72/3.77|strict child PID assertion|
|94215 + 94218/20/22/24/26–29|3.43/4.38/3.71|full fan-out, parent split, unfiltered child diagnostics|
|94231 + 94232–35/42–43|2.53/3.91/3.62|scheduled points and driver intersections|
|94248 + 94251–56|4.29/4.27/3.81|child PID exclusions, unions, other activity|
|94268 + 94269–70; 94279 + 94280|6.88/4.86/4.05; 7.43/6.93/5.08|raw kernel submissions, O standalone|

94156 exit 1 undefined timeout literal, killed/reaped 94163. 94181/82
exit 1 at 25 s child limits 94188/84. 94196 exit 0 but requiring
code 3 arg1 as a buffer produced empty order cohorts: **discard**;
it is not a verified buffer key. 94209 exit 1 found process mismatch;
retained as evidence, later explicitly bucketed. 94268 exit 1 after
R1 completed, O child 94269 stopped at 95 s; standalone O succeeded.
Other analyses exited 0. No persisted exports.

Independent auditor, same guards, original run-1 TOC and individual
tables to stdout. Parent/children, launch loads:

|Processes|Load|Review|
|---|---|---|
|94047; 94048/94049–50|2.11/2.52/2.69|package, TOCs|
|94061; 94062/94063,94076,94078,94080–82,94094|2.19/2.52/2.69|rules and tables|
|94097; 94098/94099,94101|4.45/3.12/2.90|producer and kdebug|
|94103; 94104/94105 and unlogged timeout child|4.29/3.25/2.96|mapping and raw probe|
|94137; 94136/94138,94155,94164–67,94173–80|4.09/3.48/3.07|schema, residency|
|94185; 94186/94187,94189–90|5.22/3.93/3.27|lifetime|
|94199; 94200/94201–08|5.66/4.75/3.69|marker split|
|94216; 94217/94219,94221,94223,94225|3.32/4.34/3.70|fit and raw parser|
|94237; 94236/94239–41,94244|3.54/4.05/3.69|preliminary pairing|
|94257/94260–67|3.04/3.95/3.71|corrected R1, O incomplete|
|94275/94276–78,94281|8.98/7.19/5.13|corrected O|
|94289/94291–95,94297|5.96/6.92/5.32|direct commit and partials|

94104 child timed out at 25 s. 94217 failed on referenced timestamps
and bounded wait, 94236 preliminary missing-five discarded for unresolved
references. 94257 O deadline assertion, two fork worker PIDs not
separately logged. Other auditor parents succeeded. No xctrace left.
Lead 94302 load 2.96/5.69/5.06 verified exact conservation, exit 0.
Independent audit reproduced both endpoint bijections, full selected
raw kernel begin/end equality to parent records, accelerator 1312,
all matched hole counts and exact before/inside/after totals using
explicit frame-assignment commits rather than derived latency.

## Verified

### Identity before intervals

Same macOS 27.2.1 (26B131), Instruments 27.2 (27B52), XML clocks in
trace-relative integer ns, application/commit rules and paths as
[post-encode](FLMAC-POST-ENCODE.md). The additional installed driver
rules are in `com.apple.metalsystrace-driver.dtac/modeling-rules`:

```text
rules-0000.clp 0759612ed5544daafffa7bbb4a7382b179c226fc48dba0ee73dd4c85590a9ebc
rules-0007.clp 14c8cb223b3d3ce0ea9b38dfb3887ead79b51287935da9ab93dc4e41caaafc6f
rules-0009.clp 1ba70446025fad1582ea164d1b317d22f50ea5fb28d6d8e13b9259fa5d6bdb4a
```

* `metal-driver-intervals` (“Denotes an interesting period of activity
  in the Metal driver.”), `Driver Processing`, **Command Buffer**:
  `object-id` is UINT64_MAX throughout. Never join it. `0009:127–187`
  joins submission and frame by buffer and commit ID. Its generated
  connection UUID is the **block-id** in both `metal-visual-highlight-chain-driver`
  (“Visual highlight for Metal System Trace”) and
  `metal-object-dependency-chain-driver` (“Object Dependency for Metal
  System Trace”). Both parent roots are Metal command-buffer ID;
  visual timestamp = end, object in/out = start/end. Check equality,
  never nearest time. Parent PID/device/Queue 0-0 label and sole
  frame-assignment lifetime agree for all selected buffers. Commit ID
  zero is not a generation key. No Vulkan handle or thread-order join.
* **Command Encoder** is different. `0007:265–315`, `0009:189–207,
  228–275`: visual root is buffer, object root **segment**, not buffer.
  The object chain represents a display arrow, not a proven wait edge.
  The model collects segments by submission ID, and IOGPU can use
  submission ID zero. A process mismatch is observable; its cause is
  not established. Never infer prerequisite or ownership from a root.
* Raw `kdebug` (“Tracing the kernel and some system frameworks.”)
  R1 table 20, O 29: `0x85/0x9/0`, begin/end functions 1/2. `0007:82–142`
  joins by live thread and queue, begin arg2 buffer, end arg3 PID and
  arg4 error. 7517/9102 full pairs, no repeated buffer, live-key
  collision, orphan begin/end or error. Player 6470/8534, one kernel
  queue each 74738207650/75274712084. Raw population is broader than
  driver output. This producer emits a fact named “scheduled” at
  **KernelSubmissionEnd**. `0009:27–90` has a different producer;
  neither fact name establishes Metal eligibility.
* R1 table 18, O 26: `0000:89–94`, `0x85/0x8` point codes 6/7/5/4
  Created/Committed/**CmdBufferScheduled**/Completed, arg1 Metal ID.
  Full counts 7517/7517/7516/7516 and 9100/9102/9102/9104, no
  duplicated ID per code. Each selected ID has one of each, correct
  scheduled PID, matching prior commit ns and ordered lifetime.
  Scheduled is on a different reported thread from driver end for
  724/730 selected, 396/361 incoming. Use event time, not arg2,
  callback time or the driver end. No proven conversion from this
  marker to an earlier dependency-ready point. The SDK status enum's
  description is not evidence of when that status became true.

### Full-trace fan-in and fan-out

All counts R1/O. Driver UUIDs and visual blocks individually unique,
one-to-one; all driver intervals have visual end equality. No zero or
UINT64_MAX visual root. All **54432/67498** `object-id` fields excluded.

|Full trace|R1|O|
|---|---:|---:|
|Parent rows = distinct visual parent roots|7411|9100|
|Unique frame assignments / parent roots without assignment|7409 / 2|9097 / 3|
|Child rows / missing assignment by root|47021 / 12|58398 / 10|
|Child roots without parent / parents without children|0 / 579|0 / 525|
|Max children per parent|170|178|
|Unique object blocks|54329|67383|
|Missing object block parent / child|2 / 101|3 / 112|
|Distinct child segment roots with block|46920|58286|
|Multi-parent segment / segment colliding with parent ID|0 / 0|0 / 0|
|Child process differs from parent: rows / affected roots|1088 / 199|471 / 91|

No object in/out disagreement where present. Player parent rows
6376/8532, missing chain 1/3. No unmatched or reused parent key in
the **1412/1496 selected buffers**; same sets as the preceding audit
(recorder thread render buffers whose first Active lies in cut).
14078/14659 selected children, 3–55 per parent, all inside parent,
no within-parent interval overlap. 307/98 child process conflicts on
31/11 roots. Examples: R1 root 74724304293 block 17556 names
WindowServer; O root 75260806795 block 36889 names Windows App.
These are not verified external GPU activity and not player child
costs. Parent identification does not depend on child attribution.

### Two decoded examples

Raw ns, PID and buffer IDs scoped to original recordings. All child
blocks listed in start order. Driver `connection-UUID` = chain
`block-id`; both parent roots equal the listed buffer.

|Field|R1|O|
|---|---:|---:|
|PID / B / buffer|6915 / 2978 / 74724304224|50299 / 3954 / 75260803336|
|Parent block / commit|17121 / 805720125|20678 / 873488125|
|Driver begin…end|805734291…805832708|873512333…873627500|
|Child blocks|17127,17125,17124,17123,17122|20683,20682,20681,20680,20679|
|First child segment / interval|74742835987 / 805734625…805761166|75278883715 / 873512875…873546125|
|Scheduled / first Active|805838166 / 805875083|873636916 / 873658083|
|Before / inside / after driver ns|14166 / 98417 / 42375|24208 / 115167 / 30583|

Both raw kernel begin/end pairs match parent intervals exactly. These
examples are ordered, **not** universal: R1 buffer 74724304234 has
first Active 808833666 before driver end 808867583 and scheduled
808878000. O 75260803342 has driver end 874704208, first Active
874708416, scheduled 874717500.

### Clipped partition, not a causal chain

Use the same player all-depth Active union, internal gaps ≥100 µs
ending at unique selected first Active, excluding resumptions,
nonselected, and cut edges per prior report. For each buffer take
`H = [max(previous Active end, commit), first Active)`. Commit values
from the verified latency identity in the preceding report, checked
against raw code 7. Intersect H with time before, within and after
its **own** parent driver interval. Union children separately within
their root **before** intersecting H. No adding overlaps of concurrent
buffers or counting any work after first Active. Ledger clock endpoints
trace−map ns R1 −348725152542…−348725151251, O −348561007333…−348561006042
give identical membership. All subsequent timestamps trace-native;
these totals apply at **both** endpoints.

Per-hole distributions in ns over all 1023/1054 holes including
zeros, median / nearest-rank p95 / max. Count means positive touches.

|Interval|R1 count / total ns|R1 distribution|O count / total ns|O distribution|
|---|---|---|---|---|
|Committed H|1023 / 186622831|161917 / 328708 / 794584|1054 / 177321803|159542 / 275459 / 718375|
|Before driver, reason unknown|963 / 22339421|20708 / 38916 / 69542|992 / 21770929|19270.5 / 35666 / 54958|
|Inside driver|991 / 110510129|98666 / 227292 / 635083|1021 / 108043625|95521 / 170208 / 447875|
|After driver, reason unknown|728 / 53773281|41125 / 188291 / 592167|746 / 47507249|42833 / 148291 / 335625|
|↳ end to scheduled marker|701 / 5116649|5958 / 11083 / 24500|715 / 4922491|5667 / 10083 / 47458|
|↳ after scheduled marker|689 / 48656632|33625 / 181209 / 585292|688 / 42584758|34396 / 141875 / 331667|

Before / inside / after ms per **40-flip** denominator =
0.558486 / 2.762753 / 1.344332 and 0.544273 / 2.701091 / 1.187681.
Exact residual **0 ns** both. Outside-parent unknown 76112702 /
69278178 ns. Scheduling subrows only describe the after-driver
interval; no independent dependency-ready partition. All H remains
causally unassigned. Other/unassigned Active within these three bins
399626/2184579/2174499 and 118166/491333/254209 ns, non-additive.

* Driver begins before H in 60/62 and ends before H in 32/33.
  No driver begin before commit or after first Active. Driver end
  follows first Active on 312/334 selected buffers, **295/308**
  matched holes. Excluded trailing driver durations total 49426389 /
  53246325 ns on matched holes (max 1390542 / 833583 ns).
* Scheduled never precedes driver end. It precedes H on 27/31 and
  follows first Active on 351/395 selected, **334/366** matched.
  Of those, 39/58 have only the scheduled marker late. Positive
  marker overhang totals 52500970/56413291 ns, max 1400333/849791.
  Neither reorder nor replace the events. Cut membership and order
  are not a claim of CPU or GPU clock synchronization beyond trace
  semantics. The late cases preclude using these markers as deadlines
  for beginning the first observed GPU work.

### Nested records and exclusions

Matched roots have 7615/7610 child intervals, 3–40 each. Before H
450/523, positive intersection 4585/4339, starting at/after first
Active 2580/2748. Among positive, 28/28 cross the left boundary,
266/262 the right, none both. No missing object block in this cohort.
Raw union incl. disputed rows 105103018/102550482 ns; never interpret
this as work required before the first GPU action.

|Nested in parent∩H|R1 ns|O ns|
|---|---:|---:|
|Child union, only roots without process conflicts|101904683|101085607|
|Entire parent overlap on disputed roots, unknown|3302166|1489959|
|Clean-root remainder, unknown|5303280|5468059|

Use strict root exclusion: 110/67 mismatched child rows on 18/9
incoming roots, of which 54/42 child rows intersect H. Less conservative
row-only sensitivity: same-process child union 102988144/101488357,
conflicting 2114874/1062125, no child 5407111/5493143 ns. Child
arithmetic is nested, not extra; even clean labels do not prove each
child a prerequisite. Where a child was assigned the wrong PID,
segment ownership remains unresolved.

### Alternative serial accounting and the missing link

The auditor independently retained **whole holes** with a late
scheduled marker as order-unknown for a serial interpretation.
This is an alternative to interval overlap, not an extra component:

|ns|R1|O|
|---|---:|---:|
|Entirely ordered holes|689|688|
|Before driver|13624924|12702796|
|Driver|60544177|58149284|
|Driver end to scheduled marker|4933983|4686160|
|Marker to first Active|48656632|42584758|
|Order unknown (334/366 holes)|58863115|59198805|
|Residual|0|0|

Of the order-unknown total, holes crossing the driver end alone
account for 52846120/50762265 ns (full relevant H, not overhang).
This protects against treating partially concurrent preparation as
serial. No use of the recorded scheduled event as a readiness bound.

Separate auditor check: IOGPU `0x85/9/0x38` scheduler submit **begin**
is distinct from Metal's code 5. For 375/389 holes direct raw first
GPU submission ID, matching segment, accelerator, PID, buffer,
encoder and timestamp were present, inside driver before first Active.
Before/from that marker 18923954/48750120 ns R1 and 19524635/42788666
ns O. Remaining 648/665 holes (118948757/115008502 ns) have only
raw ID minus one. Surface `rules-0003.clp:235–299,366–393` permits
completion fallback and synthetic +1 mapping; `0002:704–744` exports
low 32 bits. Do not promote aliases, use modeled time alone or add
this diagnostic to either partition.

Auditor found zero rows in both residency triplets, legacy `0x85/2`
tables empty, IOGPU device signals 267/345, shared signals 0/1,
no corresponding device/shared wait start/end codes. Wire/unwire
records cannot supply the missing chain. **Dependency readiness
unknown for all 186622831/177321803 ns**; missing wait evidence is
not proof of independence.

## Unproven

Ranked explanations to distinguish, not measured causes:

1. **Incremental driver preparation of early GPU segments.** Largest
   overlap, and later portions coexist with GPU work. Falsify blocking
   attribution if the first required segment is already ready during
   that time or the overlapping children belong only to later work.
2. **GPU queue dependencies or arbitration after submission.**
   Requires the first executing segment's ordered prerequisites,
   not a whole-buffer end. Falsify a dependency explanation with
   verified earlier completion of every required signal and resource.
3. **Host-side scheduling/notification lag.** Late scheduled markers
   are compatible with deferred notification; thread differences are
   not scheduling traces. Falsify with a producer-documented synchronous
   eligibility event in the same clock domain and bounded delivery.
4. **External contention.** Direct other/unassigned activity overlaps
   only part of H. Check complete cross-queue occupancy and priorities;
   no competing work would reject direct displacement, not indirect
   pressure. Conflicting child labels do not establish contention.
5. **Trace model or clock artifacts.** Repeated ID and interval checks
   constrain simple misjoins. Falsify remaining model ambiguity via
   independent raw segment identity, timestamp calibration and loss
   bounds, not another derived visualization.

**Missing link:** no verified event says which prerequisites of the
first Active segment became ready when. Minimum evidence is the same
process/queue, command-buffer generation, encoder/segment and GPU
submission key across producer and consumer, plus explicit ordered
wait/signal values, completion/eligibility timestamps and clock/loss
bounds. Resource residency or queue prerequisites omitted from that
chain stay unknown. No claim of a removable interval or FPS gain.
Do not pursue a queue change or another capture on this result.
The next proposed CPU task is the other families' **5.003 ms/flip**
strict setup overlap in FLMAC-RESOURCES, separate scope, not started.

## Slips

No scope changes. Read-only probe failures and incomplete auditor PID
accounting disclosed above.

## Questions

None.
