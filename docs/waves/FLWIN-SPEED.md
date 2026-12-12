# W-FLWIN round 3, speed: inFAMOUS First Light toward 60 fps on Windows

Worktree `D:\Projects\psxrs-flspeed`, branch `wave-flspeed` from `gameplay-60fps` at `2436ec65`.
Title CUSA00575 (`D:\Projects\psxrs\games\FirstLight`), `lift` backend, RTX 5090 on PCI bus 04
only (the picture wave holds bus 02 and `games\FirstLightPic`). Host: Core Ultra 9 285K,
2x RTX 5090, Windows 10. The ledger row is W-FLWIN in `docs/05-LEDGER.md`; rounds 1 and 2 are
`docs/waves/FLWIN.md`, the Mac's pier work `docs/waves/FPS-FL.md` (merged, not redone).

Owner (2026-12-11): fix the crashing and stuttering, and get the game as close to 60 fps as
this hardware allows. This round is the speed half; the picture is wave FLWIN-PIC's.

## Starting point (round 2, bus 04, `firstlight-play` 240 s)

| Window | fps | median ms | worst |
|---|---|---|---|
| title (8 to 20 s) | 44.2 | 22.0 | |
| boat cutscene (60 to 175 s) | 5.8 | 98 | 2.9 s |
| light pier (about 1,050 draws a frame) | 18.8 | 47.7 | |
| heavy pier (2,500 to 3,000 draws a frame) | about 8 | 134 to 141 | |

The heavy pier's command thread: draw packets and bindings about 11 to 15 ms a frame each,
pool takes 7 to 11 ms (about 30,000 a frame; the pool keeps 256 buffers), packet runs about
16 ms exclusive, and the fine timers themselves 5 to 7 of 47 busy cdb samples.

## Plan, in order; each item measured alone

1. **C3, per-draw cost.**
   - (a) The fine timers (per-read, per-binding and per-look spans, the draw path's inclusive
     scopes, the per-read place analysis) run only with `PSXRS_LIFT_PROGRESS=2`. With `=1` the
     10 s lines keep their coarse timers: phases, packet runs, draw packets, DMA, fences,
     waits, wave settles. Files: `services/measured/*`, `crates/build/src/cli/lift_run/
     graphics_rate.rs` (the level).
   - (b) `Pool::taken` hands out a kept buffer without zero-filling or moving bytes, and the
     pool is sized for a heavy pier frame, its limits named constants. Files:
     `renderer/pool*.rs`, `constants`.
   - (c) A draw whose stage user data, program and descriptor words equal the previous
     draw's reuses what was decoded from them (buffer views, texture set-ups, samplers) and,
     where nothing it binds was read, its bindings. Bytes a draw reads from guest memory are
     always read again (the guest may have written them); only the decoding is reused.
     Files: `renderer/bound.rs`, `renderer/draw_words.rs`, a new `renderer/bound_reuse.rs`.
2. **C5, packet runs.** Split the `spent` spans in `executor/pair.rs` and `run_pair` until the
   largest exclusive piece is named (packet parsing, register writes, the deferred-write
   order, the constant engine), then cut that piece. Files: `executor/*`, `measured/*`.
3. **C6, a second thread.** psxrs already records on a thread of its own (`recorder.rs`,
   `recorder-queue`, `recorder-drain`). First measure how much of the command thread's frame is
   recording or waiting for the recorder (cdb samples, the `recorder-*` scopes); move more off
   the command thread through the bounded queue only if that share pays, as rps5e's
   `gpu-cmd` / `gpu-record` split does (`crates/ps5gpu/src/backend.rs`, GPL-2, design only).
