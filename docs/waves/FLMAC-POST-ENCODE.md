# W-FLMAC-POST-ENCODE — where does encoding leave the queue?

## Built

Plan at `ea27d2b3`, Studio lift. Only this report and docs/14.
Independent auditor and Studio lead separately inspect original R1
and O moving cuts from FLMAC-RECORDER-MAP and FLMAC-RESOURCES.
First inspect producer schemas, IDs, queue and generation ambiguity,
loss, clipping and clocks. Distinguish host API return from actual
Metal commit. Rebuild player Active union and internal holes ≥100 µs,
match only unique first buffer work to recorder batches, partition
by host encoding envelope. Compare R1 to published 1023 / 26.281,
derive O independently. Bound post-encoding intervals on both clock
endpoints, tracking unknowns, resumed work, partials and interference.
If commit is missing, report the minimum evidence needed. Rank
alternatives with falsifiers, not savings.

**Result: most of the matched post-encoding hole is already past
Metal's commit event.** R1 4.665571 of 5.796709 ms/flip, O 4.433045
of 5.685919. The host-side remainder is elapsed time before that
event, not proof of CPU stall. Commit is not scheduling, eligibility,
completion or physical execution. No basis here to change joining,
queue depth, dependency waits, fences or buffer lifetimes.

## Tests

Read-only CPU analyses ≤120 s each, `PYTHONDONTWRITEBYTECODE=1
/opt/homebrew/bin/python3 -`. No new capture, replay, build, device,
seed, code or timing changes. No other-family or route work.

`signal.alarm(115)` on main scans. `xcrun xctrace export <retained
recorder.trace> --xpath '/trace-toc/run[@number="1"]/data/table[@schema="…"]'`
to memory only, no `--output`, child limits 19–96 s. No new trace.
PIDs and launch loads 1/5/15; parent and export children listed together.

| Independent auditor | Load | Work |
|---|---|---|
|93759 / 93775|2.84/2.60/2.73; 2.72/2.58/2.72|schemas, TOCs, CSV, maps|
|93791 / 93834|2.69/2.58/2.71; 2.68/2.61/2.71|references, clocks, integrity, preliminary joins|
|93863 / 93864|4.05/2.99/2.85|endpoint intersections; driver path|
|93865 / 93883 / 93891|3.65/2.99/2.85; 3.75/3.07/2.88; 3.10/2.97/2.85|latency fields, partitions, full-stream exceptions|

All exited 0. Discard preliminary coarse uniqueness filter (excluded
11/16 singleton candidates). Auditor fitted even/odd ≥3-pass sequences
independently and resolved candidates at each endpoint, not by ordinal.
Auditor used **original XML only**, correctly leaving commit unknown
there. Their independent latency-anchor split equals the lead's direct
commit split. The commit interpretation below is the lead's additional
retained-table and installed-model review.

| Studio lead | Load | Work |
|---|---|---|
|93808 + 93819|2.66/2.59/2.71|multi-schema probe|
|93821 + 93833|2.68/2.61/2.71|R1 submission schema|
|93838 + 93847–49|3.06/2.70/2.74|R1 application/driver/error|
|93850 + 93859–62|3.32/2.81/2.78|O driver/application/submission/error|
|93866 + 93867–68|3.67/3.01/2.86|map hashes, IDs, submission ordering|
|93886 + 93889|3.20/2.99/2.85|driver event semantics|
|93900 + 93904–05|3.44/3.07/2.89|frame assignments|
|93922 / 93923|2.87/2.93/2.84; 2.88/2.93/2.84|cut assertion, unit check|
|93930 / 93931 + 93932–35|2.80/2.90/2.84|both endpoint P/E joins; native union, commit and per-flip splits|
|93954 + 93957/93979|2.84/2.92/2.85|exact set equality, PID, frame, generation, ordering|
|93991|2.98/2.95/2.86|raw examples, preceding Active end|

