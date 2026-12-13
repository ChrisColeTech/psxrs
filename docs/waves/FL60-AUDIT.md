# W-FL60-AUDIT — Windows First Light, CUSA00575, lift

Plan (2026-12-13): freeze `aa71eb45`, compare its code and tests with Windows run
records, CI, `fd2a581f` and the Mac checkpoints including `7d258992`. Reconcile
claims by revision and workload, trace independent failure mechanisms, rank
falsifiers and give the lead gated follow-up briefs. Only expected file:
`docs/waves/FL60-AUDIT.md`. Read-only audit; no implementation or runtime grant.

Send-back scope (`8eb04b5c`): refresh remote and CI state, separate the
line-125 fault tree from sibling risks, verify Windows GDS fixtures, command
filters and diagnostic coverage on base versus `fd2a581f`, and specify
workload acceptance. Extended to shared command-thread stop/idle accounting
and old-ticket proxy ordering, in coordination with Studio. Same document
only; static review, no runtime grant.

## Decision and evidence boundaries

**Review the ownership correction before another launch. Keep the crash open.**
The base can drop a buffer owner while commands still name the buffer. The
unmerged correction has CPU evidence; the fault logs establish use, not eviction.
There is also an independently explainable CI race. Neither a green rerun nor a
successful intro qualifies the branch for speed testing. For performance, start
with the **producer of whole-wave work and the repeatable late neon hitch**,
alongside walking's draw preparation. Do not start by moving a release word.

Read with [protocol](../04-DELEGATION-PROTOCOL.md), [Windows ledger](../05-LEDGER.md)
§W-FL60 and W-FLWIN, [Mac ledger](../14-MACOS-LEDGER.md), docs/00 §§1–5,
docs/01 §2 X9, docs/02 §§2.5–6 (architecture, not timing or a console oracle).
All default code references are `aa71eb45`. Short paths: P = `crates/gpu/src/services/platform`,
G = its parent, E = `G/executor`, R = `G/renderer`, L = `crates/build/src/cli/lift_run`,
T = `L/lift_protocol`, O = `crates/os/src/services/platform`. File stems below
mean `.rs` unless otherwise indicated. Line references stay pinned to the named tree.

* B = [FLWIN-BASE](FLWIN-BASE.md), W = [FL60-WATCH](FL60-WATCH.md),
  Rpt = `git show fd2a581f:docs/waves/FL60-RETIRE.md` (line numbers below).
  **The file exists on base**, ending at the earlier `8f599853` coverage
  checkpoint (merge base). The later sections and their code are separate.
  [WAIT-FL](WAIT-FL.md) is a displacement control, not a Windows trace.
* Times like 191400 identify `D:\Projects\psxrs-fl60\build\play\20261212-HHMMSS-*`
  (Dec 13 for 00–06). Unless specified: `player.out.txt` for queue observations,
  `steps.jsonl`, `report.json`, `frames.csv` for timing. Rechecked selected
  records in place; visuals, PIDs, driver events and historical test results
  below are prior reviewers' evidence. No new window observation.
* Use the **issuing revision** for evidence, not the date of its write-up.
  `60a03ee5` retry2 used retained A `d5293fbf` and B `1312f833` hosts,
  image `f3bb72d8`, not a relink of `aa71eb45`, `6bfc5cb8` or `948b284e`.
  Rpt 1116–54, 1346–66 for pins. Mac-derived changes on base lack a Windows
  movement comparison on this exact combination. Both development branches
  reached `aa71eb45`; `gh run view 49105174709` confirms success there
  for check, macos, launcher and launcher-macos. Send-back remote check
  (`git ls-remote --heads origin`, not cached tracking refs): `macos`
  at `aa71eb45`, `gameplay-60fps` now `de1086cc` (only docs/05 changed
  since base); recorder-map and stage-reads retired, merged changes remain.
  RETIRE `fd2a581f`, flmac-audit `23015eeb`, descriptor-plan/verify,
  swizzle, flight-wip, key-reuse and issref-item6-wip remain separate.

### Evidence matrix

