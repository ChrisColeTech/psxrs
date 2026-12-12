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