93808 exit 1 assumed a separate schema child on each combined XML
node; use individual exports only. 93922 exit 1 on the initial CSV
assertion (ms scaled as µs); corrected conversion ×1,000,000 ns/ms
before counting any holes. Other listed processes exited 0. GPU package
has no separate Info.plist at the probed path; rule hashes below.

## Verified

### Scope, identity and integrity first

Original Studio **lift** moving intervals only. R1 =
`psxrs-flmac-verify/build/play/20261213-051923-flmac-recorder-map`,
O = `psxrs-flmac-resources/build/play/20261213-180312-flmac-resources-observed`.
See [R1](FLMAC-RECORDER-MAP.md) and [O](FLMAC-RESOURCES.md) for
route, exclusions, profiler effects and warnings. No other gameplay,
movie, menu, stationary or build intervals added.

| Run 1 of each Metal System Trace | R1 | O |
|---|---:|---:|
|Attached PID / recorder TID hex|6915 / deb50c|50299 / f1685e|
|TOC Unix ms / duration s|1797157514249 / 7.021559|1797203342951 / 8.989453|
|CSV ordinal, 40 whole intervals each|8313–8352|8295–8334|
|Half-open trace ns|800225000…3737462000|867833000…3859072000|
|Mean wall ms / counted builds|73.431 / 0|74.781 / 0|
|Map version, rows|v1, 947194|v3-timed, 1871480|
|Excluded batch-zero D / final open batch|41 / 8217|43 / 11979|
|Encoder / GPU XML rows|43183 / 66049|57496 / 79598|
|Selected B inclusive|2978–4389|3954–5449|
|Unique matched buffers|1412/1412|1496/1496|
|P/E pairs / D|6608 / 119370|6855 / 129222|
|C calls / matching blits|8562 / 4646|8951 / 4812|
|All-depth player Active rows / outside selected buffers|26178 / 5489|27325 / 5806|

Map SHA-256 R1 `d41001442cf0db31051669ba5ce364d9a503918f9be793984515b53f28df78cb`,
O `bd85a4c5b1bf07a51ef80956e0990cd062bac1bfc117f45312b74ec4e77b5234`.
Both exact footers, lost=0, X=0, one D producer; no job overlap.
All XML references used resolved. `metal-command-buffer-error`
("Marks Metal command buffer error") zero exported rows both. Neither
that nor map loss counts certify no kdebug loss. No selected missing
encoder, duplicate buffer/encoder key, clipped Active row or tied
incoming buffer. Full-stream unmatched IDs retained below.

CSV bounds use trace epoch and previous/current end_ms. TOC ms
precision is not a nanosecond wall-clock calibration. Recorder clocks
use S wall estimates only to search, then require equal ordered
`vkCmdBeginRendering` counts on recorder thread and every Encoding
start/end inside corresponding P/E brackets. Independent fit using
608/608 and 805/800 even/odd sequences (broader interior selection
than original reports) gives trace minus map ns:

|Fit|R1|O|
|---|---|---|
|Even|−348725152542…−348725151251|−348561007334…−348561006042|
|Odd|−348725152583…−348725151251|−348561007333…−348561006042|
|Joint|−348725152542…−348725151251|−348561007333…−348561006042|

O even-only low misses two batches by 1 ns; use joint. Lead rebuilt
every ordered candidate from original P/E at both joint endpoints.
Same bijection and exact set equality to player recorder render buffers
with first Active in cut. Minimum Encoding margins from B / to next B,
ns low→high: R1 3125/18042 → 1834/19333, O 2958/11250 → 1667/12541.
Six reused Vulkan handles per cut; never join by handle. Ordinal B in
this run identifies one recording, not a Vulkan submit call.

### What the timestamps mean

Both TOCs Instruments **27.2 (27B52)**, macOS 27.2.1 (26B131), M2
Ultra. Reading Xcode 27.2 27B52, Instruments 27.2 bundle 64578.328.
Exact schema documentation and relevant fields:

