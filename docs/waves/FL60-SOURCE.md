# FL60-SOURCE — Windows lift X9, program-source miss attribution

Base `5ba472ec`, `wave-fl60-source`. CPU diagnostic only. The `155303`
walk in `b9445139:docs/waves/FL60-SAVE-VERIFY.md` showed a sustained
~1.19 MB/flip program-load burst without builds. Distinguish absent keys,
changed bytes and failed validation reads, then test whether actual
oldest-entry searches could account for appreciable time. A burst without
evictions or with negligible search service falsifies that explanation.

Plan: `crates/gpu/src/services/renderer/sources.rs` and diagnostic siblings,
draw/fetch/compute constructors, minimal `services/kept.rs` search observer,
constants and focused CPU fixtures. `PSXRS_DIAG_SOURCE_MISS=1` only; bounded
per-map aggregates with clock and coverage, no guest data in output. Keep
read order, errors, cache policy and identities. No queue or device work.

Lead gates (1200 s each, no opt-ins): `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`,
`cargo test --locked -p cli --test style`.

## Evidence contract

`modules.rs` creates Draw and Fetch maps; `compute_codes.rs` creates
Compute. Each reads the switch at construction (exact `1` only). Off:
no diagnostic allocation, clock, output or history; the option is tested
after a miss and successful-read accounting is compiled out of
`Noting<false>`. On: one map ID allocated at setup, private preallocated
storage, no added shared hot lock. Hits don't touch the trace. The
existing watch and exact comparison stop on the same first difference
or read error; dirty but equal still reuses the Arc and updates the stamp.

`source-miss` stderr records are written on map drop, **not at row time**.
Group by process and map ID. Each `begin` identifies kind, Unix ns at
construction, bucket width and limits. Each `row` is a nonempty 250 ms
bucket indexed from that map's monotonic origin by **completion**. `first_ns`
is the start of its earliest rebuild, `last_ns` the last completion, both
offsets from origin. A long rebuild can start in an earlier bucket. `end`
samples monotonic elapsed ns and Unix ns before output and reports row
count and dropped misses. At most 4,096 populated buckets plus two lines
per map (at least 1,024 s at continuous activity); later misses count as
dropped. No keys, hashes, guest bytes or error text are printed.

- Attempts = `absent + changed + read_failed` (first validation failure).
  `make_failed` is a subset, not another reason. Successful insertions
  = attempts minus failures; `replaced` counts successful rebuilds of
  present keys. Failed makes leave any old entry subject to revalidation.
  `bytes` sums successful loader reads **before** prefix coalescing, even
  on failed makes. It excludes comparisons and unsuccessful reads.
- `make_ns` starts after validation, includes loader, noting and source
  construction or failure cleanup. `insert_ns` covers successful insertion
  including replacement, eviction and observer overhead. `search_ns` is
  **inside** insertion: only the over-limit oldest-entry scan through
  victim selection, before cloning/removing the key. `evictions` counts
  those selections (one possible per insertion into a bounded map).
  All are elapsed wall including preemption, not exposed frame cost.
- `quick` counts successful absent loads matching one of the preceding
  64 evictions of this map before recording any new victim. `expired`
  counts history slots displaced. No match does not prove first use;
  an address match does not prove identical content. History maintenance
  and bucket updates are outside the reported times.

## Window checks for a separately authorized run

Require complete begin/end pairs for all expected maps, contiguous `seq`
from zero, increasing bucket indices, matching row counts, zero dropped,
and coverage spanning the cut. Missing teardown, truncated output or a
clock jump invalidates attribution. Check end Unix minus begin Unix
against elapsed; anchors are sequential clock samples, not simultaneous.
Align each offset as `(begin_unix_ns + offset_ns)/1e9 - spawned_unix`.
Compare with whole counted intervals from `frames.csv` on the same
harness clock. Sum rows wholly inside the actual interval edges; include
all touching rows separately as an upper envelope. Widen edges for clock
uncertainty and reject conclusions sensitive to the boundary choice.
Only within complete coverage do gaps mean no completed rebuilds.

