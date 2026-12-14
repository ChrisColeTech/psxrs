# W-FL60-PRODUCER-TRACE — Windows X9 lift title verification

`1e705a7d` release on independent `fl60-producers` staging, existing
`wave-fl60-source-live` harness `868e52f1`. One supervised bus 02
`producer-title-01`, 45 seconds total, 135 s outer. No operator input
or retry. Require complete 68+4 evidence in one pair of runs before
joining placements. Check the predicted 24/25/47/48 b6 → b1 edges,
46 b0 and 59 b1–5 kept origins, guest and scratch overlaps. Treat
age separately from completeness. No execution or performance claim.

## Built

**Yes: run 181 ordinal 24 b6 is the only recorded store intersecting
run 182 ordinal 1 b1.** All four predicted writers and all six missing
copy origins match in this first complete pair. Report only, no fix.

Windows lift CUSA00575, `D:\Projects\psxrs-fl60-save`, Dec 13 2026
UTC−05. Clean `wave-fl60-producer-trace` at `1e705a7d`:

```powershell
cargo build --release -p cli --locked --target-dir target/source-pinned-host
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-producers -o FirstLight --machine
```

* Build 87016 → 85356, 19:19:29–19:20:01, 1800 s bound, exit 0.
  Between commands 83112 → 84360 copied `target/packages/fl60-replay`
  to absent sibling `fl60-producers`. Checked ordinary single-link
  files, no reparse points, exact path/SHA-256 inventory equality
  on both sides, including the saved bench-03 inventory.
* Relink 86616 → 74492, 19:20:38–42, 900 s bound, exit 0. Lift image
  unchanged, not linked. Compared all files before switching cleanly
  to `wave-fl60-source-live` at `868e52f1`. Only both host copies and
  manifest changed; JSON differs solely at `hashes.runner`. Wrote
  plan here before launch. No harness files changed.
* Pre/post checks (68856 / 77580) included original `fl60` 6574 files
  `1097b3ce…`, replay and staging, five-file private snapshot and
  FL60-ROUTE evidence pins (105/207/1 captures; 7/10/7 pinned files).
  Both 7938-file packages unchanged across play, including 7691 cache
  entries, pipeline, lift image and generated runner inputs. Inventory
  digest = SHA-256 of Python default JSON of sorted (relative POSIX
  path, lowercase file SHA-256) pairs. Pins:

```text
replay   62850a825c3111f7d23d4f9a6a2648136d328620dd727242c7ad758c5d75a8be
staged   343299a0149066441cfbfcb1a4c2eca27aa46c8fa4be3eae5d995576d144bbb4
cache    240f06df125269bf0d0998c0ae98c7106e8ce0fbbf7c16a6d8126c9523ae03f7
pipeline 969f537f50dfc9bd897b968e662c693532dc8081636a77395dac8f3f145eeaf4
image    f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
runner.c 3421797648445c6d0216cf34f571d5501904bdc39c203b0b6a7c57f02552584f
host x2  c947ef5790ba564cbb22eb121dd1394efa1f65b26bcb52bce5372cfa39669b8b
manifest 462ecf98006fbb03b3b1b074e0e48918865762d78a66b71f2efa7186d864ec60
```

## Tests

Offline checks on actual stderr (PIDs 83956, 85940), no product
change or prior failing unit test. `player.out.txt:591–1369` is one
contiguous 779-line report with matching begin/end, one stream,
`partial=0 mixed-run=0 truncated-run=0`, `missed=false`. Require
ordered ordinals 1–68 then 1–4, exact groups per FL60-PRODUCERS
step 1 then four `[2,1,1]`, stable commands and keys, contiguous
b0–9 then b0–5 per dispatch. All pass: 72 lanes, 704 bindings.
No rows borrowed from the other 1390 complete pairs or later rejected
candidate (run 22396, count 2). Shared scratch `0x3bb7e7227d0`,
retirement counter 2. `close first`, **stale, uncertain**: sampled
last run 22405, retired through 22399. Complete for placement
analysis, rejected as a current queue or fault snapshot.

| Run | Program / key | Command | Copy / kept | Rounded scratch extent |
|---|---|---|---:|---|
|181|929b8015 / f7ca7bb316573059|0x3bb9614e0d0|381 / 299|616208..8781136|
|182|d7fe6238 / de3413406e9c6c8e|0x3bb961518d0|16 / 8|8781136..9405552|

### Recorded dependencies

Compare all distinct binding pairs as half-open ranges, ordering
dispatches by (run, ordinal), never ordering bindings within a lane.
All logical = read = slot size, no padding or fill; each copy has
one span. Stores are full length on 181 b6–8 and 182 b5 only.
Of 2584 guest intersections, 2498 between dispatches and 82 within
dispatches are read-only. The **only** other four are exact prior
store → fresh copy, all crossing runs. No overlapping stores. Thus
each sole writer is also the latest within this pair.

|181 b6 → 182 b1 ordinal|Log lines|Guest hex [start,end)|Bytes|Scratch offsets|
|---|---|---|---:|---|
|24 → 1|853 → 1343|8691a7b20..8691cccc0|151968|4905248 → 8781392|
|25 → 2|864 → 1350|8692171ec..86923c38c|151968|5361184 → 8944640|
|47 → 3|1106 → 1357|869352030..869376318|148200|7206032 → 9097360|
|48 → 4|1117 → 1364|8693bead4..8693e2dbc|148200|7650688 → 9256848|

