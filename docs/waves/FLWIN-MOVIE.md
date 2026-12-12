# FLWIN-MOVIE — inFAMOUS First Light's films on Windows (sceVideodec through Media Foundation)

## Scope

- Base `ebe7cee0` (`gameplay-60fps`); branch `wave-flmovie`; worktree `D:\Projects\psxrs-flmovie`.
- Owned: `crates/os` `videodec*`, `startup_videodec*`, `services/platform/videodec*` and the
  platform media startup (`services/platform/media*.rs`), their tests, this document. Not owned:
  `crates/gpu` (wave-flfix).
- GPU: bus 02 only, First Light runs that show the films, build `games\FirstLightMovie`.

## The fault

`services/platform/videodec.rs` routes every target but macOS to `videodec_gone.rs`, whose
`create` refuses ("only the macOS VideoToolbox decoder exists"), so `sceVideodecCreateDecoder`
answers `0x80c10000` and First Light's `.bsf` films (raw Annex-B H.264, High 4.2, 1920x1080
crop 8, B-frames with a reorder depth of 2: MOV-FL.md) never play on Windows.

## Plan

1. **Host decoder** `services/platform/videodec_windows*.rs`, behind the same
   `VideoDecoderHost`/`VideoDecoder` interface as `videodec_macos.rs`: Media Foundation's H.264
   decoder MFT (`CLSID_MSH264DecoderMFT`, software, synchronous), input
   `MFVideoFormat_H264` (Annex-B as the title gives it), output `MFVideoFormat_NV12`.
   Start-up reuses `media::startup` (COM per thread, MF once).
   - `decode`: one access unit per input sample, the sample time a per-decoder key that maps back
     to the unit's pts and attached value; every output the MFT has ready goes to a queue (a
     stream change renegotiates NV12 and retries); one picture handed out per call.
   - `flush`: `MFT_MESSAGE_COMMAND_DRAIN` once, then one held picture a call until none.
   - `reset`: `MFT_MESSAGE_COMMAND_FLUSH`, the queue and keys dropped. Delete drops the MFT.
   - The copy: the output type's stride, coded rows and display aperture (`media_types::Shape`)
     into the console's layout, pitch align 64, height align 16, last row repeated into the
     padding (as the macOS adapter does); `Picture` fields as on macOS.
2. **Order**: the MFT hands pictures back in display order (it reorders by POC itself), so the
   display-order wrapper (`videodec::in_display_order`, MOV-FL) is skipped for it: a
   `VideoDecoder::display_order()` answer (default false; the Windows decoder says true) decides
   in `startup_videodec::create`. The macOS path is unchanged.
3. **Router**: `videodec.rs` sends Windows to the new decoder, macOS to VideoToolbox, the rest to
   `videodec_gone.rs`.

What would disprove it: the MFT reassigning sample times (keys out not those of the picture's own
unit), or holding pictures so long the film starts visibly late. Both are measured (tests and
the opt-in cutscene test).

## Verification

- Unit/integration (Windows, seconds): a 340-byte fixture `crates/os/tests/data/flat_200x90.h264`
  (8 flat pictures, luma 16 + 24 n, chroma 128, `IPBB` with B-frames, no SEI; made with
  `ffmpeg -f lavfi -i "color=gray:s=200x90:r=30,format=yuv420p,geq=lum='16+N*24':cb=128:cr=128"
  -frames:v 8 -c:v libx264 -profile:v high -bf 2 -b_strategy 0 -g 8 -qp 8
  -x264-params b-pyramid=none:scenecut=0:no-sei=1 -bsf:v filter_units=remove_types=6 -f h264`;
  ffmpeg decodes it to exactly those values): size 200x90, pitch 256, padded height 96 (crops
  56 and 6), every visible and padding-row byte, each picture's pts/attached its own unit's, the
  display order, held pictures out at flush, reset then a clean re-decode, delete.
- `startup_videodec` HLE test that a display-order host is not wrapped.
- Opt-in `videodec_movie` on Windows (`PSXRS_DUMP_PS4_FOLDER`): the therapy cutscene's 120 units,
  display order checked, decode time per picture.
- First Light on bus 02 (`firstlight-movie`, 200 s, `games\FirstLightMovie`): capture sheets with
  film frames, the log without a videodec refusal, `PSXRS_DIAG_VIDEODEC=1` decode times.

## Results

Commit `c301e330` (decoder, tests); this document after it.

### What was built (and how it differs from the plan)

- `services/platform/videodec_windows.rs` (host, decoder, queue, hand-out),
  `videodec_windows_mft.rs` (the transform: create, types, input, output, drain, discard),
  `videodec_windows_samples.rs` (unit into a sample, empty output samples, the NV12 copy into
  the console layout). `videodec.rs` routes Windows there; other non-macOS targets still refuse.
- **Low-latency mode** (`MF_LOW_LATENCY` on the transform), not in the plan: without it the
  decoder held all 8 pictures of the fixture until the flush (a whole DPB). With it the pictures
  still come out in display order, one a call after the reorder depth: fixture 7 before the
  flush and 1 at it; in the game 2 held at each film's end, as on the console.
