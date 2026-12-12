# MOV-FL — movie stutter in inFAMOUS First Light (macOS)

## Scope and expected files

- Base `0d648f14` (local `macos`); branch `mov`; worktree `/Users/chris/Projects/psxrs-mov`.
- Roadmap: docs/18 WP6 (guest CPU/HLE: AvPlayer and sceVideodec are HLE) and the final
  checklist's movie and "game audio heard at normal rate" items. WP6 gate, quoted: "fixes
  address a measured frame dependency or a reproduced progression fault, retain reference
  semantics and pass both-title routes."
- Owned: the movie path (`crates/os` `startup_videodec`, `videodec`, `av_player`, the host
  decoder arm `services/platform/videodec_macos*`), its tests, this document.
- Not owned: the GPU renderer's draw/compute code (DEV6-FL).

## What the route plays

First Light's movies are `.bsf` files under `art/movies/` (read-only dump): raw Annex-B H.264
elementary streams (no container), fed one access unit at a time to `sceVideodecDecode`
(M7.md §27.3: on guest thread 19, once a game frame). `cutscene/` holds the story films
(`splash_america`, `v_int_therapy`, ...), `tv/tv_default_feed_2x2` an in-world feed, `ui/` the
power-tutorial clips. The route's story cutscene is `v_int_therapy.bsf` (~150-210 s into
`firstlight-stall`).

Stream facts, from the files' own SPS/slice headers (scratch parser, read-only):

| file | size | profile/level | POC type | VUI rate | num_reorder_frames | slice order |
|---|---|---|---|---|---|---|
| `cutscene/v_int_therapy` | 1920x1080 (crop 8) | High 4.2 | 0 | 29.97 fps | 2 | `IPBBBBBBBBPBBBBBBBBP...` |
| `cutscene/splash_america` | 1920x1080 | High 4.2 | 0 | 29.97 | 2 | |
| `tv/tv_default_feed_2x2` | 640x368 | High 4.2 | 0 | 29.97 | 2 | |
| `ui/powerk_laserbolt` | 544x304 | High 4.2 | 0 | 29.97 | 2 | |

The x264 SEI says `bframes=8 b_pyramid=2`, 17 slices a picture. So the streams have B-frames:
decode order is not display order.

## Hypotheses (each proved or disproved by measurement)

- (a) decode cost per call on the guest thread (synchronous VideoToolbox) over a frame;
- (b) frame order/timing: pictures handed out in an order or at a rate other than the movie's
  (the host arm calls `VTDecompressionSessionDecodeFrame` with no flags and waits, so it emits
  each picture as soon as it is decoded: **decode order**; a B-frame stream then shows its
  pictures out of order unless the title reorders by pts itself);
- (c) the game's present pacing during movies (flip intervals over 33 ms or uneven);
- (d) per-frame NV12 upload stalls (write watch, upload waits);
- (e) audio underruns driving the clock.

## How it is reproduced and measured

- `firstlight-stall`'s route reaches the therapy cutscene; a movie scenario holds on it with
  shots every few seconds.
- A narrow trace, `PSXRS_DIAG_VIDEODEC=1`, prints one line a `sceVideodecDecode`/`Flush` call:
  host time, the call, the AU size, input pts, the decode time, whether a picture came out,
  and its pts and attached value. From it: decode cost per frame (a), the pts sequence handed
  out (b), and the call interval = the game's frame (c).
- The player's own flip log/frame timings for (c); `PSXRS_X5_IMPORT_COUNTS` for the audio
  calls (e).

## Measurements

### M1. The host decoder alone, on the cutscene's first 120 access units (no game)

`PSXRS_DUMP_PS4_FOLDER=/Users/chris/games/inFAMOUS-First-Light/CUSA00575 cargo test -p os
--release --test videodec_movie -- --nocapture` (the new opt-in test; the file read, never
written). The test splits the stream into access units at each picture's first slice and feeds
them to `videodec_host()` (VideoToolbox) with pts = decode index:

- **VideoToolbox hands the pictures back in decode order**: pts out = 0, 1, 2, ... 119, one a
  unit, no delay. The console's decoder (and shadPS4's, `videodec_impl.cpp` over libavcodec)
  hands them back in display order after the stream's reorder depth.
