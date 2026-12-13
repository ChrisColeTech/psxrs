# W-FL60-WATCH — Windows lift, CPU only

21:52 Windows, `wave-fl60-watch` from `28c98ed4`. Read AGENTS, protocol,
architecture, plan/study, 09 §6.2, 11 S7c and FLWIN-BASE. No launch,
package, dump, shared GPU or ledger changes.

1. Revisit existing 04 A1/B1 inputs and views, including prompt timing
   vs translation; propose a recalibrated future prefix. No FPS inference.
2. Trace draw looks into Windows tracker, distinguish grouping and
   allocations, mutex scope, page queries and other waits. Benchmark old
   vs flat sorted member spans on bounded CPU workloads in release mode;
   keep only if useful. Do not infer a frame gain from isolated timings.
3. Preserve original indices and ties, duplicates, layout sample points,
   per-report epochs and destructive query/record atomicity, failure
   handling and bounds. Differential grouping and real Windows watch
   tests, targeted CLI tests, fmt and Clippy. One heavy command at a time.

## Existing Windows lift evidence (no replay)

`build/play/20261212-{213207-fl60-booth-a1,214001-fl60-booth-b1}`:
`py -` 72444/18060, bytecode off, 120 s bounds, exits 0. Compared
010,012–034 game views, `game/run.log` and `player.out.txt`.
Both start on the flashlight instruction. B1 starts leaving glare at
021 (319.85 front), officer visible 022, left-stick prompt 023–030,
walk 361.63–373.60, Circle prompt 031–032, neon 384.86–396.86 to
green canoe rack 033–034. A1 stayed in glare through 034 despite
LUp 362.96–374.94 and Circle+LUp 386.22–398.20. The dropped window
events at 393.6+ are too late to explain the divergence. Exclude A1.

Same script is not the same sampled camera path: through first across
the logged left holds total 0.55 s A1 vs 0.58 B1, up 0.28 vs 0.29.
Short pulses span few frames. `py -` 70524/10792 (120 s, 0) checked
019–021 crops and bright core: resize game view to 500×281 grayscale,
centroid of pixels ≥249 in [80,305)×[0,145). At 020 fixed reticle
≈(250,106); glare A1 (159,54) vs B1 (187,68). A1 was farther off
both horizontally and vertically; even 023 (204,55) still high,
then rightward sweep reversed horizontal progress. No proof of exact
guest sampling or frames-ahead causality.

Propose a **separate** qualification: keep booth through 020, replace
021–028 sweep with `press RLeft~0.10 ; 0.6`, `shot across ; 3`,
`press RUp~0.12 ; 0.6`, `shot higher ; 3`, `press RLeft~0.10 ; 0.6`,
`shot center ; 5`, `shot check ; 3`. If still in glare stop before
walking; use reticle offset to recalibrate. On readable move prompt keep
`shot instruction ; 6`, `shot settled`, then existing final six steps.
Gate both modes on same officer/booth and readable prompt before walking;
require translated view and Circle before neon. Freeze that exact prefix
for a later series, no adaptive sweeps during timing. If secondary
diverges keep a separately matched primary only.

## Cost boundary and baseline

`renderer/binds.rs::first_pass` times `draw_looks::look_once` including
descriptor work, not just `look_batch.rs::batch` → `watch_many`.
B1 renderer group with 187 presents: 585552 looks / 5382 ms (9.19 µs
per first pass); 1573 ms bind waits and 1181 ms batch waits are separate
overlapping totals. Detailed watch timers disabled. Windows default
`Tracker::query` uses `Push::report` (hot/count locks, clean stripe
summary, stripe locks/protection on misses), not an OS query per union.
B1 late cumulative log: 131.8M reports, 322.69M clean stripe passes,
1.80M protection calls. `NtGetWriteWatch` is fallback. No independent
pages mutex contention time in these logs.

`PSXRS_LIFT_BENCH=1 cargo test --locked --release -p cli --bin
psxrs-build batch_cost_when_enabled -- --nocapture` 48416→72224,
600 s, exit 0. Median of seven, 64 synthetic shuffled draws, repeated
small bindings, separate textures, same-page and nearby streams; prep
includes page conversion and grouping, complete batches include queries,
recording and stamps. Clean push models already clean stripes only;
OS backend uses real watched pages. No lock contention, no guest.
At 12/20 looks prep 227/413 ns vs 636/1048 ns complete clean push:
worth testing removal of per-union allocation under the pages mutex.

## Flat spans — CPU checkpoint

`write_watch_many.rs` builds valid members with original index and page
ends, stable sorts on first page and records contiguous member spans.
Two pre-sized vectors replace pages, order, growing groups and one vector
per union. Sorting, allocation and grouping precede the pages lock;
drop follows unlock. Pre-sort layout sample and post-report samples
unchanged. Recheck disabled after locking. Same checked bounds, merge
gap, query order, destructive query/record lock and epoch per union.
No grouping across calls. Windows-only via `lift_protocol::guest_access`.

