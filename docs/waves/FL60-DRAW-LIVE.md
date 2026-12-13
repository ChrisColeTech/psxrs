# W-FL60-DRAW-LIVE — X9 Windows lift diagnostic qualification

Lead `docs/05` diagnostic qualification. `425a63a5` pinned build, then
`wave-fl60-source-live` `487fdd82`. Plan: `scripts/play_preflight.py`
accepts the exact optional indexed flag only on the named source probe;
`scripts/test_play_scout.py` covers both settings and negative controls.
Preserve every existing supervisor, route, snapshot, bus and timing gate.

Run scan first; require clean teardown, visual movement, full three-map
coverage, byte reconciliation and unchanged pins before indexed. Stop
on failure. Use the `FL60-SOURCE.md` window rules and `c9315768` timer
semantics. Compare workload, make, total insertion and nested selection
per flip and per eviction, including low misses and the burst. Hit refresh
is outside these timers. No parity assumption or speed qualification.

## Blocked at scan move gate — Dec 13, local UTC−05

**No indexed launch.** `20261213-171412-draw-scan-01` stopped at step
15/21: the required left-stick prompt was absent in 009. The character
was still crouching at the flashlight. No move acknowledgement, walk or
Circle input. Scan did not qualify; stop-on-first-failure applies.

### Build and harness

`D:\Projects\psxrs-fl60-save`, clean `wave-fl60-draw-pinned` `425a63a5`
on `d6d47e6f`. All Python via `py -B`, `PYTHONDONTWRITEBYTECODE=1`.
Prelaunch gates exited 0:

* 17:10:20–48 shell 80432 → 64160 `cargo test --locked -p gpu --lib source`
  (600 s), 91 passed, one ignored. 17:10:58–17:11:30 shell 79504 → 79436
  `cargo build --release -p cli --locked --target-dir target/source-pinned-host`
  (1800 s).
* 17:11:58–17:12:05 shell 77148 → 77012 `shutil.copytree` from
  `target/packages/fl60` into absent `target/packages/fl60-draw`, link
  checks and sorted full inventories as in `FL60-SOURCE.md`. Copy matched
  original before/after. No previous staging reused.
* 17:12:11–16 shell 78148 → 76052 `target/source-pinned-host/release/psxrs-build.exe
  relink --outdir target/packages/fl60-draw -o FirstLight --machine`
  (900 s). Retained image unchanged, not linked. 17:12:22–25 shell
  83732 → 79668 checked pins. Only player, headless and manifest differ.
* Clean `git switch wave-fl60-source-live` to `487fdd82`. Wrote plan
  before script edits. `3eceb1be` accepts one optional `PSXRS_DRAW_LRU=1`
  between source miss and harness bus only. Negative tests include
  missing, duplicate, reordered, misspelled, wrong value, scenario-injected
  and non-probe flags, discovery, supervision, bus, frames and deadline.
  No pre-change red run. 17:13:13–16 shell 73960 → 75316 `py -B -m
  unittest discover -s scripts -p 'test_play_*.py'` (180 s), 172 passed.

Full SHA256 verified again pre/post (70988 at 17:14:04–08 and 77148
at 17:17:35–39), 6,574 files per tree. `run.json` matches file pins.

| Item | SHA256 |
|---|---|
| Original | `1097b3ce10c4ce52a1ae09702e8c6bd10a727fd1168590ff2ee7cb8b517b238c` |
| Draw staging | `2f209c077a8d909c8591c259fb6cbecd439061d559055bf0abccef04eff474c5` |
| Both caches, 6,327 bins each | `1fcff945f6b9a415ef2316bb3912adf20a72567b99a32a59dbf5f857116712da` |
| Release and both hosts | `20f92c018c437278df6be3689da3673762cbfaa23632e99b4fb5c7db14ab6938` |
| Manifest | `37c9cbacef9f77872aaadaca13fde9b711d11a049322fb6edcf425ae89834a7a` |
| Lift image | `f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560` |

Runner `34217976`, CPU/functions headers `796957d0`/`27125c6f`,
runtime C/object `5bd5d2b1` equal by full hash. Incoming and Windows
snapshot inventories matched; staged save hashes and marker verified.