- The display order the POC gives, as decode indices: `0, 3, 4, 5, 6, 2, 7, 8, 9, 1, 12, 13,
  14, 15, 11, 16, 17, 18, 10, 21, ...`. Shown in decode order, picture 1 (display 9) appears
  second, so the film jumps ahead 8 frames and back again every 9 frames: the stutter.
- Neighbour luma difference (mean |dY| over an 8-pixel grid): decode order **1.16**, display
  order **0.62**; the decode-order sequence moves twice as much between neighbours.
- Host decode cost per unit (1920x1080, alone): median **2.4 ms**, p95 5.7 ms, max 134 ms (the
  first unit: the session opening). Well under a 33.4 ms movie frame: (a) is not the cause
  unless the game run says otherwise.

### M2. The game, before the fix (runs `mov-before1`, `mov-before2`)

`firstlight-movie` (new scenario: shots in the boot movie, then the route to the story
cutscene with a shot every 5 s and no input during it), `PSXRS_DIAG_VIDEODEC=1`, MoltenVK,
silent test run. `mov-before1` (an earlier timing of the same route, before the trace had unix
times) found the movies; `mov-before2` (binary `build/s1fl/psxrs-build-before`: this branch
with the wrapper not wired) is the measured one. The analysis (scratch script) aligns each
trace line (unix µs) with `frames.csv` (start unix ms + end ms) and maps each picture's
attached value to its display rank, computed from the file's own slice headers (POC).

What the route plays (three decoders, one at a time):

| handle | movie | harness s | decodes | AU median | paced by |
|---|---|---|---|---|---|
| 1 | `cutscene/splash_america` (the Sucker Punch logo, 368 pictures) | 2.1-14.2 | 367 | 30 KB | its own clock: 33.3 ms |
| 2 | `cutscene/v_int_therapy` (story cutscene, 1595 pictures) | 64.1-117.0 | 1594 | 44 KB | its own clock: 33.2 ms |
| 3 | a small in-world feed (4.7 KB units) | 117.2-171 | 780 | 4.7 KB | the game frame: 56 ms |

How the title drives the decoder: every `sceVideodecDecode` passes **pts = -1** and an
**attached value counting up from 0** (the unit's decode index); each call got a picture back
at once with the same attached value. The title never sends a film's last access unit (367 of
368 pictures, 1594 of 1595; the same after the fix). At a film's end it calls
`sceVideodecFlush` once (seen in the import counts of run `mov-imports`, none in the trace):
the HLE read Flush as Decode's four arguments, `(ctrl, input, frame, out)`, but Flush takes
three, `(ctrl, frame buffer, picture info)` (shadPS4 `videodec.h:99-101`), so the call failed
before reaching the decoder and the title stopped asking. Harmless while nothing was held; a
lost tail once pictures wait for their display turn.

The decode thread (guest thread 19) waits on a condition variable that the main thread (1)
broadcasts once a frame; the main thread spins on `sceVideoOutIsFlipPending` (~950/s) and
flips 30 times a second. So a picture is decoded ~1 ms after each flip and shown at the next.

| | boot movie (1) | therapy cutscene (2) |
|---|---|---|
| decode call interval ms (median / p95 / max) | 33.3 / 36.6 / 92.6 | 33.2 / 36.3 / 119.2 |
| decode cost ms on the guest thread (median / p95 / max) | 3.2 / 6.4 / 90.1 | 3.2 / 6.0 / 14.9 |
| flip interval ms in the movie (median / p95 / max) | 33.3 / 36.5 / 37.9 | 33.1 / 36.5 / 151.7 |
| pictures per flip interval (count of intervals) | 1: 362, 0: 7, 3: 1 | 1: 1569, 0: 1, 2: 3, 3: 4, 5: 1 |
| consecutive pictures shown, display-rank step +1 | **128 of 366** | **550 of 1593** |
| steps backward in the film | **120** | **519** |
| steps forward by more than one picture | **118** | **524** |

So the title shows one new picture a flip, at the film's 29.97 fps, but two picture changes in
three go to the wrong picture: decode order `0, 9, 5, 1, 2, 3, 4, 6, 7, 8, 18, 14, ...` (in
display ranks) jumps ahead to the next P frame and back through the B frames, every 9 pictures.
That is the stutter.

Hypotheses against these numbers:

- (a) decode cost: **disproved**. 3.2 ms median, 6 ms p95 on the guest thread, against 33 ms.
- (b) frame order: **proved, the cause**. The host decoder returns decode order; the title gives
  no pts (-1), so it cannot reorder by time, and shows each picture as it gets it.