Same release command after change 65112→47024 then 73916→69860
(final layout placement and disabled recheck), exit 0. Median ns/draw
baseline `bb703aac` → final; synthetic, not game samples.

| Looks | Prep | Complete clean push | Complete OS watch |
|---:|---:|---:|---:|
|1|48→20|120→90|477→499|
|4|80→38|239→204|1019→948|
|12|227→75|636→504|3176→2759|
|20|413→142|1048→837|5318→4568|
|32|693→306|1772→1364|8509→7301|

Keep: 12/20 prep down 67/66%, clean push down 21/20%. Complete OS
varies (including slower singleton); not attributing OS deltas to
sorting alone. The remaining clean-push time includes locks, queries,
epochs, answer preparation and drop; it is not a measure of contention.
No dirty-stripe, frame-rate or live queue improvement established.

CPU gates, sequential, 600 s limits unless noted, all exit 0:

* `cargo test --locked -p cli --bin psxrs-build write_watch --quiet`
  67000→74332 44 then 73172→33020 45 passed. Differential 0–80
  members incl holes, ties, nesting; real duplicate epochs, overflow,
  failed query disables tracking, existing gaps, mapping and edge tests.
  Equivalence tests, no intended red behavior change.
* `cargo clippy --locked -p cli --all-targets -- -D warnings` 69104→72008.
* `cargo test --locked -p cli --test style --quiet` 61888→73192, 2 pass.
* `cargo fmt -p cli --check` 67308 (120 s), `git diff --check` clean.

## 22:00 — real Windows lift comparison plan

Lead ledger W-FL60-WATCH, AGENTS, docs/04 and FLWIN-BASE E0. Clean
`git switch --detach bb703aac`, `cargo build --release -p cli --locked`
73448→74628, copy release CLI to `target/fl60-watch-A.exe`, restore
`git switch wave-fl60-watch` (`daf50f3d`), same build 71184→53912,
copy to `target/fl60-watch-B.exe`. Both exit 0, 1800 s. SHA256 A/B
and existing warm package image:

    CC6C5DC0BC8219D3DFF8BFE467E78CFE819E84ABEC9DE7C682DA98FEEBB633D4
    17E11517CFEED743D592E6906171FF1B839A88C3C5C0B9FFF80FB73F217B55EC
    F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560

Freeze proposed `fl60-watch` through 020 then left/up/left and dwell;
test prefix, walk and neon holds and selector. Relink matching host
before each grant, check hashes. Strict supervisor, bytecode off, no
discovery, overrides or heavy overlap. `py scripts/play.py fl60-watch
@base --bus <bus> --seconds 720 --label watch-<arm>` with `@base` =
`--source target/packages/fl60/FirstLight_data --exe
target/packages/fl60/FirstLight.exe`. 810 s outer each. 02 check-a,
check-b then 04 a1,b1,a2,b2 only after both visually qualify. Review
prompt, translation, releases, closure and driver state after each.
No advances on missed 02. Match walk and neon separately; seconds 2–11,
no mid-hold captures; retain all stalls and check workload and caches.

`py -m unittest discover -s scripts -p test_play_fl60.py` 51072 red
missing route and selector; `-p test_play_*.py` 71932→34740 130 passed,
60 s. Prefix, exact aim and dwell, final eight steps and capture exclusion
checked. Review 025/026 prompt, 027/028 walk and Circle, 029/030 neon.

### 22:18 — strict 02 checks on bc12d206, stop before 04

Both `target/fl60-watch-<A|B>.exe relink --outdir target/packages/fl60
-o FirstLight --machine` (1800 s, 0), verified pinned host/image above
before launch and in run metadata. `build/play/20261212-` prefix.
Strict watchdog, frames ahead off, same 3888 modules, 909 graphics,
322 wave read/built, 252 given. Only one 0.3 ms early wave create each.
Chrome 32428/35696. Log + nvidia-smi confirmed 02 +1.4 s. Both 55/55,
30 captures, player/harness/runtime 0, no leaks, all listed PIDs gone,
no 153/4101, both devices code 0. SHA256 manifest/player.out/report.json:

* `220212-watch-check-a` relink 70056→72336, run 58856→61740→62872
  →70064→70020 (+71768), HWND 11274558 PrintWindow 63480/62728/63408.
  CPU 9–24%, 390.0 s, F6 8571/0, detached +36 ms, destroyed +131 ms,
  02 idle 67 MiB. Walk 346.62–358.60, Circle+LUp 369.61–381.60 front.

      697332C4066DF0B0EB627ADFBAA9F925B9C38799CF28BE663C828E743F96E9CE
      C5E8050A0CD0E00DAAE3548213D13C480772F560ACF40BD856BB3C0F1B17DF12
      1ADB35E97235CA3F04BF9FACE9A8592CB7C16056BC041BB3F189D9910A6AA9D2