Compare summed bytes across kinds to `read_programs_bytes` over the same
span. CSV counts requests, including failed reads and possible survey
loads outside these maps; individual reads can post before the rebuild
finishes. Investigate discrepancies beyond these and edge effects; reject
unexplained divergence, builds or material perturbation vs an off control.
No hit counts, validation cost, flip IDs, worker exposure or queue timing.
Never add these timers to Programs or read-kind totals. Compare the walk
split near 164.17 s and early neon independently. If even the upper search
envelope divided by walk flips falls below 1.795 ms (3% of 59.831 ms),
reject search removal as a standalone 3% explanation for that workload.
Exceeding it warrants exposure work only; it establishes no speedup.

## CPU evidence

New fixtures in `renderer/tests/source_miss.rs` inject the setting locally,
without changing process environment. No pre-change run: these exercise
new counters and compare the enabled path against the disabled one.

1. Dirty equal, changed, recoverable validation failure and failed remake:
   compare the ordered 13 reads, five watches, error, returned bytes and Arc
   identities. Three successful 8+512 loads and a successful prefix before
   a failed read yield 1,568 bytes, two replacements and no eviction.
2. Two cycles of 1,024 vs 1,025 keys: compare exact make order on/off.
   Expect 1,024 vs 2,050 attempts, zero vs 1,026 searches and zero vs
   1,025 quick returns. Search service cannot exceed insertion service.
3. Refresh before eviction: verify the surviving Arc, actual victim return,
   history expiry and isolation between Fetch and Draw.
4. Strict switch parsing and synthetic sparse bucket edges: verify 4,096
   rows plus framing, one dropped miss, timestamp placement and no victim
   key in output.

All four lead gates above passed (exit 0, no opt-ins). GPU: 8,363
passed, 45 ignored, zero failed across 143 summaries (includes repeated
fixtures across targets); CLI style 2/2. Initial formatting check found
layout differences, corrected before the passing check. No live run:
stderr capture on actual lift teardown and timing overhead remain unverified.

## Live Windows lift probe — isolated `06171990`

Plan on `wave-fl60-source-live`: add `fl60-source-probe` to
`scripts/scenarios.toml`, restrict its exact supervised settings in
`scripts/play_preflight.py`, cover isolation and route in `test_play_*`.
Repeat the four visual gates, timed nine-second neon, endpoint after
neutral. Apply the above coverage and byte checks to walk +2…11 s
(split +6) and early neon +2…4.17 s from press acknowledgements.
No qualification or comparison. Follow lead ledger CPU, isolated release,
verified `fl60-source` copy, relink and single 02 gates in order.

### Harness and input pins (Dec 13, Windows local UTC−05)

`663b423c`: `PYTHONDONTWRITEBYTECODE=1 py -B -m unittest discover -s scripts
-p 'test_play_*.py'` (180 s, shell 78672, 16:16:48–50) exit 0, 171 passed.
New synthetic checks (no pre-change run) compare the expanded scout prefix,
nonce gates, timed press and post-neutral shots; reject wrong scenario,
missing/extra switches, altered base environment, missing frame rows,
wrong bus, missing snapshot, discovery, unsupervised or over-budget use.

Read-only `py -B -` 74372 16:17:05–07: reject reparse components, nonregular
files and file link counts other than one. SHA256 over default Python JSON
of sorted (package-relative POSIX name, lowercase file SHA256) pairs:
6,574 files `1097b3ce10c4ce52a1ae09702e8c6bd10a727fd1168590ff2ee7cb8b517b238c`;
6,327 cache bins `1fcff945f6b9a415ef2316bb3912adf20a72567b99a32a59dbf5f857116712da`,
pipelines `7c1a528e`. Original pair `ffc2bd0d`, image `f3bb72d8`, manifest
`ebe83ad2` match `155303` full pins; runner.c `34217976`. Helper 58652
verified incoming and Windows snapshot inventories against `d035597d`.