4. **B1, start-up and loading stalls (1.8 to 2.9 s).** Round 2: the device imports about 7 GB of
   guest memory in 256 MiB pieces at first use, the command thread in
   `NtGdiDdDDICreateAllocation`. Fix: import ahead of first use, off the command thread (a
   worker that imports a section's pieces when the section is made), or in fewer, larger
   pieces; the span lookup finds a piece imported ahead. Files:
   `platform/guest_import_*.rs`, `platform/host_span*.rs`, `platform/wave_memory*.rs`.
5. **Boat cutscene.** After 1 to 4, profile 60 to 175 s again and cut its largest item.

**What would disprove this:** the heavy pier's per-draw cost staying above 20 µs after C3, or C6
not moving the frame. Then this round stops and says so instead of cutting small items.

**Exclusions:** no lifter or translator output change that forces a game rebuild (host and
runner changes are relinks); no change to macOS behaviour (Windows-only code behind `cfg`); no
GPL code copied. Kyty (MIT) may be ported with a `PROVENANCE.tsv` row and
`LICENSES/Kyty-MIT.txt`.

## Measurement

- Host: `cargo build --release -p cli` in this worktree, then
  `target\release\psxrs-build.exe relink --outdir D:\Projects\psxrs\games\FirstLight -o
  FirstLight --machine`.
- Speed: interleaved A, B, A, B on bus 04 against the previous commit, from `D:\Projects\psxrs`:
  `py scripts/play.py firstlight-play --exe games/FirstLight/FirstLight.exe --bus 04
  --seconds 240`, relinking before each run; `firstlight-smoke` for the title. Read with
  `play.py frames` and `play.py summary` over the title (8 to 20 s), the cutscene (60 to
  175 s) and the pier (175 to 235 s), with the harness's GPU column; the pier is compared only
  within one state (light or heavy, by draws a frame). Concurrent load is recorded.
- Profiles: non-invasive cdb stack samples of the command thread (`cdb -pv -p <pid>`); frames
  in a sampled window are not used for timings. Fine timers with `PSXRS_LIFT_PROGRESS=2`.
- Correctness: unit tests per change; where a change touches what a draw reads, the run's
  sheets are read against the previous commit's.
- Gates at each commit: `cargo fmt -p <crate> --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo test -p cli --test style`;
  `cargo test --workspace` before the report. No gate beside a timing run.
- Final: Tetris relinked and `tetris-smoke` once; `games\FirstLight` left relinked to the last
  commit; run folders deleted.

## Results

Runs: `firstlight-play --seconds 240` on bus 04, from `D:\Projects\psxrs`, each host built in
this worktree and relinked into `games\FirstLight` just before its run. Windows read with
`play.py frames`: title 8 to 20 s, boat cutscene 60 to 175 s, pier 175 to 235 s; draws a frame
from `play.py summary` over 195 to 235 s; GPU busy and load are the harness's 10 s columns
over each window. The picture wave ran its own game on bus 02 through most of these runs
(load 16 to 31 %).

### What the heavy pier's command thread does (base `2436ec65`, 10 s at about 2,700 draws)

From the `measured timers` line: 214,000 draws in 9.93 s of submits, **46 µs a draw**. Draw
packets 1.20 s, bindings 1.13, pool takes 0.82 (2.05 million takes), first passes 0.73, packet
runs 0.72, watch looks 0.67, wave settles 0.59, descriptor words 0.29, streams 0.28, program
checks 0.25, texture set-ups 0.24, kept lookups 0.22, kept streams 0.18; the measuring's own
tracking 0.59 s, and 3.95 million `hazard-lock` scopes.

cdb, 38 samples of the command thread at the heavy pier with C3(a) (the fine timers off): 11
waiting for wave runs at a buffer's end (`finished` -> `land_entry` -> `before_host` ->
`WaveStream::retire`: a label lands after every wave run in flight), 21 in draws (17 building
the request), 7 in dispatches, and **9 with `RtlAllocateHeap` as the leaf**, from all over the
draw path (pipeline keys cloned, descriptor vectors, watch groups, lane keys, the pool). The
recorder thread (`gpu-commands`, the other one) waited in 24 of its 42 samples.

### C3(a) fine timers at level 2 `146b06a4`, C3(b) pool by size class `62a35b65`