* `220936-watch-check-b` relink 74576→63296, run 73756→9456→14000
  →73368→48876 (+49584), HWND 25889400 PrintWindow 73508/68712/28196.
  CPU 6–23%, 391.6 s, F6 8876/0, detached +39 ms, destroyed +227 ms,
  02 idle 49 MiB. Walk 347.56–359.54, Circle+LUp 370.87–382.87 front.

      67C4B47A0B4EB75548376429113FA9DEC54CFD7A8416EC4C40E1ED9BE7AFE09A
      BDF0A688A85AEFF74FCFCD97A932886764DC88E4EC2E37936F1ABA44F825F622
      D4764668A7B92D08E63C9EF266E899AF40F92D3A24929E9566A302139FBB04FE

Offline `py build/play/fl60-review.py check-a/check-b` 69744/58868
and `py -` 72228, 30 s each, 0. Both 322 validated records and no new
wave pairs. Right neutral and releases verified. A legs.jpg shows officer
023, left-stick instruction 025/026, translation past booth and Circle
027/028. **B fails the starting prompt**: owned 025 and game 026 still
glare, 027 emerging, Circle by 028. Both reach green rack and ESCAPE
DOCKS 029/030. Successful control script does not qualify B for timing.

At 020 bright centroids match (174,56)/(173,55), at 022 (194,66)/
(193,61). First across held 120 vs 90 ms front, next up 100 vs 110,
final left 90 each. A leaves glare 023. B still (220,60) at 026,
~30 left/46 above reticle. B descriptor bytes/flip ~0.66 MB for first
five seconds of LUp, 0.85 in sixth, 1.28 in seventh, then 1.39–1.46.
A starts at 1.34. The shift is consistent with delayed tutorial exit;
cannot tell passive dwell from input effect. Do not trim to a faster
or apparently matched subsection.

Diagnostics only (not speed arms), selector seconds 2–11. Guest
p50/p95/p99 in ms; front records aggregate accepted counts, not
per-present timestamps for shown percentiles. All over 16.67 ms;
zero in-window module/pipeline creates. No walked A/B inference.

| Check/hold | harness s | guest flips | guest p50/p95/p99 | front shown Δ/s | reads / read looks / programs / batch waits ms per flip |
|---|---|---:|---|---|---|
| A walk |348.69–357.69|165|54.92/58.44/63.63|131/7.1|25.98/20.72/17.75/5.80|
| B mixed |349.64–358.64|199|40.35/57.87/59.52|157/7.2|19.90/13.87/12.94/4.45|
| A neon |371.69–380.69|72|116.37/205.19/270.40|55/7.1|37.15/25.89/35.88/10.11|
| B neon |372.95–381.95|70|115.20/212.48/279.08|54/7.1|37.65/24.22/34.15/11.43|

No full 10 s group fits a 9 s selector. A 371.50–381.51 inside
neon hold: 4238 draws and 499 dispatches/flip, command 118.79 ms,
dispatch 34.96, dispatch bind drain 1.28, wave settles 1858.3 ms/82
≈22.66 ms per flip. B 371.49–381.49: 4275 draws, 503 dispatches,
command 124.68 ms, dispatch 41.70, drain 1.88, settles 1812.4/78
≈23.24 ms. Worker phases overlap. Next neon lever: attribute settle
time in `platform/wave_stream_retire.rs` to actual dependencies and
test retiring only required prefixes where independent, preserving
queue order, hazards and failures. Not evidence of a watch speedup.

Request new **02 only** calibration on both pinned hosts: after 023
`shot center ; 5` insert `press RUp~0.12 ; 0.6`, `shot lift ; 5`,
`shot dwell-more ; 8`, then existing `shot check ; 3` and tail.
Targets vertical residual and allows the observed delayed transition
before LUp. Reject if camera drifts or prompt absent. No retries;
04 a1/b1/a2/b2 unlaunched, would need route-matched authorization.

## 22:19 — revised qualification from 6f3e103b

Ledger 40–57 supersedes previous series. Add the proposed RUp and
5+8 dwell after 023; test frozen prefix and capture-free holds. Same
commands, relink and SHA pins, 810 s each, `watch-lift-a/b` on 02,
then only if both qualify `watch-a1/b1/a2/b2` sequentially on 04.
Require matched camera, 027/028 movement prompt, 029/030 translation
and Circle, independent 031/032 neon gate, clean exits and GPU health.
If 02 misses, stop and test feedback correction offline on saved views.