All 397 fresh slots advance consecutively after rounding each size
up to 16. Both exact and rounded scans give 1190 intersections:
307 copy/kept and 883 kept/kept, all identical read-only ranges,
none across runs. Each kept record has exactly one earlier copy in
its run matching guest, lengths, padding and scratch slot (117 distinct
origins), same binding, no intervening recorded store to that guest.

* The 23 previously unexplained suffix uses have counterparts here:
  181:61–68 b0 comes from 46 b0 (line 1089, slot 6285184), not
  8 b0 with identical guest and size but slot 1722448. 61–63 b1–5
  come from 59 b1–5 (1233–1237; slots 8455088, 8461744, 8465072,
  8471728, 8478384). 64 refreshes b1–5 for 65–68.
* In 182, 2 and 4 reuse b0/2/3/4 from 1 and 3 respectively.
* Against `20261212-191400-fl60-loss-check` log `1b675f87…`,
  lines 785–903, all 104 suffix bindings match logical/store lengths
  and placement; historical offsets exceed live by 13656512 throughout.
  Guest starts match 96/104; the eight historical b9 starts are
  0x20000 higher. These are comparisons, not joined lifetimes.
* Replayed `868e52f1` FL60-PRODUCERS steps 1–4 with that offset
  adjustment. Only **x=567, y=459** fits all 680 run-181 tuples
  (length, store, slot, copy/kept) and all 204 store starts. The
  other four fit 431 tuples and 123 starts each despite the same
  final cursor. All four 492-byte b5 stores begin exactly after the
  corresponding b6–8 triple. Together the 208 stores tile
  `[0x868f21db8,0x8694b68f8)`. This distinguishes the models for
  this recording, not uniquely for the historical loss.

## Verified

One authorized launch, 135 s outer. Active RDP session 1, Default
input desktop, both 5090s OK/code 0 after prior System 11871/11872
reset/recovery. No residual player or owner game found; bus 02
preflight listed Chrome 32428/35696 only. No inherited PSXRS settings.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-producers/FirstLight_data `
  --exe target/packages/fl60-producers/FirstLight.exe --bus 02 --seconds 45 --label producer-title-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

* 19:21:57–19:22:45, supervisor 82896 thread 84244 (system awake
  scoped and restored on same thread) → py 47876 → Python 80412 →
  FirstLight 85300 → lift-image 6348. Report child 77204. Log and
  nvidia-smi confirmed 02 at +1.5 s. Strict first missed status /
  4 s presentation guard did not trip. 150 status calls, 149 accepted
  present counts from 8 to 1877 nondecreasing. 1881 CSV rows through
  +44.646 s; largest completed interval 2087.585 ms.
* PID-checked PrintWindow 85844 at 19:22:22, HWND 48760760,
  `psxrs_window`, 1252×676: title menu with Continue selected.
  Watch captures +24.59/29.77/35.03/40.22 s, pre-capture frames
  672/945/1255/1565. No commands file or operator input; 43 sampled
  pad lines show buttons zero, sticks centered.
* Time limit, `quit` acknowledged, requested unix 1797207762.405,
  presentation detached .440, DestroyWindow true .566. Result 46.4 s
  including teardown, player and harness exit 0, no cleanup errors
  or reported runtime faults. No remaining logged PIDs. Both adapters
  healthy; 02 back at 104 MiB, 0%. No new System 42/153/4101/141
  or relevant Application 1000/1001 since 19:19. Grant released.

Preserved `build/play/20261213-192157-producer-title-01` and
`D:\Projects\FL60-local\producer-title-01` (owned.png, PID log,
stdout/stderr and previews). SHA-256:

```text
player.out.txt 77a5937e9631a640ea7a9f25b529ae69d9d4c32da8cf7a8ade7eb50a12e9cc1a
steps.jsonl    f3d4ea2153c674975816294c002e26f2553df905eeff25d67d6c24d247c89ee3
frames.csv     880be16d2d2e456da9edf0349140b63a4f14e26d23bd5b52db54337b4b8c7db5
result.json    da1e9e0c5d829317c1fa375495003d4ee8f83a18104980c7e79a6b1cded63ba5
001-watch.png  7936c9b103f7f2e88ce88eb3da3920920868ada263d5ebb25508c087b21fc8d1
002-watch.png  575eaf364e947ec7c348d230d2ec429341c8abd37557f1a8e0fd9c5a3b271613
003-watch.png  d7535ff36b38e273bad778f29ab0d3b8a7da217ee477386cb9e9ab5dca4ef7fc
004-watch.png  51e7fc68173f4580cd2e2b3a0a321acde295c81f46b166878984a3e7d76edd8b
owned.png      ccc400f3e12554fa0887927af708f8f3d859adc6fbfa7cea71fea9207b6cb14b
pids.log       8a11f48e1e8b2aa7d7039741156d3676950b14e3da3c4f7d4ea0902c9e67a294
```

## Unproven

No frame timestamp ties this first pair to a particular capture.
Queue acceptance, execution, contents, external writes, synchronization
and fault causation remain unknown. No performance credit. If a future
separately granted loss yields a complete latest pair, check its age
and run identity before comparing these dependencies. No retry here.

## Slips

Preflight queried both adapters' utilization during the recovery check
instead of filtering that query to 02. Only 02 ran the workload.

## Questions

None.