* `metal-application-encoders-list`: “Denotes an a list of encoders
  created by the tracing Metal application.” `start` Creation and
  `duration` delimit each Encoding. Take min start to max end of
  **all** encoders on that buffer, including counter sample blits at
  both ends. Not last E, not the outer application lifetime.
* `metal-gpu-intervals`: “Denotes an interesting period of activity
  in the GPU.” Use PID, device, `cmdbuffer-id`, `encoder-id`, state
  Active, all depths. `start-latency` is “CPU to GPU Latency”.
* `metal-application-command-buffer-submissions`: “Marks Metal command
  buffer submissions”. `start` **Creation** (`start-time`), `duration`
  (`duration`), `event-type` CommandBufferSubmission, gpu, track-label,
  num-encoders, encoder-time, process, thread, event-icon, event-label
  (Note), encoder-time-label, frame-number, color, cmdbuffer-id.
  `encoder-time` is not the enclosing duration or a commit bracket.
* `metal-command-buffer-frame-assignment`: “Resolves Metal Command
  Buffer frame assignment”. `timestamp` is not the commit; use
  `commit-time` (“Commit Time”, uint64), PID, buffer ID, frame and
  `commit-id`. Raw trace-relative timestamps and durations here in
  **ns**, using integer XML values, not rounded `fmt` strings.
* `metal-application-intervals`: “Denotes an interesting period of
  activity in the Metal applications.” All 49557/66025 events Encoding.
  `metal-driver-intervals`: “Denotes an interesting period of activity
  in the Metal driver.” Driver Processing, not the app commit.

Installed `GPU.instrdst/Contents/Extensions/com.apple.metalsystrace-`
rule sets (`<component>.dtac/modeling-rules/rules-<number>.clp`):

```text
app 0004    50c5ac6693a8dc6e04cbf6bcc12a5986f1120874290d42e55fd99ad27edf992e
app 0005    bfe67606b094f09de2bb40ecc027ea20b1f6db77b811b91b0847bc2889e9f83f
common 0002 b259d392a29acdf51bf96f11b050bbfa68e6ee25641f6d2554fb493788f83638
gpu 0002    079e80f390ebfada0d75abd54e3b519475ae349a67595865f4dde02f770ed5ce
```

Common 0002:365–386 takes `CmdBufferCommitted` kdebug time `t` as
pending end and commit timestamp for ordinary Metal buffers; :614–631,
681–693,768–814 carry it to frame assignment. App 0004:243–266,
610–630 emits duration `t − creation` on this path. App 0005:102–134
keeps Metal 4 encoding duration separate from commit; never assume
the equality generically. GPU 0002:841,922,989,1056,1118,1280 includes
both commit- and scheduled-based latency paths. **These are related
derivations, not three independent clocks.** For every selected buffer
explicit commit-time equals submission start + duration and every
Active start minus its reported latency. Use the explicit event point,
not a latency proxy, interpolation or API interval. No unresolved
commit band on this trace's event definition; instrumentation latency
relative to physical handoff remains unmeasured.

Driver cross-check: `driver_settings.rs:31–37,105–107` MoltenVK
prefill and joined submits; `resources/command_joined.rs:111–165`
can group reservations. Retained patched `MVKQueue.mm:532–589` has
separate enqueue and `[mtlCmdBuff commit]`; one Vulkan submission
can involve multiple Metal commits. Neither `vkQueueSubmit` return,
reservation nor completion is identified by this marker.

### Coverage and examples

Full trace distinct player buffers (ID scoped to this trace/process):

| Measure | R1 | O |
|---|---:|---:|
|Encoder / Active / submission / frame assignment|6089 / 6112 / 6374 / 6375|8165 / 8187 / 8529 / 8529|
|Duplicate submission / player assignment IDs|0 / 0|0 / 0|
|Encoder without submission / reverse|0 / 285|0 / 364|
|Active without submission / reverse|2 / 264|3 / 345|
|Active without assignment|1|3|
|Assignment without submission / reverse|1 / 0|0 / 0|
|Shared assignment vs submission creation/commit/frame disagreements|0|0|
|Assignment commit later than first Active, all shared player IDs|0|0|