- `VideoDecoder::display_order()` (default false; the Windows decoder and the wrapper itself say
  true); `startup_videodec::create` skips `in_display_order` when it is true. macOS unchanged.
- A frame buffer too small still gets the picture info (no bytes written), so the HLE answers
  `FRAME_BUFFER_SIZE` as before instead of a failure.
- Reference citations (another project's name, files and lines) removed from the videodec and
  platform media sources; they say `reference-matched` only.

### Tests

- `crates/os/tests/videodec_host.rs` (Windows): the fixture decodes to 200x90, pitch 256, padded
  height 96; every visible and padding-row byte of both planes (luma 16 + 24 n, chroma 128), the
  columns past the width untouched; order `0, 2, 3, 1, 5, 6, 4, 7` (decode indices) with each
  picture's own pts and attached value; the flush hands back the held picture; reset then a
  clean re-decode; a small frame gets the info but no bytes; a decoder after a delete works.
- `startup_videodec/tests/host.rs` (Windows): the same stream through `sceVideodecDecode` and
  `sceVideodecFlush` (three arguments): picture info in display order, width 208 (align 16),
  pitch 256, padded height 96, crops 0/56/0/6, flush one picture a call then none.
- `startup_videodec/tests/order.rs`: a host claiming display order is not wrapped (first unit's
  picture at once; a decode-order host gets none); the existing wrapper test moved here.
- Opt-in `videodec_movie` now runs on Windows too
  (`PSXRS_DUMP_PS4_FOLDER=E:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575`, release): the
  therapy cutscene's first 120 units come back from Media Foundation in exactly the order the
  wrapper works out from the slice headers (`0, 3, 4, 5, 6, 2, 7, 8, 9, 1, 12, ...`, MOV-FL's
  M1 order). Decode cost alone: median 3.1 ms, p95 20.7 ms, max 38.6 ms (VideoToolbox: 2.4,
  5.7, 134).
- Gates on `c301e330`: `cargo fmt -p os --check` clean, workspace clippy `-D warnings` clean,
  `cargo test --workspace` 8,330 passed 0 failed, `cargo test -p cli --test style` 2/2.

### The game (bus 02)

`py scripts/play.py firstlight-movie --bus 02 --seconds 200 --label flmovie-1 --env
PSXRS_DIAG_VIDEODEC=1 --exe D:/Projects/psxrs/games/FirstLightMovie/FirstLight.exe --source
D:/Projects/psxrs/games/FirstLightMovie/FirstLight_data`, `lift` backend, game PID 65168, run
folder `build/play/20261212-110117-flmovie-1`. `firstlight-movie` rather than `firstlight-play`:
the latter presses Options to skip the intro; this one holds on the boot film and the therapy
cutscene with a shot every 5 s. `games\FirstLightMovie` is a copy of `games\FirstLight`
relinked with this branch's host (`relink ... --machine`, result ok).

- Ran 182 s, 31/31 steps, quit, exit 0, no hang or device loss. The report says `failed` only on
  the 32 inherited start-up lines `mutex unlock refused 80020001` (thread 17; the console answers
  the same, docs/14-MACOS-LEDGER.md around line 605), none from the film path.
- No videodec refusal: three decoders created, every call answered 0.

| handle | film | decodes | pictures | flush (calls / pictures) | decode ms median / p95 / max | call interval |
|---|---|---|---|---|---|---|
| 1 | `cutscene/splash_america` (boot logo) | 367 | 365 | 3 / 2 | 7.9 / 24.3 / 85.5 | 33.4 ms |
| 2 | `cutscene/v_int_therapy` (story cutscene) | 1,594 | 1,592 | 3 / 2 | 10.5 / 28.4 / 58.2 | 33.4 ms |
| 3 | in-world feed (4 KB units) | 1,282 | 1,280 | - | 1.7 / 3.5 / 8.6 | 41.6 ms |

  The first picture of a film comes at its third unit (reorder depth 2), each later call gives
  one, the two held come back at the flush: every unit the title sends becomes a picture. The
  films keep their own 33.4 ms clock (as on macOS, MOV-FL M2), so the decode cost does not set
  the film's pace; the game ran 30 fps through the cutscene.
- Captures (`game/captures`, `sheet-1.png`): 001-003 the boot film ("Sony Computer Entertainment
  presents" and its legal text), 005 the lore crawl, 008-016 the therapy cutscene (Fetch on the
  bench under the spotlight, close-up of her face: right colours, no tearing or chroma shift),
  020 the game after it. On the old path these films never started.
- Audio/video sync: the harness shows no audio, so it is not measured.

### Unproven / next

- Film audio and its sync with the pictures (needs an audio-aware run or the owner's ears).
- Decode cost in the game (median 8-10 ms, p95 24-28 ms, max 85 ms on the first large units)
  is several times VideoToolbox's and runs on the guest's decode thread; no frame of the film
  missed its 33 ms turn here, but a loaded machine might. Next if needed: hardware decode
  (a D3D11 device manager on the transform) or a worker-thread count.
- The other `.bsf` films (`v_credits`, the `ui/` tutorial clips, the ends) not reached by this
  route; same decoder, same calls.