### Blocked at retained-image check — no launch

* `cargo test --locked -p gpu -p cli -p os` (1800 s, shell 81276 →
  cargo 82096, 16:17:05–16:20:30) exit 0. 312 summaries: 9,335 passes,
  45 ignored, no failures (includes repeated fixtures). No opt-ins.
* `cargo build --release -p cli --locked --target-dir target/source-host`
  (1800 s, 83452 → 82548, 16:20:39–16:21:28) exit 0. Release host SHA256
  `6c785d8221cbd5a440404f8f9007ef48ade3c383bcd0a829e3ef31ffecbb95b3`.
* `py -B -` (76380 → Python 75232, 16:21:38–45): checked original,
  `shutil.copytree` from `target/packages/fl60` to absent sibling
  `fl60-source` with `symlinks=True` to avoid following links. Repeated
  link and hash checks on both. All three inventories identical to above.
* `target/source-host/release/psxrs-build.exe relink --outdir
  target/packages/fl60-source -o FirstLight --machine` (900 s, 56628 →
  81824, 16:21:53–16:25:27) exit 0, **117/117 objects compiled again**
  due to a changed header item. Private stdout/stderr under `%TEMP%\opencode`
  `source-{cpu-81276,release-83452,relink-56628}.{log,err}`.
* `py -B -` (68200 → Python 82084, 16:25:40–44) exit 1 on retained-image
  assertion. No links. Original full inventory unchanged. Both cache
  inventories identical, including pipelines. Staged pair matches release
  host, `runner.c` unchanged, manifest `45c8e883`, 6,691 files aggregate
  `31c3a486b568d53b06129a8797f3f3db2564b32ceafc18005d720145220a288e`.
  Staged image `bd3ede3e35d34af31c0dfa7f54b93664b62a8dcf25ae351dc3a112f4535ca02f`
  differs from required
  `f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560`.
  `git diff --no-index` on `psxrs_cpu.h` shows four added lines at 211
  for an Apple-only `LX_MAC_CLOCK_STOP` branch of `lx_cancel_poll`.
  `psxrs_runtime.c` also differs. No Windows equivalence inferred.

Recorded cargo/build/copy/relink/check PIDs gone. Preserved the isolated
copy for review. No retry, bus 02 launch, live measurements or causal
ceiling. Recommend a new grant with a host built against the retained
image's matching header/runtime and fresh staging; do not bypass pins.

## Superseding grant — pinned image, missing source report

**Windows lift 02, `20261213-163031-source-pinned-01`: route completed,
attribution rejected.** The walk reproduced the burst. There are **no**
`source-miss` begin, row or end records in the run or supervisor logs.
Draw, Fetch and Compute are all uncovered, not zero. No valid classification,
byte reconciliation or upper search ceiling. Grant spent; no retry.

### Build and pins (Dec 13, UTC−05)

Clean `wave-fl60-source-pinned` `4f5ee1aa` (`fd2a581f` plus diagnostic
only). No edits. Commands from `D:\Projects\psxrs-fl60-save`; Windows
Python via `py -B` with `PYTHONDONTWRITEBYTECODE=1`. Exit 0 unless noted.

* 16:27:31–59 shell 57760 → cargo 78128 `cargo test --locked -p gpu
  --lib sources::` (600 s): 74 passed including all four miss fixtures,
  one ignored. Filter also matches `resources::`.
* 16:28:06–55 shell 71668 → cargo 84024 `cargo build --release -p cli
  --locked --target-dir target/source-pinned-host` (1800 s).
* 16:29:08–15 shell 67396 → Python 4932: same guarded `shutil.copytree`
  procedure above, `target/packages/fl60` to absent `target/packages/fl60-pinned`.
  6,574 files, full `1097b3ce` aggregate matched source before/after and copy.
  Previous `fl60-source` left alone.