| Run | Host | Title fps, med, p95 | Cutscene fps, med, p95, worst | Pier fps, med, p95, p99 (draws) | GPU % title/cut/pier |
|---|---|---|---|---|---|
| c3-1 | base | 27.9, 29.3, 55.4 | 5.6, 101.7, 395.1, 2,562 | 8.4, 113.7, 189.7, 203.6 (2,745 h) | 80/61/28 |
| c3-2 | C3a | 49.7, 19.8, 21.9 | 6.2, 89.9, 366.4, 2,741 | 18.7, 48.0, 79.4, 98.6 (1,061 l) | 51/75/39 |
| c3-3 | C3b | 40.5, 20.2, 42.2 | 6.2, 81.7, 373.4, 3,132 | 11.8, 77.6, 129.2, 138.8 (2,420 h) | 52/68/21 |
| c3-4 | base | 28.4, 40.2, 42.6 | 5.4, 107.2, 383.4, 2,451 | 17.3, 51.9, 78.5, 82.9 (1,063 l) | 66/52/32 |
| c3-5 | C3a | 50.4, 19.5, 20.5 | 6.8, 67.7, 381.5, 2,364 | 18.3, 48.4, 85.2, 98.9 (1,039 l) | 51/68/45 |
| c3-6 | C3b | 30.1, 26.2, 54.7 | 6.1, 85.9, 360.1, 2,955 | 11.2, 83.8, 135.4, 152.0 (2,707 h) | 75/64/26 |

(h) heavy pier, (l) light pier. C3b includes C3a.

- **C3(a)**, light pier against light pier: median 51.9 -> 48.0 and 48.4 ms. Cutscene median 102
  to 107 -> 68 to 90 ms. The title's base runs came out bimodal (frames of 20 and 40 ms, median
  29 and 40), so its 20 ms is not claimed from this pair. The cut only exists for a run with
  `PSXRS_LIFT_PROGRESS=1`, which every harness scenario sets; a player without it never paid it.
- **C3(a)+(b)**, heavy pier against heavy pier (no C3a run landed heavy): median 113.7 -> 77.6
  and 83.8 ms, p95 190 -> 129 and 135, **41 -> 31 µs a draw** (frame over draws). The split
  of (a) and (b) on the heavy pier is not measured; C3(b) did not move the cutscene.

These two A/Bs predate the merge of the picture wave (below), whose write-watch fix makes
draws re-read streams the device wrote; their absolute numbers are superseded by the merged
base's, and the relative gains are what they show.

### Merged base `97d6a648`, C5 split and program numbers `68465d91`, C3(d) mimalloc `563162db`

`gameplay-60fps` at `30b91356` (the picture wave: device writes reach the Windows write watch)
was merged before these runs. Runs m-1 to m-6, interleaved A, B, C, A, B, C, machine load 10 to
16 % throughout (a per-process CPU monitor showed only the player and its lift image busy). An
earlier batch (d1, 16:46 to 17:12) overlapped the lead's gates (about 16:55 to 17:05, load to
99 %) and is discarded, including two mimalloc runs that stalled for 2 to 6 s under it.

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, worst | Pier fps, med, p95, p99 (draws) | GPU % title/cut/pier |
|---|---|---|---|---|---|
| m-1 | merged base | 47.3, 20.8, 22.0, 23.0 | 6.2, 96.6, 337.2, 2,858 | 10.3, 96.4, 144.2, 149.2 (2,981 h) | 48/60/18 |
| m-2 | C5 | 48.1, 20.7, 21.4, 21.9 | 6.2, 103.2, 341.6, 2,698 | 11.7, 75.1, 130.9, 138.4 (2,372 h) | 48/53/24 |
| m-3 | C5 + C3d | 54.1, 18.2, 18.9, 19.4 | 8.1, 56.1, 327.9, 2,034 | 25.8, 34.7, 53.5, 56.0 (1,081 l) | 57/77/45 |
| m-4 | merged base | 46.9, 20.5, 21.3, 21.9 | 6.6, 79.7, 339.4, 2,265 | 12.0, 77.5, 132.3, 137.3 (2,433 h) | 50/53/23 |
| m-5 | C5 | 48.7, 20.5, 21.3, 21.7 | 6.3, 93.6, 338.4, 2,958 | 11.3, 87.5, 132.9, 145.6 (2,574 h) | 49/49/23 |
| m-6 | C5 + C3d | 54.1, 18.3, 19.0, 20.1 | 7.5, 74.3, 322.5, 1,916 | 13.9, 69.5, 106.2, 112.0 (2,756 h) | 55/67/28 |

