# W-FLWIN round 4, draw: the command thread's cost per draw and per dispatch

Worktree `D:\Projects\psxrs-fldraw`, branch `wave-fldraw` from `gameplay-60fps` at `b9c885d8`.
Title CUSA00575 (`D:\Projects\psxrs\games\FirstLight`), `lift` backend, RTX 5090 on PCI bus 04
only (the stall wave holds bus 02 and `games\FirstLightB`). Host: Core Ultra 9 285K, 2x RTX
5090, Windows 10. Ledger row W-FLWIN in `docs/05-LEDGER.md`; rounds 1 and 2 are
`docs/waves/FLWIN.md`, round 3 `docs/waves/FLWIN-SPEED.md`, the Mac's pier `FPS-FL.md`.

Owner (2026-12-11): fix the stuttering and get as close to 60 fps as this hardware allows.
This round cuts the command thread's work per draw and per dispatch by reusing what was
worked out for an earlier draw when its inputs are equal; the stall wave works in parallel.

## Starting point (round 3, bus 04, `firstlight-play` 240 s)

Title 53 to 54 fps (median 18.5 ms); light pier (about 1,050 draws a frame) 26 fps, median
34.4 ms; heavy pier (about 2,750) 13.9 fps, median 69.5 ms, 25 µs a draw on the command
thread with the GPU 28 % busy. Dispatches about 37 µs each, not named.

## Profile (base `b9c885d8`, before any change)

Runs `fldraw-prof0` (cdb) and `fldraw-lvl2` (`PSXRS_LIFT_PROGRESS=2`), `firstlight-play` 240 s
on bus 04, load 13 to 41 % (the stall wave's builds). Both pier windows (195 to 235 s) landed
in the light state, 940 to 1,045 draws a frame.

**cdb**, 30 samples of the PM4 thread (`gpu-commands` running `Executor::run`) at 195 to 225 s:
19 in draws (17 building the request: 9 in `bound::add`, the stage's buffer bindings, 5 of
them `memmove` of buffer bytes in a read, in `Pool::read_in_this_draw`'s copy or in
`Pool::taken`; 4 in the first pass; 2 in streams; 2 in program and module lookups), 3 in
dispatches, 6 waiting at a buffer's end for wave runs (`WaveStream::retire`), 2 other.

**Fine timers**, per 10 s of submits at the light pier (about 220,000 draws, 31,000
dispatches; the timers themselves inflate each by their clock reads):

| Timer | ms | µs a draw |
|---|---|---|
| bindings (buffers, textures, samplers, words) | 964 | 4.4 |
| pool takes (1.29 million) | 722 | 3.3 |
| draw packets (outside the phases) | 706 | 3.2 |
| first passes | 452 | 2.1 |
| streams | 311 | 1.4 |
| watch looks | 299 | 1.4 |
| program checks | 274 | 1.2 |
| descriptor words | 232 | 1.1 |
| dispatches (31,256) | 1,134 | 36 µs a dispatch |
| wave settles | 1,724 | |

The renderer's rows over 195 to 235 s: reads phase 15.0 s and programs phase 5.5 s for
889,000 draws (17 µs and 6.2 µs a draw).

**What the bytes say.** Storage-buffer reads are 608,000 a 10 s, **4.44 GB** (7.3 KB each,
2.8 a draw; streams are 0.30 GB, textures 0.01 GB). Of those, 499,900 reads (2.91 GB) are of a
place already read in the same submit, 493,585 of them with no write of any kind between: the
same bytes, copied again (and copied twice each time: once from guest memory, once into
`this_draw`). Textures and streams already reuse their bytes through the write watch
(99 % and 94 % of uses skipped); buffers do not.

The programs phase reads each image's descriptor (8 words), each sampler's, the image tables
and the untyped V#s through guest memory, builds two module keys (each a `Vec` of user data,
fetch fields, tables) and hashes them, and links the pixel program with a key holding a new
`Vec` of routes, every draw, though a draw's program and user data nearly always equal the
previous draw of that program.