* 16:29:21–26 shell 82524 → 80088 `target/source-pinned-host/release/psxrs-build.exe
  relink --outdir target/packages/fl60-pinned -o FirstLight --machine`
  (900 s): unchanged image, not linked. 16:29:41–44 shell 71952 → Python
  81896 checked both trees. Only player, headless host and manifest differ.
* Clean `git switch wave-fl60-source-live`, verified clean `7d76f36d`.
  16:29:50–53 shell 75720 → py 67012 `py -B -m unittest discover -s scripts
  -p 'test_play_*.py'` (180 s): 171 passed. Helper 58796 verified both
  private snapshots and checked bus availability.

Full SHA256 checks before/after launch (post helper 84816, 16:34:40–43):

| Item | SHA256 |
|---|---|
| release, player and headless | `b480a74d0945a047646ede76ec394cb91e33f963467fb81a59865d67bfa978ad` |
| retained lift image | `f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560` |
| pinned manifest | `b6aba96fcdd2dabc2fcc355aa38b4a69a590bb497ce0b170804797842416933d` |
| pinned package aggregate | `b5fe792845888f280248ade11cc9ff31df6d2a34e1af1760b71fa27ddcea21fd` |

`run.json` matches the three file pins. Original full aggregate and
both 6,327-bin cache aggregates identical to the initial pins above.
No links. Runner `34217976`, CPU/functions headers `796957d0`/`27125c6f`,
runtime C/object `5bd5d2b1`/`b3a07289` identical by full hashes. Incoming
and Windows snapshot inventories, disposable marker and slot hashes match.