- **The merge's cost:** stream reads at the heavy pier are 0.2 to 0.3 ms a frame
  (`frames.csv` `read_streams_ms`), so the picture wave's extra re-reads are not a pier cost.
  The merged base's heavy pier is 32 µs a draw (96.4 ms at 2,981 draws, 77.5 at 2,433).
- **C5.** With dispatches timed apart (`Span::Dispatches`) the packet runs' own time at the
  heavy pier is 0.22 to 0.24 s of 10 s, and dispatches 0.69 to 0.75 s (18,700 to 20,400
  dispatches, **about 37 µs each**): dispatches were the piece. The cut made, keying the
  compute maps by a number for the program's code instead of the code itself (copied three or
  four times and SipHashed per dispatch), did not move it: packet runs and dispatches together
  are 0.93 s against the base's 0.84 s of packet runs, title and pier per draw unchanged. Kept
  for the split and as a correct simplification; the dispatch's cost is elsewhere (not named).
- **C3(d), mimalloc** as the Windows host's global allocator (`crates/build/src/main.rs`; the
  cdb samples' 9 of 38 in `RtlAllocateHeap`): title median 20.5 to 20.7 -> 18.2 to 18.3 ms
  (54 fps); cutscene median 79.7 to 103.2 -> 56.1 and 74.3 ms, worst 2.3 to 3.0 s -> 1.9 to
  2.0 s, stalls over 1 s 5 to 7 -> 4 a run; heavy pier **32 to 34 -> 25 µs a draw** (69.5 ms at
  2,756 draws); light pier 34.7 ms (25.8 fps) at 1,081 draws.
- **C3 against the brief's test:** the heavy pier is still 25 µs a draw after C3 (a), (b) and
  (d), above the 20 µs that would keep the pier's 60 fps in reach on this thread; (c) was not
  built (see Unproven in the report). At 2,700 draws, 60 fps needs about 6 µs a draw.

### Item 5, the boat cutscene: one slot for a range bound twice `6242e936`

Diagnosis. The cutscene's frames are wave settles: 6.2 to 7.6 s of every 10 s of submits
(merged-base run d1, `measured timers`), and its batch times put 23.9 s of device time in 40 s
into 2,476 wave-runner dispatches, 9.66 ms each. `PSXRS_DIAG_DISPATCH_TIMES=1` (run diag-1,
device times only) names two lane modules, keys `c4db1f37…` and `c4108006…`, at 193 to 198
groups: about 10 ms and 5.4 ms a dispatch, linear at about 55 µs a group, 0.8 to 0.9 s of
device time per 2,000 dispatches between 105 and 128 s. Only `a8b68717` takes the wave model;
these are lane dispatches. A throwaway print of the copy plan (run xplan-1, not committed)
showed why they read across the bus: `c4db1f37` binds two 152 KiB ranges twice each, once read
and once stored, at the same address and length (an update in place), and
`wave_lane_copy_plan.rs` keeps in place any range a stored range overlaps, so both pairs stayed
in imported host memory; `c4108006` has one such pair.

