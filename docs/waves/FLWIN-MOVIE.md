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
- First Light on bus 02 (`firstlight-play`, 240 s, `games\FirstLightMovie`): capture sheets with
  film frames, the log without a videodec refusal, `PSXRS_DIAG_VIDEODEC=1` decode times.

## Results

(pending)