### Launch and closure

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-pinned/FirstLight_data `
  --exe target/packages/fl60-pinned/FirstLight.exe --bus 02 --seconds 360 --label source-pinned-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

450 s outer, 16:30:31–16:34:16. RDP #7 session 1 active, Default input
desktop. Both 5090s healthy code 0 before/after; only Chrome 32428/35696
on 02, log and nvidia-smi agree +1.4 s. CPU 9–30%, mean 25.6% over 22
samples. First-missed-status/4 s guard +0.02; 889 status replies, initial
frame zero then accepted presents 4→5832. No new System 42/153/4101/141;
02 returned to 120 MiB, 0%.

Private `D:\Projects\FL60-local\source-pinned-01\pids.log`, stdout/stderr
and previews. Shell 75780 (+75436) → py 82784 → Python 64260 → player
69484 (+67200) → lift 81908. Report helpers 65732/69756. Thread 73180
set/cleared system awake (previous 0x80000000/0x80000001); supervision
env cleared. Tracked tree and sampled helpers gone; 82396 reused by
unrelated processes after exit. Harness/player/lift 0, 219.0 s harness, 21/21 steps,
13 captures, five cleanup releases acknowledged, quit → quitting,
presentation detached before DestroyWindow true, zero reported leaks,
faults or cleanup errors. Unscored.

Helper 432 `PrintWindow` HWND 15074956 (1252×676) and 001 yellow Continue.
Visual confirmations +48.06 Continue, +78.09 pier/flashlight (003),
+165.78 left-stick prompt by officer (009), +200.98 Circle by dock lamps
(011). Preview helpers 83312/69012/77984; 66076 failed converting the
private RGBA preview to JPEG, 78828 converted RGB from existing files.
No extra capture or launch. Walk ack +165.84, guest held 165.817→177.795
(`read_us` to neutral); neon ack +201.05, guest Circle and left 128,0
201.035→210.056 to neutral. No in-hold shots. 012 requested +211.75
shows trailing neon by the net bin, 013 +215.72 standing at the same
water gap. No assumption of continuous travel to release.

### What survives the coverage failure

`build/play/20261213-163031-source-pinned-01`, `player.out.txt` SHA256
`c84253580eee5ab18273a56fc0a3ebc7423b95b2412c7bff6961bdfe530d4df2`,
`frames.csv` `41aca4336706ba551eb6d7a33bc8b3c2daac58f00641c1d0b49e6eac4e02740d`.
Offline helpers 83328/82216/77912, `play_frames.read/shift/select`,
`1797197432707/1000 − 1797197431.5246518 = +1.182348 s`. Whole intervals
only. CSV requested bytes, mean elapsed ms/flip, not exclusive costs.

| Cut from ack | Actual span s | n | Total program B | B/flip | program read ms | Programs ms | Reads ms | interval ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Walk +2…11 | 167.857–176.826 | 149 | 66,106,416 | 443,667 | 0.260 | 21.884 | 28.648 | 60.195 |
| Walk +2…6 | 167.857–171.821 | 70 | 90,968 | 1,300 | 0.002 | 17.513 | 27.257 | 56.634 |
| Walk +6…11 | 171.890–176.826 | 78 | 64,834,352 | 831,210 | 0.488 | 25.711 | 29.853 | 63.278 |
| Neon +2…4.17 | 203.078–205.172 | 18 | 227,592 | 12,644 | 0.016 | 28.773 | 37.861 | 116.376 |

Walk split excludes the crossing flip ending 171.8904 with 1,181,096 B:
90,968 + 1,181,096 + 64,834,352 = 66,106,416. All 55 consecutive ≥1 MB
rows ending 171.8904–175.3643 total 65,870,464 B (1,197,645/flip,
28.693 ms Programs); final 24 fall to 6,041 B/flip, 19.029 ms Programs.
Exploratory neon +2…8 (45 rows, **not** a motion claim): last 25 ending
205.695–208.980 average 1,400,164 B, 37.434 ms Programs. No module or
pipeline builds in these cuts. One 0.3 ms wave create at +20.394 outside.

`run.json` sets the switch to `1`; release player contains the switch and
three record labels. No label found in 603,817-byte player output, game
log or supervisor output. CSV arithmetic above is **not** reconciliation
with successful `Noting` reads. Neither read time nor the Programs delta
bounds the nested search across all maps. Cannot test the 1.795 ms/flip
threshold or infer a recoverable share.

**Cause and next change:** at `4f5ee1aa` only `source_miss.rs::Trace::drop`
emits. `gpu/src/services/host.rs:109–117` explicitly notes the process
ends without device drop. `lift_protocol/run.rs:50–52` retains Graphics
in access's settle callback; `lift_run.rs:107` attaches access to Graphics,
and `graphics/queue.rs::stop` stops the worker without clearing that Arc.
The ordinary `DeviceRenderer::kept_lines` output **is present** at close.
Recommend explicit once-only emission for all three maps at this existing
post-queue-stop reporting point, including empty maps, with a missing-lock
marker and no duplicate at drop. Test while owners remain live, repeated
close and retained-owner exit before any separately granted probe.

## Close verification — Windows X9 lift, 20261213-165112-source-close-01

**Draw source churn explains the walk load burst.** Of 43,052 absent
Draw loads, 42,976 (99.82%) revisit an address within 64 Draw evictions.
No changed or failed validations triggered rebuilds. Search alone measures
2.121 ms per counted walk flip, above the 1.795 ms screening threshold.
This warrants testing exposure; it does not establish recoverable time.

### Reproduction and custody (Dec 13, local UTC−05)

Close verification grant in lead `docs/05`, worktree and Python policy
as above. Clean `wave-fl60-source-pinned` `d6d47e6f` (close fix on
`4f5ee1aa`). No edits. Gates exited 0:

* 16:48:34 shell 80992 `cargo test --locked -p gpu --lib source`
  (600 s): 86 passed including seven close and four miss tests, one
  ignored. 16:49:09–41 shell 83368 → 63120 `cargo build --release -p cli
  --locked --target-dir target/source-pinned-host` (1800 s).
* 16:49:52–59 shell 9392 → 78024 guarded copy as above, `fl60` to
  absent `target/packages/fl60-close`, original before/after and copy
  match. 16:50:03–08 shell 80944 → 74228 `target/source-pinned-host/release/psxrs-build.exe
  relink --outdir target/packages/fl60-close -o FirstLight --machine`
  (900 s): image unchanged, not linked.
* 16:50:25 shell 80636 → 81232 checked both inventories. Only player,
  headless and manifest differ. Clean `git switch wave-fl60-source-live`
  to `835c0758`. 16:50:35 shell 75004 `py -B -m unittest discover -s
  scripts -p 'test_play_*.py'` (180 s): 171 passed. Helper 74276 checked
  both snapshots and 02. No previous staging reused.

SHA256 before and after (84316, 16:55:21–25), same inventory method:

| Item | SHA256 |
|---|---|
| Release, player and headless | `e484e4cb9262783b3f53c763914a7dc5e4f339894c322a1be0636c50dd9a74a7` |
| Manifest | `75a93787890e87a31218ac2841c854d0f447e649e1948354e90b8819ac09b8a4` |
| Close package, 6,574 files | `b08ffcefc93c13cee16b41b2f53dfc5361ca94495581934aaefa4a3911f9670a` |

Full original `1097b3ce`, retained image `f3bb72d8`, runner, generated
headers/runtime and both 6,327-bin `1fcff945` cache inventories matched
the pins above, no links. `run.json` host/image/manifest matched. Incoming
master, Windows snapshot, staged save hashes and disposable marker verified.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-close/FirstLight_data `
  --exe target/packages/fl60-close/FirstLight.exe --bus 02 --seconds 360 --label source-close-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Single launch, 450 s outer, 16:51:12–16:54:57. Active RDP #7 session 1,