### 22:37 — revised route qualified; 04 A1 device loss before gameplay

`py -m unittest discover -s scripts -p test_play_fl60.py` red 74204
missing correction; `-p test_play_*.py` green 73872→62788 130 tests,
60 s. Route frozen at `4bf0572e`. Commands as above, one relink
(1800 s, 0) immediately before each launch, same pinned A/B host,
image and corresponding 697332C4…/67C4B47A… manifest SHA256 as
check-a/b. Strict supervisor, bytecode off, no discovery, frames ahead
off, no diagnostics, no heavy overlap. All runs read 3888 modules,
909 graphics and 322 wave pipelines. Prefix `build/play/20261212-`.
All listed PIDs gone after their run. Hash pairs below player.out.txt,
report.json. Local `py build/play/fl60-review.py lift-a/lift-b`
59536/73824, `py -` 69380/65744/38868 offline review, exits 0.

* `222021-watch-lift-a` 02 +1.4 s confirmed. Relink 74164→54180,
  74500→71848→64612→56972→55124 (+46820), HWND 23397904
  PrintWindow 30400/73316/73392. 407.4 s, CPU 5–24%, F6 8888/0,
  detach +44 ms, destroyed +149 ms, 02 idle 67 MiB. Front LUp
  363.76–375.75; Circle+LUp 386.92–398.89.

      0AD5D1FF60A42C75ED0ADDB0E3BB2C8725B8598EEB7DE54924DEDD75793EB42A
      6E51D7C3ED3A4BF7B8B80980F295A51493BCE987F7957B2A9D378E64F6EC0806

* `222804-watch-lift-b` 02 +1.4 s confirmed. Relink 72880→74336,
  61856→73492→74648→70960→69436 (+47112), HWND 37750370
  PrintWindow 72772/69992/70092. 408.0 s, CPU 9–24%, F6 8949/0,
  detach +34 ms, destroyed +128 ms, 02 idle 48 MiB. Front LUp
  364.12–376.12; Circle+LUp 387.51–399.50.

      5496E443641A5A50D011E89FA80F3F6F6192A69D33907A0718B47836A5BB1EDE
      297C464A2D1C13C13B773D4D875C6AC726D78F17E3EA6521CDA9B76602437DE1

02 both 58/58, 32 shots, harness/player/runtime 0, no leaks or
153/4101, both GPU codes 0, Chrome 32428/35696. Right neutral,
releases confirmed. Game and owned views in legs.jpg: stable officer,
booth, left-stick prompt 024–028, small horizontal framing offset
between arms but no dwell drift. Past booth to Circle 029–030 then
green canoe rack and ESCAPE DOCKS 031–032. No aiming miss. Both
252 wave keys given; no new wave records or in-window creates.

02 qualification diagnostics only; same capture-free 2–11 s selector.
Guest p50/p95/p99 ms, aggregate shown counts (no per-present timestamps).
All intervals over 16.67 ms. No complete 10 s command group inside a
hold, so no attribution of adjacent group timers to these samples.

| Check | harness s | guest n | p50/p95/p99 | shown Δ/s | descriptor MB/flip | reads / read looks / programs / batch waits ms |
|---|---|---:|---|---|---:|---|
| A walk |365.83–374.83|159|56.89/60.08/70.93|127/7.1|1.441|26.36/20.64/18.72/5.42|
| B walk |366.19–375.19|161|56.16/59.38/61.96|128/7.1|1.408|25.96/17.96/17.28/5.79|
| A neon |388.99–397.99|72|113.72/206.99/268.75|56/7.2|2.046|35.60/26.27/33.90/9.61|
| B neon |389.58–398.58|72|113.96/213.56/267.05|55/7.2|2.069|35.77/22.93/33.62/9.36|

#### Safety stop — 04 baseline A1

`223551-watch-a1`, host A **before** flat spans. Relink 69564→21132,
16656→71000→59736→67084→43856 (+65104), 04 confirmed +1.5 s.
CPU 5–13%, 04 4347 MiB 7% at start, 7440 MiB 60% at 20.4 s;
concurrent desktop PIDs in `target/watch-a1.out`. 2/58, 32.3 s,
intro capture acknowledged 24.55, Cross 24.61, accepted 718 from
24.92 through 28.16. No movement or PrintWindow stage reached.
Device lost stop +28.2 s, quit acknowledged, harness 1/player
3221226505. Detach failed on presentation retirement -4 +32 ms,
fatal +138 ms. Not a worker timeout. SHA256 player/report/lift-run:

    A643E0B138444599979A3D8908F3A56AB492305C728AF4B858EB4525A2348718
    C00AAC2FCD5D967676FB866C92324318E303637BF55FD7B8F6DF7D9B5151FEC9
    906CF715B7930488AC4C320CBD382570DE39C3EA4F53B69B4AB1ACC33441417A