| Track | Established / corrected | Still open or not established |
|---|---|---|
| D/X loss | [FLWIN](FLWIN.md) original invalid doubles/access violation and multi-section import stop corrected; B:798–822 corrects [FLWIN-REF](FLWIN-REF.md):1662–72's completion inference. | Different recurrent NVIDIA −4; 183605, 191400, 223551, 061555. No frequency estimate from selected stops. Crossing patch and observer only on RETIRE. |
| H/Q progress | B:590–708,1193–1303,1513–36: first missed status enforcement, runtime join/logging, translated clock cancellation and `7b9d72e1` particle cancellation. Later default and two-slot exits succeeded (ledger:410–424). | Multi-second gaps, strict capture-boundary recovery and interrupted close paths. `034900c4` offline only for triggering case. |
| V picture | [FLWIN-PIC](FLWIN-PIC.md) P3–4 and ledger W-FLWIN: Windows device-write registration took 64,130 stale stream uses to zero; detached/black face corrected, warm torch light plausible. `fb15232e` guards kept planning through recording; W:527–559 device `[7,7,99]`, 60 sentinels both paths. | B-only wedge, glow/border fidelity and moving texture/geometry byte freshness; device fixture did not force original interleaving. |
| Wk/N/T movement | Prompt, booth translation, Circle, canoe rack, ESCAPE DOCKS, neutral right stick and releases corroborated in W:566–607 and Rpt:1384–1418. | Both rates and tails fail; objective completion, long traversal, keyboard/physical and audible play not proved by pad injection. |
| Lk reads | Flat grouping merged; `e1b98ad7` forwarding CPU gain. Rpt:864–1098 look attribution and `09d7abde` push changes off base. | Neither grouping nor push has a valid gameplay speed delta. No cross-draw shortcut. |
| C/G ordering and gaps | Base has retire classification, `a1b44b4f` fault retention, opt-in checked **host** publication. [WAIT-FL](WAIT-FL.md):97–185,246–255 and FLWIN-REF R1/R2/R4 negative controls. | Windows queue coverage, dependency slack, per-kernel execution and displacement unknown. No queued-release device run. |
| Pp/S cold and non-movement | Discovery and warm records allow progress; [FLWIN-STALL](FLWIN-STALL.md):97–190 and [FLWIN-BACK](FLWIN-BACK.md) reduced selected import, upload and shot costs. | First-use builds, splash/loading, cutscene and no-submit stalls remain. Discovery is not strict qualification. |
| A/K comparisons | Ledger:410–424, W:18–49,144–214,281–314, Rpt:1154–1288,1346–1465. | Frames-ahead A1 stayed in glare, B1 moved; original WATCH B late; revised A1 lost; push qualification sleep/disconnect/guard then retry2 B1 lost. No quartet. |
| I CI | [49103314984](https://github.com/ChrisColeTech/psxrs/actions/runs/49103314984) `65329fe1`: macos failed, other three green. [49105174709](https://github.com/ChrisColeTech/psxrs/actions/runs/49105174709) all four green. | Only `docs/05-LEDGER.md` differs. Shared lender/test contract unresolved. |
| U/Z shared shutdown and proofs | Static: stop can erase a running frame's count; old fence waits resolve the current proxy first. History lock correction is on base. | No title correlation. Idle policy and error delivery need explicit tests. Pending joined proxy is not the Windows NVIDIA policy. Coordinate both with Studio. |
| J/M/F/O integration | Shared history, specialization, kept hits and fixed-width reads landed. [FLWIN-MOVIE](FLWIN-MOVIE.md):94–135 decoded both films. | Windows combo, Mac-only experiments, GDS fixture, software FMA fallback and A/V evidence below. |

### Independent re-reduction (not new runs)

Read CSV named columns, drop blank intervals. Harness end seconds =
`(start_unix_ms + end_ms)/1000 - report.spawned_unix`; keep **both ends**
within acknowledged `ctl` time +[2,11] for each 12 s hold, per
`scripts/play_fl60_legs.py:16–74`. Example 060813 `steps.jsonl:1472,1563`
358.73 and 381.56, CSV start 1797160094967, spawn 1797160093.8457453.
Shown = front accepted-present deltas over their own samples, not scan-out
or per-present latency. Rates and p95/p99 from W and Rpt:1399–1417,
counts/maxima independently from CSV. These are observations, **not pairs**.

| run / leg | guest n / Hz | shown Hz | guest p95 / p99 / max ms | >100 / >250 ms |
|---|---:|---:|---:|---:|
|225753 02 walk|156 / 17.35|17.32|64.63 / 73.61 / 83.09|0 / 0|
|225753 02 neon|73 / 8.21|7.89|202.12 / 275.25 / 275.25|62 / 1|
|060019 02 B walk|161 / 18.071|17.917|59.066 / 62.988 / 82.665|0 / 0|
|060019 02 B neon|73 / 8.213|7.887|204.425 / 266.816 / 266.816|58 / 1|
|060813 04 A1 walk|177 / 19.759|20.000|55.361 / 57.675 / 74.515|0 / 0|
|060813 04 A1 neon|83 / 9.337|9.014|175.855 / 236.142 / 236.142|40 / 0|

At 060813 even the mean needs ~50.61 → 16.67 ms walking and ~107.10 →
16.67 neon (67% / 84% cuts). Do not normalize from `78774cb75`'s 41.68 Hz:
B:73–96 shows ~1,058 draws, light HUD/camera, not travel. Adjacent 060813
groups `player.out:4878,4899–4911;5018,5039–5051` have ~3,581/3,968 draws
per present (651,673/182 and 361,108/91), ~52.9/107.2 ms measured submit
work per present. At those counts even an entire 16.67 ms serial stage
could spend only 4.66/4.20 µs per draw **before** dispatches. These wider
groups straddle boundaries. Host samples, device times and parallel workers
are neither exclusive nor additive.

**New discriminator for warm tails.** Sort each cut by `interval_ms`. In
060813 walk fastest floor(n/2) vs slowest floor(n/5) means: 47.45/55.38 ms,
programs 18.53/25.42, looks 20.05/20.73, batch waits 6.89/6.38, descriptor
MB 1.344/1.525. Neon 91.66/150.64, programs 31.00/41.37, looks 23.71/30.30,
batch waits 9.99/11.34, submits 7.56/8.81. No builds. Descriptive sorting,
not a regression model. For neon, the **largest** interval and a **later**
large texture read repeat even across different diagnostic settings:

| run | max ends s into hold / ms | submits / batch wait ms | descriptor MB / texture MB | later 14.9 MB texture row: end s / interval ms |
|---|---:|---:|---:|---:|
|225753|8.85 / 275|10 / 8.4|2.30 / 0.40|9.44 / 242|
|003443|9.04 / 264|9 / 4.8|2.29 / 0.40|9.61 / 238|
|005157|8.97 / 268|9 / 4.3|2.27 / 0.40|9.56 / 245|
|060019|8.83 / 267|10 / 4.5|2.30 / 0.40|9.54 / 241|
|060813|7.91 / 236|10 / 5.6|2.31 / 0.40|8.42 / 216|

Thus align by scene/work sequence, not second alone. The later CSV charge
cannot by itself explain the earlier maximum; check asynchronous attribution.
Independent check of Rpt:105–152,319–353,785–831: sum `Direct;ReleaseMem`
wait ns (fourth numeric field) by completion in the specified 35 whole
250 ms buckets and count flip **ends** there. 231644/234040/003443 =
1683.9926/1637.0857/1600.2637 ms, 111/100/91 calls, 73/68/70 ends.
In 003443, successive five-bucket (1.25 s) sums ms / ends:
289.7/12, 262.6/10, 216.2/9, 232.8/10, 224.6/11, **182.2/7**, 192.2/11.
Low throughput does not require a peak in aggregate release wait. Calls
straddle edges; no per-frame attribution from this.

## Ranked differential

Each numbered entry is a separate candidate, ranked within its issue.
H/M/L = confidence in that mechanism **for the named observation**; test
priority also considers consequence. Evidence then counterweight; `→` gives
a discriminating prediction and conditional remedy. Without that signature,
reject or downrank that mechanism, not the symptom. Each section's gate
applies to **all** its entries plus the common gates at the end.

### D — recurring intro device loss, cause open

Rechecked 061555:319–383,997 vs 223551 queues 16817–20: same 68/4/13/5
binding counts, IPs `201795880` vs `201756520`, unexecuted words 1314 vs
3053. Independently reproduced Rpt:1424–45: strip each binding line,
replace only `pipeline 0x[0-9a-f]+` with `pipeline`, LF join, 38 rows
each, SHA256 `dfe0f17b5874702eecfc6946e50fa68e8d031434501a982e4db898beb7524322`.
Raw player SHA256 prefixes `379fef50` vs `a643e0b1` match the reports.
The 68 include a tail of `929b8015`;
only 19 distinct consecutive entries printed there. Binding changes are
not draw counts. P/resources/fence_state::poll, P/in_flight::bound and
B:798–822 invalidate “finished”. R/bound_buffer::copied → E/deferred_carry::
device_before → P/wave_flight::before_host → P/wave_stream_writes:33,62,132:
zero records at `0x868020000` can probe one byte and retire **all** on a
hazard. This is a reporting site, not proof of an illegal write, shader
instruction or the earlier 1 MiB crossing. 191400 V#7 is a different observer.

1. **M — crossing owner expires.** P/wave_memory_straddle:51–64 and
   P/render/guest_import:41–54,102–105 permit it; 191400:634,685 uses
   `0x42281bc1450+33024` twice. No replacement logged → X trace must
   show last owner displaced before positive completion; retain per X.
2. **M — wrong dispatch input despite a live buffer.** Rpt:1548–88
   has eight kept reads and only 8/68 preceding dispatches detailed;
   P/wave_lane_kept::find checks tracked writes. W's lock fix predates
   B1 and sampled intersections show no stale hit → record **all** 68+4
   ordered stores, copies and generations; first stale reuse versus a
   same-point fresh copy calls for corrected spans/invalidation, not a flush.
3. **M — bad producer output consumed by a skinned draw.** B:982–1000
   ten skinned draws, 32/32 and 25/25 stream reaches inside, not shader
   index proofs. Earlier acceptance does not exonerate compute → correlate
   `506f6d8a`/`fb2b730d` storage, indices and transformed vertices with
   final producer, including second batch. Fix first out-of-range or
   visibility mismatch; normal inputs lower this rank.
4. **L–M — reuse of a command, descriptor or scratch generation.**
   191400 /943 after /941–942, Rpt:1590–1610; P/render/descriptor_arena::
   allocate and P/resources/command_submit::wait_sent constrain reuse.
   No duplicate live sets demonstrated → match reset to actual successful
   generation, not readiness; quarantine any unproved reset/error reuse.
5. **L — shader/driver fault independent of reuse.** 153/4101 and 141
   after B1, unknown IP precision 0x10; clean serialized 191751 and
   settled 223956 perturb timing. Rpt:1611–18 argues against image
   specialization. → Correlate device-fault VA to retained pipeline and
   validate identical inputs in isolated readback. Fix invalid lowering or
   isolate a driver reproducer only if it fails with valid lifetimes.

Gate: causal failing fixture or matched loss with a violated invariant,
corrected readback and unchanged-work normal batching; report exposure
counts by bus and revision, not “fixed” from one non-loss. Even 29
independent clean exposures would only put a one-sided 95% binomial upper
bound near 9.8%; historical ~1/10 is not a measured current probability
or permission for repeated launches.

### X — import lifetime and diagnostic coverage (real base defect, exposure unknown)

1. **H — same aligned low, wider reach.** Base inserts over a sole Arc
   (`straddle`, 64 KiB alignment); `6bfc5cb8` weak witness failed before,
   passed after. Covering imports can mask it → force narrow then wide,
   open and sent; hold replaced entry through full successful retirement.
2. **H — capacity eviction.** `LANE_STRADDLES` 64, base clears even
   before fallible import; no census in either loss → fill to limit,
   fail the next import then succeed. Preserve old map on failure and
   move displaced map to pending on success; measure peak retained bytes.
3. **M — plan changes between validation and recording.** P/wave_lane:
   125–159 calls `copies` before `straddles`; P/wave_lane_places:69–92,
   144–164 recomputes choices. P/wave_lane_coverage::check catches short
   slots, not all cross-binding aliases → cause turnover after a direct
   fit, compare copied mask, alias refusal and capacity. Finalize map
   first as on RETIRE; require identical proof and recorded locations.
4. **L–M — false exposure or false negative in the observer.** `948b284e`
   P/wave_crossings::used finds the first containing matching handle;
   `sent` stamps only still-live entries, `displaced` counts since full,
   not since successful oldest reclaim. `wave_lane_record:133` passes
   logical bytes. Retention counter reflects `busy`, not observed Drop.
   → Replay overlapping shared owners, transfer-only, pre-send eviction,
   oldest, remap and failed waits. Join use ID to eventual submit,
   completion and final drop if ambiguous; missing coverage is unknown.

**Transfer coverage at `fd2a581f` only.** Yes, a run with no dispatch can
reach `used_import`. R/execution:53–57 `after_dispatches` drains binds
and calls R/compute_wave_writes:128–151 `after` with a queued write.
It needs a runner; GDS needs no prior dispatch. The separate ahead path
is R/compute_lane_labels:24–42 `land_reached` for a pending label near
known read-only use. The six call sites in P are:

* `wave_queued:41–69` `WaveRunner::{label,label_ahead}` → `word` after
  update (4 bytes); `:76–99` `copy` after DMA, both source and target.
  Ordinary label and copy need `follows()` (open dispatch or earlier
  sent run, `wave_stream:103–114`); `label_ahead` can start work.
* `wave_gds:23–99` `WaveRunner::gds`, In source and Out target after
  recording. Fill has no guest import. Refused operations don't count.
* `wave_lane_record::record:128–136` direct bindings after dispatch only. Scratch
  `wave_lane_copies::{copy_in,copy_back}` at :62,104 have no hook;
  `wave_lane_kept:121–134` → `wave_memory_reach:131–144` walks ordinary
  pieces, not the straddle map. A kept hit need not copy again.

Recording is not a counter increment. `wave_memory:112–118` prefers a
single piece, then an existing crossing; `reach` imports pieces, not new
crossings. `wave_crossings:53–55,125–148` silently ignores unmatched
handle/range pairs, including ordinary transfers. Matching a shared handle
does not identify the owner used. No kind breakdown; zero `gaps` cannot
prove every transfer was observed. `wave_stream:107–108,122–146,177–197`
counts begun/sent work without needing a dispatch; successful handoff
stamps still-live uses, not device completion. Force crossing-spanning
DMA/GDS after lane installation, plus a piece-only negative control and
pre-send displacement; compare recorder-side expected matches to trace.
Do not require a naturally aligned label to cross a piece boundary.
`wave_crossing_report:14–79` samples milestones and reports on Drop;
a fatal exit can omit the final totals. The 64-detail limit
(`crates/gpu/src/constants/overlap.rs:14`) is not a full use history.

Gate: review `6bfc5cb8` separately from `948b284e`. Rpt:1632–48,1681–1712
and `fd2a581f` P/tests/wave_memory_straddle and P/wave_stream_owners::drain test
policy, not actual VkBuffer survival. Require unchanged ordering/error
semantics, live owner through last wait, bounded high water, validation
and sentinels. Enabled trace must show relevant uses, no gaps, and
complete interval through the event; no turnover **and no replacement**
then excludes this eviction for that interval only. `strong > 1` at
eviction alone does not prove other owners live until completion.

### H — apparent hangs, status and presentation watchdog

1. **H for retry1 — observation blind spot.** 055256 status 488 at
   +19.53 through +23.16, capture +23.41, expiry +23.53, final metrics
   520. `scripts/play_supervise.py:45–70` needs fresh accepted presents;
   no actual timely reply proved. → Reproduce with a scripted pipe and
   delayed fresh/stale/late status. Retain `034900c4` pre-shot poll only
   inside remaining budget; retry2 never exercised it (Rpt:1302–44,1384).
2. **M — true scheduler starvation.** B:609–620 4.867/7.566 s gaps,
   4.446 s usleep, CPU 63–86% beside clippy; 055256 had no such recorded
   heavy gate. → Align runnable delays of guest, control thread and
   workers to gaps. Bound oversubscribed work only if ready-but-unscheduled.
3. **M — no producer progress.** [FLWIN-BACK](FLWIN-BACK.md) `base-1`
   hung at 96 s on conditions; ledger reports 7.1/9.7 s no submissions.
   No stacks proving one cause. → Sample guest PCs, condition owners,
   E/lander::serve and queued/ended counters on first stall; repair
   missing signal only with a stationary dependency chain and live host.
   In `player.out.txt` for 191400/223551/225753/055256/060019/060813/
   061555 I counted 11/11/48/9/47/55/9 F6 condition waits over 5 s.
   Each run names nine distinct condition objects; all logged mutex
   words zero, only one changed sequence (060019), no slow mutex lines.
   `crates/build/src/lift/runner_transport_c/sync.rs:85–93` logs once
   after sleeping, before rechecking the sequence. Even the successful
   060813 has these warnings (:5062–63); test signal timing with
   `round_trip/cond_races` and teardown, not a count threshold.
4. **M — real long frame.** 055256 CSV intro maxima 3754.29 and
   2591.10 ms, former 497.69 reads, 0.05 batch waits, no pipelines;
   B:1417–24 instead found 3815.9 ms builds. → Partition by S/Pp,
   driver responses and status latency. Fix measured blocking stage;
   fatal signature or reset routes to D even during a shot.
5. **H for 010916 only — suspended process/session.** Rpt:1154–1222
   System Idle 42, disconnected desktop before retry, absent on retry2.
   → Correlate power/session and monotonic discontinuities; invalidate
   affected arms, use scoped awake preflight, never extend a deadline.

Gate: fail on first missed established status, invalid/decreasing reply,
stopped process, fatal or 4 s without accepted progress including capture.
`scripts/test_play_supervise.py` late/blocked/concurrent cases, one quit,
no resurrection; actual near-edge response remains unverified until seen.

### Q — shutdown, lost evidence and label cancellation

1. **H historically — guest spin after producer stop.** B:1193–1207
   `14018de50` polling `+1b88`, detach +70 ms, fatal +20.031 s.
   B:1246–1303 translated clock-loop stops and later success weaken
   recurrence → force stop inside a non-import loop, verify safe-point
   cancellation without advancing guest time or labels.
2. **H historically — host particle join.** `210025` detached +83 ms,
   runtime deadline +20020; L/frames_ahead/particles::join polls previous
   target, B:1513–36 red fixture then `7b9d72e1`. Clean booth-two did
   not prove quit during that exact wait → synchronize quit on blocked
   N−2 rotation and require T/slot_hooks::answer to halt, label intact.
3. **M — detach versus worker/log race.** B:632–654 opening-only 437 B;
   `cli/play/run/host::close_ready` now checks both, later logs complete.
   → Delay each independently, inject dual errors; preserve final log and
   both outcomes with message pump live, report actual pending stage.
4. **L–M — command/recorder close cycle on failure.** 061555 pipe 109
   and cleanup deadline followed fatal loss, not proof of ordinary
   deadlock. `380241a4` P/in_flight_history::sent moved polls outside
   mutex; `b0ce657e` proposed joined cycle not established on Windows.
   → Force failed handoff while draining, index by thread ID and fence
   generation. Remove only proven lock inversion, retain failed owners.
   See U/Z for two independent shared-code findings.

Gate: CPU `clock_loop`, `close_interrupts_a_pending_particle_join`, slot
and history fault tests plus actual normal and interrupted exits, detached
and DestroyWindow observed, final lift status, no leaked PID. Keep F6 raw:
B:691–702,999 and `crates/build/src/lift/runner_transport_c/relock.rs`
classify same-thread EDEADLK → successful release → EPERM, not successful
double unlock. Probe `runner_relock` 2 paired/5 raw; 060019/060813
8916/9427 paired, zero unpaired. No observed current ownership failure;
any unpaired event reopens with thread, object, epoch, PCs and intervening
wait/reuse, never by changing guest return codes or hiding faults.

### U — shared command-thread shutdown, accounting and idle work

Studio referral, independently traced on `aa71eb45` (same command-thread
files at `fd2a581f`). Here CT = G/command_thread, CQ = G/command_thread/queue.
**Confirmed invariant failure under a legal schedule; no recorded First
Light stop proves this schedule.** L/graphics:69–80 publishes stop and
closing, then joins via L/graphics/queue:97–102 **before** host close.
L/graphics/host_calls:30–49 can queue a present frame with both attachments;
inline and unattached paths do not. R/recorder:116 also queues frames;
P/lent_memory:163–170 normally drains before stop. Do not infer one
worker's exposure from another's name or from the CI refusal.

1. **H static — running frame loses its count.** CT:60–69 pops the
   frame, leaving it counted. Stop at :166–178 sets stopped and calls
   CQ:59–63, adding only queued jobs to `ended` but setting **all**
   `frames` to zero. CT:79–83 then subtracts one. G/tests/command_thread:
   178–217 instead blocks a plain job with a frame still queued. →
   Gate a running `push_frame`, enqueue mixed jobs, observe stopped under
   lock, then release. Require one outstanding frame before release,
   zero after, `ended == queued`, no queued side effects. Subtract just
   discarded frame flags, preserving the active one; saturation hides it.
2. **H conditional — failure evidence lost or state corrupted.** The
   subtraction is outside `catch_unwind` and before `record`/notify;
   CT:176–178 ignores the join result. With overflow checks, expect a
   worker panic and poisoned lock instead of the real job error; ordinary
   unchecked release wraps to `usize::MAX` on success (Cargo.toml:31–32
   sets debug info only). CQ:67–87 resets counts on failure and rejects
   stopped calls, so wrap alone does **not** imply an infinite frame wait.
   → Repeat U1 returning an injected error with hook registered. Observe
   join outcome and queue before Drop; retain first error once and wake
   waiters. Surface unexpected worker failure independently of job failure.
3. **H selection, M consequence — stop manufactures an idle transition.**
   CT:72–78 checks empty and successful job, not stopped. CQ:48–54
   describes normal dry-queue semantics; G/tests/command_thread:219–247
   requires idle before normal drain. L/graphics/host_calls:75–85 can
   land deferred writes and deliver events, not merely sample counters.
   → Block a **non-frame** job, stop with a queued successor, release it.
   Count idle entry, labels, events and errors against normal drain and
   failed job controls. Define stop policy with Studio: prevent new idle
   selection after cancellation unless final landing is required; then
   explicitly order and prove that landing before detach. Never silently
   lose required writes or publish canceled work.
4. **M — already selected idle delays close.** CT:73–78 clones under
   lock, invokes outside it; :166–178 joins without interrupting an active
   callback. A selection guard alone cannot retract it. No blocked idle
   stack from `210025` (Q points elsewhere). → Stop after idle entry,
   hold its simulated proof, verify join remains pending and registry
   stays valid. Release success/error separately; require bounded teardown,
   no double delivery. Add cancellation at a safe wait boundary only
   where landing semantics allow it, never detach a live worker.

Gate: deterministic channels, bounded external timeout and explicit
worker result, debug and release, frame/plain × queued/empty × success/
failure, repeated stop, ordinary drain, failure hook and lifecycle status.
Require actual stopped state, not the existing 50 ms sleep. Verify title
exposure separately by worker ID, running flag, idle phase and close epoch.

### Z — old completion ticket waits on a newer joined proxy

Studio referral; also noted at `b0ce657e`. Paths here under P/resources
unless qualified. Same `completion`, `fence_state`, `command_handoff`
and `command_joined` on both reviewed trees. **Ordering confirmed; neither
a title deadlock nor wrong-generation GPU success established.**
P/context:137–140 → P/driver_settings:100–107 selects joining only for
MoltenVK. `command_handoff:123–139` calls `joining()` only then. Normal
Windows NVIDIA uses `apart`; `send_held` alone does not select joining.

1. **H static — unrelated pending proxy blocks an old wait.** Complete
   F:n, rearm n+1, set Pending. G/completion:34–38 forwards n;
   `completion:82–89,114–122` holds state while `proxy()` waits, before
   `fence_state:97–111` can skip the closure. `tests/overlap_fences:4–22`
   and `tests/fence_generations:49–76` test inner State only.
   → Hold assignment with a latch and
   require old wait to finish before release, current wait still pending.
   Resolve proxy lazily inside the validated wait closure, preserving
   failed-before-completed precedence and reset exclusion.
2. **M — deferred label amplifies delay.** E/deferred:63–75,90–101
   retains `batch.after(runs)` (P/wave_flight:110–116 clones `last`)
   and waits with entries held; G/completion:
   53–66 waits earlier first. A clone can outlive slot reuse; no such
   serial pair logged. `command_submit:57–65` normally checks its own
   handoff first. → Delay a cloned earlier proof until rearm, then query
   an overlapping label. If only the old proof stalls, fix Z1 and keep
   ordered landing; if the current batch remains pending, that wait is real.
3. **M — secondary poll convoy, not the former history cycle.**
   `completion:151–174` snapshots proxy without the condition wait but
   locks state first. A waiter in Z1 can block even an old `is_done`.
   `380241a4` P/in_flight_history:11–54 now polls outside history;
   `command_joined:171–177` assigns via `joined_to` without taking
   fence state. → Pause assignment, run poll and history confirmation
   concurrently. Require confirmation independent of poll; after Z1,
   no old-only convoy. Investigate a remaining cycle only with lock edges.
4. **L for permanent hang — missing assignment or submit stall.**
   `command_waiters:27–41` wakes and `command_joined:114–123` expedites
   held work. Even failed submission normally reaches assignment after
   :158–176; failed channel send falls back to `alone` (handoff:144–148).
   → Inject delayed submit, normal rejection and interrupted submitter
   separately. Track reservation→assignment→answer; on demonstrated
   orphan, guarantee explicit failed resolution and retain owners, never
   turn a failed or empty replacement submission into success.

Gate: test the **outer** wait and poll, joined and apart, old/current/
future, signalled, pending and sticky failed owner. `tests/fence_generations:
26–47` deliberately rejects even an old proof after owner failure. No
recursive wait or newer fence query on completed healthy old serial;
no early success for current. Verify actual joined and apart readback
(`tests/command_joined:31–58` forces both) and Studio's MoltenVK
coverage. No Windows performance or crash attribution from this defect.

### V — stale or missing rendering and endpoint wedge

1. **M — stale skinned/particle data.** W:410–419 `222804` 032 bright
   ROI 28,393 vs 459 at 031; W:431–484 describes reproducible old
   generation race, not this draw. No wedge at 225753 is sparse evidence.
   → Trace vertex/index and interior-store versions through the first
   divergent primitive. Keep guarded plans; repair any uncovered alias.
2. **M — missed texture or buffer invalidation.** FLWIN-PIC:172–183
   check too slow past loading; G/watch_check::skips and R/sources::
   unchanged can legitimately skip. 181559:613–614 has 17,181 texture
   and 64,767 stream skips, **not** checked equal. → Bounded same-point
   differential on moving uses including patched ranges, device writes
   and remaps. Repair first wrong stamp or patch boundary, preserve
   unknown → read. Never use a later host snapshot as oracle.
3. **M–L — view/format or render-target reuse.** R/request_reads:51–57
   selects sampled target vs kept; P/render/textures::kept_image and
   `ce570876` affect integrated replay, not cause of older wedge.
   → If bytes match, compare image identity, swizzle, mip, layout,
   depth and shader variant before first bad pass; fix key/lease lifetime
   only on mismatch. `kept_texture_device` tests identity, not scene.
4. **M–L — effect or capture phase rather than stale bytes.** W:413–419
   4.14 s between shots, no simultaneous 032 window; later 225753 ROI
   2,349 concentrated near character with red border/magenta glow.
   → Separate visual grant for bracketing, frame-linked game and owned
   PrintWindow samples; compare identical motion and effect age. If
   window differs fix capture/present; if both show it verify clip and
   blend outputs before calling it intended. No color suppression.

Gate: matched first-use and reuse pictures through face, hair, dock
lettering, rails, booth and rack; sampled byte **denominators** and zero
disagreements, exact mutation and pixel fixtures. 031 alone cannot clear
032. Keep extra captures out of timing windows.

### Wk — walking throughput

1. **H cost, M limiter — first-pass looks.** Rpt:968–996 `005157`
   489,456 batches / 5,923,498 members, 10.631 ms/flip, but this worker
   overlaps binds. → Measure input age and downstream empty time around
   R/look_batch::batch. If binds starve behind it, apply Lk; if queued
   continuously, improve the downstream stage first.
2. **M–H — draw program/descriptor work.** 060813 walk tail split
   above, R/stages::load and R/stage_second::descriptor reread mutable
   tables; no builds. `a4219d92` removes vectors, not reads, and postdates
   that host combination → time warm stage by path/depth and bytes on
   base. Reuse immutable plan/storage only, preserve ordered rereads.
3. **M — dispatch and drain service.** 060813:4900,4911 adjacent 43,532
   dispatches 2090.9 ms, bind waits at labels 749.8 and dispatch 506 ms;
   not all on critical path. → Attribute packet-to-drain latency via
   E/reads_order::waits_for_reads and P/lent_memory::drain. Narrow proven
   redundant preparation; a shorter drain with equal period rejects it.
4. **M — recorder throughput.** Same group ~39,883 full batches
   (635,313 draws), 2,116 GPU ms, 1,125 waited; CSV batch waits barely
   rise on slow walks. → Test R/recorder::queue age against ready jobs
   and P/render/flight::retire_slot. Reduce proven per-batch setup or
   safely enlarge a window only with reorder/pressure proof.

Gate: both walking rates improve with same movement, descriptor and draw
mix, no added wait at next stage. 003443 walking zero waited releases;
even eliminating 10.631 ms on that other sample's look stage alone
cannot explain a ~34 ms required cut.

### N — neon throughput (separate from isolated tail frames)

1. **H cost, M cause — whole-wave producer chain.** `003443` 91
   `read(None)` retirements, 22.861 ms/flip, zero cap; P/wave_run:131.
   Contrary to FLWIN-REF R11's earlier route, whole-wave work occurs
   here, not necessarily doubles. → Tag each contributing key, groups,
   lane refusal and GPU span without serializing. Fix busiest provable
   lane eligibility or kernel work, preserving all addressing and flags.
2. **M–H — higher packet density.** 060813:5040 41,358 dispatches /
   91 presents, 2849.7 ms versus walk group 43,532/182, 2090.9 ms;
   `:5050` 99.5% dispatch-program reuse, not free binding. → Split
   R/compute_lane_run::descriptors vs recording and drains by kernel.
   Cache validated static plan portions only if setup scales independently.
3. **M — draw fan-out.** `005157` neon 14.983 batch + 5.416 lone
   + 3.984 program look ms on different workers, 060813 2.059 MB
   descriptor vs 1.431 walking. More traffic alone doesn't explain 2×
   period → replay same draw mix in R/request_reads::reads and split
   workers; reduce repeated parsing/allocations if queue age tracks them.
4. **M — excess serialization across multiple guest submissions.**
   Rpt:1411–18 7.76 vs 2.09 submits/flip; P/resources/command_submit::
   wait_sent includes handoff, not just device wait. → Compare guest,
   recorder and actual queue submit counts separately; join only proven
   independent preparation if a waiting consumer is starved. See C/G for
   why prior Windows hold/join is a negative control.

Gate: faster rack-bound travel at equal input, exposure and effect
workload, no moved waits. Even ideal removal of 22.861 ms from ~123 ms
at 003443 would still be about 10 Hz there.

### T — warm tails in both holds

1. **M–H — recurring content transition.** Five maxima above coincide
   with ~2.3 MB descriptors and 9–10 submits; walking's highest quintile
   also carries more descriptors. R/stages::read_into is a boundary,
   not proof of cost. → Match pass/packet signatures at maxima vs
   adjacent flips. Hoist repeated state setup only where data unchanged.
2. **M — streaming/upload second hitch.** Later 14.9 MB row in all five;
   003443/005157 also ~11.9 MB buffer rows near 5 s. Maxima have just
   0.40 MB texture reads. → Track first request, P/render/textures::image,
   upload slot wait and actual first use by resource. Stage earlier only
   for a demonstrated deadline miss without stale reads.
3. **M — delayed guest work or particle pacing.** Peak arrives earlier
   on faster 04, batch waits only 5.6 ms there. L/frames_ahead/particles
   hooks off by default; cannot charge their waits. → Record guest
   producer PC, label and next-submit age. Fix actual producer/notification
   gap rather than bypassing a guest wait.
4. **M–L — synchronization convoy.** 003443 has 7 ends in segment six
   vs 12 in the first despite lower total wait. P/wave_flight::before_host
   and T/write_watch_many
   can queue work outside measured waits. → Record exclusive lock hold
   and queue age per outlier, reduce proven long critical sections.

Gate: predeclare nearest ranks and individual maxima, >33.34/100/250 ms
counts and slowest rolling 60 s where possible; improve recurring events
without moving them out of the selector. With n <100 p99 may be the max.

### Lk — read checks, contention and safety

1. **H CPU, M exposed — redundant push synchronization.** T/write_watch_push:
   45–60 nested hot/count locks under pages; Rpt:1000–1076 56,440/57,444
   sampled walk batch queries empty; `09d7abde` synthetic clean 12/20
   −27–30%, OS mixed. → Verify pages-owned state and scratch with dirty
   and concurrent traces. Accept speed only if both service and period fall.
2. **M — lock convoy, not query arithmetic.** Rpt:990–1018 walk busy
   share 20.80% lone, 37.89% program, 0.61% batch. Sampling clocks inside
   lock bias it → independent owner/contender timestamps and no-sampling
   control. Shorten locked bookkeeping without splitting destructive
   query from recording, re-evaluate contention.
3. **M — ordered hazard and fallback traffic.** Rpt:992–1008 neon
   program Ordered 40.66% aggregate vs 12.01% median bucket. R/look_batch::
   look can miss when stamp/range differ. → Count failed matches by reason,
   flight waits and actual fallbacks; improve exact same-draw consumption
   only if misses dominate. R/tests/look_batch rejects reuse into next draw.
4. **M — protection and hot-page churn.** 060813:5075 ~2.23M runner
   faults, 974,036 hot pages left unarmed cumulative; Rpt walk batch
   protect only 6.29%. Empty response can be an armed subset, not a clean
   stripe → stratify T/write_watch_push::report by dirty density, faults
   and partial stripe. Optimize scan/protect granularity with exact epochs.

Gate: compare push and OS against fresh bytes and mutation oracle:
duplicates with different stamps, empty/short/reordered answers, gaps,
single/batch alternation, remaps, concurrent host/device writes, failure
disable, scratch cap. W:74–109 and RETIRE `tests/watch_push_reports`
are prior controls. Rpt:1025–32 final bucket drops worker tails; use only
complete buckets and do not add nested read timers.

### C — command dependencies and ReleaseMem correctness

The hypothesis changed with evidence. Rpt:205–251 first suggested an
ordered chain, :403–445 ruled out import-as-authority, :534–637 added
checked synchronous publication, :794–831 found **no observed independent
work** before the next release or consuming wait. `PSXRS_CHECKED_RELEASE=1`
enables Windows host tickets (T/guest_release:21–24); E/operation:62
calls the checked landing path. `PSXRS_QUEUE_RELEASE` is a proposal,
not a player switch in either source tree. No queued-mode qualification.

1. **H — mandatory first completion.** E/operation:28–67,157–165,
   E/checked_release::land and T/guest_release::prepare separate reads,
   older deferred writes, permissions, completion and publication.
   003443 58/91 waited releases next see a met target **after** host
   write, not proof it was already met. → Compare old/new masked word
   and first actual consumer, including guest polls. If dependent,
   shorten N producer, retain dispatch/send and publication order.
2. **M — conservative reads-any inflates exposure.** 189/191 waited
   whole-run wave origin, only two bounded; P/wave_stream_writes:100–145
   reports first matching test. Unknown addressing is not disjointness.
   → Recover a sound per-program read bound and shadow against real
   accesses; prefer exact lane lowering, keep unknown and cap fallback
   and all release ordering even if target disjoint.
3. **M–L — redundant adjacent work.** 33/91 next another release with
   zero work, 722.3751 ms **charged to the first**; grouping cannot erase
   that wait. → Measure actual consecutive chain, duplicate drains and
   arrivals before changing anything. Share proven completed checks
   only if later cost significant; no skipped event, poll or invalidation.
4. **L as speed lever, H safety risk — displaced wait or failed proof.**
   P/wave_stream_retire:38–85,88–118 keeps fault through oldest and
   fallback; 231644 oldest ≤0.104 ms per window, no fallback. A signaled
   replacement fence need not mean original submit succeeded. → Inject
   failed handoff, oldest failure, shared status fault, revocation and
   late poll. Retain errors through publication; never replay a possibly
   issued store. Reject overlap if next label or bind drain absorbs it.

Gate: exact `c0054902/62f/23000000` measured form select 1 interrupt 3
low dword, **reference-matched**, not console-measured (Rpt:420–433);
preserve other forms, IRQ, GDS, clock and 64-bit behavior. E/tests/
checked_release, T/tests/guest_release, real prior reader and polling
readback, sentinels, no following packet, masked waits, conflicting
deferred label, remap and cancellation. Exactly once or explicit error.
E/operation:44–49's queued early return would skip the normal send and
release notification; never just add an opcode there.

### G — Windows GPU gaps and queue feed

No `lift progress gpu gaps:` line found in the preserved Windows
`player.out.txt` set. G/gpu_gaps:27–84 unions spans gathered on **wait**,
counts ≥100 µs holes by **following** flush, takes the vector separately
from exchanging the submit count. P/resources/command_submit:33,57–76
counts before result and reads timestamps only after success. A row is
neither complete queue occupancy nor a per-flip trace.

1. **H risk — accounting holes.** G/batch_times:72 and the asynchronous
   handoff/join counters can cross windows; not every present/copy has a
   waited span. → Close a cohort by submit ID and generation, count
   missing and late spans and compare device timeline. Fix attribution
   before optimizing any gaps that disappear with coverage.
2. **M — recorder queue nonempty but encoding late.** 060813:5018–5051
   many full batches; Mac `215ac369` 18.501 ms gaps overlapping queued
   work over 40 moving flips (docs/14:242–246), different API/driver.
   → Time R/recorder::queue ready→start→end vs driver submit. If backlog
   grows with setup, reduce measured descriptor or pass setup, not waits.
3. **M — genuinely empty queue after dependency.** C releases across
   all 35 buckets; WAIT-FL §4 wait reductions moved elsewhere. → Join
   per-buffer ready age and actual completion to next producer. If no
   ready work, attack upstream dependency; if ready, inspect handoff.
4. **M–L — fragmented submits or transfer serialization.** 060813
   preceding neon group 22,365 full batches, GPU 1253 ms, wave GPU
   3208 ms, waited 1941 ms; these are not union time. FLWIN-REF round
   5 Windows lost with Mac hold/join. → Separate queue lock, driver
   latency, early copies, barriers and actual busy union. Optimize a
   proven repeat boundary only with unchanged live-read ordering.

Gate: G/tests/gpu_gaps plus synthetic cross-window overlaps, failed and
missing spans; bound lost coverage and calibrated clock uncertainty,
avoid subtracting unrelated clocks. Repeat both holds with observer off.
Do not use lane/dispatch timing switches to infer normal batching.

### Pp — first-use pipeline stalls and warm persistence

1. **H — synchronous create on genuinely new keys.** B:1394–1429
   `202605` 13 builds in 4052.066 ms, 94.2%, zero module translations.
   P/wave_bank::take → P/compute_objects::create_pipeline. Warm selectors
   have none → compare exact validated SPIR-V + kinds on isolated caches,
   schedule demonstrated misses ahead of need without substituted shaders.
2. **M — shape proliferation.** B:1421–25 43 distinct module hashes,
   same local size, 42 with >3 storage bindings. Same group size is not
   equivalence; R/compute_lane_for::direct_images and `7a87af10` matter.
   → Diff variant inputs, specialization and layout before deduplicating;
   share only immutable identical products with complete keys.
3. **M–L — preload race or consumption.** P/wave_bank:94–123 uses
   `get_or_build`, `forget`, `take`; 107/107 given then new misses argue
   against a global preload failure. → Count queued, worker-started,
   taken twice, fallback and true miss by key. Fix scheduling or ownership
   if a previously queued identical key rebuilds; no mutable set sharing.
4. **L for repeated warm keys — retention/cache split.** P/wave_bank::
   keep asynchronously stores two records; 91→107→122 and later 337
   verified, unlike missing persistence. → Compare validated key inventory,
   boot reads and driver-cache identity across clean/aborted close.
   Repair incomplete writes or replay rejection only on demonstrated loss.

Gate: cold and warm separately, empty per-arm Vulkan caches with recorded
driver state/order; first-use cost, boot shift, throughput, no incorrect
pixels or label regressions. B:1439–1509 discovery-only 30 s cap and
4 s no-work guard never substitute for strict runs. 210025 builds
3984.8 ms of last four seconds; `231644` 15 builds **after** movement.
Do not silently omit either from whole-route results.

### S — splash, loading, story stutters outside the movement cuts

**Cross-run marker:** take each CSV's maximum `interval_ms` with
`#end_ms < 30000` in 191400, 223551, 225753, 003443, 005157, 055256,
060019, 060813 and 061555. All nine read **268,220,672 texture bytes**,
zero pipeline creates. Interval 2008.691–3754.286 ms, texture read
160.030–174.936 ms, batch waits 0.040–0.163 ms. The **shortest** is a
loss run, the longest the recovered retry1 presentation. This is a
repeatable load marker, not proof of a long texture copy or predictor
of loss. Time import, upload, guest and queue stages around this marker.

1. **M–H — pinning/import at splash.** FLWIN-STALL:97–132 paced
   P/render/guest_prefetch::run, historical late imports eliminated.
   Yet 060813/060019 peak before 30 s ends at CSV 17.903/18.025 s,
   2127/2270 ms, reads 455/454, no pipeline creates. → Correlate
   foreground `shared` miss and driver allocation vs asynchronous prefetch;
   reschedule only reached pieces if allocation actually blocks progress.
2. **M — guest loading and uploads.** FLWIN-BACK `f4d07271` loading
   1067–1209 ms; ledger W-FLWIN 214–268 MB new textures. Old wall times
   predate movie playback. → Align by scene, separate asset read/decode
   from P/render/textures::image upload and slot waits. Pipeline the
   measured serial component, no lower-resolution substitutes.
3. **M — burst compute at shot change.** FLWIN-STALL `9d07b844`,
   `20c1e3e7` ~3600 dispatches; FLWIN-BACK reduced shot to 733–857 ms,
   no guest-memory draw stores in 380 s. → Count current producer keys,
   R/compute_lane_run::run_lane vs P/wave_run::run, image dependencies
   and GPU union at that shot. Reduce verified burst cost; deferred
   guest-image writeback is unsupported as a target here.
4. **M–L — starvation outside submits.** FLWIN-BACK historical dry
   intervals and B:609–620 captures co-occur with gaps; neither proves
   capture cause. → Compare matched shot-free interval and status-only
   trace with capture timing, guest PC/event and audio/decode clocks.
   Fix blocking readback if capture-correlated, otherwise H or O.

Gate: stage-relative wall times through title, load and each story
transition, every >250 ms interval, same cache/load policy and intact
films. Prevent moving the same stall to boot or the next transition.

### A — invalid comparisons and incomplete gameplay qualification

1. **H — open-loop aim sampled differently.** W:18–40 A1/B1 020 glare
   (159,54)/(187,68), left 0.55/0.58 s, up 0.28/0.29. Not proof that
   B enabled travel → log guest pad samples versus front events and
   reticle, qualify frozen revised prefix, never score blocked camera.
2. **H — different tutorial state despite matching commands.** W:144–214
   delayed B prompt; revised 58/58 helped but not guaranteed. → Require
   stable move prompt, verified translation, Circle before hold, same
   endpoint and release. Recalibrate dwell outside comparison if late.
3. **H — nonexchangeable hosts, caches or buses.** `060019` B 02 vs
   `060813` A 04 have different load and device; `210025` diverged after
   rack. → Pin E0 hashes, settings, save, pipeline inventory and one
   change per quartet. Requalify mismatched route, reject mixed windows.
4. **H — outcome-dependent missing arms.** `223551` A1 and `061555`
   B1 both lost before movement. `scripts/play_fl60_legs.py:48–66`
   excludes failures, not proof survivors are representative → retain
   all attempts including interruption and mismatch. Resolve D/H before
   fresh authorized series; no pooling isolated successes.

Gate: B:E2/E4 plus W final selector; no manual steering during timing,
no cherry-picking, pair walk and neon independently with comparable
draw/dispatch/byte distributions. Successful steps alone cannot prove
view, translation, mission progression or sustained 60. Extend matched
travel beyond the rack and separately verify keyboard and normal play.

**How to pass A.** B:316–322 requires two complete interior progress
groups **per block**. `L/graphics_rate:14–26,55–98,154–166` emits on
the first counted completion at or beyond 10 s, then resets; it is not
a fixed grid. `L/frame_rows:70–104` reports submits per flip, not the
required pair of draw and dispatch counts. Host submit calls are not
dispatches (L/graphics/host_calls:63–95).

* Freeze a revised, repeatable route on 02 with e.g. ≥36 s uninterrupted
  movement per workload, no capture inside, verified state and release.
  Predeclare the usable block from acknowledgement +2 s to release −1 s,
  excluding capture margins. Record actual rate-reset timestamps on the
  same clock as the hold, group IDs and flip bounds; account for renderer
  snapshots taken after reset. Reject ambiguous edges, partial groups,
  mixed states or fewer than two contiguous complete groups. Duration
  alone cannot guarantee two. Expand and recalibrate if short.
* For each complete group divide its draw and dispatch totals by its
  counted guest flips, never shown samples. Require positive denominators,
  compare corresponding groups and pooled totals per flip within 5% of A
  for each metric in both pairs. Match pass/target mix, travel and load;
  predeclare bands from controls. Keep all groups and report tails.
  If adding per-flip counters, key by ordered guest flip, reconcile sums
  against the same complete groups, reject dropped/duplicate IDs or work
  attributed across boundaries. Use those counters to check the short
  cuts too; they do **not** waive the two-group rule. A different short-
  block criterion needs explicit lead adoption before collection.
* `scripts/play_fl60_legs.py:16–45` scores 9 s cuts, including two
  disjoint cuts for ≥28 s actions. Neither one cut nor their union
  satisfies B. `fl60-watch` and `fl60-booth` 12 s holds cannot qualify,
  including 225753, 003443, 005157, 060019, 060813 and the templates
  below. `fl60-speed` later 28 s actions could contain two groups only
  on favorable alignment **over the continuous action**, not its cuts;
  those different views cannot qualify the initial walk/neon pair.
  A fresh longer scenario and selector with verified boundaries are
  needed for an acceptance quartet. No existing quartet qualifies.

### K — two frames in flight, unqualified on Windows

1. **M — useful producer/consumer overlap.** [FLWIN-HOOK](FLWIN-HOOK.md):
   89–115 reports hooks and third slots ready, not simultaneous useful
   work. → Tag N/N−1/N−2 ownership in L/frames_ahead/rotate::rotate;
   adopt only with exposed bubbles reduced, actual occupancy and safe wrap.
2. **M–H — command thread already saturated.** 060813 adjacent
   9632/9754 measured submit ms per ~10 s; default only. → If B increases
   queue depth but identical service controls cadence, keep off and
   shorten Wk/N rather than adding latency.
3. **M — previous particle dependency still serializes.** B:353–366,
   L/frames_ahead/particles::{particles,join} modes 2/1 and 210025
   stop. Close failure need not imply steady wait → identify precise
   writer and wait duration. Only use narrower completion proof if all
   prior store and label visibility remains exact.
4. **M — extra latency or slot pressure changes sampled play.** W:18–40
   A1 blocked, B1 moved, not direction proof; 56.2 MB third slots and
   L/frames_ahead/rotate::free_held change lifetime. → Verify allocation
   fallback, wrap, cancellation, particles, pad-to-visible latency and
   resource high water. Repair ownership or decline the switch on regression.

Gate: off default and `PSXRS_FRAMES_AHEAD=1` separately qualified on
one integrated image, actual site/slot logs, N−2 sentinels, clean quit
during polls, stable input latency and matched 04 quartet. No inference
from Mac-only defaults or initial flashlight divergence.

### I — intermittent CI failure, shared Windows and Mac lender

`gh run view 49103314984 --log-failed`: macos workspace at
11:41:15.302–.312Z, `P/tests/lent_memory_staged.rs:125:50`,
`a_failed_first_stage_is_answered_and_its_second_never_runs`,
`unwrap` on `Err(Guest("gpu bind: not supported yet: no looks"))`;
The preceding `.281Z` `gpu-commands:` line prints that same refusal
(G/command_thread/queue:69), corroborating worker recording.
835 passed, 1 failed, 3 ignored in that summary. `git diff --name-only
65329fe1 aa71eb45` = ledger only. Test dates to `f4998610`.

**Fault tree for :125 only.** There is one supported error path, not
four competing explanations for this exact string. The rankings below
cover that failure and three independent sibling test hypotheses.

1. **H — valid early refusal, invalid unwrap.** P/lent_memory:110–132
   first maps `"no looks"` through `into_registry("bind")`; after
   `push_frame` unlock, worker can `record(done)` before caller's
   `wait_ahead(512)`. G/command_thread:128–163 checks `answer()` even
   below capacity; G/tests/command_thread:148–174 explicitly requires it.
   G/command_thread/queue:67–87 stores and clones the first error.
   No schedule trace → gate **after enqueue before caller re-lock**
   until worker record, expect Err at handoff; block first stage until
   handoff returns, expect Ok then Err at drain. Assert exact cause on
   every drain in both schedules and no second entry. No delayed reporting.

   Exclusions: staged:117–125 creates two fresh threads and submits one
   job. P/lent_memory:67–74 and G/command_thread:99–115 give fresh
   queues and distinct worker IDs, so neither a previous failure at
   `queue.answer()` before enqueue nor the inline path at :129 applies.
   One frame never exceeds 512. The first closure returns `"no looks"`
   without a guest read; `?` at P/lent_memory:113 skips even constructing
   `then`. The second would log and succeed. Queue poison, worker panic
   and stop have different messages (:47–50,70–71; queue:80–85).
   Drain at staged:126 and executor submission teardown have not run
   at the failing unwrap. The green ledger-only successor changes none
   of these paths.

**Independent sibling risks; none explains line 125:**

2. **H possible — single-thread refusal at P/tests/lent_memory:78.**
   `new` supplies one worker; `lend` wraps a successful first and
   `None => then()` runs the refusing job there (P/lent_memory:56–64,
   82–92,119–125). Earlier read at :76 delays but cannot prevent early
   failure. → Force both orders as in I1; accept only the exact
   `"a refused draw"` cause if early, keep :81–87's repeated failure,
   one read and rejected subsequent handoff.
3. **M possible — staged:82 double propagation.** After successful
   job zero, stage two can record `"a refused draw"` before head's
   `next.wait_ahead` (P/lent_memory:119–122), then head can record it
   before caller's :131. Both races must go that way; otherwise drain
   can see the second error directly. → Gate both boundaries and invert
   each separately. Require exact cause, earlier second completed and
   no later second reads (:83–112). Do not forbid already-started first
   stages by inference from a second-stage failure.
4. **M possible — staged:70 scheduler-dependent overlap assertion.**
   `hand_off` sleeps 15 ms on stage two (:33–48); caller or first
   worker can be descheduled longer even with correct independent
   threads. No evidence this assertion failed in the cited job. →
   Delay job one's enqueue until job zero's second logs to demonstrate
   sensitivity. Replace delay-based ordering with a bounded rendezvous:
   hold second zero, require first one while held, release on every
   outcome, retain FIFO, thread-name and no-late-read assertions.

Gate: deterministic schedules, exact errors, repeated drain and Drop,
parallel and serial GPU library tests, Windows and macOS CI. Preserve
borrow safety: E/submission:29–52 eagerly evaluates `reads_done` on
Result failure at end; P/lent_memory:138–170 drains both, retaining
queued count on error. Hold an earlier second stage while first fails;
require no return past borrow expiry with outstanding accesses. No
evidence of a product lifetime violation from this CI failure.

### J — shared integration and Mac dependencies

1. **M — changed timing masks/exposes races.** `380241a4` P/in_flight_history::
   sent removes proof poll/drop under history mutex; P/tests/in_flight_history:
   89–99 covers blocked proof/confirmation. `b0ce657e` hypothesized joined
   cycle, not proof of Windows loss. → Exercise generation reuse, failed
   proxy and close on actual Windows submit path. Keep lock correction;
   `DIAG_FLIGHT` changes proof retention (FLMAC-HISTORY:136–138).
2. **M — image variant fail-closed changes fallback mix.** `c1a86a0c`,
   `7a87af10` R/compute_lane_for::direct_images, R/compute_lane::lane;
   docs/14:206–225 six hashes, 905 records, not device completions.
   Neither loss-tail program among six. → Compare direct s0/s4, indirect,
   unresolved T#, alternating shapes and real Windows refusal/whole-wave
   keys. Repair incomplete key or unsupported path, never assume a type.
3. **M — warm draw fast paths change worker balance.** `a4219d92`
   R/stage_second:25–45, `ce570876` P/render/textures::single_use and
   texture_room::make_room. Tests R/tests/stage_second:123,158,186 and
   P/render/tests/kept_texture_device:53 cover mutation/identity, not
   sustained Windows cost. → Compare identical ordered reads and errors,
   eviction under load, live leases and R/recorder backlog. Retain only
   valid identity/budget behavior; no inference from Mac microbenchmarks.
4. **L direct Windows impact — importing experimental policy.**
   `7d258992:docs/14-MACOS-LEDGER.md:206–226` and its
   `docs/waves/FLMAC-DESCRIPTOR-PLAN.md`: `5d533f84` blocked on swizzle
   VUID 04465; `f1d90738` combines scratch `16bd82c1` with verified
   `86346ac0` negotiation (`a47b1e89` P/device_portability). 3×7 real
   passes, 96 comparisons, prior 256 MB teardown notice, no speed proof.
   → If integrated, test extension present/absent and forced unsupported
   view; reuse only empty storage, rebuild live writes. Count eligible
   identical views/samplers and parent leases before sharing resources.

Gate: no wholesale WIP import. `35c44b0c` WaveFlight bypass 46.60/47.39%
yet booth off/on/off 14.320/14.219/14.008, burst 10.298/10.295/9.980,
A2 stalled disabled. `4404e1ea` key reuse behind `b0ce657e` lacks a
clean baseline (`032dc8df`); `53bd15bf` framebuffer fetch unfinished.
Keep out. Preserve Mac-specific barriers, join and cancellation policy;
lead coordinates shared files and device validation per host. Requalify
Windows on exact merged tree, compare both caches and regression titles.

### M — Windows GDS fixture failure, product result unknown

1. **H — pointer used as HANDLE.** FLWIN-BACK:277–280 invalid handle
   at sync. P/tests/wave_gds:16–52,61–72 returns a `Vec` pointer.
   P/wave_memory:79–104,139–150 `sync → follow → wanted` reaches
   P/wave_views:22–34 `open → placed_view` via P/guest_import_calls:34–42.
   P/guest_import_placed:32–74 compares/duplicates a Windows HANDLE;
   P/guest_import_views:58–106 maps/closes it. A pointer works on the
   non-Windows path only. → Use the verified test-only import
   `crate::services::platform::owned_words::OwnedWords` (P/mod:79–81,
   P/tests/lane_kept_device:15,47–73,155), **not** the integration
   helper's private copy. Wrap `OwnedWords::new(BYTES, 0)` in fixture
   Memory, keep `live`/generation, index `words()[at / 4]` for this
   fixture's byte offsets and delegate `open()` for each import.
   P/owned_words:44–111 creates the section/view and duplicates the
   handle for the caller; :126–148 supplies aligned words elsewhere.
   Verify shared sentinels before GDS, keep owner through retirement.
2. **L — view placement/offset mismatch after correction.** Current
   fixture aligns only 16 KiB, but offset zero and 2 MiB size; placement
   has fallback. → Exercise occupied placeholder and unplaced view with
   real section. Fix alignment/fallback only if valid handle maps wrongly.
3. **L — stale fixture reuse.** Tests reuse address/serial zero;
   P/guest_import_placed:43–70 checks `CompareObjectHandles`, weakening
   this theory. → Two distinct sections at same address with distinct
   sentinels, serial and parallel tests; fix identity if bytes cross.
4. **L for original failure — transfer ordering bug after sync.**
   P/wave_gds::gds records fill/in/out before host conflict; original
   failed earlier. → After successful import check source overwrite,
   target read, apart read and refused transfer. Correct range tracking
   or barriers only on post-import mismatch.

Gate: P/wave_run:28–29 names P/wave_gds **`gds`**, whose :109–111
names the test module `tests`. Select `wave_run::gds::tests`, not
the filename `wave_gds`. Require all three tests actually execute on 02
with validation, expected `[MAX,7,7,0x12345678,MAX]`, source 9, no
recording on refusal. Unset Vulkan returns before assertions. No basis
to blame gameplay GDS from the fixture failure.

### F — software binary64 side finding and Windows reachability

FLWIN-STALL:99–110, `crates/gpu/tests/lane_f64.rs:35–99,135–170`:
native lane passed; software differences **printed**, not asserted.
Recomputed `inputs(18/54)` as exact rational binary64 operands and
rounded the exact product plus addend once to nearest-even, offline.
Lane 18 expected `-0x1.0afd9d5706ccep-1021` (exact sum is +½ ulp from
that negative result); 54 `-0x1.000000494098ap+31` (not a tie).
Paths here relative to `crates/shader/src/wave/emit`.

1. **H static — lane 54 shift selection.** `binary64::unpack`,
   `binary64_fma:54–106` give product exponent 2046+3−2150 = −101,
   dominant addend exponent 1054−1075 = −21. Difference −80 selects
   left shift 80. `binary64_wide::shl` selects above64/128 by **equality**
   (`binary64_ops::eq64` IEqual), otherwise small shift modulo 64.
   No intermediate capture → compare 63/64/65/80/127/128/129/191 and
   exact word boundaries with integer oracle; correct interval selection
   and zero-remainder carries, including exactly 64.
2. **H static — lane 18 spurious sticky.** Product exponent −1125,
   addend −1074, product dominates, difference +51.
   `binary64_fma:81–126` selects left-shifted other but `far = !near` also true for
   positive difference. `binary64_ops::u64_of_i32` sign-extends −51;
   `binary64_wide::shr` treats as huge and reports nonzero lost bits.
   Opposite-sign subtraction can borrow an extra unit. → Expose sticky
   before rounding; require false on exact left alignment, only use lost
   bits for actual far right shifts. Cannot explain −80 path by itself.
3. **L–M — rounding/borrow after alignment.**
   `binary64_wide_round::round` guard/odd/sticky handles ties explicitly, 54 not a tie.
   → Feed independently aligned wide words bracketing half-ulp and
   cancellation; fix only first wrong carry, sign or increment.
4. **L for FMA — mode/oracle mismatch.** `lane_f64::host` flushes f32
   subnormal inputs, explaining separate 63 widening discrepancies,
   not both f64 FMAs. → Isolate conversion mode and `mul_add` result
   index 2 versus conversion index 7; model evidenced mode separately.

Gate: assert exact fused results for both lanes and randomized boundaries,
validate generated SPIR-V and compare real device, preserve NaN policy.
Only prioritize as Windows gameplay blocker if N proves a relevant
software binary64 key; `a8b68717` uses native doubles on this card.

### O — movie/audio sync and load headroom

1. **M — audio clock differs from silent harness.** B:73–80 silent,
   `crates/os/src/audio_out/silent.rs::played,queue` model duration,
   not actual output. → Match real sink consumed samples and underruns
   to presented PTS; repair buffering only on drift. No audible claim.
2. **M–L — decode deadlines under load.** FLWIN-MOVIE:119–139 max
   85.5/58.2 ms vs 33.4 ms cadence, but observed film kept pace.
   → Measure queue headroom at late pictures in O/videodec_windows::
   decode; consider bounded worker or hardware MFT only if starved.
3. **L — timestamp association.** O/videodec_windows:69–92,119–140
   bounded tags and rounded key, unmatched sample skipped. Historical
   367/1594 units accounted including flush → test B-frame reordering,
   repeated PTS and delay across tag horizon. Preserve exact metadata,
   report unexpected drops if observed.
4. **L — transition/flush discontinuity.** Same file `flush/reset/hand_out`
   drains once and clears tags; two held frames recovered on
   tested clips. → Trace seek, cancellation and subsequent clip with
   pending frames. Repair state only on cross-clip leak or lost tail.

Gate: actual synchronized audio and owned-window evidence through boot,
therapy and transition, report A/V offset distribution and drift, no
unaccounted picture/sample loss. Preserve film cadence, never score it
as 60 Hz gameplay. Other clips remain outside demonstrated coverage.

## Conflicts and dispatch order

* **Safety vs instrumentation.** The normal loss ring omits repetitions
  and failed frames have no CSV row. `PSXRS_DIAG_FLIGHT=1` changes history;
  `PSXRS_DIAG_LANE_TIMES` and `PSXRS_DIAG_DISPATCH_TIMES` force settles.
  191751 settled at least 80,569/4,244 of the two kernels (B:1043–1059);
  223956 settled 4,790 times (W:325–355). Neither reproduces normal
  adjacency. Never use successful isolation as the control for speed or
  absence of the crash. Preserve both full failed reports across relinks.
* **Lifetime vs speed.** Pending owners can increase peak memory. Do not
  cap by dropping live resources. Earlier straddle planning can change
  lane eligibility and therefore N, C and the cache inventory. Rebaseline
  after X/J, never compare the old retained hosts to a corrected build to
  estimate the push delta. Retain `fb15232e` across all experiments.
* **Visibility vs throughput.** A precise read range does not authorize
  a store or prove completion. Guest fast polling, command-thread waits,
  live draw reads and the lander are distinct. No weakening `reads_any`,
  successful-wait proof, alias refusal, notification, sticky failure or
  per-draw freshness. A bypass can speed a timer while moving a stall to
  another worker. Hardware occupancy and measured CPU costs can overlap.
* **Coverage vs comparability.** `scripts/scenarios.toml:328–382` defines
  `fl60-speed`, `fl60-booth`, `fl60-watch`. B's proposed `fl60-route`
  and `fl60-long` are **not defined** here. The revised 9 s selectors
  cannot contain even one 10 s group, let alone B:316–322's two. Use A's
  longer matched blocks for acceptance; per-flip checks are supplemental.
  `fl60-speed` has a different aim prefix.
  Dense visual and watch-check observations belong in separate grants.

### Switch and filter audit (static, no invocation)

`aa71eb45` and `fd2a581f` are divergent trees. Lines below are base
unless marked. `scripts/play_lift.py:25–40,91–94` strips the harness
flag `PSXRS_FL60_SUPERVISE=1`, rejects stray inherited player variables
and supplies the frames path. Use repeated `--env NAME=value` for player
options. `fl60-watch` inherits `PSXRS_LIFT_PROGRESS=1`, frames and
Vulkan via `scripts/scenarios.toml:262–272,328,352,367` and following
`extends` lines. Keep `PSXRS_FL60_CACHE_DISCOVERY` unset. In both trees
strict supervision exists; only RETIRE has `capture_poll`
(`scripts/play_supervise.py:49–55`, `play_lift_run.py:134`). A poll
does not itself renew the deadline.

| Availability | Actual reader → effect |
|---|---|
| Both | `PSXRS_DIAG_GPU_GAPS=1` G/gpu_gaps:18,64–89 → L/graphics_rate:162–166 prints only with progress. `PSXRS_DIAG_RETIRES=1` P/wave_retire_causes:49–51 → P/wave_stream_retire:77, about full retirement, and `reclaim` for oldest; P/wave_release:17–19 uses the same switch, not a publication mode. |
| Both | `PSXRS_DIAG_FLIGHT=1` P/in_flight_probe:32 → P/resources/completion:92–105 enables generation proofs; on base P/in_flight_history:14 changes retained ticket. `PSXRS_DIAG_DRAW_SETTLE=1` R/device:71–72 → R/execution:17 and R/draw_settle:26–52 retires at a pending compute→draw transition, not every dispatch. |
| Both | `PSXRS_DIAG_LANE_TIMES=1` R/compute_lane_times:16 → R/compute_lane_run:163,176 disables lane deferral. `PSXRS_DIAG_DISPATCH_TIMES=1` P/wave_program_times:15 → P/wave_lane:89,168 and P/wave_run:171–174 affects **both** paths. Disable both for normal adjacency. |
| Both | `PSXRS_WATCH_CHECK` **present**, even `0`, enables byte checks (G/watch_check:74–81, R/sources:54, R/texture_watch:68). Windows `PSXRS_LIFT_TRACK=watch` selects OS watch instead of default push setup (T/guest_track:100–107); verify actual tracker. `PSXRS_FRAMES_AHEAD=0/1` L/frames_ahead:66–80 overrides title defaults (`crates/build/src/lift/title_hooks/table.rs:7–10`). |
| Base only of these two | `PSXRS_DIAG_LANE_PROOF=929b8015,d7fe6238` is a hex **hash list**, not a Boolean (R/compute_lane_trace:16,30–55, P/wave_bank:75, R/compute_lane:107,178–183). Counts selected/recorded work, not completion or the missing ordered store trace. |
| RETIRE only | `PSXRS_DIAG_LOOKS=1` G/measured/look_buckets:139 → G/measured/read_kinds:42–57,70–84. `PSXRS_DIAG_CROSSINGS=1` P/wave_crossings:17–24, P/wave_batch:51 and X above. Neither switch produces coverage on base. Require enabled banner and relevant records on the actual candidate. |

Rust filters match module/function substrings, not source filenames.
Before future runs use the corresponding test target with `-- --list`
and check each expected name separately; a combined filter succeeding
does not prove each matched. Rpt:1701–1704's `wave_gds` and
`command_submit` tokens do not identify the intended suites. See
P/resources/commands:14–15 (`submission`), command_submit:4–7 (`chain`,
`handoff`), command_handoff:20–21 (`joined`), P/wave_lane:34–35 (`plan`).
`wave_crossings`, `wave_memory::straddle::tests` and
`wave_stream::retire::owners` require the corresponding RETIRE changes.
`kept_interior_store` is a function in `wave_run::lane::kept::device`.
`guest_access::release::tests` is the Windows CLI filter for
T/tests/guest_release (T/guest_access:38–39); `checked_release` is GPU-side.

### Proposed briefs, not grants

The following common terms are part of **each** row. Lead first reviews
each mechanism, then assigns a dedicated `wave-<id>` branch/worktree from
the then-committed `gameplay-60fps` (record exact SHA and path in ledger,
refresh after each integration). Read docs/04, AGENTS, docs/00, docs/01
X9, docs/02 §2.5, host ledgers, B/W/Rpt and indicated sections above.
Write `docs/waves/<id>.md` first with plan, expected paths, negative
control, exact commands, deadline and ownership. End with §5 report.
No sharing the retained package, overlapping shared source edits, changes
to guest results, reduced workload, speculative merges or implicit
permissions. CPU-only unless explicitly listed; one heavy slot. Proposed
first review deadline for each row: 45 minutes of active investigation
or first blocker, report earlier; longer runs/series need separate
lead-scheduled windows, one arm per grant.

**Studio coordination:** `23015eeb:docs/waves/FLMAC-AUDIT-REVIEW.md:20–28`
and `de1086cc:docs/05-LEDGER.md` W-FL60-AUDIT reserve U and Z for Studio
after review. Studio supplies isolated CPU test commits; Windows owns I
and cross-host validation. Exchange exact SHAs and red/green schedules
through the lead before integration. No concurrent Windows CT/CQ, fence
or proxy edits in LEND, STOP or FEED.

| Priority / proposed ID | Ownership, falsifier and deliverable | Verification and stop |
|---|---|---|
|0 `FL60-LEND`|I, P/tests/lent_memory*, coordinate any scheduling seam with Studio. Force early and delayed refusal; no renderer changes for a test-only assumption.|`cargo test --locked -p gpu --lib -- lent_memory command_thread` and serial equivalent, repeat controlled schedules, CI both hosts. Escalate any late access before speed work.|
|0 Studio stop|U, CT/CQ and tests. Block active frame and idle separately; require correct counts, hook, join and landing policy.|`cargo test --locked -p gpu --lib command_thread` and repeat with `--release`; Windows `cargo test --locked -p cli --bin psxrs-build graphics::queue`. Stop on poison, late delivery or missed join.|
|0 Studio proxy|Z, P/resources/completion, fence_state and tests. Force old wait before current assignment and verify failure precedence.|`cargo test --locked -p gpu --lib -- fence_state in_flight::history` plus new outer fixture by name. Separate device grant `cargo test --locked -p gpu --lib commands::submission::handoff -- --nocapture --test-threads=1`.|
|0 `FL60-XOWN`|X/D, review `6bfc5cb8` and `948b284e` against base, P/wave_memory*, lane placement, stream owners and observer only. Reproduce same-low and capacity loss plus plan stability; reject unrelated push changes from this comparison.|After integration `cargo test --locked -p gpu --lib -- wave_memory wave_crossings wave_stream wave_run::lane wave_flight commands::submission::chain` plus failed wait/transfer and actual device lifetime fixture. After review, one crossing intro below.|
|0 conditional `FL60-CHAIN`|D/V if ownership not explanatory. P/wave_lane_record, lane copies, R/compute_lane_trace and in-flight records. Bounded full 68+4 and following **both** draw batches with slot/store ranges, fence generation, first host hazard, success snapshot and overflow count. Preserve batching.|CPU partial trace, generation reuse, overlapping and padded writes; `kept_interior_store` on 02 plus one newly authorized intro. Require actual sequence, not shell count. If exposure absent, report inconclusive; no blind retry.|
|1 `FL60-STOP`|H/Q, `scripts/play_{supervise,lift_run}.py`, `cli/play/run/host`, L/frames_ahead, T/slot_hooks only as implicated. Review `034900c4` independently, force cadence, blocked pipe and both pending polls.|Play supervision tests, `cargo test --locked -p cli --bin psxrs-build -- slot_hooks frames_ahead stop_end`; separate `PSXRS_LIFT_PROBE=1` with `cargo test --locked -p cli --bin psxrs-build -- clock_loop f6_distinguishes` (runner_poll:27,57 and runner_relock:43, modules `poll` and `relock`). Require actual probes and clean interrupted/normal exits.|
|1 `FL60-VIEW`|V/J, R/look_batch, request reads, sources and P/render texture diagnostics. Correlate first wrong ordered use with paired window; if bytes match investigate clip/effect rather than watch changes.|B:E4 pixel/alias tests, exact K/V mutations, separate 02 visual check; skip speed if unexplained repeat defect.|
|1 `FL60-FEED`|G/C/N/T/S, G/measured, command_thread, batch_times, P/resources and L graphics telemetry. Join queue generation, producer key, packet, draw/dispatch and wait by flip. Exclude raw pointers as persistent IDs. No changed dispatch policy.|`cargo test --locked -p gpu --lib -- gpu_gaps measured wave_retire_causes checked_release reads_order command_thread` plus overlapping and missing-span oracle. One 02 profile below; choose largest **exposed** service per hold and late event.|
|2 `FL60-PRODUCER`|N/C/T, R/compute_lane*, P/wave_run or measured kernel only. Fix one proven expensive fallback or producer. If no key dominates, follow measured feed gap instead. No asynchronous release prototype without new proof.|Lane/image and order fixtures below, masked poll and alias readback. Repeat aligned gap trace before diagnostic-off quartet. Reject displaced wait or changed dispatch results.|
|2 `FL60-READ`|Wk/Lk, T/write_watch*; review `09d7abde` only on common safe baseline. If read service isn't exposed, target measured warm program/descriptor setup as separate wave, not a combined B.|`cargo test --locked -p cli --bin psxrs-build -- write_watch harvest`, compare dirty, clean and contested push/OS. Device-write and byte differential then matched series.|
|2 `FL60-FIRSTUSE`|Pp/S, P/wave_bank, compute_objects, P/render/guest_prefetch only after identifying cold marker. Separate first-use compilation from import. Preserve validated cache pairs.|CPU missing/corrupt records, failure and retry; B:1426–1437 isolated 02 comparison under fresh grant, strict cold and warm holds. No cache deletion on pinned package.|
|2 `FL60-ROUTE`|A/K, `scripts/scenarios.toml`, `play_fl60_legs.py`, L/frames_ahead. Test longer verified continuation, freeze version and bands before comparisons. Test two-frame option alone only after stability.|`test_play_fl60.py`, negative short, capture and state mismatches; 02 both modes, matched 04 then default long confirmation. Reject any failed exit or unmatched progression.|
|Separate `FL60-GDS`, `FL60-FMA`, `FL60-AV`|M: fixture only first; F: shader binary64 wide ops plus strict oracle; O: O/videodec_windows and sink observation. Dispatch independently; F moves up if relevant key found. Mac validation via lead, J on every shared change.|M: `cargo test --locked -p gpu --lib wave_run::gds::tests -- --nocapture --test-threads=1`; F: `cargo test --locked -p gpu --test lane_f64 -- --nocapture --test-threads=1`; separate real 02 grants. O: validated `firstlight-movie` plus separate authorized audio-aware session, no demo claim.|

### Common operating and acceptance gates

1. Fixtures before fixes; count tests that actually executed. CPU commands
   above 600 s each unless lead revises; play suite `py -m unittest discover
   -s scripts -p 'test_play_*.py'` 60 s, `PYTHONDONTWRITEBYTECODE=1`.
   Changed-crate tests and `cargo test --locked -p cli --test style`,
   per-package `cargo fmt -p NAME --check` on Windows (CI command length),
   `cargo clippy --workspace --locked --all-targets -- -D warnings`,
   `cargo test --workspace --locked`, `cargo build --release --locked`
   at milestone, 1800 s heavy gates. No Vulkan, window or dump env in CPU
   gates. Require zero exits; verify actual outputs, first error and
   negative tests. CI green on exact candidate; lead independently repeats.
2. For device changes B:484–513, one 02 grant per fixture, 900 s maximum
   (600 s for focused lib filters), `PSXRS_GPU_BUS=02`, `PSXRS_VULKAN=1`,
   SDK validation, no new VUID. Relevant `lane_aliases`, `lane_path`,
   `lane_path_images`, `device_batch_order`, `device_batch_label`,
   `device_batch_scenes` 300 seeded scenes byte-equal together/apart and
   A/B (`PSXRS_BATCH_PIXELS_OUT` A then only `PSXRS_BATCH_PIXELS_IN`
   B for that same file, `crates/gpu/tests/device_batch_scenes.rs:36–68`).
   M checks `PSXRS_VULKAN` presence, F's `crates/gpu/tests/support/wave_memory.rs:105` requires
   literal `1`. Record device PID and readback; clear fixture environment.
3. Lead assigns exclusive retained lift source/package to one wave.
   Preserve failed evidence and pinned A/B/cache; B:E0 **relink only**
   for compatible candidates, invoked by each saved matching CLI before
   each arm (`relink --outdir target/packages/fl60 -o FirstLight --machine`,
   900 s). Check host, headless runner, runner source, image, manifest,
   pipeline and aggregate cache before/after per Rpt:1116–1143. Rebaseline
   on new runner requirements; no player-only swaps. With strict
   `PSXRS_FL60_SUPERVISE=1`, bytecode off, discovery and diagnostics off
   except as named, PowerShell command templates for **future** grants:

   ```powershell
   $base=@('--source','target/packages/fl60/FirstLight_data','--exe','target/packages/fl60/FirstLight.exe')
   py scripts/play.py fl60-watch @base --bus 02 --seconds 60 --env PSXRS_DIAG_CROSSINGS=1 --label xown-intro
   py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_RETIRES=1 --label feed
   py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label qual
   ```

   First line after setup only after observer review and renewed grant,
   150 s outer; 60 s cuts the scenario, so possible **harness 1 solely
   scheduled cutoff** (cf W:325–346) is diagnostic-only, require player
   and lift 0, clean close and actual coverage. Not a grant for following
   lines. Others 810 s outer each, unique wave labels, fresh saves, 58/58
   and harness/player/lift 0. These are short diagnostics/qualification
   only. After A's longer route is defined and passes 02, freeze its
   scenario, timeout and step count. Use `py scripts/play.py $route @base
   --bus 04 --seconds $ceiling --label $arm` separately for A1/B1/A2/B2
   under new grants, with matching relink and all gates per arm.
   For K only add `--env PSXRS_FRAMES_AHEAD=1`
   on separately qualified B and its B arms. No heavy concurrency.
4. Verify active desktop, scoped system-required acquisition/release on
   same thread even on error, actual bus, load, no owner game on it,
   PID-owned PrintWindow, input/release and window state. Own only logged
   supervisor/py/Python/player/lift/conhost/helper PIDs. Stop on mismatch,
   first missed status, 4 s presentation deadline, freeze, fatal, loss or
   failed close. Preserve evidence, verify all exits, driver events
   42/153/4101/141 and both controllers recovered, cancel remaining arms.
   No automatic retry. No change to system power plan.
5. B:E2/E4: match draws/flip and dispatches/flip within 5%, similar pass
   mix, load shift ≤5 percentage points, no selector builds, no skipped
   work. Same direction both pairs, ≥3% mean interval improvement beyond
   within-arm spread, guest and shown corroborate, causal service gain,
   no repeated >3% median regression or material tail, fidelity or input
   regression. Otherwise inconclusive/revert performance change. Require
   default confirmations, Neptunia and Tetris relink/run regressions on
   shared changes with their own lead grants. Goal both rates near 60
   (flag <59.5), period ~16.67 ms, investigate p95 >17.5 and p99 >20 ms,
   stable sustained movement and clean exits. No hardware-ceiling claim
   from a single route or sum of overlapping timers.

**Inventory:** 22 distinct open or unverified tracks, 90 ranked hypotheses
(five each D/H, four each otherwise; I includes one explanation for the
reported panic and three separate sibling risks). Historical fixes and rejected
experiments are controls, not further counted issues. This report is the
only deliverable. No implementation, game, device or test execution.