Active without assignment starts at trace 434725708 ns R1, and
382081708,382370500,382646041 O, outside cuts. Auditor found 1/3
startup IDs with inconsistent derived latency anchors. No imputation.
Selected IDs have no cross-PID collisions, zero missing, duplicate
or conflicting joins, one encoder thread each. All label prefilled
Queue 0-0, submission thread `gpu-submit`, type `Command Buffer`,
correct encoder count and frame, commit strictly increasing in B order.
`commit-id` is zero throughout selected sets, **not** a generation
key. No observed ID reuse there; reject repeated lifetimes rather
than infer a generation on another trace. GPU submission IDs are
many per buffer (2705/2891 of 2745/2931 in-cut player buffers had
multiple). No separate durable Vulkan queue handle or global queue
visibility inferred from labels.

Redacted decoded examples, raw ns. `CommandBufferSubmission`, Note
`Committed "vkBeginCommandBuffer (prefilled VkCommandBuffer) MTLCommandBuffer on Queue 0-0" with 5 encoders`.
No environment, device UUID or owner paths included.

|Field|R1|O|
|---|---:|---:|
|B / Metal frame|2978 / 55|3954 / 49|
|Buffer / first Active encoder|74724304224 / 74724304226|75260803336 / 75260803338|
|First Active GPU submission ID|1728391959|2264439687|
|Creation / duration|804623375 / 1096750|872394333 / 1093792|
|Encoding envelope|804631375…805705666|872403708…873470583|
|Prior player Active end|805111666|872900625|
|Commit / first Active|805720125 / 805875083|873488125 / 873658083|
|Precommit / committed post ns|14459 / 154958|17542 / 169958|

### Partitions

Half-open integer unions. Intersect all-depth player Active with cut,
merge overlapping/touching intervals, exclude leading/trailing uncovered
edges (R1 1.759041/0.223084, O 1.634083/0.164875 **ms total**).
Use internal holes ≥100 µs before clipping to CSV intervals. Require
unique next buffer and first Active over the entire trace. Every
selected buffer satisfies creation ≤ first Encoding ≤ last Encoding
end ≤ commit ≤ first Active. Minimum commit lead 74667/71792 ns.
No order violations discarded or clamped.

For `[a,b)` ending at that first Active, `p=max(a,last Encoding end)`.
Post is `[p,b)`. Intersect with times before and from commit, i.e.
split at `max(p,commit)` **after** ordering checks. In 61/64 holes
commit preceded the hole, hence no exposed precommit. Union per flip
then sum / **40**, not per matched hole. Same numbers at **both**
joint clock endpoints: only membership uses map offsets, not these
native differences. Counts are positive intersections, not additive.

|Count / ms per flip|R1|O|
|---|---:|---:|
|Player Active|29.848602|30.580672|
|All internal holes|23567 / 43.532770|24740 / 44.155329|
|≥100 µs|2144 / 40.905285|2301 / 41.171575|
|Unmatched first|544 / 11.889457|619 / 12.365880|
|Resumed selected|451 / 2.049302|516 / 2.226603|
|Resumed other|126 / 0.685724|112 / 0.592178|
|**Matched first**|**1023 / 26.280802**|**1054 / 25.986913**|
|Before envelope|43 / 0.325095|42 / 0.312222|
|During envelope|694 / 20.158998|696 / 19.988772|
|**After envelope**|**1023 / 5.796709**|**1054 / 5.685919**|
|After, before commit|962 / 1.131138|990 / 1.252874|
|After, committed|1023 / 4.665571|1054 / 4.433045|
|After, unknown commit|0 / 0|0 / 0|