Windows nvlddmkm 153 records 11794–11796 GPUID 400 Video11,
Display 4101 11797 recovered 22:36:21, two Application 1001
LiveKernelEvent 141 reports. Both RTX 5090s 616.92 code 0 and
responsive, 04 returned to 4324 MiB / 0% / 180 MHz. Package hashes
rechecked. Evidence preserved. **No retry, B1/A2/B2 not launched.**

`player.out.txt:324+`: Vulkan fence wait -4, IP unknown 0x201756520
precision 0x10, V#1 0x868020000; command 6 word 3053 not run.
Queue 16812 ready-or-failed (not completion proof), 16813–16820
unobserved. 16817 has 68 binds of 929b8015, 16818 d7fe6238 ×4,
16819 13 binds including alternating 35136/10092/6219/6921/6990/
5286/13809, 16820 five binds. Same queue pattern as FLWIN-BASE
13909–10 and 7788–91, not proof of the faulty instruction or submit.
No watch timing result. Recommend a separate bounded 02 diagnostic
with immutable flight snapshots and compute-to-draw settlement as
discriminator before considering another series. Keep settlement off
in timing; do not mix altered synchronization into these arms.

## 22:39 — boundary isolation plan from 41978db4

Remaining speed arms cancelled. Ledger 69–72: relink pinned A once,
verify hashes, strict supervised lift `py scripts/play.py firstlight-play
@base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --env
PSXRS_DIAG_DRAW_SETTLE=1 --label watch-boundary` once (150 s outer).
Verify bus, descendants, exits and driver health. Compare request
coverage with historical submissions, audit lifetimes and ordering,
check B 032 against retained views. No timing or cure inference.

### 22:43 — Windows lift isolation result

`target/fl60-watch-A.exe relink --outdir target/packages/fl60 -o
FirstLight --machine` 72520→72948 (900 s, 0). Full SHA256 before,
run.json and after match pinned check-a above: CC6C5DC0… host,
F3BB72D8… image, 697332C4… manifest. Exact command above with
`PYTHONDONTWRITEBYTECODE=1 PSXRS_FL60_SUPERVISE=1`, frames ahead off.
`build/play/20261212-223956-watch-boundary`, 62528→33328→72756→74008
→59008 (+72016 conhost). Bus 02 confirmed by log and nvidia-smi +1.5 s.
Chrome 32428/35696, CPU 4/12/15% min/mean/max. 62.0 s, harness 1
solely scheduled cutoff 7/175; quit acknowledged, player/runtime 0,
F6 363/0, no reported leaks, faults or cleanup errors. Detached +44 ms,
DestroyWindow true +147 ms. All PIDs gone, no new 153/4101, both
cards code 0, 02 idle 48 MiB. SHA256 player.out.txt/report.json/result.json:

    982F85DA986F937C7AEFD45550BAF4A69C2532EB0FD3E1D4F6E5FE2A01E47F05
    7538DE8959CBB39AC308B2F2CF8C79EFE9029974B308D72BDF2AB63D2A91C7EE
    D5DF87A8D363C5AE299047026327FE0E335D19DB923172CA437F58CE39639138

Game captures 001–003 show title figures, NEW GAME and story text
(`build/play/watch-start.jpg`, not a separate window check). First
ten-shell match at settlement 49; final **4790 settled, 1 already
idle, 1581 matches**. `renderer/execution.rs:17–25,151` arms after
dispatch, retires before first draw shell, observes requests before
handoff. `draw_settle.rs` resets partial matches on dispatch but does
not require a particular predecessor, or even a fresh settlement for
each match. Thus both mechanisms exercised; no joined proof that one
particular 68+4 stretch preceded the ten requests, or of GPU completion.
No loss ring on clean exit. Different bus and serialization from A1.

#### Offline comparisons and lifetime audit

`py -` 74540/60360/72720/74036/74360 (30 s each, 0). Last check
asserted four consecutive submission summaries equal across **183605
13908–11, 191400 7788–91, 223551 16818–21** (A1 queue numbers one
lower). Compare guest program, group triples and repeats, draw module
pairs, counts, instances and repeats, excluding handles and lane keys.
68 × 929b8015 in 19 groups of repeats, 4 × d7fe6238 [2,1,1], then
13 and 5 pipeline binds. Lane keys 83a20c3d…/27da8013… in 183605
and A1 versus f7ca7bb3…/de341340… in 191400; not byte identity.
7790's detailed 16 draws include 10692, 3435 and 11979 omitted by
the binding summary; #4–13 exactly supply the detector's counts and
module pair. Neither other summary proves those extra draws. Old
13909 “finished” withdrawn per FLWIN-BASE:800; 7789 fence /81 wait
failed, 7790/91 unobserved, 13911 unconfirmed. No guilty submit known.