- (c) present pacing: **not the cause**. In both movies one picture a flip in 99.4% of flip
  intervals, flips at 33.1-33.3 ms median (the game's own clock, not the 56 ms game frame of
  later scenes); the spread (p95 36.5 ms) is the title's pacing, the same in the decode calls.
- (d) texture upload stalls: **disproved** for these movies: no flip interval over 38 ms in the
  boot movie; in the cutscene's 1576, six over 40 ms (43-152 ms), all in its first 0.8 s
  (64.1-64.9 s, the film starting), and nine at 38.1-38.7 ms; none at the 5-s captures.
- (e) audio clock: the decode calls keep the film's rate (mean interval from the 31st call
  33.30-33.36 ms against the film's 33.37), so whatever clock paces them runs at the film's
  rate; no drift to explain. Harness runs are silent test runs (the audio stand-in takes
  buffers at the device rate); the cutscene's audio device logged 0-3 underruns.

## The fix

Diagnosis above; the correction, kept apart:

1. **Display order** (`crates/os/src/videodec/`): `in_display_order(host)` wraps a host
   decoder. For each access unit it reads the parameter sets and the first slice header
   (`bits.rs` RBSP reader, `h264.rs` SPS/PPS/slice fields, `vui.rs` the reorder depth), takes
   the picture order count (`poc.rs`, H.264 §8.2.1, all three POC types; an IDR starts a new
   run), and passes the host a key of its own as the attached value. Each host picture is held
   under its unit's (run, POC) and let out once more than the SPS's `max_num_reorder_frames`
   wait (2 in every First Light film; without a VUI, the level's DPB size; POC type 2 none),
   lowest first (§C.4.5.3 "bumping"), with its own unit's pts and attached value restored.
   One picture a call; `Flush` drains the host and then hands out what is held, one a call,
   until none. This is the console's contract (shadPS4 `videodec_impl.cpp:36-131` over
   libavcodec, which returns display order after the reorder delay): the title gets no
   picture for the first two units, then one a unit. `startup_videodec::create` wraps every
   decoder. Not read: memory-management operation 5 (x264, which wrote these films, never
   emits it).
2. **Flush's arguments** (`startup_videodec/run.rs`): `(ctrl, frame buffer, picture info)`,
   the picture info's size checked (112), as shadPS4 `videodec.cpp:109-131`.
3. **Trace** (`startup_videodec/trace.rs`): `PSXRS_DIAG_VIDEODEC=1`, one line a call (unix µs,
   unit size, pts, attached, cost, picture out). Off by default; no behaviour behind it.

## M3. Before and after, interleaved (runs `mov-before2..5`, `mov-after1..5`)

Binaries: `build/s1fl/psxrs-build-before` (this branch, the wrapper not wired, Flush's old
arguments) and `build/s1fl/psxrs-build-after` (the fix; `mov-after1` had the wrapper without
the Flush fix). Same image (`games/FirstLight`, output sha256 `734a1046...`), same scenario,
`firstlight-movie` (`--seconds 125` from run 3 on), MoltenVK, silent test runs, the other
agent's runs and builds sharing the machine (load 8-23% mean). Interleaved after4, before4,
after5, before5. Flip intervals from the film's second second to its last decode; "repeats":
decode-call gaps over 45 ms (a flip with no new picture: the last one shown twice);
"catch-ups": gaps under 20 ms (two pictures in one flip: one never shown).