Fix. The same range (address, bytes, padding) bound twice is placed as one: the plan gives a
repeat the first one's choice (stored if either is, for the per-group rule), both bind one
scratch slot, and `wave_lane_copies.rs` copies a slot in once and back once. This is the
in-place aliasing on the device's own memory. An overlap that is not the same range keeps both
in place, and a pair that ends up split is refused, as before. Tests:
`the_same_range_read_and_stored_is_copied_as_one` (the program's own ranges),
`the_same_range_twice_is_not_an_alias` (and a slot copied once each way); the device test
`lane_aliases` now runs its same-range case on the lane path and checks both stores land (it
asserted the old refusal); `lane_aliases`, `lane_path`, `lane_path_images` and
`lane_lowering` pass on bus 04, and `lane_aliases`, `lane_path` with
`PSXRS_DIAG_LANE_IN_PLACE=1`.

A/B on bus 04 against `563162db` (head), load 11 to 17 %:

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99, worst | Pier fps, med, p95 (draws) | GPU % title/cut/pier |
|---|---|---|---|---|---|
| s-1 | head | 53.3, 18.6, 19.4, 21.5 | 7.4, 66.7, 330.0, 381.8, 1,899 | 18.1, 51.5, 76.8 (1,779) | 55/72/34 |
| s-2 | slot | 52.9, 18.7, 19.9, 25.3 | 12.8, 75.7, 129.4, 245.9, 1,905 | 25.9, 34.7, 54.1 (1,062 l) | 56/55/45 |
| s-3 | head | 53.3, 18.5, 19.5, 22.1 | 8.1, 56.3, 328.6, 356.2, 1,860 | 26.0, 34.7, 52.3 (1,044 l) | 54/75/46 |
| s-4 | slot | 53.8, 18.3, 19.2, 19.8 | 12.8, 75.4, 128.8, 243.2, 1,888 | 26.4, 34.1, 52.3 (1,079 l) | 51/63/46 |

The cutscene runs at 12.8 fps against 7.4 and 8.1, p95 129 against 329 ms, p99 245 against
356 to 382, its GPU busy 55 to 63 % against 72 to 75 %. Its median rose from 56 to 67 to 75 ms
because the frames are no longer split between fast ones and 300 ms ones (the mean frame is 78
against 123 to 135 ms). Title and pier are unchanged, as expected. Sheets of s-1 and s-2 read
side by side: the same scenes (title, boat, Shane's lit face at 124 s, Fetch's face at 146 s,
the pier with HUD); faces whole and textured in both, nothing missing or placeholder.

What the cutscene is made of now (s-4, 110 to 130 s, per 10 s of submits): the reads phase
3.6 to 4.4 s (draw requests, about 23 µs a draw), batch waits 2.5 to 3.1 s, wave settles 1.7 to
1.9 s, dispatches 0.9 to 1.0 s, programs 0.8 to 1.2 s. The batch waits are largely the "alone"
batches (about 9 a second, 12 ms of device time each, waited in full): draws whose pixel
program stores to an image (`render/stored_record.rs`), each run alone after the batch before
it and read back to guest memory at once. Keeping that image on the device until the guest
reads it is round 2's §8.1 deferred write-back, in the image files the picture wave owns; not
started.

### C6 measured, not built

The PM4 thread already hands each draw to a recorder thread through a bounded queue
(`recorder.rs`, `QUEUED_DRAWS` 640): that is the rps5e `gpu-cmd` / `gpu-record` split. At the
heavy pier the recorder thread waited in 24 of its 42 cdb samples, and the PM4 thread's queue
work (`recorder-queue`, inclusive: target notes, the pipeline ask, the push) was 0.63 s of
9.93 s and its waits for room (`recorder-ahead`) 0.02 s. So recording is not on the PM4
thread's path and moving more of it would not move the frame; the PM4 thread's own request
building (reads, first passes, bindings) is the frame, and splitting that needs guest-memory
ordering this round did not design.

### B1 start-up and loading stalls: diagnosed, the planned fix disproved, not landed

Every run of this round has the same stalls over 1 s: 1.9 to 2.2 s ending at 3.4 s, 1.9 to
2.2 s at 6.5 to 7.0 s, 1.9 to 3.0 s at 65 to 67.5 s (loading), and 1.1 to 3.1 s in the
cutscene (82 to 90 s, 104 s, 124 to 131 s). With `PSXRS_DIAG_IMPORTS=1` (run d1-1, 88 imports,
9.5 GB in the run):
- **1.49 to 3.37 s:** 78 imports, 4.6 GB: the wave model's first `WaveMemory::follow`
  imports every live section in 256 MiB pieces, about 0.1 s each (2.5 GB/s). The sections
  exist by 1.49 s and the first wave dispatch is then, so there is no earlier moment to import
  them ahead.
- **3.54 to 6.72 s:** the draw path's span imports (`render/guest_import.rs`, cut on the
  cell grid and spanning first to last cell): 640 MiB that took 1.4 s, then 128 MiB and 384 MiB
  at one host pointer (one run, its V#s growing), and wave pieces between.
- **65.2 s (loading):** one 2.5 GiB draw-path import at a host pointer whose 256 MiB cells
  were already imported at 6.7 s: a V# over ten cells needs one buffer over all of them.

The planned fix, the wave model's new pieces imported on eight threads at once
(`std::thread::scope`, the shared-import lock not held across the import), was built and run
(host `b1`, run d1-3): the 3.4 s stall was 2,317 ms against 1,921 ms without it, so the driver
serialises imports (`NtGdiDdDDICreateAllocation`) and the change was reverted. What would
remove the stalls, not done here: (1) the lane path importing only the pieces its ranges reach
instead of syncing the whole page table, which needs the one wave-model program `a8b68717`
(`v_cvt_f64_i32`, crates/shader, the picture wave's) on the lane path first, since the wave
model's table must map all memory; (2) a draw span over several cells bound through a sparse
buffer over the cells' existing imports instead of a new import of all of them.

### Where it stands (bus 04, `firstlight-play` 240 s)

| Window | round-2 base `2436ec65` (c3-1, c3-4) | merged base `97d6a648` (m-1, m-4) | this round's last (runs) |
|---|---|---|---|
| title | 28 fps, median 29.3 / 40.2 (bimodal) | 47 fps, median 20.5 to 20.8 | 53 to 54 fps, median 18.3 to 18.7 (s-1 to s-4) |
| cutscene | 5.4 to 5.6 fps, median 102 to 107, p95 383 to 395 | 6.2 to 6.6 fps, median 80 to 97, p95 337 to 339 | 12.8 fps, median 75, p95 129, p99 243 to 246 (s-2, s-4) |
| light pier | 51.9 ms (17.3 fps) | not landed | 34.1 to 34.7 ms (25.9 to 26.4 fps) (s-2, s-4) |
| heavy pier | 113.7 ms at 2,745 draws, 41 µs a draw | 77.5 to 96.4 ms, 32 µs a draw | 69.5 ms at 2,756 draws, 25 µs a draw (m-6) |
| stalls over 1 s | 5 to 6 a run, to 2.6 s | 5 a run, to 2.9 s | 4 a run (3.4 s, 6.7 s, 66 s, 81.5 s), 1.8 to 2.2 s |

### Shared code, final checks

- `cargo test --workspace` at `6242e936`: 7,750 passed, 0 failed, 43 ignored. `cargo fmt -p
  gpu --check`, `cargo fmt -p cli --check` (`--all` exceeds the Windows command line here),
  workspace clippy with `-D warnings` and the style test pass at every commit.
- Tetris Forever: `target/packages/tetris-slots` relinked with this branch's host,
  `tetris-smoke` on bus 04: completed, exit 0, 1,170 frames from 5 to 27 s, median 16.7 ms,
  p95 17.4, p99 17.6; the capture at 27 s is the Tetris logo card.
- `games\FirstLight` is relinked with the host built from `6242e936` (SHA-256
  `53829ed0fb292acc…`). Every run folder of this round was deleted after its numbers were
  taken.

60 fps is not reached anywhere. The title needs about 2 ms more; the pier and the cutscene are
bound by the command thread's per-draw request building (25 µs a draw at the pier, 23 in the
cutscene), the cutscene also by the stored-image draws' read-backs.