### Only launch (450 s outer)

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-draw/FirstLight_data `
  --exe target/packages/fl60-draw/FirstLight.exe --bus 02 --seconds 360 --label draw-scan-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

17:14:12–17:17:24. Active RDP #7 session 1, Default desktop, no owner
game; Chrome 32428/35696 only on 02. Log and nvidia-smi confirmed 02
at +1.4. CPU 10–33%, mean 26.21% over 19 samples. First missed status/
4 s guard from +0, 809 status replies, 808 accepted-present readings
6→5757. Both 5090s healthy code 0 before/after; 02 returned to 72 MiB,
0%, no new System 42/153/4101/141 events.

Private `D:\Projects\FL60-local\draw-scan-01` holds PID log, supervisor
logs and previews. Shell 61364 (+31876) → py 81380 → Python 74764 →
player 76404 (+81428) → lift 25676; report 83676. Thread 82812 set and
restored awake (previous 0x80000000/0x80000001), supervision cleared.
Owned tree and sampled helpers gone; 81380 briefly reused by later rg.
PrintWindow 74644 verified HWND 6097548 owned by 76404, 1252×676.
Other visual helpers 81716/82124/81464.

001 and PrintWindow showed highlighted Continue (+44.78 confirmed);
003 showed pier and right-stick flashlight instruction (+73.66 confirmed).
Guest observed Cross at 44.765 and all four stick pulses:

| Right stick | Press ack s | Guest read → neutral s (`read_us`) |
|---|---:|---:|
| Left | 73.72 | 73.673→73.850 |
| Up | 91.09 | 91.039→91.211 |
| Left | 105.38 | 105.337→105.529 |
| Up | 121.75 | 121.707→121.844 |

Clock origins differ. 004–007 show changing aim; 008 +140.81 and
009 +149.78 still show the reticle to the right of the light, without
the move prompt. `009-move.png` SHA256
`3d4e5f33c1b1547c904588efc31786fff5cf8041190852ba6a690bccbe2403cd`.
Withheld nonce; 35 s checkpoint timeout, three cleanup releases
acknowledged +185.05…185.11. Harness exit **1**, 187.3 s, 14/21,
nine captures. Quit → quitting, player/lift 0, presentation detached
before DestroyWindow true, no reported faults, leaks or cleanup errors.

### Scan evidence only

Private `build/play/20261213-171412-draw-scan-01` SHA256:

* `player.out.txt` `a75775f31be21373c28cc83dd453a52343b0659735e9f8405f89510d87375d5c`
* `frames.csv` `922e613fe73b68d4cc9c139984758fe9b4872c3411fb44856802da1d2efd87a3`
* `steps.jsonl` `0d13cc9fa8befd7cb636779da6d2c8b9276b1d310a22c9ce55e20147ccc49c31`

Offline helpers 69776/83644. Scan environment confirmed, both diagnostics
on. 83 intact raw labels, no interleaving or repair. One begin/end per
map, contiguous sequences, increasing completion buckets, no drops.
Coverage +0.959935…0.959951 through +185.220655; wall span minus elapsed
−300/+200/+200 ns. Boundary and metrics lines follow all source records.

| Map | Rows | Absent | Bytes | Evictions | Make ms | Insert ms | Nested search ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Draw | 28 | 1,238 | 1,333,288 | 214 | 7.2508 | 2.5836 | 2.1979 |
| Fetch | 24 | 575 | 147,200 | 0 | 1.2366 | .1234 | 0 |
| Compute | 25 | 101 | 341,868 | 0 | .7510 | .0511 | 0 |

No changed, failed validation, failed make, replacement or quick return.
1,822,356 successful B = all 5,761 CSV rows. No ≥1 MB row. Excluding
the first uncounted row removes Draw seq 0 (920 B); `play_frames` shift
+1.152029 s, 5,760 intervals +1.258338…185.176018. Across these mixed
startup/tutorial intervals make 1.5875 µs, insert .4754 µs, nested scan
.3816 µs per flip. Draw seq 11–27, where every insert evicts, give
186 evictions, 256,848 B, 20.91 µs make, 11.26 µs insert, 10.31 µs
nested scan per eviction. Seq 10 mixes fill and eviction. The stationary
checkpoint wait +151…160 (215 intervals) has zero CSV program bytes and
no source rows even with ±100 ms edges. No per-eviction denominator there.
These are diagnostic wall times including scheduling and observer costs.

**Unqualified:** no walking burst, low-miss travel, neon, indexed timings
or pair. Next test under separate authorization: compare flashlight aim
after 007 to successful routes and test whether a bounded, visually gated
aim correction reaches the left-stick prompt. Guest input delivery alone
does not prove target acquisition. No retry or speed inference.

## Renewal after `bf8b94aa` — plan

009 shows the reticle below/right of the flashlight; successful
source-close-01 instead shows the officer and left-stick instruction.
In `scripts/play_scout.py` and the `QuietRun` source-probe dispatch,
allow up to four operator-selected right-stick cardinal pulses (0.08 or
0.12 s) only at move, each bound to the latest picture and nonce.
Require release, neutral status, guarded settle and a new picture before
another decision. Keep the overall deadline and reserve route time.
Test stale and queued commands, scope, limits, release/neutral failures
and normal passage in focused `test_play_*` cases before the Python gate.
Reverify existing assets, no rebuild. Renewed labels `draw-scan-02`,
then `draw-index-02` only after clean qualified scan. Exclude tutorial.

### Renewal outcome — both routes complete, walking loads unmatched

**Indexed ran in title with complete diagnostics.** Both 009 pictures
already showed the left-stick prompt. Zero corrections in either arm.
Scan had 66 consecutive ≥1 MB walk flips; indexed had none in that
cut. Do not attribute disappearance of the burst to the recency index:
an exact LRU should not change misses on an identical reference stream.
The strongest comparable high-load observation is later during the
timed Circle hold, not proof of matching movement or frame gain.

#### Code and gates

`9dfd9043` on `wave-fl60-source-live` from `bf8b94aa`. Only guarded
source-probe move accepts `aim move FILE NONCE RLeft~0.08` or the other
seven exact cardinal/duration combinations instead of `ack move FILE
NONCE`. Append one newline-terminated line to run-local `commands.txt`.
The printed ack supplies FILE and NONCE. All prior lines must remain
intact. Each correction checks neutral effective input, exact press,
explicit axis release after the timed pulse and neutral status again;
12 s supervised settle, recapture and fresh nonce. A correction never
confirms movement. Fifth picture accepts only ack. Each decision has at
most 35 s, bounded by the original deadline less 95 s for the route;
require a further 24 s headroom before issuing a pulse.

`py -B -m unittest discover -s scripts -p 'test_play_*.py'` (180 s),
17:22:29–32 shell 80180 → 85888 exit 0, 179 passed. Seven synthetic
`test_play_aim.py` cases: four directions with fresh proofs then Circle;
fifth refused; stale proof; invalid/queued lines; scope/guard/reserve;
missing press and refused release; missing neutral. Existing ordinary
flow and timeout cases passed. No red run: scan-01 demonstrated the
route failure. Recovery itself remains synthetic-only.

Same Python policy, worktree and **exact scan command above** except
`--label draw-scan-02`; second command substitutes `--label draw-index-02`
and inserts `--env PSXRS_DRAW_LRU=1` immediately after
`--env PSXRS_DIAG_SOURCE_MISS=1`. Both 360 s, 450 s outer, serial, no
retry. `run.json` confirms both diagnostics and 02, indexed flag absent
then `1`. No build or relink. All full pins in the table above matched
before/after **each** arm including 6,327 bins, both packages, release,
host pair, image, generated files, runner and manifest. Snapshot checks
as above, including staged saves and markers. Verification helpers
83936/86020 then 71668/68712. Scan exit, motion, full map coverage,
clock and byte windows, shutdown edge and health checked before indexed.

#### Custody and visual proof (Dec 13, UTC−05)

Private `build/play/20261213-172352-draw-scan-02` and
`build/play/20261213-172828-draw-index-02`; PID logs, supervisor output
and previews under `D:\Projects\FL60-local\<label>`. No media committed.

| Evidence | Scan | Indexed |
|---|---|---|
| Supervisor local time | 17:23:52–17:27:32 | 17:28:27–17:32:06 |
| Shell (+console) → py → Python | 80580 (+85444) → 85468 → 85112 | 77728 (+83300) → 81908 → 78852 |
| Player (+console) → lift | 76600 (+75224) → 81672 | 65316 (+85312) → 23332 |
| Awake thread / report helpers | 72472 / 66852 | 82908 / 83176, 69524 |
| PID-owned PrintWindow HWND | 21824822 | 14221814 |
| Visual helpers in order | 83604, 86412, 80164, 80936, 84112 | 81672, 72628, 68580, 81760, 84508 |
| Bus confirmed by log and nvidia-smi | +1.4 | +1.5 |
| CPU %, 21 samples each | 7–33 mean 26.57 | 7–35 mean 27.05 |
| Status replies / accepted presents | 849 / 11→5538 | 838 / 13→5333 |
| Continue, pier, move, Circle confirmed s | 45.75, 76.53, 162.83, 195.17 | 45.17, 74.59, 160.34, 192.94 |
| Walk ack / guest forward→neutral s | 162.86 / 162.800→174.786 | 160.41 / 160.365→172.365 |
| Neon ack / guest Circle+forward→neutral s | 195.24 / 195.174→204.169 | 193.00 / 192.983→201.957 |
| Harness duration / recovered 02 | 213.1 s / 76 MiB, 0% | 211.0 s / 75 MiB, 0% |

Both: active RDP #7 session 1, Default desktop, no owner game, only
Chrome 32428/35696 on 02 at preflight. Strict first missed status/4 s
guard from +0.02. Same-thread awake set/restored (previous 0x80000000/
0x80000001), supervision cleared. Harness, player and lift exit 0,
21/21, 13 captures each, five cleanup releases each, quit acknowledged,
presentation detached before DestroyWindow true, no reported leaks,
faults or cleanup errors. Tracked trees gone (PID reuse includes 80164
by Chrome and 81672 by a later preview). Both 5090s healthy code 0,
no new System 42/153/4101/141. Both grants spent.

Inspected both 1252×676 PrintWindow captures and 001 yellow Continue,
003 flashlight instruction, 009 officer and left-stick instruction,
010/011 advanced along lamps with Circle prompt, 012 dissipating neon
and 013 neutral at the water gap by the net bin and green rack. Cross
and all four original camera pulses reached guest; no extra input.
Guest edges use `read_us`, not harness time. No in-hold captures;
endpoints establish displacement, not uninterrupted travel.

#### Coverage and reconciliation

Offline helpers 86236/75900, 85172/66180, 35368/85752, 73844,
85372/66076. SHA256 of private evidence:

| File | Scan | Indexed |
|---|---|---|
| player.out.txt | `b0c553f0822cf66ddf7ecd34773f1d8e72a79395932cce7fe510b29a83fe889f` | `d4eb4ea40ffd82e6b98fbd4f407d2ea54ccfb08def9b8a2320f00935bc99452a` |
| frames.csv | `236282e7ad4dbaaa4e2fed26fdb82d3ac8c92f0db72836c273e0411af61f934f` | `948c8cf847384c126efda9d3967acccd0618aa646bb187f1cd28c286f7dba15a` |
| steps.jsonl | `7ad5a2539fdfb3ca06af64a2516838e1ad9e480c1747cd523d1fd71118da9529` | `b246489b686a2856234d6964f663b5d7f8eb82c8b239b22211833e85ff11c500` |

One intact begin/end for each Draw/Fetch/Compute, contiguous seq,
increasing 250 ms completion buckets, zero dropped or incomplete.
No split lines: boundary/metrics preceded scan records and followed
indexed records. Rows 121/71/53 vs 105/68/54. Unix span minus elapsed
−300/0/0 ns vs +100/+500/+500 ns. Map coverage +0.9262…210.8785 vs
+0.9645…208.8688. Whole-stream absent 179,032 vs 121,548, evictions
176,667 vs 119,183. No changed, failed validation, failed make or
replacement in either. `play_frames.read/shift/select` shifts +1.115266
and +1.142106 s. No builds in cuts; one wave creation each at startup.

Full-stream byte equality **fails at the recording boundary**. Before
Draw seq 118 scan and 102 indexed, cumulative CSV and loader bytes match
exactly at 215,814,860 and 140,592,924 respectively. Last CSV ends
+210.743317 / +208.773972 inside the final Draw rows ending +210.876511 /
+208.866127. Excluding/including that row brackets CSV:
223,626,332 ≤ 225,155,164 ≤ 226,711,156 and
148,701,856 ≤ 150,146,092 ≤ 151,738,564. Excess 1,555,992 / 1,592,472 B
is consistent with pending work, not individually assignable. No edits
or invented flip. Both walk windows independently reconcile exactly.

#### Workload-normalized results

Whole intervals relative to press ack. Walk +2…11, low control +2…5.5,
early neon +2…4.17. Exploratory held +6…8 **only** for high-load cost,
not a movement cut. Bounds use first-to-last row spans wholly inside
actual edges contracted 2 ms vs touching edges expanded 2 ms. All
selected CSV byte totals fall within the corresponding envelopes.

| Cut | Actual span s | Flips | CSV B | Loader B lower…upper | Draw evictions lower…upper |
|---|---|---:|---:|---:|---:|
| Scan walk | 164.876–173.844 | 151 | 79,528,912 | exact | 60,356 |
| Index walk | 162.431–171.368 | 152 | 71,296 | exact | 66 |
| Scan low | 164.876–168.314 | 60 | 82,184 | 46,096…88,832 | 44…72 |
| Index low | 162.431–165.888 | 61 | 37,944 | 20,136…38,456 | 28…40 |
| Scan burst | 168.797–172.786 | 66 | 79,026,840 | 76,653,064…79,418,416 | 58,082…60,264 |
| Scan early neon | 197.309–199.253 | 17 | 183,400 | 130,320…246,344 | 80…164 |
| Index early neon | 195.085–197.125 | 17 | 180,504 | 130,320…223,784 | 80…146 |
| Scan held | 201.309–203.201 | 14 | 20,941,592 | 19,539,416…25,278,992 | 15,426…20,034 |
| Index held | 199.037–200.975 | 14 | 20,761,568 | 19,353,800…25,045,592 | 14,918…19,734 |

Walk Draw bytes 79,524,048 vs 67,712, Fetch 19 vs 14 loads, Compute
zero. Quick returns 60,282 vs 38. Split +2…6 / +6…11: scan 67 flips
497,920 B / 83 flips 77,841,128 B, indexed 68 flips 66,088 B / 83
flips zero. One crossing flip omitted per split. Scan burst averaged
1,197,376 B/flip. Indexed first ≥1 MB pair ended +173.032…173.110,
after guest walk release. No indexed walk burst comparator.

Elapsed ms per flip across all maps below; last column is **Draw only**
µs per eviction for the touching set, in make / inclusive insertion /
nested search order. Every Draw load in these sets evicted. Ratios of
touching sums are estimates, not upper bounds on individual events.

| Cut | Make ms/flip | Insert ms/flip | Search ms/flip | Draw µs/eviction |
|---|---:|---:|---:|---|
| Scan walk | 1.0051 | 3.2165 | 2.9631 | 2.512 / 8.047 / 7.413 |
| Index walk | .00246 | .00064 | .00010 | 4.450 / 1.324 / .236 |
| Scan low | .00392… .00562 | .00716… .01126 | .00615… .00981 | 4.082 / 9.332 / 8.172 |
| Index low | .00209… .00303 | .00068… .00092 | .00011… .00017 | 4.235 / 1.360 / .253 |
| Scan burst | 2.212…2.292 | 7.081…7.346 | 6.523…6.768 | 2.510 / 8.045 / 7.412 |
| Scan early neon | .0442… .0791 | .0469… .0932 | .0393… .0788 | 5.876 / 9.442 / 8.165 |
| Index early neon | .0338… .0583 | .0080… .0139 | .0013… .0021 | 4.627 / 1.384 / .242 |
| Scan held | 2.794…3.643 | 8.870…11.524 | 8.168…10.603 | 2.521 / 8.051 / 7.409 |
| Index held | 3.110…3.929 | .781…1.039 | .140… .187 | 2.764 / .734 / .133 |

Held inner rows alone give Draw make/insert 2.511/8.048 vs 2.891/.730
µs per eviction. Make did not shrink consistently. Widening to ±100 ms
leaves whole walks and held Draw totals unchanged; indexed early neon
upper rises to 212 evictions and .01915 ms/flip insertion. Do not infer
exact onset from split rows. Scan search times only victim selection;
indexed includes slot recycling. Both nest inside insertion. Neither
captures hit refresh, nor isolates scheduling, observer or critical-path
costs. No addition to Programs, no FPS conclusion.

**Next falsifier:** replay one identical address/validation sequence
through both policies and compare ordered victims and successful loader
bytes, then measure full lookup cost including hits. The live pair shows
lower insertion work under comparable held load, but the walk mismatch
precludes a causal comparison or evidence of identical victim order.

## W-FL60-DRAW-REPLAY — live falsifier

Apply `3f33b84f`'s same-stream contract to one Windows lift run on 02.
Pinned `1f7c0358` staged separately as `fl60-replay`; live harness base
`c31b5a8a`. Permit only exact `PSXRS_DIAG_DRAW_REPLAY=1` instead of
indexed primary in the guarded source probe. Test exclusivity and scope.
Require a scan primary with indexed shadow, one complete aggregate,
three intact maps, hits and churn, equal presence/actions/ordered victims
and reconciled shared loader bytes. Reject on any mismatch or incomplete
coverage. Keep the existing visual gates, bounds and cleanup. No retry
or performance comparison.

### Result — same-stream check passed

**17,154,328 Draw lookups, 209,372 ordered evictions, zero presence,
action or victim errors.** One `draw-replay` after Draw end, map 1,
`primary=scan capacity=1024 rows_match=1 valid=1`. Indexed shadow
from empty. This tests the actual decisions on this stream, not the
cause of the different walking loads in the earlier pair.

| Whole Draw map | Scan | Indexed shadow |
|---|---:|---:|
| Present | 16,943,932 | 16,943,932 |
| Inserted | 210,396 | 210,396 |
| Replaced | 0 | 0 |
| Evicted | 209,372 | 209,372 |

16,943,932 hits + 210,396 attempts = lookups. Every attempt absent;
no changed source, validation read failure or failed make. Inserts
minus evictions = 1,024. Each successful insertion compares optional
victims directly, so this checks order, not just equal totals.
`shared_bytes=paired_bytes=268552768` equals the sum of Draw loader
rows. Paired bytes are primary loader inputs on matching presence,
not independent reads. Validation and make outcomes are shared.
Failure/refresh and replacement paths remain CPU-fixture evidence only.
Shadow overhead precludes timing conclusions.

### Pinned staging and harness (Dec 13, UTC−05)

Clean `wave-fl60-replay-pinned` `1f7c0358` on `425a63a5`. No Rust edits.
Commands in `D:\Projects\psxrs-fl60-save`, all exit 0 unless noted:

* 18:04:41–18:05:09 shell 81288 → 86448 `cargo test --locked -p gpu
  --lib source` (600 s): 97 passed, one ignored.
* 18:05:16–48 shell 83820 → 76188 `cargo build --release -p cli
  --locked --target-dir target/source-pinned-host` (1800 s).
* 18:06:04–11 shell 73736, helper 73292 (900 s): verified original
  `target/packages/fl60`, copied to absent sibling `fl60-replay` and
  rehashed both. Same 6,574 files and original inventory as above.
* 18:06:18–23 shell 85768 → 78588 `target/source-pinned-host/release/psxrs-build.exe
  relink --outdir target/packages/fl60-replay -o FirstLight --machine`
  (900 s): existing lift image retained. Shell 74692, helper 86908
  verified only `FirstLight.exe`, `FirstLight_data/psxrs-lift-run.exe`
  and manifest differed from original. Image, both headers, runtime C
  and object, runner and all 6,327 cache entries match prior full pins.

| Replay SHA256 | Value |
|---|---|
| Release and both hosts | `626c2c7c99c681da8186282e5a29260165656f3933c6af8617c909bc95106421` |
| Manifest | `84e304d528eacafb9ac6b5baa95ca9cfb1776057cb651198dffb9282086b2584` |
| Staged inventory | `e4f78dd7dd32f2c5c21a3a619c187746dc9e417f1f1becca4f11feea4c82d514` |

Clean `git switch wave-fl60-source-live` to `c31b5a8a`. Python throughout
with `PYTHONDONTWRITEBYTECODE=1`, `py -B`. Before preflight edit,
`-m unittest discover -s scripts -p test_play_scout.py -k draw_modes`
(50276, 180 s) failed on the authorized replay tuple, exit 1.
`e1e4d9f4` accepts either exact mode in the single optional slot.
Both orders together, duplicates, missing/reordered diagnostics,
bad values/case/space, off-probe CLI or scenario injection, missing
frames, discovery, disabled guard, snapshot, bus and time violations
are rejected. `py -B -m unittest discover -s scripts -p 'test_play_*.py'`
(180 s, 18:07:25–28, 67604 → 84004): 179 passed.

### Single authorized Windows lift launch

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-replay/FirstLight_data `
  --exe target/packages/fl60-replay/FirstLight.exe --bus 02 --seconds 360 --label draw-replay-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 --env PSXRS_DIAG_DRAW_REPLAY=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