Default input desktop, no owner game; only Chrome 32428/35696 on 02.
Log and nvidia-smi confirmed 02 at +1.4. Both 5090s OK code 0 before
and after, 02 recovered to 86 MiB/0%, no new System 42/153/4101/141.
CPU 13–28%, mean 23.45% (22 samples). Strict first missed status/4 s
guard from +0; 890 replies, 889 with accepted presents 10→5785.

Private `D:\Projects\FL60-local\source-close-01` PID log, stdout/stderr,
PrintWindow and thumbnails. Shell 72432 (+81432) → py 76256 → Python
23332 → player 82592 (+67952) → lift 77996; report 63864/73960.
Thread 47732 set/restored awake (previous 0x80000000/0x80000001),
supervision cleared. Owned tree gone; sampled PID 62876 reused later.
21/21 steps, 13 captures, 218.3 s harness, five cleanup releases,
quit acknowledged, zero exits, no reported faults, leaks or cleanup
errors. Source output preceded presentation detach then DestroyWindow true.

PID-owned PrintWindow helper 69580 HWND 9833108 1252×676; other previews
82500/75796/79672/76604. Visually confirmed Continue 001 +48.02, pier
003 +79.02, move 009 +166.36 and Circle 011 +200.49 before proceeding.
Walk ack +166.42, guest forward to neutral 166.372→178.364 `read_us`
seconds. Neon ack +200.55, Circle and forward 200.536→209.569 to neutral.
No interior neon captures. 012/013 requested +211.157/+215.047 show
the stop and neutral at the dock; endpoints cannot establish continuous
travel. Use only the prior short early-neon cut. Unscored.

### Integrity and attribution

Private `build/play/20261213-165112-source-close-01` SHA256:

* `player.out.txt` `5fb69ead109d9d43a65ab07518d1a50990bf2125a0048a15bc4e16e6953e584c`
* `frames.csv` `53575318365312f1ce7ae5422c1a1a2dec2cc115208921340539794a4af2576c`
* `steps.jsonl` `ba6ad4d9ee66166829f89485fbe54632b0487f227327d3ab78527760d7f57d26`

Offline helpers 66448/81276/58128/84968. Exactly 221 source labels,
one begin/end each: Draw 1 (94 rows), Fetch 2 (69), Compute 3 (52).
**Interleaving:** player lines 3143–45 split Draw seq 16 (bucket 384,
outside every cut). In memory only, remove the inserted `boundary:main-after-runtime-init:`
message through newline after `changed=` and `metrics backend=lift`
through newline after `read_failed=`. Both continuation values are literal
zeros; 5,728 bytes. No guessed fields. Raw line parsing alone fails there.
Independently summed intact raw rows for every cut with identical results.