* 7789 run 1313: all eight kept b0/2/3/4 reads (dispatches 2,4)
  have an earlier copy with identical run, scratch, guest address,
  logical length, slot and size. No intersection with preceding b5
  stores in that run (four 492-byte outputs). This does not cover
  missing 7788 inputs. 7790/91 separate descriptor epochs 942/641,
  64 distinct sets; shared v0 only as documented in FLWIN-BASE:1066.
  #4 b0 read then #5 kept 28656 bytes, same edge, not a full-content
  check. No guest address linking b0 to b5 proven by these snapshots.
* `platform/wave_stream.rs` begins/ends with `wave_batch.rs:143`
  ALL_COMMANDS write→read/write barrier. Windows non-range lanes
  barrier after copy-back. `wave_stream_retire.rs` waits before
  recycling; failed waits leave the run sent. `wave_lane.rs:182`
  resets parts only when idle. A stale *value* need not be freed memory.

#### Next discriminator — kept copy across a run change

`wave_lane.rs:157–159` selects `opened`, plans places, then records.
`wave_lane_kept.rs:117–120` checks the supplied run against the copy
and current writes, not that it is still open. Flight lock is released
between these operations. A landing thread (`executor/deferred_shared.rs:
137–153` → `wave_flight.rs:113–130`) can retire on an overlapping host
write. `wave_lane_record.rs:95–114` reacquires and calls `command()`,
which may begin a new generation, without revalidating kept places.
Risk: old scratch remains allocated but no longer represents guest bytes.
Not observed in 7789; not established as the cause of either symptom.

Proposed CPU test first, no game: seed run N with read-only copy X,
select kept X, force retirement and overlapping host write X→Y between
placement and record, reopen N+1. Assert no old-slot bind or dispatch;
require replan/copy Y. Also force retirement before lookup, same-run
reuse, idle unrelated access and failed retirement (no handoff). Test
the production generation guard under the flight lock, not a mock of
its answer. If reproduced, reject stale plans before recording and
rebuild placements **and descriptors** under a stable generation.
For later diagnostics count planned vs actual run mismatches with kept
slots and intersecting writes before dispatch, retain first offending
tuple. Zero mismatches through a reproduced loss excludes this path
for that occurrence; a mismatch alone does not establish a TDR cause.

#### Visual exception