450 s outer, 18:08:09–18:11:39. Private `build/play/20261213-180809-draw-replay-01`,
supervision and previews `D:\Projects\FL60-local\draw-replay-01`.
Helpers 75568/81600 rechecked both inventories, hosts, snapshots and
bus before/after; staged saves, marker and `run.json` match, no indexed
primary. Active RDP #7 session 1 Default, no owner game, only Chrome
32428/35696 on 02. Log and nvidia-smi confirmed 02 at +1.4 s. CPU
8–27%, mean 23.35% over 20 samples. First missed status/4 s guard
from +0.02; 788 status replies, accepted presents 7→5350.

Supervisor 86908 (reused PID, console 85040) → py 72472 → Python
78940 → player 85156 (+82792) → lift 85076; report 86212/79080.
Preview helpers 66968, 84692, 87004, 80560, 72404. Inspected PID-owned
PrintWindow HWND 11863844 (1252×676) and 001 yellow Continue +42.55,
003 pier flashlight +70.33, 009 left-stick prompt beside officer
+155.17 (zero corrections), 010/011 advanced down dock, Circle prompt
+185.39. Guest reads confirmed Cross and four camera pulses. Walk ack
+155.23, guest forward 155.1636→167.1776 neutral; Circle+forward ack
+185.45, guest 185.4229→194.3805 neutral. No in-hold captures. 012
+196.88 trailing neon and 013 +201.03 neutral at the water gap by
the green rack and net bin. Endpoints show displacement.