A dispatch loads its program from guest memory every time (`programs::load`: reads the code
and its record, scans it with `shader::find_programs`, copies the code twice) and hashes the
whole code for its number (`compute_codes.rs`). Draws keep their programs (`Sources`); the
compute path does not.

## Plan, in order; each item measured alone (A, B, A, B against the commit before it)

1. **D1, buffers by the write watch.** A copied storage buffer (`bound.rs`, a range under the
   discrete card's copy limit) is read through the kept-range path that streams and indices
   use (`kept_streams::watched_range`): its range is in the draw's batched look
   (`draw_looks.rs`), and when the watch says it is unchanged since the bytes were kept, the
   draw shares the kept bytes (`Arc`, no read, no copy, no pool take). Any other answer reads
   (only the written pages, when kept bytes exist) and keeps. A range bound twice in one draw
   shares the first binding's bytes instead of a second copy. `Bound::Storage` holds
   `StreamBytes`. The watch reports device writes (FLWIN-PIC), so a range a dispatch wrote is
   read again. Files: `renderer/bound.rs`, `renderer/draw_looks.rs`, `renderer/pool.rs`,
   `renderer/pool_bound.rs`, `renderer/request.rs`, `renderer/kept_streams.rs`, the
   recorder-side readers of `Bound::Storage` (`platform/render/sets.rs`, `draw_memory.rs`),
   `services/watch_check.rs` (a `Buffers` count).
2. **D2, compute programs kept by address.** A dispatch's program comes from a `Sources` of
   its own (every byte it was read from checked by the watch, or read and compared, as draws'
   programs are), and its number is kept with it, so an unchanged program is neither read,
   scanned, copied nor hashed. Files: `renderer/compute.rs`, `renderer/compute_codes.rs`,
   `renderer/compute_state.rs`.
3. **D3, a stage reused when its inputs are equal.** Each stage keeps the last draw's inputs:
   the program address, every user-data word, the registers its module and link read, the
   program and fetch shader found (by `Arc`), and the guest ranges its second pass read, with a
   look's stamp made before those reads. A draw whose inputs are equal word for word, whose
   program and fetch shader are the same kept ones, and whose ranges the watch says are
   unchanged since that stamp takes the kept module and linked words. Anything else loads
   as today and keeps the new result. Files: `renderer/stages.rs`, a new
   `renderer/stage_reuse.rs`, `renderer/modules.rs`.
4. **Then**, profile the heavy pier again and take the largest remaining item, if time allows
   (pool takes left, per-draw `Vec`s in the request, the dispatch's remaining cost).

Hit rates are counted and printed with the progress lines (kept buffer uses, kept programs per
dispatch, stage reuses), so each item's rate is in its runs.

**What would disprove this:** the heavy pier staying above 15 µs a draw after D1 to D3, or
reuse hit rates under 50 % at the pier. Either is reported as found.

**Exclusions:** no lifter or translator change that forces a game rebuild (all of this is in
the host; relinks only); no change to macOS behaviour; no GPL code copied (rps5e, rpcsx and
PS4Recomp studied for design only); First Light only.

## Measurement

- Host: `cargo build --release -p cli` in this worktree, then
  `target\release\psxrs-build.exe relink --outdir D:\Projects\psxrs\games\FirstLight -o
  FirstLight --machine`.
- Speed: interleaved A, B, A, B on bus 04 against the commit before, from `D:\Projects\psxrs`:
  `py scripts/play.py firstlight-play --exe games/FirstLight/FirstLight.exe --bus 04
  --seconds 240`, relinking before each run. Read with `play.py frames` and `play.py summary`:
  title 8 to 20 s, boat cutscene 60 to 175 s, pier 175 to 235 s; the pier compared only within
  one state (light or heavy, by draws a frame from `summary`). µs a draw is the reads plus
  programs rows over draws. GPU busy and machine load from the harness's columns.
- Profiles: cdb samples (`cdb -pv -p <pid> -c "~*kc 60;qd"`, this worktree's PDBs), in runs
  not used for timings.
- Picture: each run's sheets read against the commit before (faces whole, textures present;
  a wrong reuse shows as a stale pose or the wrong texture).
- Gates at each commit: `cargo fmt -p <crate> --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo test -p cli --test style`;
  `cargo test --workspace` before the report. No gate beside a timing run.
- End: `games\FirstLight` relinked to the last commit; run folders deleted.

## Results

Runs: `firstlight-play --seconds 240` on bus 04 from `D:\Projects\psxrs`, each host built in
this worktree and relinked into `games\FirstLight` just before its run. Windows: title 8 to
20 s, cutscene 60 to 175 s, pier 175 to 235 s (`play.py frames`); draws a frame and µs a draw
(the renderer's reads plus programs rows over draws, the command thread's own work on a
draw) over 195 to 235 s from `play.py summary`; GPU busy and machine load are the harness's
10 s columns over each window. Every pier window of this round landed in the light state
(about 1,040 draws a frame) but one (d23-6, 2,440). The stall wave built and ran on bus 02
throughout; its builds show as load spikes, named where they hit a window.

### D1, copied buffers through the write watch `8f529a2f`

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99, worst | Pier fps, med, p95, p99 (draws) | GPU % t/c/p | µs a draw (pier) |
|---|---|---|---|---|---|---|
| d1-1 | base | 51.3, 18.9, 20.8, 22.5 | 9.9, 81.0, 227, 581, 3,775 | 14.3, 36.2, 65.7, 1,013 (1,107) | 55/59/22 | 31.3 (a 5.5 s stall, load 50 %) |
| d1-2 | D1 | 53.3, 18.6, 19.3, 19.7 | 11.8, 82.7, 147, 264, 1,821 | 26.4, 34.3, 53.8, 59.1 (1,038) | 55/60/45 | 17.5 |
| d1-3 | base | 32.2, 34.4, 38.1, 44.6 | 11.1, 86.4, 154, 254, 2,012 | 24.8, 35.7, 56.5, 67.8 (1,064) | 72/59/48 | 18.6 |
| d1-4 | D1 | 50.4, 19.6, 21.3, 22.7 | 12.1, 77.6, 130, 300, 2,410 | 25.0, 36.3, 56.3, 59.6 (1,046) | 51/51/45 | 18.2 |

- Reuse: 83 % of copied-buffer uses shared kept bytes over the run (watch check: 2,770,105
  skipped of 3,363,268 by 150 s; at the pier 83 to 84 % a 10 s line). Of the uses the watch
  called changed, 81 % had the same bytes (pages written around them).
- The reads phase at the pier: 12.1 µs a draw against 13.2 (d1-2 against d1-3, the clean
  base): about 1 µs a draw, not the 2 to 3 µs the 4.4 GB of copies suggested; the copies
  were cheaper than their bytes implied. Pier median 34.3 and 36.3 against 35.7 ms: inside
  the run-to-run spread. d1-1's pier had a 5.5 s stall at load 50 % (another build), and
  d1-3's title came out bimodal (34 ms frames), as round 3 saw on its base; neither is read
  as a D1 effect.

### D2, a dispatch's program kept `1fcbfc06`; D3 first form `14e7f44a`

Runs d23-1 to d23-6, interleaved D1, D2, D3, D1, D2, D3. My dev build overlapped d23-4's
first 70 s (its title is not used); d23-5's pier had stalls to 5.1 s at load 83 % (not
used).

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99, worst | Pier fps, med, p95, p99 (draws) | GPU % t/c/p | µs a draw (pier) |
|---|---|---|---|---|---|---|
| d23-1 | D1 | 53.3, 18.7, 19.4, 20.1 | 11.5, 81.3, 152, 278, 1,953 | 26.0, 34.4, 53.8, 56.0 (1,051) | 53/58/47 | 17.1 |
| d23-2 | D2 | 53.8, 18.5, 19.3, 19.7 | 12.8, 74.6, 130, 252, 1,889 | 26.7, 33.6, 51.9, 53.6 (1,035) | 54/52/44 | 17.6 |
| d23-3 | D3a | 52.8, 18.9, 19.6, 19.9 | 12.0, 78.4, 135, 258, 1,886 | 21.6, 46.5, 71.2, 85.0 (1,062) | 53/54/54 | 18.9 |
| d23-4 | D1 | (build overlap) | 11.3, 80.3, 151, 285, 2,105 | 26.9, 34.0, 52.5, 54.3 (1,050) | 55/66/44 | 17.3 |
| d23-5 | D2 | 49.9, 19.9, 20.9, 28.5 | 11.3, 77.6, 170, 286, 1,866 | (stalls, load 83 %) | 52/52/20 | - |
| d23-6 | D3a | 49.8, 19.7, 21.2, 24.8 | 10.6, 83.0, 145, 358, 4,249 | 12.5, 73.9, 121, 142 (2,440 h) | 52/52/39 | 19.1 |

- **D2:** every dispatch at the pier found its program kept (100 %, 34,000 to 38,000 a
  10 s line). The dispatch timer went from 37.3 to 36.4 µs a dispatch (d23-1 against d23-2,
  pier lines): the program load and hash were about 1 µs of the 37; the rest is the lane
  path's own work (below). Cutscene median 74.6 against 81.3 ms, title unchanged.
- **D3, first form** (a stage kept only when every user-data word equals the last draw's):
  21 % of stage loads reused at the pier, and the programs phase rose from 5.2 to 6.1 µs a
  draw: the check (a guest-memory look per stage, the inputs built per draw) cost more than
  the few reuses saved. Not kept as is (next).

### D3, second and third forms: disproved, reverted `6b93c981`

Second form `e426c96a`: a held load compares only the user data it read (every word's shape
bits, which the module key keeps; the words of each image, sampler and untyped V# place in
the first pass's module, or the pointer to them; the fetch shader's pair), and each stage
keeps the last load of each program (up to 512), not only the last draw's. Runs d3-1 to d3-4
interleaved D2, D3, D2, D3 (load 15 to 30 %; d3-2's pier had one 3.2 s stall):

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99, worst | Pier fps, med, p95, p99 (draws) | Programs µs a draw (pier rows) |
|---|---|---|---|---|---|
| d3-1 | D2 | 50.4, 19.8, 21.0, 21.7 | 11.9, 84.7, 141, 270, 1,830 | 26.0, 34.6, 53.8, 56.4 (1,046) | 5.1 to 5.4 |
| d3-2 | D3 | 52.7, 18.8, 19.5, 20.0 | 12.5, 75.6, 129, 267, 1,887 | 21.5, 35.4, 55.0, 159 (1,044) | 6.1 to 6.7 |
| d3-3 | D2 | 51.9, 19.2, 20.2, 21.0 | 11.7, 79.1, 148, 290, 1,885 | 23.7, 37.3, 57.5, 80.2 (1,045) | 4.9 to 5.6 |
| d3-4 | D3 | 48.3, 20.1, 21.4, 39.8 | 11.4, 81.7, 139, 289, 2,219 | 23.6, 38.3, 59.2, 77.1 (1,036) | 6.4 to 6.8 |

Reuse rose to 66 to 69 % of stage loads at the pier, above the 50 % bar, and the programs
phase still rose by 1.0 to 1.3 µs a draw. A third form (inputs built without allocating,
reads under `PROGRAM_WATCH_BYTES` compared by reading instead of a look; one run, d3d-1)
measured 5.6 to 6.1 µs, still above D2; it was not committed. So the hypothesis fails for
the stage load: what a reuse must still prove (the program's and fetch shader's bytes, the
descriptor words behind user-data pointers, about 40 register words) costs about what the
load itself does, about 2.5 µs a stage. The load is not rebuilding much that a check can
skip. Sheets of d3-1 (D2) and d3-2 (D3) read side by side: the same scenes, faces whole and
textured, nothing missing. d3d-1's (the third form) are darker at the pier and show another
cutscene shot at 124 s (no warm light on Fetch's hair): camera and timing differ from run to
run, so that is not separated from a wrong reuse. None of D3 is in the branch.

### What the command thread does after D1 and D2 (run prof-head, `6b93c981`)

cdb, 81 samples of the PM4 thread at the light pier (190 to 290 s, about 1,050 draws a
frame; the sampled frames are not used for timings):

| Where | Samples | Of it |
|---|---|---|
| draws | 40 | request 34: first pass 16 (kept-range lookups 7, the batched write-watch look 6, texture set-ups 5), stage load 9 (the link key's SPIR-V compared word by word 4, program checks 2), streams 5, bindings 3; the recorder queue 4 (pipeline ask 2) |
| waiting at a buffer's end for wave and lane runs (`finished` -> `land_done` -> `WaveFlight::before_host` -> `retire`) | 20 | the device's compute work the guest's labels wait for |
| dispatches | 19 | waiting for the recorder to submit the draws that read guest memory live (`send_live_reads` -> `Recorder::device`) 8; the lane path 11 (its descriptor reads, copy plan, ranges, frees) |
| other packets | 2 | |

Three of the draw items are work repeated at every draw whose answer depends only on
something kept, and became D4 to D6.

### D4, kept ranges in a hash map `fc4efb95`

The kept streams', indices' and copied buffers' ranges were a `BTreeMap` of every range the
cache held (up to 1 GiB of ranges), searched five or six times for each range of each draw;
nothing asks for them in order any more, so they are the renderer's `KeyMap` by exact range.
Behaviour unchanged (the kept-streams, age and room tests cover it). Runs d4-1 to d4-4,
interleaved head (`6b93c981`) and D4, before the stall wave's merge:

| Run | Host | Title fps, med, p95 | Cutscene fps, med, p95, worst | Pier fps, med, p95 (draws) | Reads µs a draw (pier rows) |
|---|---|---|---|---|---|
| d4-1 | head | 40.9, 20.1, 41.3 | 12.3, 77.2, 131, 1,827 | (stalls to 4.2 s, load 74 %) | 12.0, 12.1 before the stalls |
| d4-2 | D4 | (stall 3.3 s, load 57 %) | 11.8, 68.9, 187, 5,115 | 22.4, 33.6, 90.3 (1,100) | 10.3 to 10.7 |
| d4-3 | head | 52.8, 18.8, 19.7 | 10.6, 80.9, 155, 7,540 | 8.5, 106.6, 126 (3,194 h) | 13.6 to 14.1 (heavy) |
| d4-4 | D4 | 54.1, 18.3, 19.3 | 11.8, 77.2, 161, 2,162 | 26.4, 33.7, 52.7 (1,043) | 10.5 to 11.4 |

The reads phase at the light pier: 10.3 to 11.4 µs a draw against 12.0 to 12.6 for D2 and
head (d23, d3 and d4-1 rows), **about 1.6 µs a draw**. The other wave's load hit both sides
of this pair (d4-1's pier, d4-2's title); d4-3's pier was the heavy state (106.6 ms at 3,194
draws, 33 µs a draw), which no D4 run reached.

### D5, one `Shared` for each module SPIR-V `73ece798`; D6, T# set-ups kept `e5ccc1fc`

- **D5.** Two modules of different keys often compile to the same SPIR-V, each with its own
  `Shared`; a link key held the first's, so every later draw's link lookup compared every
  SPIR-V word. A module's SPIR-V is now the `Shared` already held for equal words (compared
  once, when the module is made), so link keys are found by pointer. Test
  `equal_spirv_is_one_shared`.
- **D6.** A texture's key, view and byte count were worked out from its T# (the surface's
  layout, with allocations) at every use; they depend on the T# and the image shape alone,
  so they are kept by both (up to 4,096) across draws. Test
  `an_equal_t_sharp_is_its_kept_set_up_and_any_other_its_own` (equal to a fresh set-up;
  another size its own).

### The stall wave's merge `2adf8ded`

`gameplay-60fps` at `9165356d` (the stall wave, `873aa611`) was merged into `wave-fldraw`
after D6, with no conflict (its six lines in `compute_lane.rs` merged cleanly). Gates after
the merge: fmt, workspace clippy with `-D warnings`, `cargo test -p gpu`, the style test.
Every number above predates the merge; the base was measured again on the merged tree
(below), and only those runs count for the merge.

### On the merged tree: upstream, D1 to D4, D5, D6 (runs m-1 to m-8)

Four hosts, each a merge with `gameplay-60fps` `9165356d`: **up** (`gameplay-60fps` alone),
**base** (`b4317ff0`, D1 to D4), **D5** (`73ece798`), **final** (`2adf8ded`, D1 to D6),
interleaved up, base, D5, final, twice, 21:25 to 22:00 (after the lead's 18:40 to 18:55
gates). Load 13 to 55 %; m-1's title is at load 55 %. µs a draw is the reads plus programs
rows over draws (median of the pier's 10 s rows); frame over draws is the pier median over
draws a frame.

| Run | Host | Title fps, med, p95, p99 | Cutscene fps, med, p95, p99, worst | Pier fps, med, p95, p99 (draws) | GPU % t/c/p | µs a draw: programs + reads | Frame over draws |
|---|---|---|---|---|---|---|---|
| m-1 | up | 33.6, 21.6, 50.7, 68.7 | 12.1, 78.1, 134, 271, 2,189 | 23.1, 40.1, 58.2, 65.4 (1,060) | 45/60/45 | 5.6 + 14.3 = 19.9 | 37.8 |
| m-2 | base | 46.3, 19.2, 44.3, 49.6 | 13.0, 70.6, 130, 275, 1,771 | 24.4, 37.3, 58.2, 78.6 (1,071) | 55/57/53 | 5.3 + 10.9 = 16.2 | 34.8 |
| m-3 | D5 | 50.5, 17.9, 34.0, 45.4 | 13.2, 74.0, 124, 250, 1,635 | 26.2, 34.1, 52.6, 55.0 (1,057) | 57/64/47 | 4.5 + 11.6 = 16.1 | 32.3 |
| m-4 | final | 47.1, 18.9, 43.7, 47.5 | 11.9, 75.7, 149, 252, 2,314 | 16.4, 50.6, 87.2, 93.9 (2,171 h) | 56/59/38 | 4.2 + 10.8 = 15.0 | 23.3 |
| m-5 | up | 46.1, 19.1, 43.3, 46.9 | 12.1, 52.1, 163, 537, 4,389 | 17.9, 48.6, 93.5, 99.1 (1,253) | 54/48/54 | 5.0 + 22.6 = 27.6 (a slower state) | 38.8 |
| m-6 | base | 47.9, 17.9, 44.1, 47.7 | 12.6, 75.3, 134, 242, 1,632 | 13.9, 72.0, 107, 115 (2,379 h) | 33/58/37 | 4.9 + 12.0 = 16.9 | 30.3 |
| m-7 | D5 | 37.6, 19.5, 47.1, 65.3 | 11.8, 80.5, 138, 251, 1,679 | 12.9, 74.2, 114, 125 (2,776 h) | 65/57/35 | 4.6 + 12.3 = 16.9 | 26.7 |
| m-8 | final | 47.9, 18.9, 35.5, 47.1 | 11.9, 78.9, 137, 246, 1,724 | 12.4, 81.1, 115, 124 (2,824 h) | 54/57/39 | 4.3 + 12.2 = 16.5 | 28.7 |

- **D1 to D4 on the merged tree** (up against base): the command thread's own work per draw
  at the light pier fell from 19.9 to 16.2 µs (reads 14.3 to 10.9); the light pier's median
  from 40.1 to 37.3 ms; the cutscene median 78.1 to 70.6 ms. The merged tree's title is
  bimodal for every host (p95 34 to 51 ms against a median of 18 to 19 ms): the title's
  frames alternate, which predates this wave's commits (m-1, m-5 are `gameplay-60fps`).
- **D5:** programs 5.3 and 4.9 -> 4.5 and 4.6 µs a draw (m-2, m-6 against m-3, m-7): about
  0.5 µs a draw.
- **D6:** programs 4.5 and 4.6 -> 4.2 and 4.3 µs, reads unchanged inside the spread: about
  0.3 µs a draw.
- **Heavy pier** (2,171 to 2,824 draws a frame, only base, D5 and final reached it): 16.4 to
  16.9 µs a draw of request work, 23 to 30 µs a draw of frame, 12.4 to 16.4 fps. Round 3's
  heavy pier was 25 µs a draw of frame (69.5 ms at 2,756 draws).
- **Reuse hit rates at the pier** (final): copied buffers 86 % and 94 % of uses shared kept
  bytes (m-4, m-8, the watch check's pier lines); dispatch programs 100 % kept; T# set-ups
  and SPIR-V `Shared`s are not counted (both are exact-key lookups).
- **Dispatches** stay at 37 to 44 µs each (the `dispatches` timer, pier lines of m-2, m-4,
  m-8): D2 took about 1 µs of it; the rest is the lane path's own work and the wait for the
  recorder (below).
- **Picture:** m-2 (base) and m-4 (final) sheets read side by side: the title, the boat,
  Shane's face at 124 s, Fetch's face at 146 s, the pier with its light and the HUD; faces
  whole and textured, nothing missing or stale.

## Where it stands, and what is next

60 fps is not reached. The command thread's own request work per draw is 15 to 17 µs after
this round (19.9 µs on the merged tree without it; round 3 measured about 25 µs a draw of
whole frame). At about 1,050 draws (light pier) the frame is 32 to 37 ms, at 2,200 to 2,800
(heavy) 51 to 81 ms. The hypothesis that most of a draw's cost is rebuilding unchanged work
holds for the copied buffers (83 to 94 % reuse) and for the lookups D4 to D6 removed, and
fails for the stage load (D3: 68 % reuse, no saving). The heavy pier stays above 15 µs a
draw, which the brief names as disproving the approach as the way to 60 fps.

What the command thread does at the pier now (prof-head and the timers):

1. **Waiting at a buffer's end for compute runs** (25 % of samples): the guest's labels
   land after the wave and lane runs before them. That is the device's compute time; the
   stall wave's lane-path work moves it, this wave's request work does not.
2. **A dispatch waits for the recorder to submit the draws that read guest memory live**
   (10 % of samples, `send_live_reads` -> `Recorder::device`): the PM4 thread blocks until
   the recorder thread has recorded and submitted every queued draw. The fix is to hand the
   dispatch's submission to the recorder's queue (so the queue's order keeps it after those
   draws), or to send only when the dispatch's stored ranges reach a live-read range; both
   change the ordering contract and need their own wave.
3. **The rest of a draw's request** (12 µs of reads): the batched write-watch look (a
   report under the tracker's lock, `lift_protocol/write_watch*`), the stream and texture
   paths, the pipeline ask. Spread thin; no item above 1 µs a draw was left that this
   profile names.

## Final checks

`cargo test --workspace` at `2adf8ded`: 7,801 passed, 0 failed, 43 ignored. `cargo fmt -p gpu
--check`, `cargo fmt -p shader --check`, workspace clippy with `-D warnings` and the style
test pass at every commit and after the merge. `games\FirstLight` is relinked with the host
built from `2adf8ded`; the run folders of this wave were deleted after their numbers were
taken.

