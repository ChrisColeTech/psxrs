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