Contiguous zero-based sequences, increasing 250 ms buckets matching
completion, no dropped rows, duplicates or incomplete markers. Starts
+0.908336…0.908352, common end +216.160093; Unix span minus elapsed
−100/+200/+100 ns respectively. Whole stream 94,150 absent, 91,781
evictions, 55,940 quick. Zero changed, read_failed, make_failed or
replaced throughout. Successful loader bytes = CSV requested bytes
119,333,924 across 5,802 rows. This equality does not measure hit traffic.

`play_frames.read/shift/select`: 1797198673606/1000 − 1797198672.51521
= +1.090790 s. Whole intervals only, walk ack +2…11 split at +6,
neon +2…4.17. No builds in cuts; one 0.3 ms wave creation at Unix ms
1797198691996 outside. Times below are elapsed means in ms/flip.

| Cut | Actual span s | n | CSV B | B/flip | program read | Programs | Reads | interval |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Walk | 168.44746–177.41040 | 150 | 56,358,752 | 375,725 | .2054 | 21.428 | 28.332 | 59.753 |
| First | 168.44746–172.40592 | 70 | 85,624 | 1,223 | .0013 | 17.541 | 26.794 | 56.549 |
| Late | 172.47326–177.41040 | 79 | 55,092,032 | 697,367 | .3810 | 24.772 | 29.680 | 62.495 |
| Early neon | 202.56607–204.54061 | 17 | 200,976 | 11,822 | .2528 | 28.747 | 36.764 | 116.149 |

Map offsets aligned as above. Lower = entire first-to-last span inside
edges contracted 2 ms; upper = any touch after expanding 2 ms. Counts
below use upper rows. Search is nested in insertion. Do not sum with
CSV phases, or infer exclusive cost.

| Cut | Loader B lower…upper | Absent Draw/Fetch/Compute | Evictions / quick | Make lower…upper | Insert upper | Search lower…upper |
|---|---:|---:|---:|---:|---:|---:|
| Walk | 56,358,752 exact | 43052/20/0 | 43052/42976 | .685 exact | 2.295 | 2.121 exact |
| First | 85,624 exact | 82/14/0 | 82/52 | .00582 exact | .01079 | .00935 exact |
| Late | 51,655,304…56,273,128 | 42970/6/0 | 42970/42924 | 1.185…1.295 | 4.348 | 3.705…4.019 |
| Early neon | 155,240…262,000 | 164/71/4 | 164/0 | .038… .314 | .091 | .039… .078 |

Walk Draw 56,353,632 B + Fetch 5,120 B; all evictions and search
are Draw. Total make 102.7276 ms, insert 344.2617, search 318.1550.
Late upper minus CSV is exactly the excluded crossing flip (1,181,096 B);
Draw seq 38 and Fetch seq 28 straddle the late start. Neon CSV lies
inside the envelope, not uniquely apportioned. Expanding 100 ms leaves
walk, late and neon uppers unchanged but pulls the burst into first
(search upper .364 ms); avoid precision claims at onset.

47 consecutive ≥1 MB flips ending +172.4733…175.4197 account for
56,268,976 B, Programs 28.540 ms; last 33 total 4,152 B. Burst-only
search 6.753…6.755 ms/flip, make 2.176…2.177. Duration differs from
the prior 55 flips. Neither run is a paired off control.

**Next falsifiable target:** test whether a bounded 64-entry Draw victim
store with full existing validation would actually reuse these addresses.
First measure shadow matches, dirty-equal, changed and failed reads plus
retained bytes; reject reuse if most quick addresses fail validation.
Address recurrence alone cannot establish byte stability after eviction.
Separately measure whether scans delay the critical path: even perfect
scan removal would need about 85% of measured walk search exposed to
reach 1.795 ms/flip. Make alone falls short. No speed or general neon
claim. Grant spent.