| run | movie | pictures shown | +1 steps | back | jumps | flip ms median / p95 / p99 / max | repeats | catch-ups |
|---|---|---|---|---|---|---|---|---|
| mov-before2 | boot | 367 | 128 | 120 | 118 | 33.4 / 36.6 / 37.4 / 37.9 | 0 | 0 |
| mov-before2 | cutscene | 1594 | 550 | 519 | 524 | 33.1 / 36.4 / 37.7 / 38.7 | 1 | 3 |
| mov-before3 | boot | 367 | 128 | 120 | 118 | 33.3 / 36.2 / 37.5 / 37.9 | 4 | 4 |
| mov-before3 | cutscene | 1594 | 550 | 519 | 524 | 33.1 / 36.5 / 37.6 / 39.9 | 2 | 4 |
| mov-before4 | boot | 367 | 128 | 120 | 118 | 33.3 / 36.6 / 37.8 / 38.4 | 0 | 0 |
| mov-before4 | cutscene | 1594 | 550 | 519 | 524 | 33.1 / 36.6 / 37.7 / 39.9 | 7 | 8 |
| mov-before5 | boot | 367 | 128 | 120 | 118 | 33.4 / 40.9 / 46.0 / 58.9 | 21 | 20 |
| mov-before5 | cutscene | 1594 | 550 | 519 | 524 | 32.8 / 38.3 / 41.0 / 53.3 | 94 | 96 |
| mov-after1 | boot | 365 | 364 | 0 | 0 | 33.6 / 38.7 / 40.7 / 42.4 | 7 | 7 |
| mov-after1 | cutscene | 1592 | 1591 | 0 | 0 | 32.8 / 38.1 / 40.9 / 42.6 | 3 | 3 |
| mov-after2 | boot | 367 | 365 | 0 | 1 | 33.5 / 37.9 / 40.3 / 40.8 | 0 | 0 |
| mov-after2 | cutscene | 1594 | 1592 | 0 | 1 | 32.8 / 38.0 / 40.8 / 42.5 | 2 | 5 |
| mov-after3 | boot | 367 | 365 | 0 | 1 | 33.2 / 36.9 / 37.8 / 38.8 | 18 | 19 |
| mov-after3 | cutscene | 1594 | 1592 | 0 | 1 | 33.2 / 36.4 / 38.0 / 39.7 | 2 | 5 |
| mov-after4 | boot | 367 | 365 | 0 | 1 | 33.2 / 36.7 / 37.4 / 38.2 | 3 | 3 |
| mov-after4 | cutscene | 1594 | 1592 | 0 | 1 | 33.1 / 36.6 / 37.6 / 38.7 | 2 | 3 |
| mov-after5 | boot | 367 | 365 | 0 | 1 | 33.4 / 38.7 / 41.1 / 42.4 | 0 | 0 |
| mov-after5 | cutscene | 1594 | 1592 | 0 | 1 | 32.9 / 37.8 / 40.4 / 41.8 | 18 | 20 |

- **Order: fixed.** Before, 128 of 366 (boot) and 550 of 1593 (cutscene) picture changes went
  to the next picture, the same in every run (the decode order is the file's). After, every
  change but one goes to the next picture; the one "jump" (cutscene ranks 1592 -> 1594, boot
  365 -> 367) passes over the picture of the access unit the title never sends (missing
  before the fix too). After1 lost the films' last
  two pictures (Flush failed); after2-5 get them from the title's three Flush calls (two
  pictures, then none), all 367 and 1594 sent pictures shown.
- **Pacing: unchanged by the fix.** The flip spread and the repeats move from run to run in
  both binaries (before: p95 36.2-40.9 ms, cutscene repeats 1-94; after: p95 36.4-38.7 ms,
  repeats 2-18). The decode cost stays 3.2-3.4 ms median (the held picture's extra copy).
- **Picture: unchanged.** Captures at the same moments (`001-boot_movie` at 9 s, `011-movie`
  at 88 s, before2 vs after1/after2) show the same frames of the films with the same colours
  and crop; the films reach the same scenes and the route goes on to the pier text.

The remaining irregularity (median 33.1-33.4 ms but p95 up to 41 ms, a repeated or skipped
picture in 0.1-6% of flips, varying run to run in both binaries) sits in the flip clock, not
the movie path. Measured: the title's main thread flips when `sceVideoOutIsFlipPending`
clears, the decode follows ~1 ms after each flip, and flips land 29-38 ms apart where the
console's land on vblanks (33.37 ms for a film at 29.97). psxrs completes a flip at its
present once two vblanks have passed (`video_out_flip/pacing.rs`, the X9-NEP rule), not on the
vblank. Inferred, not measured: the film's clock check after an early flip finds no picture
due (repeat) and two after the next (catch-up). That is the video-out pacing every title
shares, outside this wave's scope; see Unproven.

## M4. The pier is not slowed (`walk-after`)

`firstlight-walk` with `build/s1fl/psxrs-build-after`: the route reaches the pier (shot at
404 s) and walks (key and pad, shots to `key-back` at 496 s), exit 0, the known halt at quit
(`lift guest halted`, also in `mov-before3`, the unfixed binary). Frames 400-500 s:

| run | build | frames | fps | median ms | p95 ms | machine load mean |
|---|---|---|---|---|---|---|
| `walk-after` | this branch | 1649 | 17.2 | 60.1 | 63.2 | 32% |
| `merge4-a` (main checkout) | base `0d648f14` | 2031 | 20.3 | 49.7 | 52.3 | 18% |
| `merge4-b` (main checkout) | base `0d648f14` | 1421 | 14.6 | 71.1 | 76.4 | 44% |

Within the base's own spread, which follows the machine's load (the other agent's runs and
builds). The movie path's only work at the pier is the small in-world feed: 1.7 ms a decode
on guest thread 19, once a game frame, the same before and after (M3, handle 3).

## Tests

- `videodec::tests::parse` (7): Exp-Golomb and fixed fields through emulation prevention; a
  read past the end; Annex-B splitting at 3- and 4-byte start codes; the movies' SPS (POC
  fields, VUI reorder depth 2); an SPS scaling list skipped; the level's DPB size without a
  VUI and none for POC type 2; a slice header's frame number and POC lsb. Streams are written
  by `tests/writer.rs` (no game bytes).
