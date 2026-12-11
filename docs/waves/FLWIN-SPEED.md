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

Entered per item, with its commit, as it lands.