R1 reproduces 26.281 = 0.325 + 20.159 + 5.797. Exact after ns
231868365 = 45245534 + 186622831; O 227436766 = 50114963 +
177321803. **Outside** matched-first scope 1121/1247 holes remain
unattributed, 14.624484/15.184662 ms per flip. Same-immediately-prior
buffer 576/625 is a subset of resumptions. Prior work or other
buffers can cover unclipped intervals: naive last Encoding→commit
sums 9.220668/10.143929 and commit→Active 5.489953/5.583245 are
not the clipped partition.

Per-flip clipped unions in CSV order, µs rounded individually,
identical at both offsets; totals use ns before rounding:

```text
R1 pre
850 775 753 741 724 706 556 779 890 708
1247 974 1620 1567 1283 1370 1605 1164 884 1115
1760 1307 1580 1866 1436 1425 1469 833 1053 987
1180 1141 1083 1155 1030 1264 1154 898 1188 1126
R1 committed
3486 4395 4179 3506 4544 4217 4355 3664 3930 4340
4115 4854 4950 4688 4691 4992 5055 5309 4299 4173
4259 4247 4278 4188 4899 4901 5275 4840 5780 5051
5610 5063 5379 4868 4794 5423 5022 5251 5154 4596
O pre
633 922 949 1051 2038 2557 2164 1715 1555 1445
1887 2490 2235 1885 1536 1183 1282 951 1207 992
912 923 1020 880 1042 843 1045 953 992 1015
1123 1319 955 797 961 965 1026 1031 804 833
O committed
4356 4894 4610 4412 4888 4424 4088 4699 4619 4388
3917 3993 4399 4840 4135 4281 4521 4364 4140 4531
4148 4543 4385 4056 4216 4539 5117 4666 4204 4127
4269 4632 4330 4282 4603 5059 4243 4153 4610 4636
```

**Overlapping evidence**, ms/flip. Other/unassigned Active intersects
matched holes 0.471029/0.183696, post 0.137228/0.024554, committed
post 0.118968/0.021593. No other player queue established by the
prefilled labels. Absent rows do not imply a globally idle GPU.
Auditor: later application Encoding overlaps post 3.109054/3.175646;
any-batch proven draw backlog at low→high 5.037372→5.036940 R1,
5.079311→5.078503 O. These can be later buffers. Using last E.after
instead of the whole Encoding envelope inflates post by 0.267–0.289
and 0.250–0.273. No overlap is an additional budget.

## Unproven

Ranked next explanations to test, not causal findings:

1. **Committed driver processing or scheduling delay.** Largest side
   of this split. Falsify a driver-processing explanation if verified
   driver completion precedes most of the clipped interval; scheduling
   remains distinct. Require buffer-specific events, not label proximity.
2. **Dependency or prior queue work blocks eligibility.** Falsify if
   exact predecessor, signal/wait and residency evidence shows the
   buffer eligible throughout. No basis to omit a wait.
3. **Host handoff or joined reservation delay.** Only the precommit
   portion can directly contain this buffer's uncommitted hold.
   Falsify if reserve/dequeue/API brackets show immediate handoff or
   work already occurs in the driver. Running samples are not waits.
4. **External interference.** Observed direct occupancy is small.
   Falsify direct displacement where complete cross-queue coverage
   shows no competing work. Indirect bandwidth, power and scheduler
   effects remain unmeasured.
5. **Trace bias or incomplete attribution.** Test against independent
   clock/coverage and comparable uninstrumented work. Missing events,
   startup anomalies and profiler cost preclude generalization.

For review only: next evidence would be a proven buffer-to-driver
processing, scheduled/eligible and prerequisite chain, with unknowns
where links fail. If unavailable, minimum additional evidence is a
generation-keyed reservation/dequeue/Vulkan submit bracket linked to
the same Metal buffer, plus scheduled and dependency-ready timestamps.
The recovered event does not require a new capture merely to timestamp
commit. No other-family study started. No savings or FPS inference.

## Slips

None. Failed read-only probes and discarded intermediate fits above.

## Questions

None.