- `videodec::tests::display` (8): I P B B P B B gives none, none, then display order and the
  rest at the flush; each picture keeps its unit's pts, attached value and pixels; an IDR shows
  every earlier picture first; the POC lsb wraps without reordering; POC type 2 has no delay;
  POC type 1 counts; a unit with unknown parameter sets goes out in decode order; reset drops
  the waiting pictures and resets the host.
- `startup_videodec::tests` (2): through `create`, `Decode` and `Flush` with guest structs over
  a decode-order host, the title's picture info and frame get display order, its attached
  values and pixels (failed before the wiring: `[0, 3, 1, 2, 6, 4, 5]`); Flush takes `(ctrl,
  frame buffer, picture info)` and checks the info's size (failed before: four-argument read).
- `crates/os/tests/videodec_movie.rs` (opt-in `PSXRS_DUMP_PS4_FOLDER`, macOS): M1.
- `scripts/scenarios.toml`: `firstlight-movie` (the scenario of M2-M3); the play script tests
  that read the scenarios (`test_play`, `test_play_paths`, `test_play_trust`,
  `test_play_references`: 42 OK).

## Gate (final tree)

`cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`;
`PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo test --workspace --no-fail-fast` (under
the machine lock); `cargo test --release --locked -p cli --test style`; the opt-in movie test.
All pass: fmt clean; clippy clean (after `is_multiple_of` in the test writer); workspace
7839 passed, 0 failed, 41 ignored; style 2 passed; the movie test passes (1.16 vs 0.62). The
first workspace run found `startup_videodec/tests.rs` at 208 lines against the 200 limit for
a file outside a `tests/` folder; trimmed to 200 and rerun.

## Unproven

- The flip clock's spread (M3's last paragraph): a repeat or catch-up in 0.1-6% of a film's
  flips, varying run to run and the same in both binaries. The next step is in
  `video_out_flip/pacing.rs` (every title's flips, not the movie path): measure whether
  completing a 30-Hz flip on the vblank tick, as the console does, removes the repeats in
  `firstlight-movie` without slowing `firstlight-walk` or Neptunia (X9-NEP's 16.7/33 ms case).
- The picture is checked by eye on captures (same frames, colours, crop), not by hash: the
  frames shown at a capture moment differ between runs by the film's own timing.
- Real audio (an interactive run, the owner's ears) is not exercised: harness runs are silent
  test runs. The films' decode rate keeps the film clock (M2 (e)); audio is the title's own
  (`sceAudioOut`), untouched here.
- MMCO 5 (a POC reset inside a stream) is not read; none of the titles' x264 films use it.
  Field-coded (interlaced) streams are not exercised by any test.
- Second Son's films are checked for route and picture only (M5), not measured for order or
  pacing.

## M5. Second Son's route (`ss-after`)

`secondson-play` with `build/s1fl/psxrs-build-after` on an image built in this worktree
(`games/SecondSon`, output sha256 `18b40753...`), `PSXRS_DIAG_VIDEODEC=1`: exit 0, errors 0.
The boot film (handle 1: 308 decodes, two none while the wrapper waits out the reorder
depth, then a picture a call; three Flush calls give two pictures and none) and the intro
cinematic (handle 2: 901 decodes, 899 pictures) play through the wrapper; the crawl, the
title screen and the cinematic's lighthouse and coast scenes show in `sheet-1.png` with the
right picture.