`build/play/watch-streak.jpg`: A/B rows, game 031, owned PrintWindow
031, game 032. B 032 alone shows a pale tapered wedge from near the
character's head to the right edge. At 1920×1080 in x=[960,1920),
y=[540,810), pixels with all channels >200: A 031/032 531/440, B
459/**28393**; earlier check-a/b last pairs 296–409. B capture requests
400.66 and 404.80 front seconds: adjacent saved shots, not consecutive
frames. No later shot or simultaneous 032 PrintWindow. Flag possible
render artifact, not verified normal neon, persistence or watch causality.
Movement remains visible; visual correctness at B's endpoint is open.

## 22:44 — CPU-only generation investigation from dea7bc20

Trace actual landing and worker paths, proof/queued restrictions and
stream locking. Exercise the production placement decision across
retirement and rollover without Vulkan. If reachable, plan once under
the recording guard after opening the real generation; keep imports
outside it. Check reuse, failed retirement, alias and allocation
behavior, targeted GPU CPU tests, formatting, Clippy and style.

### 22:53 — fb15232e: one flight guard for lane selection and recording

**Correction to the proposed interleaving:** a pending EOP write
directly overlapping the next lane read is not a good witness.
`renderer/compute_lane_run.rs` calls `compute_lane_labels::land_reached`
before the platform run. It queues eligible proven labels or lands
them via `sections_for` (including a 256-byte margin). A queued label
does not call `before_host` again on landing. No-proof writes settle
synchronously. Bind work drains before dispatch.

**Reachable alternative, by call-site inspection:**

1. With memory and events attached, lift `graphics/host_calls.rs:88`
   starts `gpu-labels` via `land_as_done` before `submit_ahead`.
   `executor/submission.rs` installs the renderer's shared wave flight.
   The command thread and `executor/lander.rs::serve` are distinct.
2. A lane reads L. An END_OF_PIPE word write to L then sends the
   dispatches (`operation.rs:54–55,135–140`), not a retirement.
   Unlike a CS_DONE word, this is not a `memory_queued` fast path.
   `renderer/recorder.rs::send` returns a proof. `Ordered::push`
   joins the previous sent proof; neither proof removes L from
   `Writes::reads`. The lander can be scheduled later even when ready.
3. Later deferred lanes in one open run, disjoint from L and not
   requiring another settle, copy read-only X, then store four bytes
   inside X via a different binding range. This is across dispatches,
   not conflicting aliases within one dispatch. The narrower key
   doesn't remove X. `Writes::touch` normally prevents reusing X.
4. Between old `open_run()` and `copied_place()`, the ready nonqueued
   label lands. `deferred_shared.rs::land` calls `before_host(L,4,true)`.
   The **earlier** read of L is still tracked, so `Writes::reaches`
   retires the whole stream, including the later store. On success
   `wave_stream_retire.rs:108` resets Writes. No concurrent change to
   the runner-owned Kept table is needed. The old lookup combined the
   saved run number with cleared history, accepting stale scratch;
   recording could then begin another run. The label never writes X.

This path needs a retained hazard, asynchronous proven nonqueued
landing, and the indicated scheduling gap. It is not a claim that
either historical symptom encountered those conditions.

**Fix and lock scope.** `kept::recording` takes the existing per-flight
guard once, sends a full run first, calls `command()` once and passes
that stream and command to `record`. Placement uses the actual
`stream.opened` and `stream.writes` together. The guard covers final
placement, validation, descriptor updates, copies, dispatch and hazard
publication. No retry, second slot allocation, added wait or global
lock. Prior set capacity/settlement logic and post-record send/settle
remain outside. `follow`, `reach`, straddling imports, pipeline and
set allocation precede the guard. `locate`/`spans` inspect existing
mapping metadata; word slots copy prepared host words. No guest access,
label queue/entries acquisition or recursive flight lock in added scope.
The existing entries→flight landing order has no new reverse edge.
Send/open errors return before placement. Failed waits still retain
sent work per `retire_now`; no change to its error handling.

**CPU verification**, Windows, bytecode off, no Vulkan/dump opt-ins.
Cargo commands serial, 600 s limits except fmt 120 s:

* `cargo test --locked -p gpu --lib landing_a_label_cannot_hide -- --nocapture`
  67972→74308 red 101 on extracted split-lock order, 65776→65824
  green 0. With rollover and failure controls added, replayed the
  guard drop/reacquire between begin and placement in the production
  coordinator: `cargo test --locked -p gpu --lib wave_run::lane::kept::tests --quiet`
  30272→74188 red 101, 8 pass, only regression fails: run 7,
  slot 16384, 260288 bytes returned despite the interior store.
* Restored continuous guard. `cargo test --locked -p gpu --lib --quiet --
  wave_run::lane wave_flight wave_stream::writes executor::lander
  executor::deferred executor::tests::device_writes wave_order`
  64612→64344 green 61 passed. Device-gated bodies skipped. Regression
  runs the production guard/rollover coordinator, Writes and Kept
  lookup. A scoped competing thread attempts retirement at the gap
  and after unlock, without sleeps. CPU substitutes for driver
  commands and successful retirement's history reset. Controls cover
  full send before begin, failed send/open without handoff, same-run
  reuse and unrelated write. Existing lander tests exercise proof
  ordering and actual worker callback separately.
* `cargo fmt -p gpu` 66716, `cargo fmt -p gpu --check` 66632,
  `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  74672→70408, `cargo test --locked -p cli --test style --quiet`
  74016→6348 (2 passed), `git diff --check` clean.

No device execution, gameplay, speed, TDR or wedge result. Remaining
device check: compare readback after the interior store against the
fresh range with and without an intervening successful retirement.

## 22:55 — device verification plan from a9ee7f0f

Ledger 80–90. One opt-in `kept_interior_store` on bus 02, 600 s:
require real scratch reuse before a narrower interior store; compare
continuous and retired paths, changed word, old outputs and sentinels.
Only after device readback succeeds, clear fixture environment, build
release CLI and relink retained warm package once. Pin host and image,
keep A/B, one strict `fl60-watch` on 02 (`watch-generation`, 810 s).
Review owned views, prompt, movement, endpoint, frame diagnostics,
driver health and exits. No causal inference from a single run.

### 23:06 — 8dcb92df Windows device readback and default lift

Checked previous report with `rg` and raw UTF-8 `py -c` 72400,
Unicode categories `py -` 64912: no stray C0/DEL or Unicode control/
format characters. PID arrows are U+2192 (E2 86 92), not SUB bytes.
Bytecode off throughout. No new production changes. Fixture compile
`cargo test --locked -p gpu --lib --no-run` 46820→68756,
`cargo fmt -p gpu --check` 72064 (120 s), `cargo clippy --locked
-p gpu --all-targets -- -D warnings` 55396→43856 and `cargo test
--locked -p cli --test style --quiet` 71872→73668 (2 pass), all 0,
600 s unless noted. `git diff --check` clean.

**22:56:46, bus 02 once**, 600 s, `PSXRS_VULKAN=1 PSXRS_GPU_BUS=02
cargo test --locked -p gpu --lib kept_interior_store -- --nocapture
--test-threads=1`. pwsh 67432→61148→65784→34988, exit 0, 1 passed,
0 ignored, 0.46 s. `target/kept-interior.out` and `.err`: test PID
34988 printed NVIDIA GeForce RTX 5090 at PCI bus 02 device 00,
actual wave pipeline creation and both post-assertion lines:

    retire=false hits=1 outputs=[7, 7, 99] interior=99 sentinels=60
    retire=true hits=1 outputs=[7, 7, 99] interior=99 sentinels=60

Fresh owned guest section per path; device load at offset 16 of a
64-byte V# twice, 4-byte store via separate interior V#, load again.
Host writes through GuestAccess panic. The second load hit a kept
scratch copy, the large key remained after the narrow store and the
third load added no hit. Verified retirement count 0/1 before final
settle, 1/2 after; the explicit intermediate settle also exposed 99.
All other dwords in source and three destination ranges retained
0xa55a1234. Both orderings give the same readback, not a forced
device-side reproduction of the CPU scheduling gap. All PIDs gone,
02 idle 47 MiB. Removed both fixture variables before rebuild.

`cargo build --release -p cli --locked` 60476→64900 (1800 s), then
`target/release/psxrs-build.exe relink --outdir target/packages/fl60
-o FirstLight --machine` 41084→72404 (900 s), both 0. Retained A/B
hashes checked unchanged. 6279 module-cache bin files before relink;
pipeline cache SHA256 identical across relink. Release CLI = package
host; host/image/manifest matched run.json and post-run hashes.
SHA256 host, image, manifest, pre-play pipeline cache:

    4A93FE7AAC7F3E57A4E80AECD15D9D21F836A88DAB19BDBF58C9FFD47A4E678D
    F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
    55522C1895ECAE5C54552D94888769CD148F6E8FC5B3B5CCF08503050D418381
    D0B587B60202165454A7263CAC885B552085A0F97191C9D8BC2C1D37E8CAA453

**22:57:53 `build/play/20261212-225753-watch-generation`**.
`PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch @base --bus 02
--seconds 720 --label watch-generation` (810 s). Strict watchdog,
frames ahead off, default lift, bus 02 log + nvidia-smi +1.4 s,
Chrome 32428/35696, CPU 5/19.7/25% min/mean/max. 73320→48796→28812
→58644→71344 (+64496 conhost), HWND 28837504 PrintWindow
52672/71768/72640. 407.4 s, 58/58, 32 captures. Harness/player/
runtime 0, no faults or reported leaks, F6 8761/0. Detached +35 ms,
destroyed +147 ms. All listed build/run PIDs gone, 02 idle 47 MiB,
both cards code 0, no new 153/4101 across grants. SHA256 player.out.txt
and report.json:

    88968C4439308CAD1757C43F8ABF794731C5A96AD8B7476EA059FD4C4782579A
    C87804B4899D6E7E9108DCD939276EA352ADCB4AD0E5A785351161EA36BA1A8D

Offline `py build/play/fl60-review.py generation` 70720, `py -`
58216/64912/74148, 30 s, 0. Boot 3888 modules, 909 graphics,
322 wave built, 257 given, one early 0.3 ms create. 322 validated
wave records, no new pairs or movement-window module/pipeline creates.
`review.jpg`, `legs.jpg` and full-size 032: officer 023, stable move
prompt 024–028, translation past booth to Circle 029–030, green rack
and ESCAPE DOCKS 031–032. Front LUp 363.55–375.55 and Circle+LUp
386.82–398.81, right neutral, releases confirmed. No previous white
wedge visible. Different endpoint effects: red border and magenta
glow also in owned 031. Same bright ROI 544/2349 pixels; 1978 of
032's bright pixels are in x=[960,1100) around the character. No
claim of effect fidelity, TDR prevention or wedge correction.

Capture-free seconds 2–11. Guest percentiles ms; shown aggregate only.
All guest intervals over 16.67 ms. No comparative speed inference.

| Hold | harness s | guest n/FPS | p50/p95/p99 | shown n/s/FPS | descriptor MB/flip | reads / read looks / programs / batch waits ms |
|---|---|---|---|---|---:|---|
| Walk |365.61–374.61|156/17.35|59.07/64.63/73.61|123/7.1/17.32|1.484|26.77/18.22/21.06/5.45|
| Neon |388.89–397.89|73/8.21|113.36/202.12/275.25|56/7.1/7.89|2.062|35.96/23.75/34.64/9.82|

Neon one >250 ms interval. Adjacent 391.64–401.65 s group includes
release: 4113 draws, 497 dispatches, command 110.22 ms/flip,
dispatch 33.69, looks 40.05. Overlapping work, not selector timing.