21/21, 13 captures, 203.2 s harness. Five cleanup releases, quit,
lift status 0, player and supervisor exit 0. Presentation detached
before DestroyWindow true. No reported leaks, faults or cleanup errors.
Awake thread 72604 previous 0x80000000, restored (returned 0x80000001).
Tracked processes gone; both 5090s healthy code 0, 02 recovered to
59 MiB/0%, no new System 42/153/4101/141. Grant spent.

### Independent log checks

Offline helpers 81288 (reused) and 75664. All 250 rows intact, one
begin/end each, sequential records, increasing 250 ms completion buckets,
zero dropped. Clock residuals 0/+300/+400 ns, maps cover +0.967…201.244.
Recomputed Draw counts and aggregate identities above from raw evidence.

| Map | Rows | Absent | Evictions | Loader B |
|---|---:|---:|---:|---:|
| Draw | 129 | 210,396 | 209,372 | 268,552,768 |
| Fetch | 68 | 1,063 | 39 | 272,128 |
| Compute | 53 | 317 | 0 | 1,078,156 |

CSV shift +1.151269 s. Walk ack +2…11 selects 144 whole intervals
(+157.262…166.199), 94,850,360 B inside the prior ±2 ms bucket envelope
90,919,920…95,355,976 B, 69,390…72,838 Draw evictions. Whole CSV
5,363 rows, 268,370,020 B vs all maps 269,903,052 B. Exact prefix
265,303,956 B before Draw seq 127. Last flip +201.137791 lies inside
127 (+200.969674…201.211454, 4,441,488 B); 128 adds 157,608 B after
that flip. Excess 1,533,032 B equals one final-flip-sized load,
consistent with shutdown work, not proof of exact attribution.

| Private evidence | SHA256 |
|---|---|
| player.out.txt | `5ea353cab4dad605d19efd30bb6968443b7e18a605a606ae4d4f6e3eecd49ca7` |
| frames.csv | `0d23debe6fa8219d198563314a9b4348686c9997ca9545330fa79193143c4948` |
| steps.jsonl | `938f37d0b3c6e254b73b82bd11d499d1fbe7eacc69a16364a9f032b04a503506` |
